use std::collections::HashSet;

use capy_core::{Expense, expense, money, play, stats};
use leptos::html;
use leptos::prelude::*;

use crate::components::{
    Capy, ExpenseRow, Icon, Period, PhotoCard, RecapStory, UnlockBanner, Wardrobe, WeekChallenge, build_recap, open_recap, open_wardrobe, worn,
};
use crate::state::AppState;
use crate::{prefs, time};

#[component]
pub fn Today() -> impl IntoView {
    let state = AppState::get();
    let now = time::now();
    let (from, to) = time::day_bounds(now);

    let items = Memo::new(move |_| state.expenses.with(|v| stats::in_range(v, from, to)));
    let total = Memo::new(move |_| items.with(|v| expense::total(v)));
    let photos = Memo::new(move |_| items.with(|v| v.iter().filter(|e| e.photo_id.is_some()).cloned().collect::<Vec<_>>()));
    let streak = Memo::new(move |_| state.expenses.with(|v| streak_days(v, now)));

    let budget = state.budget;
    // Nuôi Capy: tâm trạng theo mức tiêu hôm nay, tủ đồ mở theo thành tích, thử thách tuần.
    let wear = RwSignal::new(prefs::wear());
    let wardrobe = NodeRef::<html::Dialog>::new();
    let mood = Signal::derive(move || play::mood(total.get(), budget.get()));
    let progress = Memo::new(move |_| {
        state.expenses.with(|v| play::progress(&crate::play::all_days(v, now), budget.get(), crate::play::photos(v, i64::MIN, i64::MAX)))
    });
    // Thứ Hai, thứ Ba: mời xem recap tuần trước (một lần mỗi tuần, chỉ khi tuần trước có ghi chi).
    let story = NodeRef::<html::Dialog>::new();
    let last_week = Period::week(time::week_bounds(now).0 - 1, "tuần trước");
    let week = crate::play::week_no(now);
    let recap_new = RwSignal::new(time::weekday_mon0(now) <= 1 && prefs::recap_seen() != week);
    let show_recap = Memo::new({
        let p = last_week.clone();
        move |_| recap_new.get() && build_recap(&p).is_some()
    });
    let challenge = Memo::new(move |_| {
        let (mon, sun) = time::week_bounds(now);
        state.expenses.with(|v| {
            play::challenge(crate::play::week_no(now), &crate::play::days(v, mon, now), budget.get(), crate::play::photos(v, mon, sun))
        })
    });
    let pct = move || (total.get() * 100 / budget.get().max(1)).clamp(0, 100);
    let left_text = move || {
        let left = budget.get() - total.get();
        if left >= 0 {
            format!("Còn {} / {}", money::vnd(left), money::vnd(budget.get()))
        } else {
            format!("Lố {} rồi nè!", money::vnd(-left))
        }
    };

    view! {
        <header class="home-head rise">
            <div>
                <p class="muted date">{time::long_date(now)}</p>
                <h1>{greeting(now)}</h1>
            </div>
            <Show when=move || { streak.get() >= 2 }>
                <span class="pill" aria-label=move || format!("Chuỗi {} ngày ghi chi tiêu", streak.get())>
                    <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">
                        <path d="M12 2.5c1 3.5 5.5 5.5 5.5 11a5.5 5.5 0 0 1-11 0c0-2.6 1.3-4 2.4-5.2.2 1.6.9 2.6 1.9 3C10.5 8.6 11 5.4 12 2.5z" fill="#FF7A1A" stroke="#1B2340" stroke-width="1.6"></path>
                    </svg>
                    {move || format!("{} ngày", streak.get())}
                </span>
            </Show>
        </header>

        <section class="summary rise" style="--d:80ms" aria-label="Tổng chi hôm nay"
            class:worried=move || mood.get() == play::Mood::Worried class:sad=move || mood.get() == play::Mood::Sad>
            <div class="summary-text">
                <p class="label">"Hôm nay đã tiêu"</p>
                <p class="num total">{move || money::vnd(total.get())}</p>
                <div class="bar" role="progressbar" aria-label="Đã dùng ngân sách ngày"
                    aria-valuemin="0" aria-valuemax="100" aria-valuenow=pct>
                    <span style=move || format!("width:{}%", pct())></span>
                </div>
                <p class="label">{left_text}</p>
            </div>
            <button type="button" class="mascot-stage" aria-label="Tủ đồ của Capy" on:click=move |_| open_wardrobe(wardrobe)>
                <svg class="coin" viewBox="0 0 24 24" width="26" height="26" aria-hidden="true">
                    <circle cx="12" cy="12" r="10" fill="#FFD84D" stroke="#1B2340" stroke-width="2"></circle>
                    <path d="M12 8v8" stroke="#1B2340" stroke-width="2" stroke-linecap="round"></path>
                </svg>
                <span class="bob"><Capy mood wear=Signal::derive(move || worn(&wear.get(), &progress.get()).to_string()) /></span>
            </button>
        </section>
        <Wardrobe sheet=wardrobe wear progress />
        <UnlockBanner sheet=wardrobe progress />
        <Show when=move || show_recap.get()>
            <button type="button" class="unlock recap-banner toy rise press" on:click=move |_| {
                prefs::set_recap_seen(week);
                recap_new.set(false);
                open_recap(story);
            }>
                <span class="unlock-burst" aria-hidden="true">"✨"</span>
                <span class="unlock-text">
                    <strong>"Recap tuần trước đã sẵn sàng!"</strong>
                    <span>"Xem Capy chấm điểm tuần qua"</span>
                </span>
            </button>
        </Show>
        <RecapStory sheet=story period=last_week />
        <WeekChallenge state=challenge />

        <section class="rise" style="--d:160ms" aria-labelledby="moments">
            <div class="section-head">
                <h2 id="moments">"Khoảnh khắc hôm nay"</h2>
                <a href="/history">"Xem lịch ảnh"</a>
            </div>
            <div class="moments">
                <a class="add-shot press" href="/capture">
                    <span class="bubble"><Icon name="plus" /></span>
                    "Chụp thêm"
                </a>
                <For each=move || photos.get().into_iter().enumerate() key=|(_, e)| e.id.clone() let((i, e))>
                    <PhotoCard expense=e index=i />
                </For>
            </div>
        </section>

        <section class="list" aria-labelledby="spends">
            <h2 id="spends" class="rise" style="--d:220ms">"Các khoản chi"</h2>
            <Show
                when=move || items.with(|v| !v.is_empty())
                fallback=|| view! {
                    <div class="empty rise" style="--d:260ms">
                        <img class="bob" src="/img/capy.svg" alt="" width="88" height="84" />
                        <p>"Chưa có khoản nào hôm nay."<br />"Bấm nút camera để chụp món đầu tiên nha!"</p>
                    </div>
                }
            >
                <ul>
                    <For each=move || items.get().into_iter().enumerate() key=|(_, e)| (e.id.clone(), e.updated_at) let((i, e))>
                        <ExpenseRow expense=e index=i />
                    </For>
                </ul>
            </Show>
        </section>
    }
}

fn greeting(now: i64) -> &'static str {
    match time::hour(now) {
        4..=10 => "Chào buổi sáng!",
        11..=13 => "Chào buổi trưa!",
        14..=17 => "Chào buổi chiều!",
        _ => "Chào buổi tối!",
    }
}

/// Số ngày liên tiếp có ghi chi tiêu, tính đến hôm nay (hôm nay chưa ghi thì tính từ hôm qua).
fn streak_days(items: &[Expense], now: i64) -> usize {
    let days: HashSet<i64> = items.iter().filter(|e| !e.deleted).map(|e| time::day_bounds(e.spent_at).0).collect();
    let (y, m, d) = time::ymd(now);
    let has = |back: i32| days.contains(&time::midnight(y, m, d - back));
    let start = if has(0) { 0 } else { 1 };
    (start..).take_while(|&back| has(back)).count()
}
