//! Chụp → nhập → xong. Ba bước nằm cùng trang, CSS hiện bước theo `data-step`.

use capy_core::expense::{MAX_AMOUNT, MAX_NOTE};
use capy_core::{Category, Expense, Item, expense, money, receipt, stats};
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use web_sys::{Blob, MediaStream};

use crate::components::{Icon, ItemsEditor};
use crate::state::AppState;
use crate::{camera, db, ocr, time};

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
    let flashing = RwSignal::new(false);
    let stream = StoredValue::new_local(None::<MediaStream>);
    let shot = StoredValue::new_local(None::<Blob>);
    let shot_url = RwSignal::new(None::<String>);

    let amount = RwSignal::new(String::new());
    let category = RwSignal::new(Category::Food);
    let note = RwSignal::new(String::new());
    let saved = RwSignal::new(None::<Expense>);
    let saving = RwSignal::new(false);
    // OCR: đang đọc, các dòng chữ đọc được, và số tiền có phải do OCR điền (để nhắc kiểm tra lại).
    let reading = RwSignal::new(false);
    let ocr_lines = RwSignal::new(Vec::<String>::new());
    let bought = RwSignal::new(Vec::<Item>::new());
    let auto_amount = RwSignal::new(false);
    // Giờ in trên hóa đơn (ảnh chọn từ thư viện thường là hóa đơn cũ); không có thì lấy lúc lưu.
    let receipt_at = RwSignal::new(None::<i64>);
    // Ghi chú / danh sách món do OCR điền lần trước; chụp lại thì thay nếu người dùng chưa sửa.
    let auto_note = StoredValue::new(None::<String>);
    let auto_items = StoredValue::new(None::<Vec<Item>>);
    let scan_run = StoredValue::new(0u32);
    // Mỗi lần bật camera một số mới; stream về muộn của lượt cũ (đổi camera liên tục, đóng trang) bị tắt ngay.
    let camera_run = StoredValue::new(0u32);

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
        camera_run.update_value(|n| *n += 1);
        let run = camera_run.get_value();
        if let (true, Some(v)) = (want, video.get()) {
            spawn_local(async move {
                let Ok(s) = camera::start(&v, use_front).await else { return };
                if camera_run.try_get_value() != Some(run) {
                    camera::stop(&s); // trang đã đóng hoặc đã có lượt bật mới
                    return;
                }
                stream.set_value(Some(s));
                cam_on.set(true);
            });
        }
    });

    // Ảnh xem trước: thu hồi object URL cũ mỗi khi thay ảnh để không giữ blob trong bộ nhớ.
    let set_shot = move |blob: Option<Blob>| {
        if let Some(old) = shot_url.get_untracked() {
            let _ = web_sys::Url::revoke_object_url(&old);
        }
        shot_url.set(blob.as_ref().and_then(|b| web_sys::Url::create_object_url_with_blob(b).ok()));
        shot.set_value(blob);
    };
    on_cleanup(move || {
        stop_camera();
        if let Some(Some(old)) = shot_url.try_get_untracked() {
            let _ = web_sys::Url::revoke_object_url(&old);
        }
    });

    // Nạp sẵn thư viện OCR khi mở màn chụp (từ lần thứ hai đã có trong cache).
    ocr::warm();

    // Đọc chữ trong ảnh vừa chụp; ảnh mới hoặc rời trang thì bỏ kết quả của lượt cũ.
    let scan = move |blob: Blob| {
        scan_run.update_value(|n| *n += 1);
        let run = scan_run.get_value();
        ocr_lines.set(Vec::new());
        receipt_at.set(None);
        reading.set(true);
        // Ảnh mới: bỏ những gì OCR của ảnh cũ đã điền mà người dùng chưa đụng tới.
        if auto_amount.get_untracked() {
            amount.set(String::new());
            auto_amount.set(false);
        }
        if auto_note.get_value().is_some_and(|n| note.with_untracked(|cur| *cur == n)) {
            note.set(String::new());
        }
        if auto_items.get_value().is_some_and(|v| bought.with_untracked(|cur| *cur == v)) {
            bought.set(Vec::new());
        }
        spawn_local(async move {
            let text = ocr::read(&blob).await;
            if scan_run.try_get_value() != Some(run) {
                return;
            }
            reading.set(false);
            let Some(text) = text else { return };
            receipt_at.set(receipt::when(&text).and_then(|(y, m, d, hm)| {
                let now = time::now();
                let (h, min) = hm.unwrap_or((12, 0));
                let t = time::at_hm(y, m as i32 - 1, d as i32, h as i32, min as i32);
                // Chỉ tin ngày trong 60 ngày qua (OCR đọc nhầm thì thôi); hóa đơn hôm nay không in giờ → lúc lưu.
                let fresh = t <= now + 5 * 60_000 && t > now - 60 * 86_400_000;
                (fresh && !(hm.is_none() && t >= time::day_bounds(now).0)).then_some(t.min(now))
            }));
            let found = receipt::items(&text);
            // Không thấy dòng tổng thì cộng các món.
            let total = receipt::total(&text).or_else(|| Some(found.iter().map(|i| i.price).sum()));
            if amount.get_untracked().is_empty()
                && let Some(a) = total.filter(|&a| a > 0)
            {
                amount.set(money::group(a));
                auto_amount.set(true);
            }
            if note.with_untracked(String::is_empty) && !found.is_empty() {
                let names: Vec<&str> = found.iter().map(|i| i.name.as_str()).collect();
                let filled: String = names.join(", ").chars().take(MAX_NOTE).collect();
                auto_note.set_value(Some(filled.clone()));
                note.set(filled);
            }
            if bought.with_untracked(Vec::is_empty) {
                auto_items.set_value(Some(found.clone()));
                bought.set(found);
            }
            // Bỏ dòng rác (ảnh không có chữ thì OCR hay đọc ra vài ký tự lẻ).
            let lines = text.lines().map(str::trim).filter(|l| l.chars().filter(|c| c.is_alphanumeric()).count() >= 3);
            ocr_lines.set(lines.take(30).map(String::from).collect());
        });
    };

    let show_shot = move |blob: Option<Blob>| {
        match &blob {
            Some(b) => scan(b.clone()),
            None => receipt_at.set(None), // ảnh lỗi: không giữ ngày của hóa đơn trước
        }
        set_shot(blob);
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
        if saving.get_untracked() {
            return; // chạm hai lần liên tiếp không tạo hai khoản chi
        }
        let value = money::parse(&amount.get_untracked());
        if value == 0 {
            if let Some(el) = amount_input.get() {
                let _ = el.focus();
            }
            return;
        }
        let blob = shot.get_value();
        let now = time::now();
        let photo_id = blob.as_ref().map(|_| db::new_id());
        let e = Expense {
            id: db::new_id(),
            amount: value,
            category: category.get_untracked(),
            note: note.get_untracked().trim().to_string(),
            spent_at: receipt_at.get_untracked().unwrap_or(now),
            photo_id: photo_id.clone(),
            updated_at: now,
            deleted: false,
            items: bought.get_untracked().into_iter().filter(|i| !i.name.is_empty() || i.price > 0).collect(),
        };
        saving.set(true);
        spawn_local(async move {
            if let (Some(id), Some(b)) = (&photo_id, &blob) {
                let _ = db::save_photo(id, b).await;
            }
            if state.save(e.clone()).await.is_ok() {
                saved.set(Some(e));
                step.set(Step::Done);
            }
            saving.set(false);
        });
    };

    let reset = move |_| {
        scan_run.update_value(|n| *n += 1);
        reading.set(false);
        ocr_lines.set(Vec::new());
        bought.set(Vec::new());
        auto_amount.set(false);
        receipt_at.set(None);
        amount.set(String::new());
        note.set(String::new());
        set_shot(None);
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
                </div>

                <div class="viewfinder">
                    <video node_ref=video playsinline=true muted=true autoplay=true></video>
                    <div class="vf-empty">
                        <img class="bob" src="/img/capy.svg" alt="" width="120" height="114" />
                        <p>"Cho phép dùng camera để chụp nhé."<br />"Hoặc chọn ảnh có sẵn bên dưới."</p>
                    </div>
                    <span class="corner tl"></span><span class="corner tr"></span>
                    <span class="corner bl"></span><span class="corner br"></span>
                    <p class="hint">"Đưa món đồ hoặc hóa đơn vào khung nha"</p>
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
                    <figcaption>{move || {
                        let t = receipt_at.get().unwrap_or_else(time::now);
                        format!("{} · {}", time::relative_day(t), time::hhmm(t))
                    }}</figcaption>
                </figure>

                <Show when=move || reading.get()>
                    <p class="ocr-reading" role="status">
                        <img src="/img/capy.svg" alt="" width="28" height="27" />
                        "Capy đang đọc chữ trong ảnh"
                        <span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>
                    </p>
                </Show>

                <div class="amount toy">
                    <label for="amount">
                        "Số tiền"
                        <Show when=move || auto_amount.get()>
                            <span class="ocr-hint">" · lấy từ hóa đơn, kiểm tra lại nhé"</span>
                        </Show>
                    </label>
                    <div class="amount-row">
                        <input id="amount" node_ref=amount_input class="num" inputmode="numeric" autocomplete="off"
                            placeholder="0" prop:value=amount
                            on:input=move |ev| {
                                let v = money::parse(&event_target_value(&ev));
                                amount.set(if v == 0 { String::new() } else { money::group(v) });
                                auto_amount.set(false);
                            } />
                        <span class="num">"đ"</span>
                    </div>
                    <div class="quick">
                        {QUICK.iter().map(|&q| view! {
                            <button class="press" type="button"
                                on:click=move |_| amount.update(|a| *a = money::group((money::parse(a) + q).min(MAX_AMOUNT)))>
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

                <Show when=move || !bought.with(Vec::is_empty)>
                    <ItemsEditor items=bought />
                </Show>

                <Show when=move || !ocr_lines.with(Vec::is_empty)>
                    <details class="ocr toy">
                        <summary>"Chữ trong ảnh"<span>" · chạm dòng để ghi chú"</span></summary>
                        <ul>
                            {move || ocr_lines.get().into_iter().map(|line| {
                                let pick: String = line.chars().take(MAX_NOTE).collect();
                                view! { <li><button type="button" on:click=move |_| note.set(pick.clone())>{line}</button></li> }
                            }).collect_view()}
                        </ul>
                    </details>
                </Show>

                <button class="btn press" type="button" on:click=save disabled=saving>"Ghi vào sổ"</button>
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
                        // Khoản của ngày khác (theo hóa đơn): nói rõ ngày đã ghi thay vì số dư hôm nay.
                        if time::day_bounds(e.spent_at) != time::day_bounds(time::now()) {
                            format!("{} · ghi vào {}, {}", e.category.label(), time::relative_day(e.spent_at).to_lowercase(), time::hhmm(e.spent_at))
                        } else if left >= 0 {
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

fn event_target<T: JsCast>(ev: &leptos::ev::Event) -> T {
    ev.target().expect("event target").unchecked_into()
}
