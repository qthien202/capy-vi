use capy_core::money;
use leptos::prelude::*;

use crate::components::BudgetPicker;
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
        SyncStatus::Locked => ("var(--food)", format!("Dữ liệu được mã hóa — mở khóa bằng {} để đồng bộ", biometric())),
        SyncStatus::Failed(e) => ("var(--food)", format!("Lỗi đồng bộ: {e}")),
    };

    view! {
        <header class="budget-page rise">
            <h1>"Ngân sách"</h1>
        </header>

        <section class="setting toy rise" style="--d:80ms" aria-labelledby="daily">
            <h2 id="daily">"Mỗi ngày tiêu tối đa"</h2>
            <BudgetPicker
                value=state.budget
                on_change=move |v| {
                    state.budget.set(v);
                    prefs::set_daily_budget(v);
                }
            />
            <p class="muted">{move || format!("Khoảng {} mỗi tháng", money::vnd(state.budget.get() * 30))}</p>
        </section>

        <section class="setting toy rise" style="--d:140ms" aria-labelledby="sync">
            <h2 id="sync">"Đồng bộ"</h2>
            {(!prefs::username().is_empty()).then(|| view! { <p class="account">"Tài khoản: " <b>{prefs::username()}</b></p> })}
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
