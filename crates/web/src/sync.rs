//! Đồng bộ nền với Worker: đẩy ảnh → đẩy khoản chi → kéo thay đổi từ máy khác.
//! Mọi lỗi mạng chỉ làm đổi trạng thái; dữ liệu vẫn an toàn trong IndexedDB và thử lại lần sau.
//! Mọi thứ rời máy đều đã mã hóa (`vault`); máy chưa có khóa thì dừng ở trạng thái `Locked`.

use std::cell::{Cell, RefCell};

use std::time::Duration;

use leptos::prelude::set_timeout;
use capy_core::sync::{MAX_CHANGES, PAGE_SIZE, SyncRequest, SyncResponse};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestInit, RequestRedirect, Response};

use crate::state::{AppState, SyncStatus};
use crate::{db, prefs, time, vault};

thread_local! {
    static RUNNING: Cell<bool> = const { Cell::new(false) };
    static AGAIN: Cell<bool> = const { Cell::new(false) };
    /// Đã hẹn một lượt đồng bộ lại sau 429.
    static RETRY: Cell<bool> = const { Cell::new(false) };
    /// Challenge đăng nhập lấy sẵn (giá trị, lúc lấy).
    static CHALLENGE: RefCell<Option<(String, i64)>> = const { RefCell::new(None) };
    /// Tài khoản đang đăng nhập nhưng máy chưa có khóa (Locked): đăng nhập lại phải ra đúng tài khoản này.
    static ACCOUNT: RefCell<Option<String>> = const { RefCell::new(None) };
}

async fn json(res: web_sys::Response) -> Option<serde_json::Value> {
    let text = JsFuture::from(res.text().ok()?).await.ok()?.as_string()?;
    serde_json::from_str(&text).ok()
}

async fn json_field(res: web_sys::Response, field: &str) -> Option<String> {
    json(res).await?[field].as_str().map(str::to_string)
}

enum Error {
    Offline,
    SignedOut,
    Locked,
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
                Err(Error::Locked) => SyncStatus::Locked,
                // Hạn mức chung (đăng ký mở): dữ liệu vẫn trên máy, gửi tiếp ở lần sau.
                // Hạn mức ngày reset lúc 0 giờ UTC = 7 giờ sáng ở VN.
                Err(Error::Server(403)) => SyncStatus::Failed("Đã đồng bộ hết hạn mức hôm nay — dữ liệu vẫn trên máy, tiếp tục sau 7 giờ sáng".into()),
                // Gọi quá dồn dập (vd. chụp liền mấy khoản): không phải lỗi, tự thử lại sau một phút.
                Err(Error::Server(429)) => {
                    if !RETRY.with(|r| r.replace(true)) {
                        set_timeout(
                            move || {
                                RETRY.with(|r| r.set(false));
                                trigger(state);
                            },
                            Duration::from_secs(60),
                        );
                    }
                    SyncStatus::Waiting
                }
                Err(Error::Server(code)) => SyncStatus::Failed(format!("Máy chủ báo lỗi {code}")),
                Err(Error::Local(e)) => SyncStatus::Failed(e),
            };
            if matches!(status, SyncStatus::SignedOut | SyncStatus::Locked) {
                prefetch_challenge();
            }
            state.sync.set(status);
            if !AGAIN.with(Cell::get) {
                break;
            }
        }
        RUNNING.with(|r| r.set(false));
    });
}

/// Lấy sẵn challenge đăng nhập: lúc bấm phải gọi passkey ngay (Safari iOS chỉ cho mở Face ID trong
/// cử chỉ người dùng), không kịp chờ mạng. Challenge sống 5 phút trên server.
fn prefetch_challenge() {
    // Còn challenge mới lấy (< 2 phút) thì thôi, khỏi gọi lại mỗi lượt đồng bộ.
    if CHALLENGE.with(|c| c.borrow().as_ref().is_some_and(|(_, at)| time::now() - at < 2 * 60_000)) {
        return;
    }
    spawn_local(async {
        let Ok(res) = call("GET", "/api/auth/challenge", None, false).await else { return };
        let ch = json_field(res, "challenge").await;
        CHALLENGE.with(|c| *c.borrow_mut() = ch.map(|v| (v, time::now())));
    });
}

