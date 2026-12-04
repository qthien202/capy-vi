//! Camera (getUserMedia) và nén ảnh trước khi lưu/tải lên.
//!
//! Mọi ảnh — chụp hay chọn từ thư viện (HEIC gốc 2–5 MB) — đều được vẽ lại lên canvas,
//! thu nhỏ cạnh dài ≤ 1280px và xuất JPEG ≈ 150–250 KB.

use capy_core::sync::MAX_PHOTO_BYTES;
use js_sys::{Object, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, CanvasRenderingContext2d, File, HtmlCanvasElement, HtmlVideoElement, ImageBitmap, MediaStream,
    MediaStreamConstraints, MediaStreamTrack,
};

const MAX_SIDE: f64 = 1280.0;
/// Thử lần lượt; gần như luôn dừng ở mức đầu.
const QUALITIES: [f64; 3] = [0.75, 0.55, 0.35];

type Res<T> = Result<T, JsValue>;

pub async fn start(video: &HtmlVideoElement, front: bool) -> Res<MediaStream> {
    let devices = web_sys::window().ok_or("no window")?.navigator().media_devices()?;
    let video_opts = Object::new();
    Reflect::set(&video_opts, &"facingMode".into(), &(if front { "user" } else { "environment" }).into())?;
    let constraints = MediaStreamConstraints::new();
    constraints.set_video(&video_opts);
    constraints.set_audio(&false.into());

    let stream: MediaStream = JsFuture::from(devices.get_user_media_with_constraints(&constraints)?)
        .await?
        .dyn_into()?;
    video.set_src_object(Some(&stream));
    let _ = video.play();
    Ok(stream)
}

pub fn stop(stream: &MediaStream) {
    for track in stream.get_tracks() {
        if let Ok(t) = track.dyn_into::<MediaStreamTrack>() {
            t.stop();
        }
    }
}

/// Chụp khung hình hiện tại của video.
pub async fn snap(video: &HtmlVideoElement) -> Res<Blob> {
    compress(video.video_width(), video.video_height(), |ctx, w, h| {
        ctx.draw_image_with_html_video_element_and_dw_and_dh(video, 0.0, 0.0, w, h)
    })
    .await
}

/// Ảnh chọn từ thư viện.
pub async fn from_file(file: &File) -> Res<Blob> {
    let window = web_sys::window().ok_or("no window")?;
    let bmp: ImageBitmap = JsFuture::from(window.create_image_bitmap_with_blob(file)?).await?.dyn_into()?;
    compress(bmp.width(), bmp.height(), |ctx, w, h| {
        ctx.draw_image_with_image_bitmap_and_dw_and_dh(&bmp, 0.0, 0.0, w, h)
    })
    .await
}

async fn compress(
    width: u32,
    height: u32,
    draw: impl FnOnce(&CanvasRenderingContext2d, f64, f64) -> Res<()>,
) -> Res<Blob> {
    if width == 0 || height == 0 {
        return Err("ảnh rỗng".into());
    }
    let scale = (MAX_SIDE / width.max(height) as f64).min(1.0);
    let (w, h) = ((width as f64 * scale).round(), (height as f64 * scale).round());

    let doc = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
    let canvas: HtmlCanvasElement = doc.create_element("canvas")?.dyn_into()?;
    canvas.set_width(w as u32);
    canvas.set_height(h as u32);
    let ctx: CanvasRenderingContext2d = canvas.get_context("2d")?.ok_or("no 2d")?.dyn_into()?;
    draw(&ctx, w, h)?;

    let mut blob = to_jpeg(&canvas, QUALITIES[0]).await?;
    for q in &QUALITIES[1..] {
        if (blob.size() as usize) <= MAX_PHOTO_BYTES {
            break;
        }
        blob = to_jpeg(&canvas, *q).await?;
    }
    Ok(blob)
}

async fn to_jpeg(canvas: &HtmlCanvasElement, quality: f64) -> Res<Blob> {
    let promise = Promise::new(&mut |resolve, reject| {
        if let Err(e) = canvas.to_blob_with_type_and_encoder_options(&resolve, "image/jpeg", &quality.into()) {
            let _ = reject.call1(&JsValue::NULL, &e);
        }
    });
    JsFuture::from(promise).await?.dyn_into()
}
