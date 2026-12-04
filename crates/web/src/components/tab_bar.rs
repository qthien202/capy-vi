use leptos::prelude::*;
use leptos_router::hooks::use_location;

use crate::components::Icon;

const TABS: [(&str, &str, &str); 4] = [
    ("/", "Hôm nay", "home"),
    ("/feed", "Feed", "stack"),
    ("/stats", "Thống kê", "chart"),
    ("/budget", "Ngân sách", "wallet"),
];

/// Thanh tab Liquid Glass: bong bóng kính trượt theo tab đang mở, nút camera tách riêng.
#[component]
pub fn TabBar() -> impl IntoView {
    let location = use_location();
    let active = Memo::new(move |_| {
        let path = location.pathname.get();
        // Lịch tháng mở từ Feed nên vẫn sáng tab Feed.
        let path = if path == "/history" { "/feed" } else { path.as_str() };
        TABS.iter().position(|t| t.0 == path).unwrap_or(0)
    });
    // Đổi tên animation mỗi lần chuyển tab để hiệu ứng "bẹt rồi nảy" chạy lại.
    let squish = Memo::new(move |prev: Option<&(usize, u8)>| match prev {
        Some(&(i, n)) if i != active.get() => (active.get(), n % 2 + 1),
        Some(&p) => p,
        None => (active.get(), 0),
    });

    view! {
        <div class="tab-bar">
            <nav class="tabs glass" aria-label="Điều hướng chính" style=move || format!("--idx:{}", active.get())>
                <span class=move || format!("lens m{}", squish.get().1) aria-hidden="true"></span>
                {TABS
                    .iter()
                    .enumerate()
                    .map(|(i, &(href, label, icon))| {
                        view! {
                            <a href=href aria-current=move || (active.get() == i).then_some("page")>
                                <Icon name=icon />
                                <span>{label}</span>
                            </a>
                        }
                    })
                    .collect_view()}
            </nav>
            <a class="cam glass" href="/capture" aria-label="Chụp chi tiêu">
                <Icon name="camera" />
            </a>
        </div>
    }
}
