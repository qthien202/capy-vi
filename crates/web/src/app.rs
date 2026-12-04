use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::hooks::{use_location, use_navigate};
use leptos_router::path;

use crate::components::TabBar;
use crate::pages::{Budget, Capture, ExpenseDetail, History, Onboarding, Stats, Today};
use crate::state::AppState;
use crate::{prefs, sync, time};

#[component]
pub fn App() -> impl IntoView {
    AppState::provide();
    register_service_worker();

    // Có mạng trở lại → đồng bộ ngay.
    let state = AppState::get();
    let _ = window_event_listener(leptos::ev::online, move |_| sync::trigger(state));

    // PWA trên iOS thường được mở lại từ nền chứ không khởi động lại: đồng bộ, và qua ngày thì làm mới.
    let opened_on = time::ymd(time::now());
    let _ = window_event_listener(leptos::ev::visibilitychange, move |_| {
        if document().visibility_state() != web_sys::VisibilityState::Visible {
            return;
        }
        // ponytail: qua ngày thì tải lại để mọi màn hình tính lại "hôm nay"; đổi sang signal ngày
        // trong AppState nếu cần giữ dở dang (vd. đang nhập dở lúc nửa đêm).
        if time::ymd(time::now()) != opened_on {
            let _ = window().location().reload();
            return;
        }
        sync::trigger(state);
    });

    view! {
        <Router>
            <Shell />
        </Router>
    }
}

#[component]
fn Shell() -> impl IntoView {
    let location = use_location();
    let navigate = use_navigate();

    Effect::new(move |_| {
        if !prefs::onboarded() && location.pathname.get() != "/welcome" {
            navigate("/welcome", Default::default());
        }
    });
    let show_tabs = move || {
        location.pathname.with(|p| !(p == "/capture" || p == "/welcome" || p.starts_with("/expense/")))
    };

    // Vùng cuộn là .scroll (không phải window) nên tự đưa về đầu trang mỗi khi đổi tab.
    let scroll_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        location.pathname.track();
        if let Some(el) = scroll_ref.get_untracked() {
            el.set_scroll_top(0);
        }
    });

    view! {
        <main class="app">
            <div class="scroll" node_ref=scroll_ref>
            <Routes fallback=|| view! { <p class="empty">"Không tìm thấy trang này"</p> }>
                <Route path=path!("/") view=Today />
                <Route path=path!("/capture") view=Capture />
                <Route path=path!("/expense/:id") view=ExpenseDetail />
                <Route path=path!("/history") view=History />
                <Route path=path!("/stats") view=Stats />
                <Route path=path!("/budget") view=Budget />
                <Route path=path!("/welcome") view=Onboarding />
            </Routes>
            </div>
            <Show when=show_tabs>
                <TabBar />
            </Show>
        </main>
    }
}

fn register_service_worker() {
    let _ = window().navigator().service_worker().register("/sw.js");
}
