//! Feed kiểu Locket: lướt từng khoản chi một (ảnh to, số tiền, ghi chú), có bộ lọc
//! thời gian / danh mục / khoảng tiền. Bộ lọc nằm trong AppState nên đổi tab không mất.

use capy_core::feed::{self, Amount};
use capy_core::{Category, Expense, expense, money};
use std::cell::Cell;

use leptos::html;
use leptos::prelude::*;

use crate::components::{Icon, PhotoImg};
use crate::state::AppState;
use crate::time;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Period {
    #[default]
    All,
    Today,
    Week,
    Month,
}

impl Period {
    const ALL: [Period; 4] = [Period::All, Period::Today, Period::Week, Period::Month];

    fn label(self) -> &'static str {
        match self {
            Period::All => "Tất cả",
            Period::Today => "Hôm nay",
            Period::Week => "Tuần này",
            Period::Month => "Tháng này",
        }
    }

    fn range(self, now: i64) -> Option<(i64, i64)> {
        match self {
            Period::All => None,
            Period::Today => Some(time::day_bounds(now)),
            Period::Week => Some(time::week_bounds(now)),
            Period::Month => {
                let (y, m, _) = time::ymd(now);
                Some(time::month_bounds(y, m))
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeedFilter {
    pub period: Period,
    pub cats: Vec<Category>,
    pub amount: Amount,
}

impl FeedFilter {
    fn active(&self) -> usize {
        usize::from(self.period != Period::All) + usize::from(!self.cats.is_empty()) + usize::from(self.amount != Amount::Any)
    }
}

thread_local! {
    /// Vị trí cuộn của danh sách lúc mở một thẻ, để quay lại từ màn chi tiết đúng thẻ đang xem.
    /// (Feed tự cuộn trong .feed-list nên phần ghi nhớ cuộn của .scroll trong app.rs không áp dụng.)
    static BACK_TOP: Cell<i32> = const { Cell::new(0) };
}

#[component]
pub fn Feed() -> impl IntoView {
    let state = AppState::get();
    let filter = state.feed;
    let list = Memo::new(move |_| {
        let f = filter.get();
        let range = f.period.range(time::now());
        state.expenses.with(|v| feed::filter(v, range, &f.cats, f.amount))
    });

    let list_ref = NodeRef::<html::Ol>::new();
    // Không dùng on_load: danh sách dựng lại khi đổi bộ lọc, on_load chạy lần hai sẽ panic.
    Effect::new(move || {
        if let Some(el) = list_ref.get() {
            let top = BACK_TOP.take();
            if top > 0 {
                request_animation_frame(move || el.set_scroll_top(top));
            }
        }
    });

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

    view! {
        <div class="feed">
            <header class="feed-head">
                <div class="feed-title">
                    <h1>"Feed"</h1>
                    <p class="feed-sum" aria-live="polite">
                        {move || list.with(|v| format!("{} khoản · {}", v.len(), money::vnd(expense::total(v))))}
                        {move || (filter.with(FeedFilter::active) > 0).then(|| view! {
                            <button type="button" on:click=move |_| filter.set(FeedFilter::default())>"Bỏ lọc"</button>
                        })}
                    </p>
                </div>
                <a class="round-btn light press" href="/history" aria-label="Xem lịch tháng">
                    <Icon name="calendar" />
                </a>
                <button class="round-btn light press filter-btn" type="button" on:click=open
                    aria-label=move || match filter.with(FeedFilter::active) { 0 => "Bộ lọc".to_string(), n => format!("Bộ lọc, đang bật {n}") }>
                    <Icon name="filter" />
                    {move || match filter.with(FeedFilter::active) {
                        0 => None,
                        n => Some(view! { <span class="badge" aria-hidden="true">{n}</span> }),
                    }}
                </button>
            </header>

            {move || if list.with(Vec::is_empty) {
                view! {
                    <div class="empty feed-empty">
                        <img class="bob" src="/img/capy.svg" alt="" width="88" height="84" />
                        <p>{if filter.with(FeedFilter::active) > 0 { "Không có khoản nào khớp bộ lọc." } else { "Chưa có khoản chi nào. Chụp một tấm nhé!" }}</p>
                    </div>
                }.into_any()
            } else {
                view! {
                    <ol class="feed-list" node_ref=list_ref
                        on:click=move |_| if let Some(el) = list_ref.get_untracked() { BACK_TOP.set(el.scroll_top()) }>
                        <For each=move || list.get() key=|e| (e.id.clone(), e.updated_at) let:e>
                            <li><FeedCard e /></li>
                        </For>
                    </ol>
                }.into_any()
            }}

            <dialog class="sheet" node_ref=sheet aria-labelledby="filter-title"
                // Chạm ra ngoài (vào nền mờ) thì đóng
                on:click=move |ev| if ev.target() == ev.current_target() { close() }>
                <div class="sheet-body">
                    <span class="grabber" aria-hidden="true"></span>
                    <h2 id="filter-title">"Lọc chi tiêu"</h2>

                    <fieldset>
                        <legend>"Thời gian"</legend>
                        {Period::ALL.into_iter().map(|p| view! {
                            <button type="button" class="chip press" aria-pressed=move || (filter.with(|f| f.period) == p).to_string()
                                on:click=move |_| filter.update(|f| f.period = p)>{p.label()}</button>
                        }).collect_view()}
                    </fieldset>

                    <fieldset>
                        <legend>"Danh mục"<span>" · chọn nhiều được"</span></legend>
                        {Category::ALL.into_iter().map(|c| view! {
                            <button type="button" class="chip press" style=format!("--c:var(--{})", c.key())
                                aria-pressed=move || filter.with(|f| f.cats.contains(&c)).to_string()
                                on:click=move |_| filter.update(|f| match f.cats.iter().position(|&x| x == c) {
                                    Some(i) => { f.cats.remove(i); }
                                    None => f.cats.push(c),
                                })>
                                <Icon name=c.key() />{c.label()}
                            </button>
                        }).collect_view()}
                    </fieldset>

                    <fieldset>
                        <legend>"Khoảng tiền"</legend>
                        {Amount::ALL.into_iter().map(|a| view! {
                            <button type="button" class="chip press" aria-pressed=move || (filter.with(|f| f.amount) == a).to_string()
                                on:click=move |_| filter.update(|f| f.amount = a)>{a.label()}</button>
                        }).collect_view()}
                    </fieldset>

                    <div class="sheet-actions">
                        <button class="btn light press" type="button" on:click=move |_| filter.set(FeedFilter::default())>"Đặt lại"</button>
                        <button class="btn press" type="button" on:click=move |_| close()>
                            {move || format!("Xem {} khoản", list.with(Vec::len))}
                        </button>
                    </div>
                </div>
            </dialog>
        </div>
    }
}

/// Một khoản trên Feed: thẻ polaroid to — ảnh bo tròn ở trên, dải dưới có danh mục, số tiền, ghi chú và lúc chi.
#[component]
fn FeedCard(e: Expense) -> impl IntoView {
    let key = e.category.key();
    let title = if e.note.is_empty() { e.category.label().to_string() } else { e.note.clone() };
    let when = format!("{} · {}", time::relative_day(e.spent_at), time::hhmm(e.spent_at));
    let label = format!("{title}, {}, {when}", money::vnd(e.amount));
    view! {
        <a class="feed-card press" href=format!("/expense/{}", e.id) aria-label=label>
            <figure class="feed-photo">
                {match e.photo_id.clone() {
                    Some(id) => view! { <PhotoImg id /> }.into_any(),
                    None => view! { <div class="photo" style=format!("--c:var(--{key})")><Icon name=key class="" /></div> }.into_any(),
                }}
            </figure>
            <div class="feed-info">
                <span class="bubble" style=format!("--c:var(--{key})")><Icon name=key /></span>
                <div class="feed-text">
                    <span class="num feed-amt">{format!("−{}", money::vnd(e.amount))}</span>
                    <p class="feed-meta"><span class="feed-note">{title}</span><span class="when">"· "{when}</span></p>
                </div>
            </div>
        </a>
    }
}
