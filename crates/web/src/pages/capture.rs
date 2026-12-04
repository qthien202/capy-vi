//! Chụp → nhập → xong. Ba bước nằm cùng trang, CSS hiện bước theo `data-step`.

use capy_core::{Category, Expense, expense, money, stats};
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use web_sys::{Blob, MediaStream};

use crate::components::Icon;
use crate::state::AppState;
use crate::{camera, time};

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Camera,
    Form,
    Done,
}

const QUICK: [i64; 4] = [5_000, 10_000, 20_000, 50_000];

#[component]
pub fn Capture() -> impl IntoView {
    let state = AppState::get();

    let step = RwSignal::new(Step::Camera);
    let cam_on = RwSignal::new(false);
    let front = RwSignal::new(false);
    let receipt = RwSignal::new(false);
    let flash = RwSignal::new(false);
    let flashing = RwSignal::new(false);
    let stream = StoredValue::new_local(None::<MediaStream>);
    let shot = StoredValue::new_local(None::<Blob>);
    let shot_url = RwSignal::new(None::<String>);

    let amount = RwSignal::new(String::new());
    let category = RwSignal::new(Category::Food);
    let note = RwSignal::new(String::new());
    let saved = RwSignal::new(None::<Expense>);

    let video = NodeRef::<html::Video>::new();
    let picker = NodeRef::<html::Input>::new();
    let amount_input = NodeRef::<html::Input>::new();

    let stop_camera = move || {
        if let Some(s) = stream.get_value() {
            camera::stop(&s);
        }
        stream.set_value(None);
        cam_on.set(false);
    };

    // Bật camera khi đang ở bước chụp (và khi đổi camera trước/sau); tắt ở bước khác.
    Effect::new(move |_| {
        let want = step.get() == Step::Camera;
        let use_front = front.get();
        stop_camera();
        if let (true, Some(v)) = (want, video.get()) {
            spawn_local(async move {
                if let Ok(s) = camera::start(&v, use_front).await {
                    stream.set_value(Some(s));
                    cam_on.set(true);
                }
            });
        }
    });
    on_cleanup(stop_camera);

    let show_shot = move |blob: Option<Blob>| {
        let url = blob.as_ref().and_then(|b| web_sys::Url::create_object_url_with_blob(b).ok());
        shot.set_value(blob);
        shot_url.set(url);
        step.set(Step::Form);
    };

    let shutter = move |_| {
        // Không có camera (chưa cấp quyền / máy tính) → mở thư viện ảnh.
        let Some(v) = video.get().filter(|v| cam_on.get_untracked() && v.video_width() > 0) else {
            if let Some(p) = picker.get() {
                p.click();
            }
            return;
        };
        flashing.set(true);
        set_timeout(move || flashing.set(false), std::time::Duration::from_millis(350));
        spawn_local(async move {
            show_shot(camera::snap(&v).await.ok());
        });
    };

    let picked = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
        input.set_value("");
        spawn_local(async move {
            show_shot(camera::from_file(&file).await.ok());
        });
    };

    let save = move |_| {
        let value = money::parse(&amount.get_untracked());
        if value == 0 {
            if let Some(el) = amount_input.get() {
                let _ = el.focus();
            }
            return;
        }
        let blob = shot.get_value();
        let now = time::now();
        let photo_id = blob.as_ref().map(|_| new_id());
        let e = Expense {
            id: new_id(),
            amount: value,
            category: category.get_untracked(),
            note: note.get_untracked().trim().to_string(),
            spent_at: now,
            photo_id: photo_id.clone(),
            updated_at: now,
            deleted: false,
        };
        spawn_local(async move {
            if let (Some(id), Some(b)) = (&photo_id, &blob) {
                let _ = crate::db::save_photo(id, b).await;
            }
            if state.save(e.clone()).await.is_ok() {
                saved.set(Some(e));
                step.set(Step::Done);
            }
        });
    };

    let reset = move |_| {
        amount.set(String::new());
        note.set(String::new());
        shot.set_value(None);
        shot_url.set(None);
        saved.set(None);
        step.set(Step::Camera);
    };

    let remaining = move || {
        let (from, to) = time::day_bounds(time::now());
        let spent = state.expenses.with(|v| expense::total(&stats::in_range(v, from, to)));
        state.budget.get() - spent
    };

    view! {
        <div
            class="capture"
            class:flashing=flashing
            data-step=move || match step.get() { Step::Camera => "camera", Step::Form => "form", Step::Done => "done" }
            data-cam=move || if cam_on.get() { "on" } else { "off" }
            data-shot=move || if shot_url.get().is_some() { "yes" } else { "no" }
        >
            // ---------- Bước 1: camera ----------
            <section class="step step-camera" aria-label="Chụp ảnh chi tiêu">
                <div class="cam-top">
                    <a class="round-btn glass" href="/" aria-label="Đóng"><Icon name="close" /></a>
                    <div class="seg glass" role="radiogroup" aria-label="Chế độ chụp">
                        <label>
                            <input type="radio" name="mode" prop:checked=move || !receipt.get() on:change=move |_| receipt.set(false) />
                            <span>"Món đồ"</span>
                        </label>
                        <label>
                            <input type="radio" name="mode" prop:checked=move || receipt.get() on:change=move |_| receipt.set(true) />
                            <span>"Hóa đơn"</span>
                        </label>
                    </div>
                    <button class="round-btn glass" id="flash" type="button" aria-label="Đèn flash"
                        aria-pressed=move || flash.get().to_string() on:click=move |_| flash.update(|f| *f = !*f)>
                        <Icon name="flash" />
                    </button>
                </div>

                <div class="viewfinder">
                    <video node_ref=video playsinline=true muted=true autoplay=true></video>
                    <div class="vf-empty">
                        <img class="bob" src="/img/capy.svg" alt="" width="120" height="114" />
                        <p>"Cho phép dùng camera để chụp nhé."<br />"Hoặc chọn ảnh có sẵn bên dưới."</p>
                    </div>
                    <span class="corner tl"></span><span class="corner tr"></span>
                    <span class="corner bl"></span><span class="corner br"></span>
                    <p class="hint">{move || if receipt.get() { "Để cả tờ hóa đơn nằm gọn trong khung" } else { "Đưa món đồ vào khung nha" }}</p>
                </div>

                <div class="cam-controls">
                    <label class="round-btn big glass" aria-label="Chọn ảnh từ thư viện">
                        <input node_ref=picker class="sr-only" type="file" accept="image/*" on:change=picked />
                        <Icon name="image" />
                    </label>
                    <button class="shutter" type="button" aria-label="Chụp" on:click=shutter><span></span></button>
                    <button class="round-btn big glass" type="button" aria-label="Đổi camera trước/sau"
                        on:click=move |_| front.update(|f| *f = !*f)>
                        <Icon name="flip" />
                    </button>
                </div>
                <div class="flash-overlay" aria-hidden="true"></div>
            </section>

            // ---------- Bước 2: nhập ----------
            <section class="step step-form" aria-labelledby="form-title">
                <header class="form-head">
                    <button class="round-btn light press" type="button" aria-label="Chụp lại" on:click=move |_| step.set(Step::Camera)>
                        <Icon name="back" />
                    </button>
                    <h1 id="form-title">"Thêm chi tiêu"</h1>
                    <span class="spacer"></span>
                </header>

                <figure class="preview">
                    <img class="shot" alt="Ảnh vừa chụp" src=move || shot_url.get().unwrap_or_default() />
                    <div class="shot-empty"><Icon name="image" class="" /></div>
                    <figcaption>{move || format!("Hôm nay · {}", time::hhmm(time::now()))}</figcaption>
                </figure>

                <div class="amount toy">
                    <label for="amount">"Số tiền"</label>
                    <div class="amount-row">
                        <input id="amount" node_ref=amount_input class="num" inputmode="numeric" autocomplete="off"
                            placeholder="0" prop:value=amount
                            on:input=move |ev| {
                                let v = money::parse(&event_target_value(&ev));
                                amount.set(if v == 0 { String::new() } else { money::group(v) });
                            } />
                        <span class="num">"đ"</span>
                    </div>
                    <div class="quick">
                        {QUICK.iter().map(|&q| view! {
                            <button class="press" type="button"
                                on:click=move |_| amount.update(|a| *a = money::group(money::parse(a) + q))>
                                {format!("+{}k", q / 1000)}
                            </button>
                        }).collect_view()}
                        <button class="press clear" type="button" on:click=move |_| amount.set(String::new())>"Xóa"</button>
                    </div>
                </div>

                <fieldset class="cats">
                    <legend>"Danh mục"</legend>
                    {Category::ALL.into_iter().map(|c| view! {
                        <label class="press" style=format!("--c:var(--{})", c.key())>
                            <input type="radio" name="cat" prop:checked=move || category.get() == c on:change=move |_| category.set(c) />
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

                <button class="btn press" type="button" on:click=save>"Ghi vào sổ"</button>
            </section>

            // ---------- Bước 3: xong ----------
            <section class="step step-done" aria-live="polite">
                <div class="rain" aria-hidden="true">
                    {[(8, 0.0), (22, 0.35), (38, 0.1), (52, 0.5), (66, 0.2), (80, 0.6), (90, 0.15), (30, 0.75)]
                        .into_iter()
                        .map(|(x, d)| view! { <i style=format!("--x:{x}%;--d:{d}s")></i> })
                        .collect_view()}
                </div>
                <img class="mascot-big" src="/img/capy.svg" alt="" width="180" height="171" />
                <h1>"Capy ghi sổ rồi nha!"</h1>
                <p class="num done-amount">{move || saved.get().map(|e| format!("−{}", money::vnd(e.amount)))}</p>
                <p class="muted">
                    {move || saved.get().map(|e| {
                        let left = remaining();
                        if left >= 0 {
                            format!("{} · hôm nay còn {}", e.category.label(), money::vnd(left))
                        } else {
                            format!("{} · hôm nay lố {} rồi", e.category.label(), money::vnd(-left))
                        }
                    })}
                </p>
                <div class="done-actions">
                    <a class="btn press" href="/">"Về trang chủ"</a>
                    <button class="ghost press" type="button" on:click=reset>"Chụp món khác"</button>
                </div>
            </section>
        </div>
    }
}

/// UUID v4 từ `crypto.randomUUID()` có sẵn trong trình duyệt.
fn new_id() -> String {
    window()
        .crypto()
        .map(|c| c.random_uuid())
        .unwrap_or_else(|_| format!("{:08x}-0000-4000-8000-000000000000", js_sys::Math::random().to_bits() as u32))
}

fn event_target<T: JsCast>(ev: &leptos::ev::Event) -> T {
    ev.target().expect("event target").unchecked_into()
}
