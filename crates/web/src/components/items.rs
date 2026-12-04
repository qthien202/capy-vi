//! Danh sách món đã mua: bản sửa được (màn thêm / sửa khoản chi) và bản chỉ xem (màn chi tiết).

use capy_core::expense::{MAX_AMOUNT, MAX_ITEM_NAME, MAX_ITEMS};
use capy_core::{Item, money};
use leptos::prelude::*;

use super::Icon;

/// Tổng thành tiền các món.
fn sum(items: &[Item]) -> i64 {
    items.iter().map(|i| i.price).sum()
}

/// Sửa tại chỗ: tên, số lượng, thành tiền; xóa món đọc nhầm; thêm món.
/// Ghi vào signal khi rời ô (`change`), không phải mỗi phím, để danh sách không vẽ lại lúc đang gõ.
#[component]
pub fn ItemsEditor(items: RwSignal<Vec<Item>>) -> impl IntoView {
    let set = move |i: usize, f: Box<dyn Fn(&mut Item)>| items.update(|v| if let Some(it) = v.get_mut(i) { f(it) });
    view! {
        <div class="items toy">
            <p class="items-head">
                "Món đã mua"
                <span>{move || items.with(|v| if v.is_empty() { String::new() } else { format!("{} món · {}", v.len(), money::vnd(sum(v))) })}</span>
            </p>
            <ul>
                {move || items.get().into_iter().enumerate().map(|(i, it)| view! {
                    <li>
                        <input class="item-name" type="text" aria-label=format!("Tên món {}", i + 1) maxlength=MAX_ITEM_NAME.to_string()
                            placeholder="Tên món" prop:value=it.name
                            on:change=move |ev| { let v = event_target_value(&ev); set(i, Box::new(move |it| it.name = v.trim().to_string())) } />
                        <input class="item-qty num" inputmode="numeric" aria-label=format!("Số lượng món {}", i + 1) prop:value=format!("×{}", it.qty)
                            on:change=move |ev| { let q = money::parse(&event_target_value(&ev)).clamp(1, 9999) as u32; set(i, Box::new(move |it| it.qty = q)) } />
                        <input class="item-price num" inputmode="numeric" aria-label=format!("Thành tiền món {}", i + 1) placeholder="0"
                            prop:value=money::group(it.price)
                            on:change=move |ev| { let p = money::parse(&event_target_value(&ev)).min(MAX_AMOUNT); set(i, Box::new(move |it| it.price = p)) } />
                        <button class="item-del press" type="button" aria-label=format!("Xóa món {}", i + 1)
                            on:click=move |_| items.update(|v| { v.remove(i); })>
                            <Icon name="close" />
                        </button>
                    </li>
                }).collect_view()}
            </ul>
            <Show when=move || items.with(|v| v.len() < MAX_ITEMS)>
                <button class="item-add press" type="button"
                    on:click=move |_| items.update(|v| v.push(Item { name: String::new(), qty: 1, price: 0 }))>
                    <Icon name="plus" />"Thêm món"
                </button>
            </Show>
        </div>
    }
}

/// Bản chỉ xem cho màn chi tiết.
#[component]
pub fn ItemsList(items: Vec<Item>) -> impl IntoView {
    let total = money::vnd(sum(&items));
    view! {
        <div class="items toy rise" style="--d:150ms">
            <p class="items-head">"Món đã mua"<span>{format!("{} món · {total}", items.len())}</span></p>
            <ul class="items-view">
                {items.into_iter().map(|it| view! {
                    <li>
                        <span class="item-name">{it.name}</span>
                        {(it.qty > 1).then(|| view! { <span class="item-qty">{format!("×{}", it.qty)}</span> })}
                        <span class="item-price num">{money::vnd(it.price)}</span>
                    </li>
                }).collect_view()}
            </ul>
        </div>
    }
}
