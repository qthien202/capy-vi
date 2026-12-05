use capy_core::{Expense, money};
use leptos::prelude::*;

use crate::components::Icon;
use crate::{db, sync};

/// Thẻ sticker: ảnh thật nếu có, không thì ô màu theo danh mục.
#[component]
pub fn PhotoCard(expense: Expense, #[prop(optional)] show_price: bool, #[prop(default = 0)] index: usize) -> impl IntoView {
    let key = expense.category.key();
    let tilt = if index.is_multiple_of(2) { -3 } else { 3 };
    let label = if expense.note.is_empty() { expense.category.label().to_string() } else { expense.note.clone() };
    let price = show_price.then(|| view! { <span class="price">{money::vnd(expense.amount)}</span> });

    let href = format!("/expense/{}", expense.id);
    view! {
        <a class="card-link" href=href>
        <figure class="polaroid wig" style=format!("--t:{tilt}deg;--d:-{}s", index as f32 * 1.3)>
            {match expense.photo_id {
                Some(id) => view! { <PhotoImg id /> }.into_any(),
                None => view! {
                    <div class="photo" style=format!("--c:var(--{key})")>
                        <Icon name=key class="" />
                    </div>
                }.into_any(),
            }}
            <figcaption><span class="cap">{label}</span>{price}</figcaption>
        </figure>
        </a>
    }
}

/// Ảnh trên máy (IndexedDB) nếu có; ảnh chụp từ máy khác thì tải bản mã từ server, giải mã rồi cất vào máy.
#[component]
pub fn PhotoImg(id: String) -> impl IntoView {
    let src = LocalResource::new(move || {
        let id = id.clone();
        async move {
            let blob = match db::photo(&id).await.ok().flatten() {
                Some(b) => b,
                None => sync::fetch_photo(&id).await?,
            };
            // ponytail: object URL không được thu hồi; vài chục ảnh/màn hình thì không đáng kể.
            web_sys::Url::create_object_url_with_blob(&blob).ok()
        }
    });
    // Đang đọc / chưa tải được → chưa gán src (giữ nền ô ảnh).
    view! { <img class="photo" alt="" src=move || src.get().flatten() /> }
}
