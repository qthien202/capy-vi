use std::cell::RefCell;

use capy_core::jwt;
use js_sys::{Array, JSON, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CryptoKey, SubtleCrypto};
use worker::{Date, Fetch, Request, Response, Result, RouteContext, Url};

/// JWT do Cloudflare Access ký, gắn vào mọi request đã đăng nhập.
const ACCESS_JWT: &str = "Cf-Access-Jwt-Assertion";

thread_local! {
    /// Bộ khóa công khai của team (JSON từ /cdn-cgi/access/certs), cache theo isolate.
    static CERTS: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
}

/// Email người dùng đã được Access xác thực, hoặc response 401.
///
/// Không tin header email: kiểm chữ ký JWT bằng khóa công khai của team, rồi `aud`/`iss`/`exp`.
/// Thiếu cấu hình `ACCESS_TEAM_DOMAIN` / `ACCESS_AUD` → luôn 401 (đóng mặc định).
/// Local (`wrangler dev`): `DEV_USER` trong `.dev.vars` — không bao giờ đặt biến này trên production.
pub async fn user(req: &Request, ctx: &RouteContext<()>) -> std::result::Result<String, Result<Response>> {
    if let Ok(dev) = ctx.var("DEV_USER") {
        return Ok(dev.to_string());
    }
    let deny = || Err(Response::error("Chưa đăng nhập", 401));
    let (Ok(team), Ok(aud)) = (ctx.var("ACCESS_TEAM_DOMAIN"), ctx.var("ACCESS_AUD")) else {
        return deny();
    };
    let (team, aud) = (team.to_string(), aud.to_string());
    let Some(token) = req.headers().get(ACCESS_JWT).ok().flatten().and_then(|t| jwt::parse(&t)) else {
        return deny();
    };
    let iss = format!("https://{team}");
    let now = (Date::now().as_millis() / 1000) as i64;
    if team.is_empty() || !token.claims.check(&aud, &iss, now) {
        return deny();
    }
    match verify(&iss, &token).await {
        Ok(true) => Ok(token.claims.email.to_lowercase()),
        _ => deny(),
    }
}

async fn verify(iss: &str, token: &jwt::Token) -> Result<bool> {
    let Some(jwk) = key(iss, &token.kid).await? else {
        return Ok(false);
    };
    let subtle: SubtleCrypto = Reflect::get(&js_sys::global(), &"crypto".into())
        .and_then(|c| Reflect::get(&c, &"subtle".into()))
        .map_err(js)?
        .unchecked_into();
    let algo = JSON::parse(r#"{"name":"RSASSA-PKCS1-v1_5","hash":"SHA-256"}"#).map_err(js)?;
    let algo: &Object = algo.unchecked_ref();
    let jwk = JSON::parse(&jwk.to_string()).map_err(js)?;
    let usages = Array::of1(&"verify".into());
    let key = subtle.import_key_with_object("jwk", jwk.unchecked_ref(), algo, false, &usages).map_err(js)?;
    let key: CryptoKey = JsFuture::from(key).await.map_err(js)?.unchecked_into();
    let ok = subtle
        .verify_with_object_and_buffer_source_and_buffer_source(
            algo,
            &key,
            &Uint8Array::from(token.signature.as_slice()),
            &Uint8Array::from(token.signed.as_slice()),
        )
        .map_err(js)?;
    Ok(JsFuture::from(ok).await.map_err(js)?.as_bool() == Some(true))
}

/// Khóa theo `kid`; không thấy trong cache thì tải lại một lần (Access xoay khóa định kỳ).
async fn key(iss: &str, kid: &str) -> Result<Option<serde_json::Value>> {
    let find = |certs: &serde_json::Value| {
        certs["keys"].as_array().and_then(|ks| ks.iter().find(|k| k["kid"] == kid)).cloned()
    };
    if let Some(k) = CERTS.with(|c| c.borrow().as_ref().and_then(find)) {
        return Ok(Some(k));
    }
    let url = Url::parse(&format!("{iss}/cdn-cgi/access/certs"))?;
    let certs: serde_json::Value = Fetch::Url(url).send().await?.json().await?;
    let k = find(&certs);
    CERTS.with(|c| *c.borrow_mut() = Some(certs));
    Ok(k)
}

fn js(e: JsValue) -> worker::Error {
    worker::Error::JsError(format!("{e:?}"))
}
