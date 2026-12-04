use capy_core::{Expense, money};
use leptos::prelude::*;

use crate::components::Icon;
use crate::time;

/// Một dòng khoản chi. Chạm để xem chi tiết (xóa nằm trong màn chi tiết).
#[component]
pub fn ExpenseRow(expense: Expense, #[prop(default = 0)] index: usize) -> impl IntoView {
    let key = expense.category.key();
    let name = if expense.note.is_empty() { expense.category.label().to_string() } else { expense.note.clone() };
    let meta = format!(
        "{} · {}{}",
        time::hhmm(expense.spent_at),
        expense.category.label(),
        if expense.photo_id.is_some() { " · có ảnh" } else { "" }
    );
    let amount = format!("−{}", money::vnd(expense.amount));
    let label = format!("{name}, {amount}");

    view! {
        <li>
            <a
                class="row toy rise press"
                style=format!("--d:{}ms", 260 + index * 70)
                href=format!("/expense/{}", expense.id)
                aria-label=label
            >
                <span class="bubble" style=format!("--c:var(--{key})")>
                    <Icon name=key />
                </span>
                <span class="text">
                    <span class="name">{name}</span>
                    <span class="meta">{meta}</span>
                </span>
                <span class="num amount">{amount}</span>
            </a>
        </li>
    }
}
