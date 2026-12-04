//! 4 trang giới thiệu, vuốt ngang như iOS. Trang cuối hỏi ngân sách ngày.

use leptos::html;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use web_sys::{ScrollBehavior, ScrollToOptions};

use crate::components::{BudgetPicker, Icon};
use crate::prefs;
use crate::state::AppState;

const PAGES: usize = 4;

#[component]
pub fn Onboarding() -> impl IntoView {
    let state = AppState::get();
    let navigate = use_navigate();
    let slides = NodeRef::<html::Div>::new();
    let page = RwSignal::new(0usize);
    let budget = RwSignal::new(state.budget.get_untracked());

    let go = move |i: usize| {
        if let Some(el) = slides.get() {
            let opts = ScrollToOptions::new();
            opts.set_left(i as f64 * el.client_width() as f64);
            opts.set_behavior(ScrollBehavior::Smooth);
            el.scroll_to_with_scroll_to_options(&opts);
        }
    };
    let on_scroll = move |_| {
        if let Some(el) = slides.get() {
            let w = el.client_width().max(1) as f64;
            page.set((el.scroll_left() as f64 / w).round() as usize);
        }
    };
    let finish = move || {
        state.budget.set(budget.get_untracked());
        prefs::set_daily_budget(budget.get_untracked());
        prefs::set_onboarded();
        navigate("/", Default::default());
    };
    let next = move |_| {
        let p = page.get_untracked();
        if p + 1 < PAGES { go(p + 1) } else { finish() }
    };
    let on = move |i: usize| move || page.get() == i;
    let standalone = window()
        .match_media("(display-mode: standalone)")
        .ok()
        .flatten()
        .is_some_and(|m| m.matches());

    view! {
        <div class="onboarding">
            <div class="ob-top">
                <Show when=move || { page.get() + 1 < PAGES }>
                    <button class="ob-skip" type="button" on:click=move |_| go(PAGES - 1)>"Bỏ qua"</button>
                </Show>
            </div>

            <div class="slides" node_ref=slides on:scroll=on_scroll>
                <section class="slide" class:on=on(0) aria-label="Trang 1/4">
                    <div class="art" style="--blob:var(--mint)">
                        <div class="orbit" aria-hidden="true"><i></i><i></i><i></i></div>
                        <img class="wave" src="/img/capy.svg" alt="" width="190" height="181" />
                    </div>
                    <h1>"Chào bạn, mình là Capy!"</h1>
                    <p>"Mình giữ sổ chi tiêu giùm bạn — nhẹ nhàng, không bắt nhập dài dòng."</p>
                </section>

                <section class="slide" class:on=on(1) aria-label="Trang 2/4">
                    <div class="art" style="--blob:var(--drink)">
                        <div class="fan" aria-hidden="true">
                            <figure class="polaroid"><div class="photo" style="--c:var(--food)"><Icon name="food" class="" /></div><figcaption>"Bánh mì"</figcaption></figure>
                            <figure class="polaroid"><div class="photo" style="--c:var(--boba)"><Icon name="boba" class="" /></div><figcaption>"Trà sữa"</figcaption></figure>
                            <figure class="polaroid"><div class="photo" style="--c:var(--ride)"><Icon name="ride" class="" /></div><figcaption>"Grab"</figcaption></figure>
                        </div>
                    </div>
                    <h1>"Chụp một tấm, xong một khoản"</h1>
                    <p>"Chụp món đồ hoặc hóa đơn, gõ số tiền, chọn danh mục. Ba giây là xong."</p>
                </section>

                <section class="slide" class:on=on(2) aria-label="Trang 3/4">
                    <div class="art" style="--blob:var(--shop)">
                        <div class="mini-cal" aria-hidden="true">
                            {["food", "drink", "more", "ride", "boba", "shop", "food", "drink", "boba", "more", "ride", "food", "shop", "drink", "food"]
                                .iter()
                                .enumerate()
                                .map(|(i, k)| view! { <i style=format!("--c:var(--{k});--d:{}ms", i * 90)></i> })
                                .collect_view()}
                        </div>
                    </div>
                    <h1>"Nhìn lại cả tháng bằng ảnh"</h1>
                    <p>"Lịch ảnh và thống kê cho bạn thấy tiền đi đâu — không cần mở Excel."</p>
                </section>

                <section class="slide" class:on=on(3) aria-label="Trang 4/4">
                    <div class="art" style="--blob:var(--food);height:200px;width:200px">
                        <img class="bob" src="/img/capy.svg" alt="" width="140" height="133" />
                    </div>
                    <h1>"Mỗi ngày tiêu tối đa bao nhiêu?"</h1>
                    <BudgetPicker value=budget on_change=move |v| budget.set(v) />
                    {(!standalone).then(|| view! {
                        <p class="a2hs">
                            <Icon name="plus" />
                            "Mẹo: trong Safari bấm Chia sẻ → “Thêm vào MH chính” để dùng như app thật."
                        </p>
                    })}
                </section>
            </div>

            <div class="ob-bottom">
                <div class="dots" aria-hidden="true">
                    {(0..PAGES).map(|i| view! { <i class:on=move || page.get() == i></i> }).collect_view()}
                </div>
                <button class="btn press" type="button" on:click=next>
                    {move || if page.get() + 1 < PAGES { "Tiếp tục" } else { "Bắt đầu thôi" }}
                </button>
            </div>
        </div>
    }
}
