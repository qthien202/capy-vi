//! Đăng nhập / tạo tài khoản bằng passkey (Face ID / vân tay), hiện ngay khi mở app nếu chưa đăng nhập.
//! Gõ tên đăng nhập trước rồi mới Face ID: tạo tài khoản (tên cũng là tên passkey trong ứng dụng
//! Mật khẩu) hay đăng nhập (passkey chọn phải thuộc đúng tên đó) đều vậy.

use capy_core::id;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;

use super::budget::biometric;
use crate::state::{AppState, SyncStatus};
use crate::{prefs, sync};

#[component]
pub fn Login() -> impl IntoView {
    let state = AppState::get();
    let navigate = use_navigate();
    let name = RwSignal::new(prefs::username());

    let home = {
        let navigate = navigate.clone();
        move || navigate("/", NavigateOptions { replace: true, ..Default::default() })
    };
    // Đã đăng nhập (vd. mở lại trang) hoặc mất mạng (app vẫn dùng offline được) → về trang chính.
    Effect::new({
        let home = home.clone();
        move |_| {
            if matches!(state.sync.get(), SyncStatus::Synced(_) | SyncStatus::Waiting | SyncStatus::Offline) {
                home();
            }
        }
    });

    let busy = move || state.sync.get() == SyncStatus::Syncing;
    // Máy đang giữ phiên của một tài khoản nhưng chưa có khóa (Locked) — nhớ cho tới khi rời màn hình.
    let held = RwSignal::new(false);
    Effect::new(move |_| {
        if state.sync.get() == SyncStatus::Locked {
            held.set(true);
            // Tên của tài khoản đang giữ phiên (server trả về) — điền sẵn nếu chưa gõ gì.
            if name.get_untracked().trim().is_empty() {
                name.set(prefs::username());
            }
        }
    });
    // Không phải tài khoản của mình / muốn tạo tài khoản mới: thoát hẳn phiên đang giữ (xóa dữ liệu
    // của nó trên máy), app mở lại ở màn hình đăng nhập trống.
    let unsynced = RwSignal::new(0usize);
    spawn_local(async move { unsynced.set(sync::unsynced().await) });
    let leave = move |_| {
        let who = match prefs::username() {
            n if n.is_empty() => "tài khoản đang đăng nhập".to_string(),
            n => format!("tài khoản {n}"),
        };
        let ok = window()
            .confirm_with_message(&format!(
                "Thoát {who} trên máy này?\nDữ liệu của tài khoản đó trên máy sẽ được xóa (dữ liệu đã đồng bộ vẫn còn, đăng nhập lại để tải về).{}",
                match unsynced.get_untracked() {
                    0 => String::new(),
                    n => format!("\n\nCòn {n} mục chưa đồng bộ sẽ bị mất."),
                }
            ))
            .unwrap_or(false);
        if ok {
            state.sync.set(SyncStatus::Syncing);
            spawn_local(async move {
                if let Err(m) = sync::sign_out().await {
                    state.sync.set(SyncStatus::Failed(m));
                }
            });
        }
    };
    let message = move || match state.sync.get() {
        SyncStatus::Failed(m) => m,
        SyncStatus::Syncing => "Đang xác thực…".into(),
        // Đã có phiên nhưng máy chưa có khóa dữ liệu (thường: vừa tạo tài khoản, iPhone chưa trả khóa).
        SyncStatus::Locked => match prefs::username() {
            n if n.is_empty() => format!("Máy này đang đăng nhập một tài khoản — bấm Đăng nhập bằng {} để hoàn tất", biometric()),
            n => format!("Máy này đang đăng nhập tài khoản {n} — bấm Đăng nhập bằng {} để hoàn tất", biometric()),
        },
        _ => String::new(),
    };

    // Passkey phải được gọi ngay trong cú bấm (Safari iOS): kiểm tên xong là gọi luôn, không chờ gì.
    // Chỉ có Đăng nhập / Tạo tài khoản, luôn gõ tên trước rồi mới Face ID. Máy chưa có khóa dữ liệu
    // (Locked) cũng chỉ là đăng nhập lại bằng đúng tên đó: một lần passkey vừa đăng nhập vừa lấy khóa.
    // Đăng nhập xong là vào app ngay, không chờ kết quả lượt đồng bộ sau đó.
    let go = move |new_account: bool, home: Box<dyn FnOnce()>| {
        if busy() {
            return; // phím Go không bị khóa như nút: không chạy lượt thứ hai khi đang xác thực
        }
        // Máy đang giữ phiên của một tài khoản (thường: vừa tạo, iPhone chưa trả khóa): tạo thêm tài khoản
        // nữa sẽ dồn dữ liệu trên máy sang tài khoản mới và bỏ trống tài khoản cũ → chỉ cho đăng nhập để hoàn tất.
        // `held` nhớ qua các lần bấm (dòng nhắc đổi trạng thái Locked → Failed).
        if new_account && held.get_untracked() {
            let mine = prefs::username();
            let who = if mine.is_empty() { "một tài khoản".to_string() } else { format!("tài khoản {mine}") };
            if !mine.is_empty() {
                name.set(mine);
            }
            return state.sync.set(SyncStatus::Failed(format!(
                "Máy này đang đăng nhập {who} — bấm Đăng nhập bằng {} để hoàn tất, hoặc thoát tài khoản này để tạo tài khoản mới",
                biometric()
            )));
        }
        match id::username(&name.get_untracked()) {
            Some(n) => {
                name.set(n.clone());
                sync::authenticate(state, new_account, n, home);
            }
            None => state.sync.set(SyncStatus::Failed(
                if name.get_untracked().trim().is_empty() { "Nhập tên đăng nhập trước nhé" } else { "Tên đăng nhập 3–24 ký tự: chữ không dấu, số, dấu chấm, gạch dưới" }.into(),
            )),
        }
    };
    let sign_in = {
        let home = home.clone();
        move |_: ()| go(false, Box::new(home.clone()))
    };
    let sign_up = move |_| go(true, Box::new(home.clone()));
    let enter = sign_in.clone();

    view! {
        <section class="login">
            <img class="login-art rise" src="/img/capy.svg" alt="" width="132" height="132" />
            <h1 class="rise" style="--d:60ms">"Chào mừng đến Capy Ví"</h1>
            <p class="lead rise" style="--d:100ms">
                "Không cần mật khẩu: đăng nhập bằng " {biometric()} ". Khoản chi và ảnh được mã hóa ngay trên máy."
            </p>

            <label class="field toy rise" style="--d:140ms">
                <span>"Tên đăng nhập"</span>
                // type="search": Safari iOS bỏ qua autocomplete="off" với ô trông như ô đăng nhập và vẫn bật
                // bảng passkey khi chạm vào; ô tìm kiếm thì không bao giờ được tự điền tài khoản.
                // Passkey chỉ được gọi khi bấm nút (hoặc phím Go).
                <input type="search" name="capy-q" autocomplete="off" autocapitalize="none" enterkeyhint="go"
                    aria-label="Tên đăng nhập" spellcheck="false" maxlength="24" placeholder="vd. thien.capy"
                    prop:value=name on:input=move |ev| name.set(event_target_value(&ev))
                    on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                        if ev.key() == "Enter" && !ev.is_composing() {
                            ev.prevent_default();
                            enter(());
                        }
                    } />
            </label>

            <p class="login-msg" role="status" aria-live="polite">{message}</p>

            <div class="login-actions rise" style="--d:180ms">
                <button class="btn press" type="button" prop:disabled=busy on:click=move |_| sign_in(())>
                    {format!("Đăng nhập bằng {}", biometric())}
                </button>
                <button class="btn light press" type="button" prop:disabled=busy on:click=sign_up>
                    "Tạo tài khoản mới"
                </button>
                <Show when=move || held.get()>
                    <button class="login-leave" type="button" prop:disabled=busy on:click=leave>
                        "Không phải bạn? Thoát tài khoản này"
                    </button>
                </Show>
            </div>
        </section>
    }
}
