//! Tủ đồ của Capy, banner mở khóa món mới, thử thách tuần (trang Hôm nay).

use capy_core::money;
use capy_core::play::{self, Goal, Mood, Progress, WEARS};
use leptos::html;
use leptos::prelude::*;

use super::capy::svg;
use crate::prefs;

fn goal_text(g: Goal) -> String {
    match g {
        Goal::Free => "Có sẵn".into(),
        Goal::Streak(n) => format!("Ghi chi {n} ngày liền"),
        Goal::Under(n) => format!("{n} ngày liền không lố"),
        Goal::Saved(n) => format!("Để dành {}", money::vnd(n)),
        Goal::Photos(n) => format!("{n} khoản có ảnh"),
    }
}

fn left_text(g: Goal, p: &Progress) -> String {
    let (have, need) = g.status(p);
    match g {
        Goal::Saved(_) => format!("còn {}", money::vnd(need - have)),
        _ => format!("{have}/{need}"),
    }
}

/// Món đang đội nếu còn mở khóa (hạ ngân sách / xóa khoản chi có thể khóa lại), không thì quả quýt.
pub fn worn(wear: &str, p: &Progress) -> &'static str {
    WEARS.iter().find(|w| w.key == wear && w.goal.done(p)).map_or(WEARS[0].key, |w| w.key)
}

pub fn open(sheet: NodeRef<html::Dialog>) {
    if let Some(d) = sheet.get_untracked() {
        let _ = d.show_modal();
    }
}

#[component]
pub fn Wardrobe(sheet: NodeRef<html::Dialog>, wear: RwSignal<String>, #[prop(into)] progress: Signal<Progress>) -> impl IntoView {
    let close = move || {
        if let Some(d) = sheet.get() {
            d.close();
        }
    };
    view! {
        <dialog class="sheet" node_ref=sheet aria-labelledby="wardrobe-title"
            on:click=move |ev| if ev.target() == ev.current_target() { close() }>
            <div class="sheet-body">
                <span class="grabber" aria-hidden="true"></span>
                <h2 id="wardrobe-title">"Tủ đồ của Capy"</h2>
                <p class="muted wardrobe-stats">{move || {
                    let p = progress.get();
                    format!("Đã để dành {} · chuỗi dài nhất {} ngày", money::vnd(p.saved), p.best_streak)
                }}</p>
                <div class="wear-grid">
                    {WEARS.iter().map(|w| {
                        let key = w.key;
                        let unlocked = move || w.goal.done(&progress.get());
                        view! {
                            <button type="button" class="wear press" class:locked=move || !unlocked()
                                aria-pressed=move || (worn(&wear.get(), &progress.get()) == key).to_string()
                                aria-disabled=move || (!unlocked()).to_string()
                                on:click=move |_| if unlocked() {
                                    wear.set(key.into());
                                    prefs::set_wear(key);
                                }>
                                <span class="wear-art" inner_html=svg(Mood::Happy, key)></span>
                                <span class="wear-name">{w.name}</span>
                                <span class="wear-goal">{move || if unlocked() {
                                    if worn(&wear.get(), &progress.get()) == key { "Đang đội".to_string() } else { goal_text(w.goal) }
                                } else {
                                    format!("🔒 {} · {}", goal_text(w.goal), left_text(w.goal, &progress.get()))
                                }}</span>
                            </button>
                        }
                    }).collect_view()}
                </div>
            </div>
        </dialog>
    }
}

/// Món vừa mở khóa mà chưa báo: hiện banner tới khi người dùng mở tủ đồ.
#[component]
pub fn UnlockBanner(sheet: NodeRef<html::Dialog>, #[prop(into)] progress: Signal<Progress>) -> impl IntoView {
    let seen = RwSignal::new(prefs::seen_wears());
    let fresh = move || {
        let p = progress.get();
        seen.with(|s| WEARS.iter().filter(|w| w.goal.done(&p) && w.goal != Goal::Free && !s.iter().any(|k| k == w.key)).map(|w| w.name).collect::<Vec<_>>())
    };
    let go = move |_| {
        let p = progress.get_untracked();
        let keys: Vec<&str> = WEARS.iter().filter(|w| w.goal.done(&p)).map(|w| w.key).collect();
        prefs::set_seen_wears(&keys);
        seen.set(keys.into_iter().map(String::from).collect());
        open(sheet);
    };
    view! {
        <Show when=move || !fresh().is_empty()>
            <button type="button" class="unlock toy rise press" on:click=go>
                <span class="unlock-burst" aria-hidden="true">"🎉"</span>
                <span class="unlock-text">
                    <strong>{move || format!("Capy mở khóa {}!", fresh().join(", "))}</strong>
                    <span>"Chạm để đội thử"</span>
                </span>
            </button>
        </Show>
    }
}

#[component]
pub fn WeekChallenge(#[prop(into)] state: Signal<(&'static play::Challenge, usize)>) -> impl IntoView {
    let pct = move || {
        let (c, have) = state.get();
        have * 100 / c.need.max(1)
    };
    let done = move || {
        let (c, have) = state.get();
        have >= c.need
    };
    view! {
        <section class="challenge toy rise" class:done=done style="--d:120ms" aria-labelledby="challenge-title">
            <div class="challenge-head">
                <h2 id="challenge-title">"Thử thách tuần"</h2>
                <span class="num">{move || { let (c, have) = state.get(); format!("{have}/{}", c.need) }}</span>
            </div>
            <p class="challenge-goal">{move || state.get().0.title}</p>
            <div class="bar" role="progressbar" aria-label="Tiến độ thử thách" aria-valuemin="0" aria-valuemax="100" aria-valuenow=pct>
                <span style=move || format!("width:{}%", pct())></span>
            </div>
            <p class="muted challenge-note">{move || if done() { "Xong rồi! Capy tự hào về bạn lắm 🧡" } else { "Thử thách mới vào mỗi thứ Hai" }}</p>
        </section>
    }
}