/// Bấm "Đăng nhập" / "Tạo tài khoản": một lần passkey (Face ID / vân tay) vừa đăng nhập
/// vừa mở khóa dữ liệu, rồi đồng bộ. `done` chạy ngay khi đăng nhập + mở khóa xong, trước lượt đồng bộ
/// (đồng bộ lỗi, vd. hết hạn mức, không được giữ người dùng lại ở màn hình đăng nhập).
pub fn authenticate(state: AppState, new_account: bool, name: String, done: impl FnOnce() + 'static) {
    let before = state.sync.get_untracked();
    let challenge = CHALLENGE.with(|c| c.borrow_mut().take()).filter(|(_, at)| time::now() - at < 4 * 60_000);
    let Some((challenge, _)) = challenge else {
        prefetch_challenge(); // chưa có / sắp hết hạn: lấy mới, bấm lại
        state.sync.set(SyncStatus::Failed("Chưa kết nối được máy chủ, bấm lại sau giây lát".into()));
        return;
    };
    // Khóa nút ngay (đồng bộ, vẫn trong cử chỉ người dùng): bấm hai lần không chạy hai lượt.
    state.sync.set(SyncStatus::Syncing);
    spawn_local(async move {
        match sign_in_and_unlock(&challenge, new_account, &name).await {
            Ok(()) => {
                done();
                trigger(state);
            }
            Err(None) => {
                // Người dùng hủy Face ID / vân tay: về như cũ.
                state.sync.set(if matches!(before, SyncStatus::Failed(_)) { SyncStatus::SignedOut } else { before });
                prefetch_challenge();
            }
            Err(Some(SyncStatus::Locked)) => trigger(state), // kiểm lại trạng thái → Locked + challenge mới
            Err(Some(s)) => {
                state.sync.set(s);
                prefetch_challenge();
            }
        }
    });
}

/// `Err(None)` = người dùng hủy; `Err(Some(trạng thái))` = lỗi cần hiện.
async fn sign_in_and_unlock(challenge: &str, new_account: bool, name: &str) -> Result<(), Option<SyncStatus>> {
    let failed = |m: &str| Some(SyncStatus::Failed(m.into()));
    let status = |e: Error| match e {
        Error::Offline => Some(SyncStatus::Offline),
        Error::SignedOut => Some(SyncStatus::SignedOut),
        Error::Server(429) => failed("Thao tác quá nhanh, thử lại sau một phút"),
        _ => failed("Máy chủ đang lỗi, thử lại sau"),
    };

    let (payload, path) = if new_account {
        (vault::sign_up(challenge, name).await.map_err(|_| None)?, "/api/auth/register")
    } else {
        (vault::sign_in(challenge, name).await.map_err(|_| None)?, "/api/auth/login")
    };
    let res = call("POST", path, Some(payload.into()), true).await;
    // Server từ chối hẳn (tên trùng, hết lượt, dữ liệu sai): passkey vừa tạo không gắn với tài khoản nào,
    // báo máy xóa đi. Mất mạng / 5xx / 429 thì không: có thể server đã tạo tài khoản rồi.
    if new_account && matches!(res, Err(Error::Server(400 | 403 | 409 | 422))) {
        vault::forget().await;
    }
    match res {
        Ok(res) => {
            let body = json(res).await.unwrap_or_default();
            // Đang mở khóa tài khoản A mà lại chọn passkey của tài khoản B (vd. chung Apple ID):
            // không chuyển tài khoản, kẻo dữ liệu chờ gửi của máy này lọt sang B.
            let expected = ACCOUNT.with(|a| a.borrow().clone());
            if let Some(expected) = expected.filter(|_| !new_account)
                && body["user"].as_str() != Some(expected.as_str())
            {
                let _ = call("POST", "/api/auth/logout", None, true).await;
                return Err(failed("Passkey này thuộc tài khoản khác — hãy chọn passkey của tài khoản đang dùng"));
            }
            if let Some(n) = body["name"].as_str() {
                prefs::set_username(n);
            }
            if let Some(a) = body["avatar"].as_u64() {
                prefs::set_avatar(a as u8);
            }
        }
        // 403: đăng ký = đủ số tài khoản / đủ người mới hôm nay; đăng nhập = quá số lần trong ngày.
        Err(Error::Server(403)) if new_account => return Err(failed("Capy Ví tạm chưa nhận thêm người mới, thử lại sau 7 giờ sáng")),
        Err(Error::Server(403)) => return Err(failed("Hôm nay đã đăng nhập quá nhiều lần, thử lại sau 7 giờ sáng")),
        Err(Error::SignedOut) if name.is_empty() => return Err(failed("Passkey này chưa gắn với tài khoản nào — hãy tạo tài khoản")),
        Err(Error::SignedOut) => return Err(failed("Passkey này không thuộc tên đăng nhập đó")),
        Err(Error::Server(409)) if new_account => return Err(failed("Tên đăng nhập này đã có người dùng, chọn tên khác")),
        Err(Error::Server(422)) => return Err(failed("Tên đăng nhập 3–24 ký tự: chữ không dấu, số, dấu chấm, gạch dưới")),
        Err(Error::Server(400 | 409)) => return Err(failed("Passkey không hợp lệ, hãy thử lại")),
        Err(e) => return Err(status(e)),
    }

    // Mở khóa dữ liệu bằng PRF của chính passkey vừa dùng.
    let res = call("GET", "/api/keys", None, false).await.map_err(status)?;
    let keys = JsFuture::from(res.text().map_err(|_| None)?).await.map_err(|_| None)?.as_string().unwrap_or_default();
    match vault::unlock(&keys).await {
        Ok(None) => Ok(()),
        // Khóa mới chỉ được giữ trên máy khi server đã lưu bản bọc: không bao giờ mã hóa bằng
        // một khóa mà máy khác không mở được.
        Ok(Some(slot)) => match call("POST", "/api/keys", Some(slot.clone().into()), true).await {
            Ok(_) => vault::commit(&slot).await.map_err(|e| Some(SyncStatus::Failed(e))),
            Err(e) => {
                vault::discard().await;
                Err(match e {
                    Error::Server(409) => Some(SyncStatus::Locked), // máy khác vừa tạo khóa trước
                    e => status(e),
                })
            }
        },
        // Máy chưa trả khóa PRF cả lúc tạo passkey lẫn lần Face ID xin thêm ngay sau đó: bấm Đăng nhập để hoàn tất.
        Err(e) if e == "needs-prf" => Err(Some(SyncStatus::Locked)),
        Err(e) if e == "unsupported" => Err(failed("Máy này chưa hỗ trợ mã hóa bằng passkey (cần iOS 18+ hoặc Chrome mới trên Android)")),
        Err(e) if e == "other-passkey" => Err(failed("Passkey này chưa mở được dữ liệu của tài khoản (passkey tạo trên hệ điều hành khác)")),
        Err(e) => Err(Some(SyncStatus::Failed(e))),
    }
}

