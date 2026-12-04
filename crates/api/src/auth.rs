//! Đăng nhập bằng passkey (WebAuthn), không email, không mật khẩu.
//!
//! - `GET  /api/auth/challenge`: challenge ký HMAC, dùng một lần (5 phút); phát ra không ghi D1.
//! - `POST /api/auth/register`: tạo tài khoản mới từ passkey vừa tạo (tối đa `MAX_USERS` tài khoản).
//! - `POST /api/auth/login`: kiểm chữ ký ES256 của passkey bằng khóa công khai đã lưu.
//! - `POST /api/auth/logout`.
//! - `POST /api/auth/avatar` `{avatar}`: đổi avatar.
//!
//! Phiên: token ngẫu nhiên trong cookie HttpOnly; D1 chỉ giữ SHA-256 của token.

use capy_core::id;
use capy_core::webauthn::{self, AuthData, ClientData, b64url_decode, b64url_encode};
use js_sys::{Array, Function, JSON, Object, Reflect, Uint8Array};
use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CryptoKey, SubtleCrypto};
use std::cell::RefCell;
use std::collections::HashMap;
use std::net::IpAddr;

use worker::{D1Database, Date, Request, Response, Result, RouteContext, console_warn};

const COOKIE: &str = "capy_session";
const SESSION_MS: i64 = 365 * 24 * 3600 * 1000;
const CHALLENGE_MS: i64 = 5 * 60 * 1000;

fn now() -> i64 {
    Date::now().as_millis() as i64
}

/// Id tài khoản của phiên hiện tại, hoặc response 401 (429 khi gọi quá dồn dập).
pub async fn user(req: &Request, ctx: &RouteContext<()>) -> std::result::Result<String, Result<Response>> {
    user_limited(req, ctx, "API_LIMIT").await
}

/// Như `user`, với giới hạn tần suất riêng (vd. tải ảnh về: máy mới mở Feed tải cả trăm ảnh một lúc).
pub async fn user_limited(req: &Request, ctx: &RouteContext<()>, limit: &str) -> std::result::Result<String, Result<Response>> {
    let user = match session_user(req, &ctx.d1("DB").map_err(Err)?).await {
        Ok(Some(u)) => u,
        Ok(None) => return Err(Response::error("Chưa đăng nhập", 401)),
        Err(e) => return Err(Err(e)),
    };
    if !allowed(ctx, limit, &user).await {
        return Err(too_many());
    }
    Ok(user)
}

/// Giới hạn tần suất của Cloudflare (đếm trong bộ nhớ, không ghi D1). Thiếu binding → cho qua.
async fn allowed(ctx: &RouteContext<()>, binding: &str, key: &str) -> bool {
    match ctx.env.rate_limiter(binding) {
        Ok(rl) => rl.limit(key.to_string()).await.map(|o| o.success).unwrap_or(true),
        Err(_) => {
            console_warn!("thiếu binding giới hạn tần suất {binding}");
            true
        }
    }
}

fn too_many() -> Result<Response> {
    Response::error("Thao tác quá nhanh, thử lại sau một phút", 429)
}

