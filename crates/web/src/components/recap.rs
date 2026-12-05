//! Recap tuần / tháng dạng story: chạm phải để sang thẻ sau, chạm trái để quay lại.

use capy_core::play::Mood;
use capy_core::recap::{self, Recap};
use capy_core::{money, stats};
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::capy::svg;
use super::wardrobe::worn;
use super::{Icon, PhotoImg};
use crate::state::AppState;
use crate::{prefs, time};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = capyShare, js_name = recap, catch)]
    fn share_card(card: JsValue) -> Result<js_sys::Promise, JsValue>;
}

#[derive(Serialize)]
struct Card {
    period: String,
    total: String,
    change: String,
    grade: String,
    lines: Vec<String>,
    svg: String,
    color: &'static str,
}

const CARDS: usize = 5;
const COLORS: [&str; CARDS] = ["#2EC4A0", "#FFB37A", "#FFD84D", "#C3A6FF", "#FBF6EC"];

/// Một kỳ: [from, to), kỳ trước để so, và tên ("tuần này", "tháng 11").
#[derive(Clone, PartialEq)]
pub struct Period {
    pub from: i64,
    pub to: i64,
    pub prev: (i64, i64),
    pub label: String,
}

impl Period {
    pub fn week(at: i64, label: &str) -> Period {
        let (from, to) = time::week_bounds(at);
        Period { from, to, prev: time::week_bounds(from - 1), label: label.into() }
    }

    pub fn month(at: i64) -> Period {
        let (y, m, _) = time::ymd(at);
        let (from, to) = time::month_bounds(y, m);
        Period { from, to, prev: time::month_bounds(y, m - 1), label: format!("tháng {}", m + 1) }
    }
}

pub fn build(p: &Period) -> Option<Recap> {
    let state = AppState::get();
    let now = time::now();
    state.expenses.with(|v| {
        let items = stats::in_range(v, p.from, p.to);
        let finished = p.to <= now;
        // Kỳ đang dở: so với cùng khoảng thời gian đã qua của kỳ trước, không phải cả kỳ.
        let prev_to = if finished { p.prev.1 } else { (p.prev.0 + (now - p.from)).min(p.prev.1) };
        let prev = capy_core::expense::total(&stats::in_range(v, p.prev.0, prev_to));
        let days = crate::play::days(v, p.from, now.min(p.to - 1));
        recap::recap(&items, prev, &days, finished, state.budget.get())
    })
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn mood(grade: char) -> Mood {
    match grade {
        'A' | 'B' | '–' => Mood::Happy,
        'C' => Mood::Worried,
        _ => Mood::Sad,
    }
}

fn change_text(r: &Recap) -> String {
    match recap::change(r.total, r.prev) {
        Some(c) if c < 0 => format!("Ít hơn kỳ trước {}% 🎉", -c),
        Some(c) if c > 0 => format!("Nhiều hơn kỳ trước {c}%"),
        Some(_) if r.total == r.prev => "Bằng đúng kỳ trước".into(),
        Some(_) => "Gần bằng kỳ trước".into(),
        None => String::new(),
    }
}

fn grade_text(g: char) -> &'static str {
    match g {
        'A' => "Xuất sắc! Capy muốn học bạn cách giữ ví",
        'B' => "Giỏi lắm, thêm chút nữa là điểm A",
        'C' => "Tạm ổn — kỳ sau mình cố thêm nha",
        '–' => "Kỳ mới bắt đầu — hết ngày đầu tiên Capy mới chấm nha",
        _ => "Ví hơi mỏng rồi, Capy ôm bạn một cái 🫂",
    }
}

pub fn open(sheet: NodeRef<html::Dialog>) {
    if let Some(d) = sheet.get_untracked() {
        let _ = d.show_modal();
    }
}

