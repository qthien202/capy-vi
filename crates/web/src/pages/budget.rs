use capy_core::{id, money};
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::{BudgetPicker, SavingsJar};
use crate::state::{AppState, SyncStatus};
use crate::{prefs, sync, time};

#[component]
pub fn Budget() -> impl IntoView {
    let state = AppState::get();
    let taps = RwSignal::new(0u32);

    let status = move || match state.sync.get() {
        SyncStatus::Idle => ("var(--soft)", "Chưa đồng bộ".to_string()),
        SyncStatus::Syncing => ("var(--drink)", "Đang đồng bộ…".to_string()),
        SyncStatus::Synced(at) => ("var(--mint)", format!("Đã đồng bộ lúc {}", time::hhmm(at))),
        SyncStatus::Offline => ("var(--soft)", "Đang offline — dữ liệu vẫn lưu trên máy".to_string()),
        SyncStatus::Waiting => ("var(--soft)", "Đang chờ — tự đồng bộ lại sau một phút".to_string()),
        SyncStatus::SignedOut => ("var(--food)", "Chưa đăng nhập — dữ liệu chỉ lưu trên máy này".to_string()),
        SyncStatus::Locked => ("var(--food)", format!("Cần đăng nhập lại bằng {} để đồng bộ", biometric())),
        SyncStatus::Failed(e) => ("var(--food)", format!("Lỗi đồng bộ: {e}")),
    };

    view! {
        <header class="budget-page rise">
            <h1>"Ngân sách"</h1>
        </header>

        {(!prefs::username().is_empty()).then(|| view! { <Account /> })}

        <section class="setting toy rise" style="--d:80ms" aria-labelledby="daily">
            <h2 id="daily">"Mỗi ngày tiêu tối đa"</h2>
            <BudgetPicker
                value=state.budget
                on_change=move |v| {
                    state.budget.set(v);
                    prefs::set_daily_budget(v);
                }
            />
            <p class="muted">{move || {
                // Cùng con số với Thống kê: ngân sách ngày × số ngày của tháng này.
                let (y, m, _) = time::ymd(time::now());
                format!("Cả tháng {} là {}", m + 1, money::vnd(state.budget.get() * time::days_in_month(y, m) as i64))
            }}</p>
        </section>

        <SavingsJar />

        <section class="setting toy rise" style="--d:140ms" aria-labelledby="sync">
            <h2 id="sync">"Đồng bộ"</h2>
            <div class="sync-row" aria-live="polite">
                <span class="dot" style=move || format!("--c:{}", status().0)></span>
                <p>{move || status().1}</p>
                // Chưa đăng nhập / chưa mở khóa thì app tự chuyển sang màn hình đăng nhập.
                <button class="btn press" type="button"
                    prop:disabled=move || state.sync.get() == SyncStatus::Syncing
                    on:click=move |_| sync::trigger(state)>
                    "Đồng bộ"
                </button>
            </div>
        </section>

        // Chạm logo 5 lần: hiện số đo màn hình (dò lỗi chiều cao app trên MH chính iPhone).
        <img class="rise" style="--d:200ms;align-self:center;margin-top:8px" src="/img/logo.png" alt="Capy Ví" width="210" height="70"
            on:click=move |_| taps.update(|n| *n += 1) />
        <Show when=move || { taps.get() >= 5 }>
            <pre class="diag">{viewport_diag()}</pre>
        </Show>
    }
}

