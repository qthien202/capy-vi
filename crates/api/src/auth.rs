//! Đăng nhập bằng passkey (WebAuthn), không email, không mật khẩu.
//!
//! - `GET  /api/auth/challenge`: challenge dùng một lần (5 phút), lưu trong D1.
//! - `POST /api/auth/register`: tạo tài khoản mới từ passkey vừa tạo (tối đa `MAX_USERS` tài khoản).
//! - `POST /api/auth/login`: kiểm chữ ký ES256 của passkey bằng khóa công khai đã lưu.
//! - `POST /api/auth/logout`.
//!
//! Phiên: token ngẫu nhiên trong cookie HttpOnly; D1 chỉ giữ SHA-256 của token.

use capy_core::webauthn::{self, AuthData, ClientData, b64url_decode, b64url_encode};
use js_sys::{Array, Function, JSON, Object, Reflect, Uint8Array};
use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CryptoKey, SubtleCrypto};
use worker::{D1Database, Date, Request, Response, Result, RouteContext};

const COOKIE: &str = "capy_session";
const SESSION_MS: i64 = 365 * 24 * 3600 * 1000;
const CHALLENGE_MS: i64 = 5 * 60 * 1000;

fn now() -> i64 {
    Date::now().as_millis() as i64
}

/// Id tài khoản của phiên hiện tại, hoặc response 401 (429 khi gọi quá dồn dập).
pub async fn user(req: &Request, ctx: &RouteContext<()>) -> std::result::Result<String, Result<Response>> {
    let user = match session_user(req, &ctx.d1("DB").map_err(Err)?).await {
        Ok(Some(u)) => u,
        Ok(None) => return Err(Response::error("Chưa đăng nhập", 401)),
        Err(e) => return Err(Err(e)),
    };
    if !allowed(ctx, "API_LIMIT", &user).await {
        return Err(too_many());
    }
    Ok(user)
}

/// Giới hạn tần suất của Cloudflare (đếm trong bộ nhớ, không ghi D1). Thiếu binding → cho qua.
async fn allowed(ctx: &RouteContext<()>, binding: &str, key: &str) -> bool {
    match ctx.env.rate_limiter(binding) {
        Ok(rl) => rl.limit(key.to_string()).await.map(|o| o.success).unwrap_or(true),
        Err(_) => true,
    }
}

fn too_many() -> Result<Response> {
    Response::error("Thao tác quá nhanh, thử lại sau một phút", 429)
}

fn client_ip(req: &Request) -> String {
    req.headers().get("CF-Connecting-IP").ok().flatten().unwrap_or_default()
}

/// Đếm theo ngày (UTC), một lần ghi D1: `false` khi `key` đã dùng hết `max` lượt hôm nay.
pub async fn take_quota(db: &D1Database, key: &str, max: u32) -> Result<bool> {
    let day = (now() / 86_400_000) as f64;
    let res = db
        .prepare(
            "INSERT INTO quotas (key, day, n) VALUES (?1, ?2, 1)
             ON CONFLICT (key, day) DO UPDATE SET n = n + 1 WHERE n < ?3",
        )
        .bind(&[key.into(), day.into(), (max as f64).into()])?
        .run()
        .await?;
    Ok(res.meta()?.and_then(|m| m.changes) == Some(1))
}

fn var_u32(ctx: &RouteContext<()>, name: &str, default: u32) -> u32 {
    ctx.var(name).ok().and_then(|v| v.to_string().parse().ok()).unwrap_or(default)
}

async fn session_user(req: &Request, db: &D1Database) -> Result<Option<String>> {
    let Some(token) = cookie(req) else { return Ok(None) };
    #[derive(Deserialize)]
    struct Row {
        user_id: String,
    }
    let row: Option<Row> = db
        .prepare("SELECT user_id FROM sessions WHERE token_hash = ?1 AND expires > ?2")
        .bind(&[hash_token(&token).await?.into(), (now() as f64).into()])?
        .first(None)
        .await?;
    Ok(row.map(|r| r.user_id))
}

fn cookie(req: &Request) -> Option<String> {
    let header = req.headers().get("Cookie").ok().flatten()?;
    header.split(';').find_map(|c| c.trim().strip_prefix(&format!("{COOKIE}=")).map(str::to_string))
}

