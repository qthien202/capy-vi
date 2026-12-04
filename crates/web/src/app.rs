use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::hooks::{use_location, use_navigate};
use leptos_router::path;

use crate::components::TabBar;
use crate::pages::{Budget, Capture, ExpenseDetail, Feed, History, Login, Onboarding, Stats, Today};
use crate::state::{AppState, SyncStatus};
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

    // Thứ tự: giới thiệu → đăng nhập (khi máy chủ báo chưa đăng nhập / chưa mở khóa) → app.
    // Offline thì không chặn: app vẫn ghi chi tiêu trên máy, đăng nhập khi có mạng.
    let state = AppState::get();
    Effect::new(move |_| {
        let path = location.pathname.get();
        if !prefs::onboarded() {
            if path != "/welcome" {
                navigate("/welcome", Default::default());
            }
        } else if matches!(state.sync.get(), SyncStatus::SignedOut | SyncStatus::Locked)
            && path != "/login"
            // Đang chụp / sửa dở (vd. vừa có mạng lại): không chuyển trang làm mất phần đang nhập.
            && !(path == "/capture" || path.starts_with("/expense/"))
        {
            navigate("/login", Default::default());
        }
    });
    let show_tabs = move || {
        location.pathname.with(|p| !(p == "/capture" || p == "/welcome" || p == "/login" || p.starts_with("/expense/")))
    };

    // Vùng cuộn là .scroll (không phải window): đổi tab thì về đầu trang, còn quay lại từ màn
    // chi tiết thì trả về đúng chỗ đang xem (vị trí cuộn được ghi lại theo từng trang).
    let scroll_ref = NodeRef::<leptos::html::Div>::new();
    let saved = StoredValue::new(std::collections::HashMap::<String, i32>::new());
    let remember = move |_| {
        if let Some(el) = scroll_ref.get_untracked() {
            let top = el.scroll_top();
            saved.update_value(|m| { m.insert(location.pathname.get_untracked(), top); });
        }
    };
    Effect::new(move |prev: Option<String>| {
        let path = location.pathname.get();
        let from_detail = prev.is_some_and(|p| p.starts_with("/expense/"));
        let top = if from_detail { saved.with_value(|m| m.get(&path).copied().unwrap_or(0)) } else { 0 };
        // Đợi một khung hình để trang mới render đủ chiều cao rồi mới cuộn.
        request_animation_frame(move || {
            if let Some(el) = scroll_ref.get_untracked() {
                el.set_scroll_top(top);
            }
        });
        path
    });

    view! {
        <main class="app">
            <div class="scroll" node_ref=scroll_ref on:scroll=remember>
            <Routes fallback=|| view! { <p class="empty">"Không tìm thấy trang này"</p> }>
                <Route path=path!("/") view=Today />
                <Route path=path!("/capture") view=Capture />
                <Route path=path!("/expense/:id") view=ExpenseDetail />
                <Route path=path!("/feed") view=Feed />
                <Route path=path!("/history") view=History />
                <Route path=path!("/stats") view=Stats />
                <Route path=path!("/budget") view=Budget />
                <Route path=path!("/welcome") view=Onboarding />
                <Route path=path!("/login") view=Login />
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
