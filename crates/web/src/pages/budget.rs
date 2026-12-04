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
        SyncStatus::SignedOut => ("var(--food)", "Hết phiên đăng nhập — dữ liệu vẫn lưu trên máy".to_string()),
        SyncStatus::Locked => ("var(--food)", "Dữ liệu được mã hóa — mở khóa bằng Face ID / vân tay để đồng bộ".to_string()),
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
                    on:click=move |_| {
                        // App trên MH chính có cookie riêng (không chung Safari): tải lại để Access
                        // hiện trang đăng nhập ngay trong app, xong quay về đây.
                        match state.sync.get_untracked() {
                            SyncStatus::SignedOut => { let _ = window().location().reload(); }
                            SyncStatus::Locked => sync::unlock(state),
                            _ => sync::trigger(state),
                        }
                    }>
                    {move || match state.sync.get() {
                        SyncStatus::SignedOut => "Đăng nhập",
                        SyncStatus::Locked => "Mở khóa",
                        _ => "Đồng bộ",
                    }}
                </button>
            </div>
        </section>

        <img class="rise" style="--d:200ms;align-self:center;margin-top:8px" src="/img/logo.png" alt="Capy Ví" width="210" height="70" />
    }
}
