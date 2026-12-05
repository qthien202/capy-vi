use capy_core::{expense, money, stats};
use leptos::prelude::*;

use crate::components::{Icon, Period, RecapStory, open_recap};
use crate::state::AppState;
use crate::time;

#[component]
pub fn Stats() -> impl IntoView {
    let state = AppState::get();
    let now = time::now();
    let (y, m, d) = time::ymd(now);
    let back = time::weekday_mon0(now);

    let week = RwSignal::new(false);
    let story = NodeRef::<leptos::html::Dialog>::new();
    let period = Signal::derive(move || if week.get() { Period::week(now, "tuần này") } else { Period::month(now) });
    let range = Memo::new(move |_| if week.get() { time::week_bounds(now) } else { time::month_bounds(y, m) });
    let items = Memo::new(move |_| {
        let (from, to) = range.get();
        state.expenses.with(|v| stats::in_range(v, from, to))
    });
    let cats = Memo::new(move |_| items.with(|v| stats::by_category(v)));
    let total = Memo::new(move |_| items.with(|v| expense::total(v)));
    let budget_total = move || state.budget.get() * if week.get() { 7 } else { time::days_in_month(y, m) as i64 };

    // Cột theo ngày của tuần này (T2 → CN).
    let bars = Memo::new(move |_| {
        state.expenses.with(|v| {
            (0..7)
                .map(|i| {
                    let from = time::midnight(y, m, d - back + i);
                    let to = time::midnight(y, m, d - back + i + 1);
                    expense::total(&stats::in_range(v, from, to))
                })
                .collect::<Vec<_>>()
        })
    });
    let peak = Memo::new(move |_| {
        bars.with(|b| b.iter().enumerate().max_by_key(|(_, v)| **v).filter(|(_, v)| **v > 0).map(|(i, _)| i))
    });

    let donut = move || {
        let total = total.get().max(1) as f64;
        let gap = if cats.with(|c| c.len()) > 1 { 1.5 } else { 0.0 };
        let mut offset = 0.0;
        cats.get()
            .into_iter()
            .enumerate()
            .map(|(i, (c, amount))| {
                let p = amount as f64 / total * 100.0;
                // Một danh mục duy nhất: vẽ quá 100 một chút để không lộ đường nối ở đỉnh.
                let len = if gap == 0.0 { 101.0 } else { (p - gap).max(0.5) };
                let style = format!(
                    "--p:{:.2};--o:{:.2};--col:var(--{});--d:{:.2}s",
                    len,
                    -offset,
                    c.key(),
                    0.2 + i as f64 * 0.15
                );
                offset += p;
                view! { <circle class="seg-arc" style=style cx="21" cy="21" r="17" pathLength="100"></circle> }
            })
            .collect_view()
    };
    let donut_label = move || {
        let total = total.get().max(1);
        cats.get()
            .iter()
            .map(|(c, a)| format!("{} {}%", c.label(), a * 100 / total))
            .collect::<Vec<_>>()
            .join(", ")
    };

    view! {
        <header class="stats-head rise">
            <h1>"Thống kê"</h1>
            <div class="seg" role="radiogroup" aria-label="Khoảng thời gian">
                <label>
                    <input type="radio" name="range" prop:checked=week on:change=move |_| week.set(true) />
                    <span>"Tuần"</span>
                </label>
                <label>
                    <input type="radio" name="range" prop:checked=move || !week.get() on:change=move |_| week.set(false) />
                    <span>"Tháng"</span>
                </label>
            </div>
        </header>

        <button type="button" class="recap-cta toy rise press" style="--d:40ms" on:click=move |_| open_recap(story)>
            <span class="recap-play" aria-hidden="true">"▶"</span>
            <span>{move || format!("Xem recap {}", period.with(|p| p.label.clone()))}</span>
        </button>
        <RecapStory sheet=story period />

        <section class="donut-card toy rise" style="--d:80ms" aria-labelledby="by-cat">
            <h2 id="by-cat">{move || if week.get() { "Tuần này tiêu vào đâu?".to_string() } else { format!("Tháng {} tiêu vào đâu?", m + 1) }}</h2>
            <Show
                when=move || { total.get() > 0 }
                fallback=|| view! {
                    <div class="empty">
                        <img class="bob" src="/img/capy.svg" alt="" width="88" height="84" />
                        <p>"Chưa có khoản chi nào trong khoảng này."</p>
                    </div>
                }
            >
                <div class="donut-wrap">
                    <svg class="donut" viewBox="0 0 42 42" role="img" aria-label=donut_label>
                        <circle class="outline" cx="21" cy="21" r="17"></circle>
                        {donut}
                    </svg>
                    <div class="donut-center">
                        <p class="num">{move || money::vnd(total.get())}</p>
                        <p class="muted">{move || format!("trên ngân sách {}", money::vnd(budget_total()))}</p>
                    </div>
                </div>
                <ul class="legend">
                    {move || {
                        let max = cats.with(|c| c.first().map_or(1, |x| x.1.max(1)));
                        cats.get().into_iter().map(|(c, amount)| view! {
                            <li style=format!("--col:var(--{k});--c:var(--{k});--w:{}%", amount * 100 / max, k = c.key())>
                                <span class="bubble sm"><Icon name=c.key() /></span>
                                <span class="name">{c.label()}</span>
                                <span class="track-bar"><i></i></span>
                                <span class="num">{money::short(amount)}</span>
                            </li>
                        }).collect_view()
                    }}
                </ul>
            </Show>
        </section>

        <section class="week-card toy rise" style="--d:160ms" aria-labelledby="by-week">
            <div class="section-head">
                <h2 id="by-week">"Tuần này"</h2>
                <p class="muted"><b class="num">{move || money::vnd(bars.with(|b| b.iter().sum()))}</b></p>
            </div>
            <div class="bars" role="img" aria-label=move || {
                bars.get().iter().enumerate().map(|(i, v)| format!("{} {}", time::WEEKDAYS_SHORT[i], money::short(*v))).collect::<Vec<_>>().join(", ")
            }>
                {move || {
                    let b = bars.get();
                    let max = b.iter().copied().max().unwrap_or(0).max(1);
                    let peak = peak.get();
                    b.into_iter().enumerate().map(|(i, v)| view! {
                        <div class:peak=peak == Some(i) style=format!("--h:{}%;--d:{:.2}s", (v * 100 / max).max(2), 0.25 + i as f64 * 0.07)>
                            <span class="v">{(v > 0).then(|| money::short(v))}</span>
                            <i></i>
                            <span class="day">{time::WEEKDAYS_SHORT[i]}</span>
                        </div>
                    }).collect_view()
                }}
            </div>
            {move || peak.get().map(|i| view! {
                <p class="tip">
                    <img src="/img/capy.svg" alt="" width="36" height="34" />
                    {format!("{} tiêu nhiều nhất tuần này nè, để ý chút nha!", time::weekday_name(i))}
                </p>
            })}
        </section>
    }
}
