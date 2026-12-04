//! Passkey + mã hóa đầu-cuối: gọi `public/vault.js` (WebAuthn, PRF, WebCrypto AES-GCM).
//! Một lần Face ID / vân tay vừa đăng nhập vừa mở khóa; khoản chi và ảnh được mã hóa trước khi rời máy.

use capy_core::Expense;
use capy_core::sync::Record;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::Blob;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = capyVault, js_name = ready, catch)]
    fn js_ready() -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = commit, catch)]
    fn js_commit(slot: &str) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = wipe, catch)]
    fn js_wipe() -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = forget, catch)]
    fn js_forget() -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = discard, catch)]
    fn js_discard() -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = signUp, catch)]
    fn js_sign_up(challenge: &str, name: &str) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = signIn, catch)]
    fn js_sign_in(challenge: &str, name: &str) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = unlock, catch)]
    fn js_unlock(keys: &str) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = seal, catch)]
    fn js_seal(text: &str, aad: &str) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = open, catch)]
    fn js_open(data: &str, aad: &str) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = sealBlob, catch)]
    fn js_seal_blob(blob: &Blob, aad: &str) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = capyVault, js_name = openBlob, catch)]
    fn js_open_blob(blob: &Blob, aad: &str) -> Result<js_sys::Promise, JsValue>;
}

async fn call(p: Result<js_sys::Promise, JsValue>) -> Result<JsValue, String> {
    JsFuture::from(p.map_err(err)?).await.map_err(err)
}

fn err(e: JsValue) -> String {
    js_sys::Error::from(e).message().into()
}

/// Máy này đã có khóa dữ liệu chưa.
pub async fn ready() -> bool {
    call(js_ready()).await.ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Tạo passkey cho tài khoản mới → JSON gửi `POST /api/auth/register`. Gọi ngay trong cử chỉ bấm.
pub async fn sign_up(challenge: &str, name: &str) -> Result<String, String> {
    Ok(call(js_sign_up(challenge, name)).await?.as_string().unwrap_or_default())
}

/// Đăng nhập bằng passkey có sẵn → JSON gửi `POST /api/auth/login`. Gọi ngay trong cử chỉ bấm.
pub async fn sign_in(challenge: &str, name: &str) -> Result<String, String> {
    Ok(call(js_sign_in(challenge, name)).await?.as_string().unwrap_or_default())
}

/// Mở khóa dữ liệu bằng PRF của passkey vừa đăng ký / đăng nhập. `keys` = JSON từ `GET /api/keys`.
/// Trả slot mới (JSON) cần gửi lên server nếu tài khoản chưa có khóa.
pub async fn unlock(keys: &str) -> Result<Option<String>, String> {
    Ok(call(js_unlock(keys)).await?.as_string())
}

/// Server đã lưu đúng `slot` này → giữ khóa tương ứng trên máy.
pub async fn commit(slot: &str) -> Result<(), String> {
    call(js_commit(slot)).await.map(drop)
}

/// Không lưu được slot → bỏ khóa mới (chưa mã hóa gì bằng nó); passkey đang chờ giữ để thử lại.
/// Passkey vừa tạo mà server không nhận: nhờ trình quản lý mật khẩu xóa (Safari 26, Chrome 132+).
pub async fn forget() {
    let _ = call(js_forget()).await;
}

pub async fn wipe() -> bool {
    call(js_wipe()).await.is_ok()
}

pub async fn discard() {
    let _ = call(js_discard()).await;
}

pub async fn seal(e: &Expense) -> Result<Record, String> {
    let json = serde_json::to_string(e).map_err(|e| e.to_string())?;
    let data = call(js_seal(&json, &e.id)).await?.as_string().unwrap_or_default();
    Ok(Record { id: e.id.clone(), updated_at: e.updated_at, data })
}

/// `None` nếu không giải mã được (khóa khác / dữ liệu hỏng).
pub async fn open(r: &Record) -> Option<Expense> {
    let json = call(js_open(&r.data, &r.id)).await.ok()?.as_string()?;
    // Máy khác (bản cũ / lỗi) có thể gửi dòng sai: server không kiểm được nữa nên kiểm ở đây.
    serde_json::from_str::<Expense>(&json).ok().filter(|e| e.id == r.id && e.is_valid())
}

pub async fn seal_blob(blob: &Blob, id: &str) -> Result<Blob, String> {
    call(js_seal_blob(blob, id)).await?.dyn_into().map_err(err)
}

pub async fn open_blob(blob: &Blob, id: &str) -> Option<Blob> {
    call(js_open_blob(blob, id)).await.ok()?.dyn_into().ok()
}