/// Nhóm IP của người gọi: IPv4 nguyên địa chỉ, IPv6 theo /64 (một máy chủ thuê có cả dải /64,
/// đổi địa chỉ mỗi lần gọi được, nên đếm theo từng địa chỉ thì vô dụng).
fn client_ip(req: &Request) -> String {
    let raw = req.headers().get("CF-Connecting-IP").ok().flatten().unwrap_or_default();
    match raw.parse::<IpAddr>() {
        Ok(IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        Ok(ip) => ip.to_string(),
        Err(_) => {
            console_warn!("thiếu CF-Connecting-IP");
            "unknown".into()
        }
    }
}

/// Ngày UTC: cùng mốc reset với hạn mức free của Cloudflare (0 giờ UTC = 7 giờ sáng VN).
fn today() -> f64 {
    (now() / 86_400_000) as f64
}

/// Hạn mức trong ngày: cộng `weight` vào bộ đếm `key`, một lần ghi D1.
/// `false` (không ghi gì) khi cộng vào sẽ vượt `max`.
pub async fn take_quota(db: &D1Database, key: &str, max: u32, weight: u32) -> Result<bool> {
    take(db, key, today(), max, weight).await
}

/// Lượt đã dùng hôm nay của `key` (một lượt đọc D1, không ghi).
pub async fn quota_used(db: &D1Database, key: &str) -> Result<u32> {
    #[derive(Deserialize)]
    struct Row {
        n: f64,
    }
    let row: Option<Row> = db
        .prepare("SELECT n FROM quotas WHERE key = ?1 AND day = ?2")
        .bind(&[key.into(), today().into()])?
        .first(None)
        .await?;
    Ok(row.map_or(0, |r| r.n as u32))
}

/// Hạn mức trọn đời tài khoản (`day` = 0, không bị dọn).
pub async fn take_lifetime(db: &D1Database, key: &str, max: u32, weight: u32) -> Result<bool> {
    take(db, key, 0.0, max, weight).await
}

async fn take(db: &D1Database, key: &str, day: f64, max: u32, weight: u32) -> Result<bool> {
    let res = db
        .prepare(
            "INSERT INTO quotas (key, day, n) SELECT ?1, ?2, ?4 WHERE ?4 <= ?3
             ON CONFLICT (key, day) DO UPDATE SET n = n + ?4 WHERE n + ?4 <= ?3",
        )
        .bind(&[key.into(), day.into(), (max as f64).into(), (weight as f64).into()])?
        .run()
        .await?;
    Ok(res.meta()?.and_then(|m| m.changes) == Some(1))
}

pub fn var_u32(ctx: &RouteContext<()>, name: &str, default: u32) -> u32 {
    ctx.var(name).ok().and_then(|v| v.to_string().parse().ok()).unwrap_or(default)
}

thread_local! {
    /// Phiên đã kiểm gần đây (hash token → tài khoản, lúc kiểm), theo isolate: gọi API liên tục
    /// không tốn một lượt đọc D1 mỗi request. Đăng xuất ở isolate khác có hiệu lực sau tối đa 5 phút.
    static SESSIONS: RefCell<HashMap<String, (String, i64)>> = RefCell::new(HashMap::new());
}
const SESSION_MEMO_MS: i64 = 5 * 60 * 1000;

async fn session_user(req: &Request, db: &D1Database) -> Result<Option<String>> {
    let Some(token) = cookie(req) else { return Ok(None) };
    let hash = hash_token(&token).await?;
    let t = now();
    if let Some(u) = SESSIONS.with(|s| s.borrow().get(&hash).filter(|(_, at)| t - at < SESSION_MEMO_MS).map(|(u, _)| u.clone())) {
        return Ok(Some(u));
    }
    #[derive(Deserialize)]
    struct Row {
        user_id: String,
    }
    let row: Option<Row> = db
        .prepare("SELECT user_id FROM sessions WHERE token_hash = ?1 AND expires > ?2")
        .bind(&[hash.as_str().into(), (t as f64).into()])?
        .first(None)
        .await?;
    let user = row.map(|r| r.user_id);
    SESSIONS.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() > 1000 {
            s.clear(); // ponytail: xóa sạch thay vì LRU; chỉ là bộ nhớ đệm
        }
        match &user {
            Some(u) => s.insert(hash, (u.clone(), t)),
            None => s.remove(&hash),
        }
    });
    Ok(user)
}

fn cookie(req: &Request) -> Option<String> {
    let header = req.headers().get("Cookie").ok().flatten()?;
    header.split(';').find_map(|c| c.trim().strip_prefix(&format!("{COOKIE}=")).map(str::to_string))
}

