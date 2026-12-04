use capy_core::{Expense, money};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::Icon;
use crate::state::AppState;
use crate::time;

/// Một dòng khoản chi. Chạm để xóa (hộp xác nhận native của iOS).
#[component]
pub fn ExpenseRow(expense: Expense, #[prop(default = 0)] index: usize) -> impl IntoView {
    let state = AppState::get();
    let key = expense.category.key();
    let name = if expense.note.is_empty() { expense.category.label().to_string() } else { expense.note.clone() };
    let meta = format!(
        "{} · {}{}",
        time::hhmm(expense.spent_at),
        expense.category.label(),
        if expense.photo_id.is_some() { " · có ảnh" } else { "" }
    );
    let amount = format!("−{}", money::vnd(expense.amount));

    let ask = format!("Xóa “{name}” {}?", money::vnd(expense.amount));
    let remove = move |_| {
        if window().confirm_with_message(&ask).unwrap_or(false) {
            let mut e = expense.clone();
            e.deleted = true;
            e.updated_at = time::now();
            spawn_local(async move {
                let _ = state.save(e).await;
            });
        }
    };

    view! {
        <li>
            <button
                type="button"
                class="row toy rise press"
                style=format!("--d:{}ms", 260 + index * 70)
                on:click=remove
                aria-label=format!("{name}, {amount}. Chạm để xóa")
            >
                <span class="bubble" style=format!("--c:var(--{key})")>
                    <Icon name=key />
                </span>
                <span class="text">
                    <span class="name">{name.clone()}</span>
                    <span class="meta">{meta.clone()}</span>
                </span>
                <span class="num amount">{amount.clone()}</span>
            </button>
        </li>
    }
}
