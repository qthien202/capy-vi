//! Chi tiết một khoản chi: ảnh lớn, số tiền, danh mục, thời gian; sửa và xóa.

use capy_core::expense::MAX_AMOUNT;
use capy_core::{Category, Expense, Item, money};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_navigate, use_params_map};

use crate::components::{Icon, ItemsEditor, ItemsList, PhotoImg};
use crate::state::AppState;
use crate::{camera, db, time};

/// Ảnh trong bản nháp: giữ ảnh cũ, ảnh mới (object URL để xem trước), hoặc bỏ ảnh.
#[derive(Clone, PartialEq)]
enum PhotoEdit {
    Keep,
    New(String),
    Remove,
}

#[component]
pub fn ExpenseDetail() -> impl IntoView {
    let state = AppState::get();
    let params = use_params_map();
    let navigate = use_navigate();

    let expense = Memo::new(move |_| {
        let id = params.with(|p| p.get("id").unwrap_or_default());
        state.expenses.with(|v| v.iter().find(|e| e.id == id && !e.deleted).cloned())
    });

    // Bản nháp khi sửa; chép từ khoản chi lúc bấm "Sửa".
    let editing = RwSignal::new(false);
    let amount = RwSignal::new(String::new());
    let category = RwSignal::new(Category::Food);
    let note = RwSignal::new(String::new());
    let when = RwSignal::new(String::new());
    let bought = RwSignal::new(Vec::<Item>::new());
    let photo_edit = RwSignal::new(PhotoEdit::Keep);
    let new_blob = StoredValue::new_local(None::<web_sys::Blob>);
    on_cleanup(move || revoke_preview(photo_edit));
    let saving = RwSignal::new(false);

    let start_edit = move |_| {
        let Some(e) = expense.get_untracked() else { return };
        amount.set(money::group(e.amount));
        category.set(e.category);
        note.set(e.note);
        when.set(time::to_input(e.spent_at));
        bought.set(e.items);
        revoke_preview(photo_edit); // ảnh xem trước của lần sửa trước
        photo_edit.set(PhotoEdit::Keep);
        new_blob.set_value(None);
        editing.set(true);
    };

    let save_edit = move |_| {
        let Some(mut e) = expense.get_untracked() else { return };
        let value = money::parse(&amount.get_untracked());
        if value == 0 || saving.get_untracked() {
            return;
        }
        e.amount = value;
        e.category = category.get_untracked();
        e.note = note.get_untracked().trim().to_string();
        // Giữ nguyên giây của giờ cũ nếu người dùng không đổi giờ.
        let w = when.get_untracked();
        if w != time::to_input(e.spent_at) {
            e.spent_at = time::from_input(&w).unwrap_or(e.spent_at);
        }
        e.items = bought.get_untracked().into_iter().filter(|i| !i.name.is_empty() || i.price > 0).collect();
        e.updated_at = time::now();
        let photo = photo_edit.get_untracked();
        let blob = new_blob.get_value();
        saving.set(true);
        spawn_local(async move {
            // ponytail: ảnh cũ vẫn nằm trên máy và server (không ai tham chiếu nữa); dọn khi tốn chỗ.
            match (photo, blob) {
                (PhotoEdit::New(_), Some(b)) => {
                    let id = db::new_id();
                    if db::save_photo(&id, &b).await.is_err() {
                        saving.set(false);
                        return;
                    }
                    e.photo_id = Some(id);
                }
                (PhotoEdit::Remove, _) => e.photo_id = None,
                _ => {}
            }
            if state.save(e).await.is_ok() {
                editing.set(false);
            }
            saving.set(false);
        });
    };

    // Quay lại đúng màn trước (Hôm nay / Feed / Lịch); mở thẳng link thì về trang chủ.
    let back = move |ev: leptos::ev::MouseEvent| {
        if editing.get_untracked() {
            ev.prevent_default();
            editing.set(false); // đang sửa thì "quay lại" là hủy sửa
            return;
        }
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
                <a class="round-btn light press" href="/" aria-label=move || if editing.get() { "Hủy sửa" } else { "Quay lại" } on:click=back>
                    {move || if editing.get() { view! { <Icon name="close" /> } } else { view! { <Icon name="back" /> } }}
                </a>
                <h1>{move || if editing.get() { "Sửa khoản chi" } else { "Chi tiết" }}</h1>
                {move || if editing.get() || expense.with(Option::is_none) {
                    view! { <span class="spacer"></span> }.into_any()
                } else {
                    view! {
                        <button class="round-btn light press" type="button" aria-label="Sửa khoản chi" on:click=start_edit>
                            <Icon name="edit" />
                        </button>
                    }.into_any()
                }}
            </header>

            {move || match expense.get() {
                None => view! {
                    <div class="empty">
                        <img class="bob" src="/img/capy.svg" alt="" width="88" height="84" />
                        <p>"Không tìm thấy khoản chi này."</p>
                    </div>
                }.into_any(),
                Some(e) if editing.get() => edit_form(e, Draft { amount, category, note, when, bought, photo_edit, new_blob }, saving, save_edit).into_any(),
                Some(e) => view_mode(e, remove.clone()).into_any(),
            }}
        </div>
    }
}

fn photo(key: &'static str, photo_id: Option<String>, compact: bool) -> impl IntoView {
    view! {
        <figure class="detail-photo toy rise" class:compact=compact>
            {match photo_id {
                Some(id) => view! { <PhotoImg id /> }.into_any(),
                None => view! {
                    <div class="photo" style=format!("--c:var(--{key})")><Icon name=key class="" /></div>
                }.into_any(),
            }}
        </figure>
    }
}

