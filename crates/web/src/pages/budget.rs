use capy_core::money;
use leptos::prelude::*;

use crate::components::BudgetPicker;
use crate::state::{AppState, SyncStatus};
use crate::{prefs, sync, time};

#[component]
pub fn Budget() -> impl IntoView {
    let state = AppState::get();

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
            <div class="sync-row" aria-live="polite">
                <span class="dot" style=move || format!("--c:{}", status().0)></span>
                <p>{move || status().1}</p>
                <button class="btn press" type="button"
                    prop:disabled=move || state.sync.get() == SyncStatus::Syncing
                    on:click=move |_| match state.sync.get_untracked() {
                        // Passkey phải được gọi ngay trong cú bấm (Safari iOS).
                        SyncStatus::SignedOut | SyncStatus::Locked => sync::authenticate(state, false),
                        _ => sync::trigger(state),
                    }>
                    {move || match state.sync.get() {
                        SyncStatus::SignedOut => format!("Đăng nhập bằng {}", biometric()),
                        SyncStatus::Locked => format!("Mở khóa bằng {}", biometric()),
                        _ => "Đồng bộ".to_string(),
                    }}
                </button>
                <Show when=move || state.sync.get() == SyncStatus::SignedOut>
                    <button class="btn light press" type="button" on:click=move |_| sync::authenticate(state, true)>
                        "Tạo tài khoản mới"
                    </button>
                </Show>
            </div>
        </section>

        <img class="rise" style="--d:200ms;align-self:center;margin-top:8px" src="/img/logo.png" alt="Capy Ví" width="210" height="70" />
    }
}

/// Cách xác thực passkey trên máy này, để ghi đúng chữ trên nút.
fn biometric() -> &'static str {
    let ua = window().navigator().user_agent().unwrap_or_default();
    if ua.contains("iPhone") || ua.contains("iPad") {
        "Face ID"
    } else if ua.contains("Android") {
        "vân tay"
    } else {
        "passkey"
    }
}