/// Challenge không lưu gì khi phát (gọi bao nhiêu cũng không tốn lượt ghi D1):
/// hạn dùng (8 byte) ‖ ngẫu nhiên (16) ‖ HMAC-SHA256 của hai phần đầu (16).
/// Chỉ ghi D1 để đánh dấu "đã dùng" sau khi passkey hợp lệ (chống dùng lại). Không giới hạn tần suất:
/// phát ra không tốn gì; giới hạn nằm ở register/login.
pub async fn challenge(_req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let mut value = ((now() + CHALLENGE_MS) as u64).to_be_bytes().to_vec();
    value.extend(random(16)?);
    let mac = hmac(&ctx, &value).await?;
    value.extend(&mac[..16]);
    Response::from_json(&serde_json::json!({ "challenge": b64url_encode(&value) }))
}

/// Challenge do server này phát và còn hạn → hạn dùng (ms).
async fn verify_challenge(ctx: &RouteContext<()>, challenge: &str) -> Result<Option<i64>> {
    let Some(b) = b64url_decode(challenge).filter(|b| b.len() == 40) else { return Ok(None) };
    let mac = hmac(ctx, &b[..24]).await?;
    // So sánh không dừng sớm
    if mac[..16].iter().zip(&b[24..]).fold(0u8, |d, (x, y)| d | (x ^ y)) != 0 {
        return Ok(None);
    }
    let expires = u64::from_be_bytes(b[..8].try_into().map_err(|_| "challenge")?) as i64;
    Ok((expires > now()).then_some(expires))
}

/// Đánh dấu challenge đã dùng; `false` nếu đã dùng rồi (gửi lại cùng một passkey assertion).
async fn consume(db: &D1Database, challenge: &str, expires: i64) -> Result<bool> {
    let res = db
        .prepare("INSERT OR IGNORE INTO challenges (value, expires) VALUES (?1, ?2)")
        .bind(&[challenge.into(), (expires as f64).into()])?
        .run()
        .await?;
    Ok(res.meta()?.and_then(|m| m.changes) == Some(1))
}

#[derive(Deserialize)]
struct Register {
    name: String,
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
    let Some(name) = id::username(&body.name) else {
        return Response::error("Tên đăng nhập 3–24 ký tự: chữ không dấu, số, dấu chấm, gạch dưới", 422);
    };
    let db = ctx.d1("DB")?;
    let Some((challenge, expires)) = check_client(&req, &ctx, &body.client_data, "webauthn.create").await? else {
        return Response::error("Passkey không hợp lệ hoặc đã hết hạn, hãy thử lại", 400);
    };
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

    let taken = db.prepare("SELECT 1 AS x FROM users WHERE name = ?1").bind(&[name.as_str().into()])?;
    if taken.first::<serde_json::Value>(None).await?.is_some() {
        return Response::error("Tên đăng nhập này đã có người dùng", 409);
    }
    let taken = db.prepare("SELECT 1 AS x FROM credentials WHERE id = ?1").bind(&[cred_id.as_str().into()])?;
    if taken.first::<serde_json::Value>(None).await?.is_some() {
        return Response::error("Passkey này đã được đăng ký", 409);
    }

    // Tài khoản mới mỗi ngày: theo nhóm IP (khóa là HMAC của IP, không đảo ngược được) và toàn app.
    // Kiểm trước mọi lần ghi khác: hết lượt thì không ghi gì. 403 = hết hạn mức (429 = gọi quá nhanh).
    let ip = b64url_encode(&hmac(&ctx, client_ip(&req).as_bytes()).await?);
    if !take_quota(&db, &format!("signup:{ip}"), var_u32(&ctx, "SIGNUPS_PER_IP", 10), 1).await?
        || !take_quota(&db, "signup:*", var_u32(&ctx, "SIGNUPS_PER_DAY", 20), 1).await?
    {
        return Response::error("Hôm nay Capy Ví đã nhận đủ người mới, thử lại ngày mai", 403);
    }
    if !consume(&db, &challenge, expires).await? {
        return Response::error("Passkey không hợp lệ hoặc đã hết hạn, hãy thử lại", 400);
    }