fn view_mode(e: Expense, remove: impl Fn(leptos::ev::MouseEvent) + 'static) -> impl IntoView {
    let key = e.category.key();
    let title = if e.note.is_empty() { e.category.label().to_string() } else { e.note.clone() };
    view! {
        {photo(e.category.key(), e.photo_id.clone(), false)}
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
        {(!e.items.is_empty()).then(|| view! { <ItemsList items=e.items.clone() /> })}
        <button class="btn danger press rise" style="--d:180ms" type="button" on:click=remove>
            "Xóa khoản chi"
        </button>
    }
}

/// Bản nháp đang sửa.
#[derive(Clone, Copy)]
struct Draft {
    amount: RwSignal<String>,
    category: RwSignal<Category>,
    note: RwSignal<String>,
    when: RwSignal<String>,
    bought: RwSignal<Vec<Item>>,
    photo_edit: RwSignal<PhotoEdit>,
    new_blob: StoredValue<Option<web_sys::Blob>, LocalStorage>,
}

/// Thu hồi object URL của ảnh xem trước (nếu có).
fn revoke_preview(edit: RwSignal<PhotoEdit>) {
    if let Some(PhotoEdit::New(url)) = edit.try_get_untracked() {
        let _ = web_sys::Url::revoke_object_url(&url);
    }
}

/// Ảnh khi sửa: xem trước + "Đổi ảnh" (iOS cho chọn chụp mới hoặc thư viện) + "Bỏ ảnh".
fn photo_editor(key: &'static str, old: Option<String>, edit: RwSignal<PhotoEdit>, blob: StoredValue<Option<web_sys::Blob>, LocalStorage>) -> impl IntoView {
    let set_url = move |next: PhotoEdit| {
        revoke_preview(edit);
        edit.set(next);
    };
    // Lần chọn ảnh gần nhất; ảnh nén xong muộn (đã chọn ảnh khác / Bỏ ảnh / rời màn) thì bỏ qua.
    let picks = StoredValue::new(0u32);
    let picked = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
        input.set_value("");
        picks.update_value(|n| *n += 1);
        let run = picks.get_value();
        spawn_local(async move {
            let Ok(b) = camera::from_file(&file).await else { return };
            if picks.try_get_value() != Some(run) {
                return;
            }
            let Ok(url) = web_sys::Url::create_object_url_with_blob(&b) else { return };
            blob.set_value(Some(b));
            set_url(PhotoEdit::New(url));
        });
    };
    let had_photo = old.is_some();
    let has_photo = move || match edit.get() { PhotoEdit::Keep => had_photo, PhotoEdit::New(_) => true, PhotoEdit::Remove => false };
    let tile = move || view! { <div class="photo" style=format!("--c:var(--{key})")><Icon name=key class="" /></div> };
    view! {
        <figure class="detail-photo toy compact photo-edit">
            {move || match (edit.get(), old.clone()) {
                (PhotoEdit::New(url), _) => view! { <img class="photo" src=url alt="Ảnh mới" /> }.into_any(),
                (PhotoEdit::Keep, Some(id)) => view! { <PhotoImg id /> }.into_any(),
                _ => tile().into_any(),
            }}
            <div class="photo-actions">
                <label class="pill press">
                    <input class="sr-only" type="file" accept="image/*" on:change=picked />
                    <Icon name="camera" />{move || if has_photo() { "Đổi ảnh" } else { "Thêm ảnh" }}
                </label>
                {move || has_photo().then(|| view! {
                    <button class="pill press" type="button" on:click=move |_| { picks.update_value(|n| *n += 1); blob.set_value(None); set_url(PhotoEdit::Remove) }>
                        <Icon name="close" />"Bỏ ảnh"
                    </button>
                })}
            </div>
        </figure>
    }
}

/// Cùng kiểu ô nhập với màn thêm chi tiêu (CSS trong capture.css).
fn edit_form(e: Expense, d: Draft, saving: RwSignal<bool>, save: impl Fn(leptos::ev::MouseEvent) + 'static) -> impl IntoView {
    let Draft { amount, category, note, when, bought, photo_edit, new_blob } = d;
    view! {
        {photo_editor(e.category.key(), e.photo_id.clone(), photo_edit, new_blob)}
        <div class="amount toy">
            <label for="edit-amount">"Số tiền"</label>
            <div class="amount-row">
                <input id="edit-amount" class="num" inputmode="numeric" autocomplete="off" placeholder="0" prop:value=amount
                    on:input=move |ev| {
                        let v = money::parse(&event_target_value(&ev)).min(MAX_AMOUNT);
                        amount.set(if v == 0 { String::new() } else { money::group(v) });
                    } />
                <span class="num">"đ"</span>
            </div>
        </div>

        <fieldset class="cats">
            <legend>"Danh mục"</legend>
            {Category::ALL.into_iter().map(|c| view! {
                <label class="press" style=format!("--c:var(--{})", c.key())>
                    <input type="radio" name="edit-cat" prop:checked=move || category.get() == c on:change=move |_| category.set(c) />
                    <Icon name=c.key() />
                    {c.label()}
                </label>
            }).collect_view()}
        </fieldset>

        <label class="note toy">
            <span>"Ghi chú"</span>
            <input type="text" maxlength="500" placeholder="Trà sữa với hội bạn…" prop:value=note
                on:input=move |ev| note.set(event_target_value(&ev)) />
        </label>

        <label class="note toy">
            <span>"Thời gian"</span>
            <input type="datetime-local" prop:value=when on:input=move |ev| when.set(event_target_value(&ev)) />
        </label>

        <ItemsEditor items=bought />

        <button class="btn press" type="button" on:click=save
            disabled=move || saving.get() || money::parse(&amount.get()) == 0>
            "Lưu thay đổi"
        </button>
    }
}
