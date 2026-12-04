use capy_core::id;
use capy_core::sync::MAX_PHOTO_BYTES;
use worker::{Cache, Headers, Request, Response, Result, RouteContext};

use crate::auth;

/// Khóa KV tách theo người dùng: `<id tài khoản>/<uuid>.jpg`. Id đã được kiểm tra là UUID.
/// Nội dung là ảnh JPEG đã mã hóa ở client: server không đọc được, chỉ giới hạn kích thước.
fn key(user: &str, ctx: &RouteContext<()>) -> std::result::Result<String, Result<Response>> {
    match ctx.param("id") {
        Some(photo) if id::is_valid(photo) => Ok(format!("{user}/{photo}.jpg")),
        _ => Err(Response::error("Id ảnh không hợp lệ", 400)),
    }
}

pub async fn put(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let (user, key) = match auth::user(&req, &ctx).await.and_then(|u| key(&u, &ctx).map(|k| (u, k))) {
        Ok(k) => k,
        Err(resp) => return resp,
    };
    let bytes = req.bytes().await?;
    if bytes.len() > MAX_PHOTO_BYTES {
        return Response::error("Ảnh quá lớn — hãy nén trước khi tải lên", 413);
    }
    // KV free chỉ có 1.000 lượt ghi/ngày và 1 GB cho mọi người: chia phần, không ai dùng hết một mình.
    // 403 = hết hạn mức (ảnh ở lại máy, gửi sau); 429 = gọi quá nhanh.
    let db = ctx.d1("DB")?;
    if !auth::take_quota(&db, &format!("photo:{user}"), auth::var_u32(&ctx, "PHOTOS_PER_DAY", 30), 1).await?
        || !auth::take_lifetime(&db, &format!("photos:{user}"), auth::var_u32(&ctx, "PHOTOS_TOTAL", 1000), 1).await?
        || !auth::take_quota(&db, "photo:*", auth::var_u32(&ctx, "PHOTOS_ALL_PER_DAY", 900), 1).await?
    {
        return Response::error("Đã tải đủ ảnh cho phép, ảnh còn lại vẫn ở trên máy", 403);
    }

    // ponytail: Workers KV (free 1 GB, 1.000 lần ghi/ngày, không cần thẻ) thay R2; ảnh không đổi
    // sau khi ghi nên KV hợp. Chuyển sang R2 nếu vượt 1 GB.
    ctx.kv("PHOTOS")?.put_bytes(&key, &bytes)?.execute().await?;
    Ok(Response::empty()?.with_status(204))
}

/// Ảnh không bao giờ đổi (id mới cho mỗi ảnh) → giữ trong cache của Cloudflare: tải lại cùng ảnh
/// không tốn lượt đọc KV (free 100.000/ngày cho mọi người). Kiểm đăng nhập trước, khóa cache gồm cả
/// id tài khoản nên không ai lấy được ảnh của người khác.
pub async fn get(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let key = match auth::user_limited(&req, &ctx, "READ_LIMIT").await.and_then(|u| key(&u, &ctx)) {
        Ok(k) => k,
        Err(resp) => return resp,
    };
    let cache = Cache::default();
    let cache_key = format!("https://photos.capy-vi.internal/{key}");
    let (bytes, hit) = match cache.get(&cache_key, false).await? {
        Some(mut cached) => (cached.bytes().await?, true),
        None => {
            let Some(bytes) = ctx.kv("PHOTOS")?.get(&key).bytes().await? else {
                return Response::error("Không tìm thấy ảnh", 404);
            };
            let headers = Headers::new();
            headers.set("Cache-Control", "public, max-age=31536000, immutable")?;
            let _ = cache.put(&cache_key, Response::from_bytes(bytes.clone())?.with_headers(headers)).await;
            (bytes, false)
        }
    };

    let headers = Headers::new();
    headers.set("Content-Type", "application/octet-stream")?;
    headers.set("X-Capy-Cache", if hit { "hit" } else { "miss" })?;
    // Trên máy cũng cache vĩnh viễn, riêng tư (không qua proxy dùng chung).
    headers.set("Cache-Control", "private, max-age=31536000, immutable")?;
    Ok(Response::from_bytes(bytes)?.with_headers(headers))
}
