//! Hũ tiết kiệm: đặt một mục tiêu, phần ngân sách chưa dùng mỗi ngày (từ lúc đặt) rơi vào hũ.

use capy_core::money;
use capy_core::play;
use leptos::prelude::*;

use crate::prefs::{self, Jar};
use crate::state::AppState;
use crate::time;

const PRESETS: [i64; 4] = [500_000, 1_000_000, 2_000_000, 5_000_000];
const MAX_NAME: usize = 30;

/// Hũ thủy tinh, phần đã góp tô vàng (`pct` 0–100).
fn jar_svg(pct: i64) -> String {
    let top = 128.0 - 88.0 * (pct.clamp(0, 100) as f64 / 100.0);
    let coins = if pct > 0 {
        format!(
            r##"<g fill="#FFD84D" stroke-width="2.5"><ellipse cx="50" cy="{a:.1}" rx="9" ry="4"/><ellipse cx="70" cy="{b:.1}" rx="9" ry="4"/></g>"##,
            a = top.max(46.0) + 1.0,
            b = top.max(46.0) + 5.0
        )
    } else {
        String::new()
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 140" fill="none" stroke="#1B2340" stroke-width="3.5" stroke-linejoin="round" aria-hidden="true">
<defs><clipPath id="jar-in"><path d="M26 42h68v66a22 22 0 0 1-22 22H48a22 22 0 0 1-22-22z"/></clipPath></defs>
<path d="M26 42h68v66a22 22 0 0 1-22 22H48a22 22 0 0 1-22-22z" fill="#FFFFFF"/>
<rect clip-path="url(#jar-in)" x="20" y="{top:.1}" width="80" height="110" fill="#FFD84D" stroke="none"/>
{coins}
<path d="M26 42h68v66a22 22 0 0 1-22 22H48a22 22 0 0 1-22-22z"/>
<path d="M34 60v40" stroke="#FFFFFF" stroke-width="4" stroke-linecap="round" opacity=".8"/>
<rect x="32" y="22" width="56" height="18" rx="7" fill="#FF7A1A"/>
</svg>"##
    )
}

#[component]
pub fn SavingsJar() -> impl IntoView {
    let state = AppState::get();
    let jar = RwSignal::new(prefs::jar());
    let editing = RwSignal::new(false);
    let name = RwSignal::new(String::new());
    let target = RwSignal::new(1_000_000i64);

    let now = time::now();
    // Đã góp: ngân sách chưa dùng của các ngày đã xong từ ngày đặt hũ.
    let saved = Memo::new(move |_| {
        let Some(j) = jar.get() else { return 0 };
        state.expenses.with(|v| play::progress(&crate::play::days(v, j.start, now), state.budget.get(), 0).saved)
    });
    let eta = Memo::new(move |_| {
        let j = jar.get()?;
        let recent = state.expenses.with(|v| crate::play::days(v, now - 7 * 86_400_000, now));
        play::eta_days(j.target - saved.get(), &recent, state.budget.get())
    });

    let start_edit = move |_| {
        let j = jar.get_untracked();
        name.set(j.as_ref().map(|j| j.name.clone()).unwrap_or_default());
        target.set(j.map_or(1_000_000, |j| j.target));
        editing.set(true);
    };
    let save = move |_| {
        let n: String = name.get_untracked().trim().chars().take(MAX_NAME).collect();
        let t = target.get_untracked();
        if t <= 0 {
            return;
        }
        // Đổi mục tiêu giữ nguyên ngày bắt đầu (tiền đã góp không mất); hũ mới góp từ hôm nay.
        let start = jar.get_untracked().map_or_else(|| time::day_bounds(time::now()).0, |j| j.start);
        let j = Jar { name: if n.is_empty() { "Mục tiêu của mình".into() } else { n }, target: t, start };
        prefs::set_jar(Some(&j));
        jar.set(Some(j));
        editing.set(false);
    };
    let restart = move |_| {
        let ok = window().confirm_with_message("Đập hũ này và bắt đầu mục tiêu mới?").unwrap_or(false);
        if ok {
            prefs::set_jar(None);
            jar.set(None);
            editing.set(true);
            name.set(String::new());
        }
    };

    let pct = move || jar.get().map_or(0, |j| saved.get() * 100 / j.target.max(1));
    let reached = move || jar.get().is_some_and(|j| saved.get() >= j.target);

    view! {
        <section class="setting toy rise jar-card" class:reached=reached style="--d:110ms" aria-labelledby="jar-title">
            <h2 id="jar-title">"Hũ tiết kiệm"</h2>
            <Show when=move || editing.get() || jar.with(Option::is_none) fallback=move || view! {
                <div class="jar-row">
                    <span class="jar-art" inner_html=move || jar_svg(pct())></span>
                    <div class="jar-info">
                        <p class="jar-name">{move || jar.get().map(|j| j.name).unwrap_or_default()}</p>
                        <p class="num jar-amount">{move || money::vnd(saved.get())}</p>
                        <p class="muted">{move || jar.get().map(|j| format!("/ {} · {}%", money::vnd(j.target), pct().min(100))).unwrap_or_default()}</p>
                    </div>
                </div>
                <p class="jar-note">{move || match (reached(), eta.get()) {
                    (true, _) => "🎉 Đầy hũ rồi! Tự thưởng cho mình đi nào".to_string(),
                    (false, Some(d)) => format!("Giữ như 7 ngày qua thì khoảng {d} ngày nữa là đầy hũ"),
                    (false, None) => "Mỗi ngày tiêu dưới ngân sách, phần còn lại rơi vào hũ".to_string(),
                }}</p>
                <div class="jar-actions">
                    <button type="button" class="btn light press" on:click=start_edit>"Đổi mục tiêu"</button>
                    <button type="button" class="btn light press" on:click=restart>
                        {move || if reached() { "Mục tiêu mới" } else { "Đập hũ" }}
                    </button>
                </div>
            }>
                <p class="muted">"Để dành cho điều gì đó? Phần ngân sách mỗi ngày chưa dùng sẽ rơi vào hũ."</p>
                <label class="field toy jar-field">
                    <span>"Mục tiêu"</span>
                    <input type="text" maxlength="30" placeholder="vd. Tai nghe mới" enterkeyhint="done"
                        prop:value=name on:input=move |ev| name.set(event_target_value(&ev)) />
                </label>
                <div class="budget-input toy">
                    <input class="num" inputmode="numeric" autocomplete="off" aria-label="Số tiền mục tiêu"
                        prop:value=move || money::group(target.get())
                        on:input=move |ev| target.set(money::parse(&event_target_value(&ev))) />
                    <span>"đ"</span>
                </div>
                <div class="chips">
                    {PRESETS.map(|p| view! {
                        <button type="button" class="press" aria-pressed=move || (target.get() == p).to_string()
                            on:click=move |_| target.set(p)>{money::short(p)}</button>
                    }).collect_view()}
                </div>
                <div class="jar-actions">
                    <Show when=move || jar.with(Option::is_some)>
                        <button type="button" class="btn light press" on:click=move |_| editing.set(false)>"Hủy"</button>
                    </Show>
                    <button type="button" class="btn press" prop:disabled=move || { target.get() <= 0 } on:click=save>
                        {move || if jar.with(Option::is_some) { "Lưu" } else { "Bắt đầu góp" }}
                    </button>
                </div>
            </Show>
        </section>
    }
}
