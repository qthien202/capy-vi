//! Đăng nhập / tạo tài khoản bằng passkey (Face ID / vân tay), hiện ngay khi mở app nếu chưa đăng nhập.
//! Tên đăng nhập: bắt buộc khi tạo tài khoản (cũng là tên passkey trong ứng dụng Mật khẩu);
//! khi đăng nhập thì không bắt buộc (bảng passkey của máy đã hiện tên), gõ vào thì phải khớp.

use capy_core::id;
use leptos::prelude::*;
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

    let locked = move || state.sync.get() == SyncStatus::Locked;
    let busy = move || state.sync.get() == SyncStatus::Syncing;
    let message = move || match state.sync.get() {
        SyncStatus::Failed(m) => m,
        SyncStatus::Syncing => "Đang xác thực…".into(),
        SyncStatus::Locked => format!("Dữ liệu được mã hóa — mở khóa bằng {} để tiếp tục", biometric()),
        _ => String::new(),
    };

    // Passkey phải được gọi ngay trong cú bấm (Safari iOS): kiểm tên xong là gọi luôn, không chờ gì.
    // Đăng nhập xong là vào app ngay, không chờ kết quả lượt đồng bộ sau đó.
    let sign_in = {
        let home = home.clone();
        move |_| sync::authenticate(state, false, name.get_untracked().trim().to_string(), home.clone())
    };
    let sign_up = move |_| match id::username(&name.get_untracked()) {
        Some(n) => {
            name.set(n.clone());
            sync::authenticate(state, true, n, home.clone());
        }
        None => state.sync.set(SyncStatus::Failed("Tên đăng nhập 3–24 ký tự: chữ không dấu, số, dấu chấm, gạch dưới".into())),
    };

    view! {
        <section class="login">
            <img class="login-art rise" src="/img/capy.svg" alt="" width="132" height="132" />
            <h1 class="rise" style="--d:60ms">{move || if locked() { "Mở khóa dữ liệu" } else { "Chào mừng đến Capy Ví" }}</h1>
            <p class="lead rise" style="--d:100ms">
                "Không cần mật khẩu: đăng nhập bằng " {biometric()} ". Khoản chi và ảnh được mã hóa ngay trên máy."
            </p>

            <Show when=move || !locked()>
                <label class="field toy rise" style="--d:140ms">
                    <span>"Tên đăng nhập"</span>
                    <input type="text" name="username" autocomplete="username" autocapitalize="none"
                        spellcheck="false" maxlength="24" placeholder="vd. thien.capy"
                        prop:value=name on:input=move |ev| name.set(event_target_value(&ev)) />
                </label>
            </Show>

            <p class="login-msg" role="status" aria-live="polite">{message}</p>

            <div class="login-actions rise" style="--d:180ms">
                <button class="btn press" type="button" prop:disabled=busy on:click=sign_in>
                    {move || format!("{} bằng {}", if locked() { "Mở khóa" } else { "Đăng nhập" }, biometric())}
                </button>
                <Show when=move || !locked()>
                    <button class="btn light press" type="button" prop:disabled=busy on:click=sign_up.clone()>
                        "Tạo tài khoản mới"
                    </button>
                </Show>
            </div>
        </section>
    }
}
