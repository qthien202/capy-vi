//! Chi tiết một khoản chi: ảnh lớn, số tiền, danh mục, thời gian; xóa.

use capy_core::money;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_navigate, use_params_map};

use crate::components::{Icon, PhotoImg};
use crate::state::AppState;
use crate::time;

#[component]
pub fn ExpenseDetail() -> impl IntoView {
    let state = AppState::get();
    let params = use_params_map();
    let navigate = use_navigate();

    let expense = Memo::new(move |_| {
        let id = params.with(|p| p.get("id").unwrap_or_default());
        state.expenses.with(|v| v.iter().find(|e| e.id == id && !e.deleted).cloned())
    });

    // Quay lại đúng màn trước (Hôm nay / Lịch ảnh); mở thẳng link thì về trang chủ.
    let back = move |ev: leptos::ev::MouseEvent| {
        if window().history().and_then(|h| h.length()).unwrap_or(0) > 1 {
            ev.prevent_default();
            let _ = window().history().map(|h| h.back());
        }
    };

    let remove = move |_| {
        let Some(mut e) = expense.get_untracked() else { return };
        let ask = format!("Xóa khoản chi {}?\nKhông hoàn tác được.", money::vnd(e.amount));
        if !window().confirm_with_message(&ask).unwrap_or(false) {
            return;
        }
        e.deleted = true;
        e.updated_at = time::now();
        let navigate = navigate.clone();
        spawn_local(async move {
            if state.save(e).await.is_ok() {
                navigate("/", NavigateOptions { replace: true, ..Default::default() });
            }
        });
    };

    view! {
        <div class="detail">
            <header class="form-head">
                <a class="round-btn light press" href="/" aria-label="Quay lại" on:click=back>
                    <Icon name="back" />
                </a>
                <h1>"Chi tiết"</h1>
                <span class="spacer"></span>
            </header>

            {move || match expense.get() {
                None => view! {
                    <div class="empty">
                        <img class="bob" src="/img/capy.svg" alt="" width="88" height="84" />
                        <p>"Không tìm thấy khoản chi này."</p>
                    </div>
                }.into_any(),
                Some(e) => {
                    let key = e.category.key();
                    let title = if e.note.is_empty() { e.category.label().to_string() } else { e.note.clone() };
                    view! {
                        <figure class="detail-photo toy rise">
                            {match e.photo_id.clone() {
                                Some(id) => view! { <PhotoImg id /> }.into_any(),
                                None => view! {
                                    <div class="photo" style=format!("--c:var(--{key})")><Icon name=key class="" /></div>
                                }.into_any(),
                            }}
                        </figure>
                        <div class="detail-head rise" style="--d:60ms">
                            <p class="num detail-amount">{format!("−{}", money::vnd(e.amount))}</p>
                            <h2>{title}</h2>
                        </div>
                        <dl class="detail-meta toy rise" style="--d:120ms">
                            <div>
                                <dt>"Danh mục"</dt>
                                <dd>
                                    <span class="bubble sm" style=format!("--c:var(--{key})")><Icon name=key /></span>
                                    {e.category.label()}
                                </dd>
                            </div>
                            <div>
                                <dt>"Thời gian"</dt>
                                <dd>{format!("{} · {}", time::long_date(e.spent_at), time::hhmm(e.spent_at))}</dd>
                            </div>
                        </dl>
                        <button class="btn danger press rise" style="--d:180ms" type="button" on:click=remove.clone()>
                            "Xóa khoản chi"
                        </button>
                    }.into_any()
                }
            }}
        </div>
    }
}