pub async fn challenge(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if !allowed(&ctx, "AUTH_LIMIT", &client_ip(&req)).await {
        return too_many();
    }
    let db = ctx.d1("DB")?;
    let value = b64url_encode(&random(32)?);
    let t = now() as f64;
    db.batch(vec![
        db.prepare("DELETE FROM challenges WHERE expires < ?1").bind(&[t.into()])?,
        db.prepare("INSERT INTO challenges (value, expires) VALUES (?1, ?2)")
            .bind(&[value.as_str().into(), (t + CHALLENGE_MS as f64).into()])?,
    ])
    .await?;
    Response::from_json(&serde_json::json!({ "challenge": value }))
}

#[derive(Deserialize)]
struct Register {
    id: String,
    client_data: String,
    attestation: String,
}

pub async fn register(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if !allowed(&ctx, "AUTH_LIMIT", &client_ip(&req)).await {
        return too_many();
    }
    let Ok(body) = req.json::<Register>().await else {
        return Response::error("Dữ liệu không hợp lệ", 400);
    };
    let db = ctx.d1("DB")?;
    if !check_client(&req, &db, &body.client_data, "webauthn.create").await? {
        return Response::error("Passkey không hợp lệ hoặc đã hết hạn, hãy thử lại", 400);
    }
    let auth = b64url_decode(&body.attestation)
        .and_then(|a| webauthn::attestation_auth_data(&a))
        .and_then(|a| AuthData::parse(&a));
    let Some(auth) = auth else {
        return Response::error("Passkey không hợp lệ", 400);
    };
    if !auth.user_verified() || auth.rp_id_hash != rp_id_hash(&req).await? {
        return Response::error("Passkey không hợp lệ", 400);
    }
    // Chỉ nhận ES256 (P-256): iCloud Keychain và Google Password Manager đều dùng loại này.
    let Some((cred_id, key)) = auth.credential else {
        return Response::error("Máy này tạo loại passkey chưa hỗ trợ", 400);
    };
    let cred_id = b64url_encode(&cred_id);
    if cred_id != body.id {
        return Response::error("Passkey không hợp lệ", 400);
    }

    let taken = db.prepare("SELECT 1 AS x FROM credentials WHERE id = ?1").bind(&[cred_id.as_str().into()])?;
    if taken.first::<serde_json::Value>(None).await?.is_some() {
        return Response::error("Passkey này đã được đăng ký", 409);
    }

    // Mỗi IP tạo tối đa SIGNUPS_PER_IP tài khoản/ngày (lưu SHA-256 của IP, không lưu IP).
    let ip = hash_token(&client_ip(&req)).await?;
    if !take_quota(&db, &format!("signup:{ip}"), var_u32(&ctx, "SIGNUPS_PER_IP", 5)).await? {
        return Response::error("Hôm nay mạng này đã tạo nhiều tài khoản, thử lại ngày mai", 429);
    }

    // Luôn là tài khoản mới, có trần tổng số tài khoản (chốt an toàn cho gói free).
    // Đầy thì cả lệnh không ghi gì (credential chỉ được thêm khi user vừa được tạo).
    let max = var_u32(&ctx, "MAX_USERS", 1000) as f64;
    let user = random_uuid()?;
    let t = now() as f64;
    let results = db
        .batch(vec![
            db.prepare("INSERT INTO users (id, created_at) SELECT ?1, ?2 WHERE (SELECT COUNT(*) FROM users) < ?3")
                .bind(&[user.as_str().into(), t.into(), max.into()])?,
            db.prepare(
                "INSERT OR IGNORE INTO credentials (id, user_id, public_key, sign_count, created_at)
                 SELECT ?1, ?2, ?3, ?4, ?5 WHERE EXISTS (SELECT 1 FROM users WHERE id = ?2)",
            )
            .bind(&[
                cred_id.as_str().into(),
                user.as_str().into(),
                b64url_encode(&key).into(),
                (auth.sign_count as f64).into(),
                t.into(),
            ])?,
        ])
        .await?;
    let changes = |i: usize| results.get(i).and_then(|r| r.meta().ok().flatten()).and_then(|m| m.changes);
    if changes(0) != Some(1) {
        return Response::error("Capy Ví đã đủ số tài khoản, chưa nhận thêm người mới", 403);
    }
    if changes(1) != Some(1) {
        return Response::error("Passkey này đã được đăng ký", 409);
    }
    start_session(&db, &user).await
}