    // Luôn là tài khoản mới, có trần tổng số tài khoản (chốt an toàn cho gói free).
    // Đầy thì cả lệnh không ghi gì (credential chỉ được thêm khi user vừa được tạo).
    let max = var_u32(&ctx, "MAX_USERS", 120) as f64;
    let avatar = id::default_avatar(&name);
    let user = random_uuid()?;
    let t = now() as f64;
    let results = db
        .batch(vec![
            db.prepare("INSERT INTO users (id, created_at, name, avatar) SELECT ?1, ?2, ?4, ?5 WHERE (SELECT COUNT(*) FROM users) < ?3")
                .bind(&[user.as_str().into(), t.into(), max.into(), name.as_str().into(), avatar.into()])?,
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
    start_session(&db, &user, Some(&name), avatar).await
}

#[derive(Deserialize)]
struct Login {
    /// Không bắt buộc: có thì passkey phải thuộc đúng tên này.
    #[serde(default)]
    name: Option<String>,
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
    let Some((challenge, expires)) = check_client(&req, &ctx, &body.client_data, "webauthn.get").await? else {
        return Response::error("Passkey không hợp lệ hoặc đã hết hạn, hãy thử lại", 400);
    };

    #[derive(Deserialize)]
    struct Cred {
        user_id: String,
        name: Option<String>,
        avatar: u8,
        public_key: String,
        sign_count: f64,
    }
    let cred: Option<Cred> = db
        .prepare(
            "SELECT c.user_id, u.name, u.avatar, c.public_key, c.sign_count
             FROM credentials c JOIN users u ON u.id = c.user_id WHERE c.id = ?1",
        )
        .bind(&[body.id.as_str().into()])?
        .first(None)
        .await?;
    let Some(cred) = cred else {
        return Response::error("Passkey này chưa gắn với tài khoản nào", 401);
    };
    // Gõ tên mà chọn passkey của tên khác (vd. hai người chung Apple ID) → từ chối.
    if let Some(typed) = body.name.as_deref().map(str::trim).filter(|n| !n.is_empty())
        && id::username(typed) != cred.name
    {
        return Response::error("Passkey này không thuộc tên đăng nhập đó", 401);
    }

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
    // Mỗi lần đăng nhập ghi ~7 dòng D1: giới hạn theo ngày (hết lượt thì không ghi gì).
    if !take_quota(&db, &format!("login:{}", cred.user_id), var_u32(&ctx, "LOGINS_PER_DAY", 10), 1).await? {
        return Response::error("Hôm nay đã đăng nhập quá nhiều lần, thử lại ngày mai", 403);
    }
    // Chữ ký đúng rồi mới tốn một lượt ghi để chặn dùng lại.
    if !consume(&db, &challenge, expires).await? {
        return Response::error("Passkey không hợp lệ hoặc đã hết hạn, hãy thử lại", 400);
    }
    db.prepare("UPDATE credentials SET sign_count = ?2 WHERE id = ?1")
        .bind(&[body.id.as_str().into(), (auth.sign_count as f64).into()])?
        .run()
        .await?;
    start_session(&db, &cred.user_id, cred.name.as_deref(), cred.avatar).await
}

/// `POST /api/auth/avatar` `{avatar}`: đổi avatar (số trong bộ có sẵn). Tối đa 20 lần/ngày (mỗi lần 2 dòng ghi D1).
pub async fn set_avatar(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let user = match user(&req, &ctx).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    #[derive(Deserialize)]
    struct Body {
        avatar: u8,
    }
    let Ok(Body { avatar }) = req.json().await else {
        return Response::error("Avatar không hợp lệ", 422);
    };
    if avatar >= id::AVATARS {
        return Response::error("Avatar không hợp lệ", 422);
    }
    let db = ctx.d1("DB")?;
    if !take_quota(&db, &format!("avatar:{user}"), 20, 1).await? {
        return Response::error("Hôm nay đã đổi avatar nhiều lần, thử lại ngày mai", 403);
    }
    db.prepare("UPDATE users SET avatar = ?2 WHERE id = ?1").bind(&[user.as_str().into(), avatar.into()])?.run().await?;
    Response::empty().map(|r| r.with_status(204))
}

pub async fn logout(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if let Some(token) = cookie(&req) {
        let hash = hash_token(&token).await?;
        SESSIONS.with(|s| s.borrow_mut().remove(&hash));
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

/// clientDataJSON đúng loại thao tác, đúng origin của request, và challenge do server phát còn hạn.
/// Chưa ghi gì: gọi `consume` sau khi passkey hợp lệ.
async fn check_client(req: &Request, ctx: &RouteContext<()>, client_data: &str, kind: &str) -> Result<Option<(String, i64)>> {
    let Some(client) = b64url_decode(client_data).and_then(|b| ClientData::parse(&b)) else {
        return Ok(None);
    };
    let url = req.url()?;
    if client.kind != kind || client.cross_origin || client.origin != url.origin().ascii_serialization() {
        return Ok(None);
    }
    Ok(verify_challenge(ctx, &client.challenge).await?.map(|exp| (client.challenge, exp)))
}

/// rpId = tên miền của app (passkey chỉ dùng được trên đúng tên miền này).
async fn rp_id_hash(req: &Request) -> Result<[u8; 32]> {
    let url = req.url()?;
    let host = url.host_str().unwrap_or_default();
    let h = sha256(host.as_bytes()).await?;
    h.try_into().map_err(|_| "sha256".into())
}

async fn start_session(db: &D1Database, user: &str, name: Option<&str>, avatar: u8) -> Result<Response> {
    let token = b64url_encode(&random(32)?);
    let t = now() as f64;
    let yesterday = today() - 1.0;
    db.batch(vec![
        db.prepare("DELETE FROM sessions WHERE expires < ?1").bind(&[t.into()])?,
        db.prepare("DELETE FROM quotas WHERE day > 0 AND day < ?1").bind(&[yesterday.into()])?,
        db.prepare("DELETE FROM challenges WHERE expires < ?1").bind(&[t.into()])?,
        db.prepare("INSERT INTO sessions (token_hash, user_id, expires) VALUES (?1, ?2, ?3)")
            .bind(&[hash_token(&token).await?.into(), user.into(), (t + SESSION_MS as f64).into()])?,
    ])
    .await?;
    let mut resp = Response::from_json(&serde_json::json!({ "user": user, "name": name, "avatar": avatar }))?;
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

/// HMAC-SHA256 bằng secret `AUTH_SECRET` (`wrangler secret put AUTH_SECRET`). Thiếu secret → lỗi (đóng mặc định).
async fn hmac(ctx: &RouteContext<()>, data: &[u8]) -> Result<Vec<u8>> {
    let secret = ctx.secret("AUTH_SECRET")?.to_string();
    let s = subtle()?;
    let algo: Object = JSON::parse(r#"{"name":"HMAC","hash":"SHA-256"}"#).map_err(js)?.unchecked_into();
    let key = s
        .import_key_with_object("raw", &Uint8Array::from(secret.as_bytes()), &algo, false, &Array::of1(&"sign".into()))
        .map_err(js)?;
    let key: CryptoKey = JsFuture::from(key).await.map_err(js)?.unchecked_into();
    let sig = s.sign_with_str_and_u8_array("HMAC", &key, data).map_err(js)?;
    Ok(Uint8Array::new(&JsFuture::from(sig).await.map_err(js)?).to_vec())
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
