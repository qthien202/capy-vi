//! Đồng bộ nền với Worker: đẩy ảnh → đẩy khoản chi → kéo thay đổi từ máy khác.
//! Mọi lỗi mạng chỉ làm đổi trạng thái; dữ liệu vẫn an toàn trong IndexedDB và thử lại lần sau.

use std::cell::Cell;

use capy_core::sync::{MAX_CHANGES, PAGE_SIZE, SyncRequest, SyncResponse};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestInit, RequestRedirect, Response};

use crate::state::{AppState, SyncStatus};
use crate::{db, prefs, time};

thread_local! {
    static RUNNING: Cell<bool> = const { Cell::new(false) };
    static AGAIN: Cell<bool> = const { Cell::new(false) };
}

enum Error {
    Offline,
    SignedOut,
    Server(u16),
    Local(String),
}

impl From<String> for Error {
    fn from(e: String) -> Self {
        Error::Local(e)
    }
}

/// Gọi bao nhiêu lần cũng được: chỉ một lượt chạy tại một thời điểm, gọi trong lúc chạy thì chạy thêm một lượt.
pub fn trigger(state: AppState) {
    if RUNNING.with(|r| r.replace(true)) {
        AGAIN.with(|a| a.set(true));
        return;
    }
    spawn_local(async move {
        loop {
            AGAIN.with(|a| a.set(false));
            state.sync.set(SyncStatus::Syncing);
            let status = match run(state).await {
                Ok(()) => SyncStatus::Synced(time::now()),
                Err(Error::Offline) => SyncStatus::Offline,
                Err(Error::SignedOut) => SyncStatus::SignedOut,
                Err(Error::Server(code)) => SyncStatus::Failed(format!("Máy chủ báo lỗi {code}")),
                Err(Error::Local(e)) => SyncStatus::Failed(e),
            };
            state.sync.set(status);
            if !AGAIN.with(Cell::get) {
                break;
            }
        }
        RUNNING.with(|r| r.set(false));
    });
}

async fn run(state: AppState) -> Result<(), Error> {
    loop {
        // Ảnh trước khoản chi, mỗi vòng: máy khác kéo khoản chi về là có ảnh để tải.
        push_photos().await?;
        let ids = db::outbox().await?;
        let mut changes = Vec::new();
        for id in ids.iter().take(MAX_CHANGES) {
            match db::expense(id).await? {
                Some(e) if e.is_valid() => changes.push(e),
                // Mất hoặc không hợp lệ: server sẽ không nhận, giữ lại chỉ làm kẹt hàng chờ.
                _ => db::outbox_done(id).await?,
            }
        }

        let body = serde_json::to_string(&SyncRequest { since: prefs::sync_cursor(), changes: changes.clone() })
            .map_err(|e| e.to_string())?;
        let res = call("POST", "/api/sync", Some(body.into()), true).await?;
        let text = JsFuture::from(res.text().map_err(js)?).await.map_err(js)?;
        let res: SyncResponse =
            serde_json::from_str(&text.as_string().unwrap_or_default()).map_err(|e| e.to_string())?;

        for sent in &changes {
            db::ack_sent(sent).await?;
        }
        let pulled = res.changes.len();
        for incoming in res.changes {
            if db::merge_incoming(&incoming).await? {
                state.put_local(incoming);
            }
        }
        prefs::set_sync_cursor(res.cursor);

        if pulled < PAGE_SIZE && db::outbox().await?.is_empty() {
            return Ok(());
        }
    }
}

async fn push_photos() -> Result<(), Error> {
    for id in db::photo_outbox().await? {
        let Some(blob) = db::photo(&id).await? else {
            db::photo_outbox_done(&id).await?;
            continue;
        };
        match call("PUT", &format!("/api/photos/{id}"), Some(blob.into()), false).await {
            Ok(_) => db::photo_outbox_done(&id).await?,
            // Ảnh hỏng/không hợp lệ: thử lại cũng vô ích, bỏ khỏi hàng chờ (ảnh vẫn còn trên máy).
            Err(Error::Server(413 | 415 | 400)) => db::photo_outbox_done(&id).await?,
            // Lỗi phía server (vd. KV hết dung lượng / quota ghi trong ngày): giữ ảnh trong hàng chờ,
            // thử lại lượt sau; không để ảnh chặn đồng bộ số liệu.
            Err(Error::Server(500..)) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

async fn call(method: &str, path: &str, body: Option<JsValue>, json: bool) -> Result<Response, Error> {
    let init = RequestInit::new();
    init.set_method(method);
    // Chưa đăng nhập Access → bị chuyển hướng sang trang login; bắt lại thay vì đi theo.
    init.set_redirect(RequestRedirect::Manual);
    if let Some(b) = &body {
        init.set_body(b);
    }
    let req = Request::new_with_str_and_init(path, &init).map_err(js)?;
    if json {
        req.headers().set("Content-Type", "application/json").map_err(js)?;
    }
    let resp = JsFuture::from(window().fetch_with_request(&req)).await.map_err(|_| Error::Offline)?;
    let resp: Response = resp.dyn_into().map_err(js)?;
    match resp.status() {
        200..=299 => Ok(resp),
        0 | 401 | 403 => Err(Error::SignedOut), // 0 = opaque redirect
        code => Err(Error::Server(code)),
    }
}

fn js(e: JsValue) -> Error {
    Error::Local(format!("{e:?}"))
}