#[derive(Deserialize)]
struct Login {
    id: String,
    client_data: String,
    authenticator_data: String,
    signature: String,
}

pub async fn login(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if !allowed(&ctx, "AUTH_LIMIT", &client_ip(&req)).await {
        return too_many();
    }
    let Ok(body) = req.json::<Login>().await else {
        return Response::error("Dữ liệu không hợp lệ", 400);
    };
    let db = ctx.d1("DB")?;
    let deny = || Response::error("Không đăng nhập được bằng passkey này", 401);
    if !check_client(&req, &db, &body.client_data, "webauthn.get").await? {
        return Response::error("Passkey không hợp lệ hoặc đã hết hạn, hãy thử lại", 400);
    }

    #[derive(Deserialize)]
    struct Cred {
        user_id: String,
        public_key: String,
        sign_count: f64,
    }
    let cred: Option<Cred> = db
        .prepare("SELECT user_id, public_key, sign_count FROM credentials WHERE id = ?1")
        .bind(&[body.id.as_str().into()])?
        .first(None)
        .await?;
    let Some(cred) = cred else {
        return Response::error("Passkey này chưa gắn với tài khoản nào", 401);
    };

    let (Some(auth_bytes), Some(client_bytes), Some(sig), Some(key)) = (
        b64url_decode(&body.authenticator_data),
        b64url_decode(&body.client_data),
        b64url_decode(&body.signature).and_then(|s| webauthn::der_to_raw(&s)),
        b64url_decode(&cred.public_key),
    ) else {
        return deny();
    };
    let Some(auth) = AuthData::parse(&auth_bytes) else { return deny() };
    if !auth.user_verified() || auth.rp_id_hash != rp_id_hash(&req).await? {
        return deny();
    }
    // Dữ liệu được ký = authenticatorData ‖ SHA-256(clientDataJSON)
    let mut signed = auth_bytes.clone();
    signed.extend(sha256(&client_bytes).await?);
    if !verify_es256(&key, &sig, &signed).await? {
        return deny();
    }
    // Bộ đếm: passkey đồng bộ thường luôn là 0; khác 0 thì phải tăng (chống passkey bị sao chép).
    let stored = cred.sign_count as u32;
    if (stored != 0 || auth.sign_count != 0) && auth.sign_count <= stored {
        return deny();
    }
    db.prepare("UPDATE credentials SET sign_count = ?2 WHERE id = ?1")
        .bind(&[body.id.as_str().into(), (auth.sign_count as f64).into()])?
        .run()
        .await?;
    start_session(&db, &cred.user_id).await
}

pub async fn logout(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if let Some(token) = cookie(&req) {
        ctx.d1("DB")?
            .prepare("DELETE FROM sessions WHERE token_hash = ?1")
            .bind(&[hash_token(&token).await?.into()])?
            .run()
            .await?;
    }
    let mut resp = Response::empty()?.with_status(204);
    resp.headers_mut().set("Set-Cookie", &format!("{COOKIE}=; Path=/api; Max-Age=0; HttpOnly; Secure; SameSite=Strict"))?;
    Ok(resp)
}

/// clientDataJSON đúng loại thao tác, đúng origin của request, và challenge còn hạn (dùng xong xóa luôn).
async fn check_client(req: &Request, db: &D1Database, client_data: &str, kind: &str) -> Result<bool> {
    let Some(client) = b64url_decode(client_data).and_then(|b| ClientData::parse(&b)) else {
        return Ok(false);
    };
    let url = req.url()?;
    if client.kind != kind || client.cross_origin || client.origin != url.origin().ascii_serialization() {
        return Ok(false);
    }
    let used = db
        .prepare("DELETE FROM challenges WHERE value = ?1 AND expires > ?2")
        .bind(&[client.challenge.as_str().into(), (now() as f64).into()])?
        .run()
        .await?;
    Ok(used.meta()?.and_then(|m| m.changes) == Some(1))
}

