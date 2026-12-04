//! Splash trong index.html: ẩn khi app đã đọc xong dữ liệu, nhưng để animation chạy đủ một lượt.

use std::time::Duration;

use leptos::prelude::*;

/// Thời gian tối thiểu splash hiện, tính từ lúc mở trang (đủ cho Capy nhún và chữ hiện ra).
const MIN_MS: f64 = 1500.0;

pub fn hide() {
    let Some(el) = document().get_element_by_id("splash") else { return };
    let since_open = window().performance().map_or(MIN_MS, |p| p.now());
    let wait = (MIN_MS - since_open).max(0.0) as u64;
    set_timeout(
        move || {
            let _ = el.class_list().add_1("out");
            set_timeout(move || el.remove(), Duration::from_millis(450));
        },
        Duration::from_millis(wait),
    );
}