#[component]
pub fn RecapStory(sheet: NodeRef<html::Dialog>, #[prop(into)] period: Signal<Period>) -> impl IntoView {
    let idx = RwSignal::new(0usize);
    let data = Memo::new(move |_| build(&period.get()));
    let sharing = RwSignal::new(false);
    let close = move || {
        if let Some(d) = sheet.get() {
            d.close();
        }
    };
    let label = move || period.with(|p| p.label.clone());
    // Món đang đội (còn mở khóa), như trên trang Hôm nay.
    // Đọc lúc vẽ thẻ (không theo dõi) để luôn đúng món vừa đổi trong tủ đồ.
    let wear = move || {
        untrack(|| {
            let state = AppState::get();
            let now = time::now();
            let p = state.expenses.with(|v| {
                capy_core::play::progress(&crate::play::all_days(v, now), state.budget.get(), crate::play::photos(v, i64::MIN, i64::MAX))
            });
            worn(&prefs::wear(), &p).to_string()
        })
    };

    let share = move |_| {
        let Some(r) = data.get_untracked() else { return };
        let card = Card {
            period: label(),
            total: money::vnd(r.total),
            change: change_text(&r),
            grade: r.grade.to_string(),
            lines: vec![
                format!("{} khoản chi · {}/{} ngày không lố", r.count, r.under, r.days),
                r.top.map(|(c, a)| format!("Nhiều nhất: {} {}", c.label(), money::vnd(a))).unwrap_or_default(),
            ],
            svg: svg(mood(r.grade), &wear()),
            color: COLORS[0],
        };
        let Ok(js) = serde_wasm_bindgen::to_value(&card) else { return };
        sharing.set(true);
        spawn_local(async move {
            if let Ok(p) = share_card(js) {
                let _ = wasm_bindgen_futures::JsFuture::from(p).await;
            }
            sharing.set(false);
        });
    };

    let body = move || {
        let Some(r) = data.get() else {
            return view! {
                <div class="story-body">
                    <span class="story-capy" inner_html=svg(Mood::Happy, &wear())></span>
                    <h2>"Chưa có gì để recap"</h2>
                    <p>{format!("Ghi vài khoản chi {} rồi quay lại nha!", label())}</p>
                </div>
            }
            .into_any();
        };
        match idx.get() {
            0 => view! {
                <div class="story-body">
                    <p class="story-kicker">{format!("Recap {}", label())}</p>
                    <span class="story-capy" inner_html=svg(mood(r.grade), &wear())></span>
                    <h2>"Capy tổng kết cho bạn nè!"</h2>
                    <p>{format!("{} khoản chi đã ghi", r.count)}</p>
                </div>
            }.into_any(),
            1 => view! {
                <div class="story-body">
                    <p class="story-kicker">{format!("{} bạn đã tiêu", upper_first(&label()))}</p>
                    <p class="num story-big">{money::vnd(r.total)}</p>
                    <p class="story-sub">{change_text(&r)}</p>
                </div>
            }.into_any(),
            2 => match r.top {
                Some((c, a)) => view! {
                    <div class="story-body">
                        <p class="story-kicker">"Tiêu nhiều nhất cho"</p>
                        <span class="bubble story-bubble" style=format!("--c:var(--{})", c.key())><Icon name=c.key() /></span>
                        <h2>{c.label()}</h2>
                        <p class="story-sub">{format!("{} · {}% tổng chi", money::vnd(a), a * 100 / r.total.max(1))}</p>
                    </div>
                }.into_any(),
                None => ().into_any(),
            },
            3 => match r.biggest.clone() {
                Some(e) => {
                    let name = if e.note.is_empty() { e.category.label().to_string() } else { e.note.clone() };
                    view! {
                        <div class="story-body">
                            <p class="story-kicker">"Khoản lớn nhất"</p>
                            {e.photo_id.clone().map(|id| view! { <div class="story-photo"><PhotoImg id /></div> })}
                            <p class="num story-big">{money::vnd(e.amount)}</p>
                            <p class="story-sub story-name">{name}</p>
                            <p class="story-sub">{format!("{} · {}", time::long_date(e.spent_at), time::hhmm(e.spent_at))}</p>
                        </div>
                    }.into_any()
                }
                None => ().into_any(),
            },
            _ => view! {
                <div class="story-body">
                    <p class="story-kicker">"Capy chấm điểm"</p>
                    <span class="story-grade num">{r.grade.to_string()}</span>
                    <p class="story-sub">{format!("{}/{} ngày không lố ngân sách", r.under, r.days)}</p>
                    <h2>{grade_text(r.grade)}</h2>
                    <div class="story-actions">
                        <button type="button" class="btn press" prop:disabled=sharing on:click=share>
                            {move || if sharing.get() { "Đang tạo ảnh…" } else { "Chia sẻ ảnh recap" }}
                        </button>
                        <button type="button" class="btn light press" on:click=move |_| close()>"Xong"</button>
                    </div>
                </div>
            }.into_any(),
        }
    };
    let count = move || if data.with(Option::is_some) { CARDS } else { 1 };

    view! {
        <dialog class="story" node_ref=sheet aria-label=move || format!("Recap {}", label())
            on:close=move |_| idx.set(0)>
            <div class="story-card" style=move || format!("--story:{}", COLORS[idx.get().min(CARDS - 1)])>
                <div class="story-bars" aria-hidden="true">
                    {move || (0..count()).map(|i| view! { <span class:on=move || i <= idx.get()></span> }).collect_view()}
                </div>
                <button type="button" class="story-close round-btn light press" aria-label="Đóng recap" on:click=move |_| close()>
                    <Icon name="close" />
                </button>
                <button type="button" class="story-tap prev" aria-label="Thẻ trước"
                    on:click=move |_| idx.update(|i| *i = i.saturating_sub(1))></button>
                <button type="button" class="story-tap next" aria-label="Thẻ tiếp"
                    prop:hidden=move || { idx.get() + 1 >= count() }
                    on:click=move |_| idx.update(|i| *i = (*i + 1).min(count() - 1))></button>
                {body}
            </div>
        </dialog>
    }
}