/// rpId = tên miền của app (passkey chỉ dùng được trên đúng tên miền này).
async fn rp_id_hash(req: &Request) -> Result<[u8; 32]> {
    let url = req.url()?;
    let host = url.host_str().unwrap_or_default();
    let h = sha256(host.as_bytes()).await?;
    h.try_into().map_err(|_| "sha256".into())
}

async fn start_session(db: &D1Database, user: &str) -> Result<Response> {
    let token = b64url_encode(&random(32)?);
    let t = now() as f64;
    let yesterday = (now() / 86_400_000 - 1) as f64;
    db.batch(vec![
        db.prepare("DELETE FROM sessions WHERE expires < ?1").bind(&[t.into()])?,
        db.prepare("DELETE FROM quotas WHERE day < ?1").bind(&[yesterday.into()])?,
        db.prepare("INSERT INTO sessions (token_hash, user_id, expires) VALUES (?1, ?2, ?3)")
            .bind(&[hash_token(&token).await?.into(), user.into(), (t + SESSION_MS as f64).into()])?,
    ])
    .await?;
    let mut resp = Response::from_json(&serde_json::json!({ "user": user }))?;
    resp.headers_mut().set(
        "Set-Cookie",
        &format!("{COOKIE}={token}; Path=/api; Max-Age={}; HttpOnly; Secure; SameSite=Strict", SESSION_MS / 1000),
    )?;
    Ok(resp)
}

async fn hash_token(token: &str) -> Result<String> {
    Ok(b64url_encode(&sha256(token.as_bytes()).await?))
}

// ===== WebCrypto của Workers =====

fn subtle() -> Result<SubtleCrypto> {
    Ok(Reflect::get(&crypto()?, &"subtle".into()).map_err(js)?.unchecked_into())
}

fn crypto() -> Result<JsValue> {
    Reflect::get(&js_sys::global(), &"crypto".into()).map_err(js)
}

fn random(n: u32) -> Result<Vec<u8>> {
    let c = crypto()?;
    let buf = Uint8Array::new_with_length(n);
    let f: Function = Reflect::get(&c, &"getRandomValues".into()).map_err(js)?.unchecked_into();
    f.call1(&c, &buf).map_err(js)?;
    Ok(buf.to_vec())
}

fn random_uuid() -> Result<String> {
    let c = crypto()?;
    let f: Function = Reflect::get(&c, &"randomUUID".into()).map_err(js)?.unchecked_into();
    f.call0(&c).map_err(js)?.as_string().ok_or_else(|| "uuid".into())
}

async fn sha256(data: &[u8]) -> Result<Vec<u8>> {
    let p = subtle()?.digest_with_str_and_u8_array("SHA-256", data).map_err(js)?;
    Ok(Uint8Array::new(&JsFuture::from(p).await.map_err(js)?).to_vec())
}

async fn verify_es256(point: &[u8], sig: &[u8; 64], data: &[u8]) -> Result<bool> {
    let s = subtle()?;
    let import: Object = JSON::parse(r#"{"name":"ECDSA","namedCurve":"P-256"}"#).map_err(js)?.unchecked_into();
    let algo: Object = JSON::parse(r#"{"name":"ECDSA","hash":"SHA-256"}"#).map_err(js)?.unchecked_into();
    let key = s
        .import_key_with_object("raw", &Uint8Array::from(point), &import, false, &Array::of1(&"verify".into()))
        .map_err(js)?;
    let Ok(key) = JsFuture::from(key).await else { return Ok(false) }; // khóa hỏng
    let key: CryptoKey = key.unchecked_into();
    let ok = s
        .verify_with_object_and_buffer_source_and_buffer_source(&algo, &key, &Uint8Array::from(&sig[..]), &Uint8Array::from(data))
        .map_err(js)?;
    Ok(JsFuture::from(ok).await.map_err(js)?.as_bool() == Some(true))
}

fn js(e: JsValue) -> worker::Error {
    worker::Error::JsError(format!("{e:?}"))
}