async fn run(state: AppState) -> Result<(), Error> {
    if !vault::ready().await {
        // Chưa có khóa trên máy: kiểm đăng nhập trước (401 → SignedOut), rồi mới tới Locked.
        let keys = json(call("GET", "/api/keys", None, false).await?).await.unwrap_or_default();
        ACCOUNT.with(|a| *a.borrow_mut() = keys["user"].as_str().map(str::to_string));
        // Màn đăng nhập điền sẵn đúng tên của tài khoản đang giữ phiên.
        if let Some(n) = keys["name"].as_str() {
            prefs::set_username(n);
        }
        return Err(Error::Locked);
    }
    let mut unreadable = 0;
    let mut photos_waiting = false;
    loop {
        // Ảnh trước khoản chi, mỗi vòng: máy khác kéo khoản chi về là có ảnh để tải.
        // Hết lượt ảnh thì thôi gửi ảnh trong lượt này (không gửi lại rồi bị từ chối mỗi vòng).
        if !photos_waiting {
            photos_waiting = !push_photos().await?;
        }
        let ids = db::outbox().await?;
        let mut changes = Vec::new();
        for id in ids.iter().take(MAX_CHANGES) {
            match db::expense(id).await? {
                Some(e) if e.is_valid() => changes.push(e),
                // Mất hoặc không hợp lệ: server sẽ không nhận, giữ lại chỉ làm kẹt hàng chờ.
                _ => db::outbox_done(id).await?,
            }
        }

        let mut sealed = Vec::with_capacity(changes.len());
        for e in &changes {
            sealed.push(vault::seal(e).await?);
        }
        let body = serde_json::to_string(&SyncRequest { since: prefs::sync_cursor(), changes: sealed })
            .map_err(|e| e.to_string())?;
        let res = call("POST", "/api/sync", Some(body.into()), true).await?;
        let text = JsFuture::from(res.text().map_err(js)?).await.map_err(js)?;
        let res: SyncResponse =
            serde_json::from_str(&text.as_string().unwrap_or_default()).map_err(|e| e.to_string())?;

        for sent in &changes {
            db::ack_sent(sent).await?;
        }
        let pulled = res.changes.len();
        for record in res.changes {
            // Không mở được (khóa khác / hỏng): bỏ qua dòng đó, không chặn cả lượt, nhưng báo ra.
            let Some(incoming) = vault::open(&record).await else {
                unreadable += 1;
                continue;
            };
            if db::merge_incoming(&incoming).await? {
                state.put_local(incoming);
            }
        }
        prefs::set_sync_cursor(res.cursor);

        if pulled < PAGE_SIZE && db::outbox().await?.is_empty() {
            return match unreadable {
                0 if photos_waiting => Err(Error::Local("Đã tải đủ ảnh cho phép — ảnh còn lại vẫn trên máy, gửi sau".into())),
                0 => Ok(()),
                n => Err(Error::Local(format!("{n} khoản trên máy chủ không mở được hoặc bị hỏng"))),
            };
        }
    }
}

