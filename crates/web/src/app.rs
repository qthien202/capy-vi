use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::hooks::{use_location, use_navigate};
use leptos_router::path;

use crate::components::TabBar;
use crate::pages::{Budget, Capture, History, Onboarding, Stats, Today};
use crate::state::AppState;
use crate::{prefs, sync};

#[component]
pub fn App() -> impl IntoView {
    AppState::provide();
    register_service_worker();

    // Có mạng trở lại → đồng bộ ngay.
    let state = AppState::get();
    let _ = window_event_listener(leptos::ev::online, move |_| sync::trigger(state));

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
    let show_tabs = move || !matches!(location.pathname.get().as_str(), "/capture" | "/welcome");

    view! {
        <main class="app">
            <Routes fallback=|| view! { <p class="empty">"Không tìm thấy trang này"</p> }>
                <Route path=path!("/") view=Today />
                <Route path=path!("/capture") view=Capture />
                <Route path=path!("/history") view=History />
                <Route path=path!("/stats") view=Stats />
                <Route path=path!("/budget") view=Budget />
                <Route path=path!("/welcome") view=Onboarding />
            </Routes>
            <Show when=show_tabs>
                <TabBar />
            </Show>
        </main>
    }
}

fn register_service_worker() {
    let _ = window().navigator().service_worker().register("/sw.js");
}
