//! Đọc chữ trong ảnh trên máy: gọi `public/ocr/ocr.js` (Tesseract.js, tiếng Việt).

use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::Blob;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = capyOcr, catch)]
    fn capy_ocr(blob: &Blob) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_name = capyOcrWarm, catch)]
    fn capy_ocr_warm() -> Result<(), JsValue>;
}

/// Nạp sẵn thư viện để lúc chụp xong đọc được ngay.
pub fn warm() {
    let _ = capy_ocr_warm();
}

/// Chữ đọc được; `None` nếu chưa nạp được thư viện (lần đầu mà mất mạng) hoặc lỗi.
pub async fn read(blob: &Blob) -> Option<String> {
    JsFuture::from(capy_ocr(blob).ok()?).await.ok()?.as_string()
}
