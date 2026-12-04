use capy_core::id;
use capy_core::sync::MAX_PHOTO_BYTES;
use worker::{Headers, HttpMetadata, Request, Response, Result, RouteContext};

use crate::auth;

/// Khóa R2 tách theo người dùng: `<email>/<uuid>.jpg`. Id đã được kiểm tra là UUID.
fn key(user: &str, ctx: &RouteContext<()>) -> std::result::Result<String, Result<Response>> {
    match ctx.param("id") {
        Some(photo) if id::is_valid(photo) => Ok(format!("{user}/{photo}.jpg")),
        _ => Err(Response::error("Id ảnh không hợp lệ", 400)),
    }
}

pub async fn put(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let key = match auth::user(&req, &ctx).await.and_then(|u| key(&u, &ctx)) {
        Ok(k) => k,
        Err(resp) => return resp,
    };
    let bytes = req.bytes().await?;
    if bytes.len() > MAX_PHOTO_BYTES {
        return Response::error("Ảnh quá lớn — hãy nén trước khi tải lên", 413);
    }
    if !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Response::error("Chỉ nhận ảnh JPEG", 415);
    }

    let meta = HttpMetadata { content_type: Some("image/jpeg".into()), ..Default::default() };
    ctx.bucket("PHOTOS")?.put(key, bytes).http_metadata(meta).execute().await?;
    Ok(Response::empty()?.with_status(204))
}

pub async fn get(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let key = match auth::user(&req, &ctx).await.and_then(|u| key(&u, &ctx)) {
        Ok(k) => k,
        Err(resp) => return resp,
    };
    let Some(obj) = ctx.bucket("PHOTOS")?.get(key).execute().await? else {
        return Response::error("Không tìm thấy ảnh", 404);
    };
    let Some(body) = obj.body() else {
        return Response::error("Không tìm thấy ảnh", 404);
    };

    let headers = Headers::new();
    headers.set("Content-Type", "image/jpeg")?;
    // Ảnh không bao giờ đổi nội dung (id mới cho mỗi ảnh) → cache vĩnh viễn trên máy.
    headers.set("Cache-Control", "private, max-age=31536000, immutable")?;
    Ok(Response::from_bytes(body.bytes().await?)?.with_headers(headers))
}
