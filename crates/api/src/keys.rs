//! Khóa dữ liệu đã bọc bằng passkey. Server chỉ cất giữ; không có passkey thì không mở được.

use capy_core::sync::{KeySlot, Keys};
use worker::{Request, Response, Result, RouteContext};

use crate::auth;

pub async fn list(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let user = match auth::user(&req, &ctx).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let db = ctx.d1("DB")?;
    let slots: Vec<KeySlot> = db
        .prepare("SELECT credential, wrapped FROM key_slots WHERE user_id = ?1")
        .bind(&[user.as_str().into()])?
        .all()
        .await?
        .results()?;
    let name = db
        .prepare("SELECT name FROM users WHERE id = ?1")
        .bind(&[user.as_str().into()])?
        .first::<String>(Some("name"))
        .await
        .ok()
        .flatten();
    Response::from_json(&Keys { user, name, slots })
}

pub async fn add(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let user = match auth::user(&req, &ctx).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let Ok(slot) = req.json::<KeySlot>().await else {
        return Response::error("Dữ liệu không hợp lệ", 400);
    };
    if !slot.is_valid() {
        return Response::error("Khóa không hợp lệ", 400);
    }
    // Chỉ nhận khóa đầu tiên của mỗi người (một câu SQL, không chạy đua): hai máy cùng tạo khóa
    // thì máy sau nhận 409 và mở bằng khóa đã có, dữ liệu không bị tách làm hai khóa.
    // ponytail: thêm passkey thứ hai (vd. Android + iPhone) cần bọc lại khóa cũ; làm khi có nhu cầu.
    let added = ctx
        .d1("DB")?
        .prepare(
            "INSERT INTO key_slots (user_id, credential, wrapped)
             SELECT ?1, ?2, ?3 WHERE NOT EXISTS (SELECT 1 FROM key_slots WHERE user_id = ?1)",
        )
        .bind(&[user.as_str().into(), slot.credential.into(), slot.wrapped.into()])?
        .run()
        .await?;
    match added.meta()?.and_then(|m| m.changes) {
        Some(0) => Response::error("Đã có khóa mã hóa", 409),
        _ => Ok(Response::empty()?.with_status(204)),
    }
}