/// `Ok(false)` = còn ảnh phải chờ vì hết hạn mức ảnh (403).
async fn push_photos() -> Result<bool, Error> {
    for id in db::photo_outbox().await? {
        let Some(blob) = db::photo(&id).await? else {
            db::photo_outbox_done(&id).await?;
            continue;
        };
        let sealed = vault::seal_blob(&blob, &id).await?;
        match call("PUT", &format!("/api/photos/{id}"), Some(sealed.into()), false).await {
            Ok(_) => db::photo_outbox_done(&id).await?,
            // Ảnh hỏng/không hợp lệ: thử lại cũng vô ích, bỏ khỏi hàng chờ (ảnh vẫn còn trên máy).
            Err(Error::Server(413 | 415 | 400)) => db::photo_outbox_done(&id).await?,
            // Lỗi phía server (vd. KV hết dung lượng / quota ghi trong ngày): giữ ảnh trong hàng chờ,
            // thử lại lượt sau; không để ảnh chặn đồng bộ số liệu.
            Err(Error::Server(500..)) => break,
            // Hết hạn mức ảnh: khoản chi vẫn đồng bộ, ảnh chờ. Gọi quá nhanh: thử lại lượt sau.
            Err(Error::Server(403)) => return Ok(false),
            Err(Error::Server(429)) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

/// Đổi avatar (cần mạng: lưu trên server để máy khác cũng thấy).
pub async fn set_avatar(n: u8) -> Result<(), String> {
    let body = JsValue::from_str(&format!("{{\"avatar\":{n}}}"));
    match call("POST", "/api/auth/avatar", Some(body), true).await {
        Ok(_) => {
            prefs::set_avatar(n);
            Ok(())
        }
        Err(Error::Offline) => Err("Cần có mạng để đổi avatar".into()),
        Err(Error::Server(403)) => Err("Hôm nay đã đổi avatar nhiều lần, thử lại ngày mai".into()),
        Err(Error::Server(429)) => Err("Thao tác quá nhanh, thử lại sau một phút".into()),
        Err(_) => Err("Chưa đổi được avatar, thử lại sau".into()),
    }
}

/// Số khoản chi / ảnh chưa gửi lên server (đăng xuất sẽ mất).
pub async fn unsynced() -> usize {
    db::outbox().await.map_or(0, |v| v.len()) + db::photo_outbox().await.map_or(0, |v| v.len())
}

/// Đăng xuất: hủy phiên trên server rồi xóa sạch dữ liệu + khóa trên máy, mở lại app ở màn hình đăng nhập.
/// Giữ cờ RUNNING suốt quá trình: không lượt đồng bộ nào ghi lại dữ liệu vào máy sau khi đã xóa.
pub async fn sign_out() -> Result<(), String> {
    if RUNNING.with(|r| r.replace(true)) {
        return Err("Đang đồng bộ, thử lại sau giây lát".into());
    }
    let fail = |m: &str| {
        RUNNING.with(|r| r.set(false));
        Err(m.to_string())
    };
    match call("POST", "/api/auth/logout", None, true).await {
        Ok(_) | Err(Error::SignedOut) => {}
        // Không hủy được phiên thì không xóa máy: mở lại app vẫn đang đăng nhập, dữ liệu không mất oan.
        Err(Error::Offline) => return fail("Cần có mạng để đăng xuất"),
        Err(_) => return fail("Chưa đăng xuất được, thử lại sau"),
    }
    let wiped = vault::wipe().await;
    if let Err(e) = db::wipe().await {
        return fail(&format!("Chưa xóa được dữ liệu trên máy: {e}"));
    }
    if !wiped {
        return fail("Chưa xóa được khóa trên máy, thử lại");
    }
    prefs::forget_account();
    let _ = window().location().replace("/login");
    Ok(())
}

/// Ảnh chụp từ máy khác: tải bản mã, giải mã, cất vào máy (không đưa vào hàng chờ tải lên).
pub async fn fetch_photo(id: &str) -> Option<web_sys::Blob> {
    let res = call("GET", &format!("/api/photos/{id}"), None, false).await.ok()?;
    let sealed: web_sys::Blob = JsFuture::from(res.blob().ok()?).await.ok()?.dyn_into().ok()?;
    let blob = vault::open_blob(&sealed, id).await?;
    let _ = db::cache_photo(id, &blob).await;
    Some(blob)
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
        0 | 401 => Err(Error::SignedOut), // 0 = opaque redirect
        code => Err(Error::Server(code)),
    }
}

fn js(e: JsValue) -> Error {
    Error::Local(format!("{e:?}"))
}
