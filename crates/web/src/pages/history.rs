use std::collections::BTreeMap;

use capy_core::{Expense, expense, money, stats};
use leptos::prelude::*;

use crate::components::{Icon, PhotoCard};
use crate::state::AppState;
use crate::time;

#[component]
pub fn History() -> impl IntoView {
    let state = AppState::get();
    let now = time::now();
    let (ty, tm, td) = time::ymd(now);

    let month = RwSignal::new((ty, tm));
    let selected = RwSignal::new(Some(td));
    let is_current = move || month.get() == (ty, tm);

    // Khoản chi của tháng đang xem, gom theo ngày.
    let by_day = Memo::new(move |_| {
        let (y, m) = month.get();
        let (from, to) = time::month_bounds(y, m);
        state.expenses.with(|v| {
            let mut map: BTreeMap<i32, Vec<Expense>> = BTreeMap::new();
            for e in stats::in_range(v, from, to) {
                map.entry(time::ymd(e.spent_at).2).or_default().push(e);
            }
            map
        })
    });

    let shift = move |delta: i32| {
        month.update(|(y, m)| {
            let idx = *y * 12 + *m + delta;
            *y = idx.div_euclid(12);
            *m = idx.rem_euclid(12);
        });
        selected.set(is_current().then_some(td));
    };

    let cells = move || {
        let (y, m) = month.get();
        let lead = time::weekday_mon0(time::midnight(y, m, 1));
        let days = time::days_in_month(y, m);
        let map = by_day.get();
        let blanks = (0..lead).map(|_| view! { <span></span> }.into_any());
        let filled = (1..=days).map(move |d| match map.get(&d) {
            Some(items) => {
                let key = items[0].category.key();
                let count = items.len();
                view! {
                    <button type="button" class="day has"
                        style=format!("--c:var(--{key});--d:{}ms", d * 18)
                        aria-pressed=move || (selected.get() == Some(d)).to_string()
                        aria-label=format!("Ngày {d}, {count} khoản")
                        on:click=move |_| selected.set(Some(d))>
                        <span class="n">{d}</span>
                        <Icon name=key />
                        {(count > 1).then(|| view! { <span class="badge">{count}</span> })}
                    </button>
                }
                .into_any()
            }
            None => view! { <span class="day">{d}</span> }.into_any(),
        });
        blanks.chain(filled).collect_view()
    };

    let day_items = Memo::new(move |_| selected.get().and_then(|d| by_day.with(|m| m.get(&d).cloned())).unwrap_or_default());
    let day_title = move || {
        let (y, m) = month.get();
        selected.get().map(|d| time::short_date(time::midnight(y, m, d))).unwrap_or_else(|| "Chọn một ngày".into())
    };

    view! {
        <header class="rise">
            <h1 class="page-title">"Lịch ảnh"</h1>
            <p class="muted sub">"Mỗi ngày một tấm, nhìn lại là nhớ liền"</p>
        </header>

        <section class="calendar toy rise" style="--d:80ms" aria-labelledby="month">
            <div class="month-head">
                <button class="nav-btn press" type="button" aria-label="Tháng trước" on:click=move |_| shift(-1)>
                    <Icon name="back" />
                </button>
                <h2 id="month">{move || { let (y, m) = month.get(); format!("Tháng {}, {y}", m + 1) }}</h2>
                <button class="nav-btn press" type="button" aria-label="Tháng sau"
                    prop:disabled=is_current on:click=move |_| shift(1)>
                    <Icon name="next" />
                </button>
            </div>
            <div class="weekdays" aria-hidden="true">
                {time::WEEKDAYS_SHORT.map(|w| view! { <span>{w}</span> }).collect_view()}
            </div>
            <div class="days">{cells}</div>
        </section>

        <div class="stats-row rise" style="--d:140ms">
            <span class="pill"><b>{move || by_day.with(|m| m.len())}</b>" ngày có chi"</span>
            <span class="pill"><b>{move || by_day.with(|m| m.values().map(Vec::len).sum::<usize>())}</b>" khoản"</span>
        </div>

        <section class="day-panel rise" style="--d:200ms" aria-live="polite">
            <div class="section-head">
                <h2>{day_title}</h2>
                <p class="num day-total">{move || money::vnd(expense::total(&day_items.get()))}</p>
            </div>
            <Show
                when=move || day_items.with(|v| !v.is_empty())
                fallback=|| view! { <p class="empty">"Ngày này chưa có khoản chi nào."</p> }
            >
                <div class="day-photos">
                    <For each=move || day_items.get().into_iter().enumerate() key=|(_, e)| e.id.clone() let((i, e))>
                        <PhotoCard expense=e index=i show_price=true />
                    </For>
                </div>
            </Show>
        </section>
    }
}
