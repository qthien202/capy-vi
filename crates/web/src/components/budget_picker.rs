use capy_core::money;
use leptos::prelude::*;

const PRESETS: [i64; 4] = [100_000, 200_000, 300_000, 500_000];

/// Ô nhập ngân sách ngày + nút chọn nhanh (dùng ở onboarding và trang Ngân sách).
#[component]
pub fn BudgetPicker(value: RwSignal<i64>, #[prop(into)] on_change: Callback<i64>) -> impl IntoView {
    view! {
        <div class="budget-input toy">
            <input class="num" inputmode="numeric" autocomplete="off" aria-label="Ngân sách mỗi ngày"
                prop:value=move || money::group(value.get())
                on:input=move |ev| on_change.run(money::parse(&event_target_value(&ev)))
            />
            <span>"đ"</span>
        </div>
        <div class="chips">
            {PRESETS.map(|p| view! {
                <button type="button" class="press"
                    aria-pressed=move || (value.get() == p).to_string()
                    on:click=move |_| on_change.run(p)>
                    {money::short(p)}
                </button>
            }).collect_view()}
        </div>
    }
}