/// Tài khoản: avatar (chạm để đổi), tên đăng nhập, đăng xuất.
#[component]
fn Account() -> impl IntoView {
    let state = AppState::get();
    let avatar = RwSignal::new(prefs::avatar());
    let note = RwSignal::new(String::new());
    let leaving = RwSignal::new(false);
    let unsynced = RwSignal::new(0usize);
    spawn_local(async move { unsynced.set(sync::unsynced().await) });

    let sheet = NodeRef::<html::Dialog>::new();
    let open = move |_| {
        if let Some(d) = sheet.get() {
            let _ = d.show_modal();
        }
    };
    let close = move || {
        if let Some(d) = sheet.get() {
            d.close();
        }
    };
    // Đổi ngay trên màn hình, server không nhận thì trả lại avatar cũ.
    let pick = move |n: u8| {
        close();
        let old = avatar.get_untracked();
        if n == old {
            return;
        }
        avatar.set(n);
        note.set(String::new());
        spawn_local(async move {
            if let Err(m) = sync::set_avatar(n).await {
                avatar.set(old);
                note.set(m);
            }
        });
    };
    let sign_out = move |_| {
        let warn = match unsynced.get_untracked() {
            0 => String::new(),
            n => format!("\n\nCòn {n} mục chưa đồng bộ sẽ bị mất."),
        };
        let ok = window()
            .confirm_with_message(&format!("Đăng xuất khỏi Capy Ví?\nDữ liệu trên máy này sẽ được xóa; đăng nhập lại để tải về.{warn}"))
            .unwrap_or(false);
        if !ok {
            return;
        }
        leaving.set(true);
        note.set(String::new());
        spawn_local(async move {
            if let Err(m) = sync::sign_out().await {
                leaving.set(false);
                note.set(m);
            }
        });
    };

    view! {
        <section class="setting toy rise account-card" style="--d:40ms" aria-labelledby="account">
            <div class="account-row">
                <button class="avatar-btn press" type="button" on:click=open aria-label="Đổi avatar">
                    <img src=move || format!("/img/avatars/{}.svg", avatar.get()) alt="" width="64" height="64" />
                    <span class="avatar-edit" aria-hidden="true">"✎"</span>
                </button>
                <div class="account-name">
                    <h2 id="account">{prefs::username()}</h2>
                    <p class="muted">"Tài khoản Capy Ví"</p>
                </div>
            </div>
            <p class="account-note" role="status" aria-live="polite">{move || note.get()}</p>
            <button class="btn light press signout" type="button"
                prop:disabled=move || leaving.get() || state.sync.get() == SyncStatus::Syncing
                on:click=sign_out>
                {move || if leaving.get() { "Đang đăng xuất…" } else { "Đăng xuất" }}
            </button>

            <dialog class="sheet" node_ref=sheet aria-labelledby="avatar-title"
                on:click=move |ev| if ev.target() == ev.current_target() { close() }>
                <div class="sheet-body">
                    <span class="grabber" aria-hidden="true"></span>
                    <h2 id="avatar-title">"Chọn avatar"</h2>
                    <div class="avatar-grid">
                        {(0..id::AVATARS).map(|n| view! {
                            <button type="button" class="avatar-pick press" aria-label=format!("Avatar {}", n + 1)
                                aria-pressed=move || (avatar.get() == n).to_string()
                                on:click=move |_| pick(n)>
                                <img src=format!("/img/avatars/{n}.svg") alt="" width="72" height="72" />
                            </button>
                        }).collect_view()}
                    </div>
                </div>
            </dialog>
        </section>
    }
}

/// Số đo viewport để so với ảnh chụp màn hình khi app bị hụt chiều cao trên iPhone.
fn viewport_diag() -> String {
    const JS: &str = r#"(() => {
      const p = document.createElement('div');
      p.style.cssText = 'position:fixed;visibility:hidden;padding:env(safe-area-inset-top) 0 env(safe-area-inset-bottom)';
      document.body.append(p);
      const cs = getComputedStyle(p), safe = cs.paddingTop + ' / ' + cs.paddingBottom;
      p.remove();
      const app = document.querySelector('.app').getBoundingClientRect();
      return [
        'inner ' + innerWidth + '×' + innerHeight,
        'screen ' + screen.width + '×' + screen.height,
        'visualViewport ' + (window.visualViewport?.height ?? '-'),
        'html client ' + document.documentElement.clientHeight,
        '--app-h ' + getComputedStyle(document.documentElement).getPropertyValue('--app-h'),
        '.app top ' + app.top + ' h ' + app.height,
        'safe top/bottom ' + safe,
        'standalone ' + matchMedia('(display-mode: standalone)').matches + ' / ' + navigator.standalone,
        navigator.userAgent,
      ].join('\n');
    })()"#;
    js_sys::eval(JS).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

/// Cách xác thực passkey trên máy này, để ghi đúng chữ trên nút.
pub fn biometric() -> &'static str {
    let ua = window().navigator().user_agent().unwrap_or_default();
    if ua.contains("iPhone") || ua.contains("iPad") {
        "Face ID"
    } else if ua.contains("Android") {
        "vân tay"
    } else {
        "passkey"
    }
}
