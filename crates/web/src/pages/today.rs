use std::collections::HashSet;

use capy_core::{Expense, expense, money, play, stats};
use leptos::html;
use leptos::prelude::*;

use crate::components::{
    Capy, ExpenseRow, Icon, Period, PhotoCard, RecapStory, UnlockBanner, Wardrobe, build_recap, open_recap, open_wardrobe, worn,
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
    let pct = move || total.get() * 100 / budget.get().max(1);
    let left = move || budget.get() - total.get();
    // Tiền còn lại = chồng xu cạnh Capy (0–5 đồng).
    let coins = move || ((left().max(0) * 5 + budget.get().max(1) - 1) / budget.get().max(1)).clamp(0, 5) as usize;
    let coin_text = move || if left() >= 0 { format!("còn {}", money::short(left())) } else { format!("lố {}", money::short(-left())) };
    let line = move || match (total.get(), mood.get()) {
        (0, _) => "Ví còn nguyên, Capy vui lắm!",
        (_, play::Mood::Happy) => "Ví còn dày lắm, cứ vậy nha! 😌",
        (_, play::Mood::Worried) => "Sắp chạm ngân sách rồi, chậm lại xíu nha 😬",
        (_, play::Mood::Sad) => "Lố rồi… mai mình cố nha 🥲",
    };
    let night = !(5..18).contains(&time::hour(now));
    let jar = prefs::jar();
    let jar_pct = Memo::new({
        let jar = jar.clone();
        move |_| {
            let j = jar.as_ref()?;
            let saved = state.expenses.with(|v| play::progress(&crate::play::days(v, j.start, now), budget.get(), 0).saved);
            Some((saved * 100 / j.target.max(1)).clamp(0, 100))
        }
    });
    let jar_name = jar.map_or_else(|| "đặt mục tiêu".to_string(), |j| j.name);

    view! {
        <header class="home-head rise">
            <div>
                <p class="muted date">{time::long_date(now)}</p>
                <h1>{greeting(now)}</h1>
            </div>
            <a class="me press" href="/budget" aria-label="Tài khoản và ngân sách">
                <img src=format!("/img/avatars/{}.svg", prefs::avatar()) alt="" width="48" height="48" />
            </a>
        </header>

        <section class="room rise" style="--d:60ms" aria-label="Capy hôm nay" class:night=night
            class:worried=move || mood.get() == play::Mood::Worried class:sad=move || mood.get() == play::Mood::Sad>
            <span class="room-window" aria-hidden="true"><span class="sky-dot"></span></span>
            <svg class="room-plant" viewBox="0 0 44 60" aria-hidden="true" fill="none" stroke="#1B2340" stroke-width="2.5" stroke-linejoin="round">
                <path d="M22 34C10 30 6 18 10 8c8 4 12 14 12 26zM22 34c12-4 16-16 12-26-8 4-12 14-12 26z" fill="#2EC4A0"></path>
                <path d="M10 34h24l-3 22H13z" fill="#FF7A1A"></path>
            </svg>
            <span class="room-floor" aria-hidden="true"></span>
            <button type="button" class="room-capy" aria-label="Tủ đồ của Capy" on:click=move |_| open_wardrobe(wardrobe)>
                <span class="bob"><Capy mood wear=Signal::derive(move || worn(&wear.get(), &progress.get()).to_string()) size=140 /></span>
            </button>
            <div class="coins" aria-hidden="true">
                <span class="coin-tag">{coin_text}</span>
                {move || (0..coins()).map(|i| view! { <i style=format!("--i:{i}")></i> }).collect_view()}
            </div>
            <div class="talk">
                <p class="talk-kicker">"Hôm nay đã tiêu"</p>
                <p class="num talk-total">{move || money::vnd(total.get())}</p>
                <p class="talk-line">{line}</p>
                <p class="talk-left">{move || if left() >= 0 { format!("Còn {}", money::vnd(left())) } else { format!("Lố {}", money::vnd(-left())) }}</p>
            </div>
        </section>
        <div class="meter rise" style="--d:100ms" role="progressbar" aria-label="Đã dùng ngân sách ngày"
            aria-valuemin="0" aria-valuemax="100" aria-valuenow=move || pct().clamp(0, 100)>
            {(0..10i64).map(|i| view! { <i class:on=move || { pct() > i * 10 } style=format!("--i:{i}")></i> }).collect_view()}
        </div>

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

        <div class="tiles rise" style="--d:140ms">
            <div class="tile streak" role="group" aria-label=move || format!("Chuỗi {} ngày ghi chi tiêu", streak.get())>
                <span class="tile-ico" aria-hidden="true">"🔥"</span>
                <span class="num">{move || streak.get()}</span>
                <span class="tile-text">"ngày liền"</span>
            </div>
            <a class="tile jar press" href="/budget" aria-label=move || match jar_pct.get() {
                Some(p) => format!("Hũ tiết kiệm {p}%"),
                None => "Đặt hũ tiết kiệm".into(),
            }>
                <span class="tile-ico" aria-hidden="true">"🫙"</span>
                <span class="num">{move || jar_pct.get().map_or("Hũ".into(), |p| format!("{p}%"))}</span>
                <span class="tile-text">{jar_name}</span>
            </a>
            <div class="tile chal" role="group" class:done=move || { let (c, have) = challenge.get(); have >= c.need }
                aria-label=move || { let (c, have) = challenge.get(); format!("Thử thách tuần: {}, {have}/{}", c.title, c.need) }>
                <span class="tile-ico" aria-hidden="true">"🏆"</span>
                <span class="num">{move || { let (c, have) = challenge.get(); format!("{}/{}", have.min(c.need), c.need) }}</span>
                <span class="tile-text">{move || challenge.get().0.title}</span>
            </div>
        </div>

        <section class="rise" style="--d:180ms" aria-labelledby="moments">
            <div class="section-head">
                <h2 id="moments">"Khoảnh khắc" <span class="tag">"HÔM NAY"</span></h2>
                <a href="/history">"Xem lịch ảnh"</a>
            </div>
            <div class="moments board">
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
