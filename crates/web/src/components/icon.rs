use leptos::prelude::*;

/// Icon từ sprite `/img/icons.svg`, màu theo `currentColor`.
#[component]
pub fn Icon(#[prop(into)] name: String, #[prop(into, default = "i".into())] class: String) -> impl IntoView {
    // `name` là hằng trong code (không phải dữ liệu người dùng) nên ghép HTML an toàn.
    let inner = format!(r#"<use href="/img/icons.svg#{name}"></use>"#);
    view! { <svg class=class aria-hidden="true" inner_html=inner></svg> }
}
