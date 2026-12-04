//! Khóa dữ liệu đã bọc bằng passkey. Server chỉ cất giữ; không có passkey thì không mở được.

use capy_core::sync::{KeySlot, Keys, MAX_KEY_SLOTS};
use worker::{Request, Response, Result, RouteContext};

use crate::auth;

pub async fn list(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let user = match auth::user(&req, &ctx).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let slots: Vec<KeySlot> = ctx
        .d1("DB")?
        .prepare("SELECT credential, wrapped FROM key_slots WHERE user_id = ?1")
        .bind(&[user.as_str().into()])?
        .all()
        .await?
        .results()?;
    Response::from_json(&Keys { user, slots })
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
    // Giữ nguyên khóa đã có (không cho ghi đè); tối đa MAX_KEY_SLOTS passkey mỗi người.
    let added = ctx
        .d1("DB")?
        .prepare(
            "INSERT OR IGNORE INTO key_slots (user_id, credential, wrapped)
             SELECT ?1, ?2, ?3 WHERE (SELECT COUNT(*) FROM key_slots WHERE user_id = ?1) < ?4",
        )
        .bind(&[user.as_str().into(), slot.credential.into(), slot.wrapped.into(), (MAX_KEY_SLOTS as f64).into()])?
        .run()
        .await?;
    match added.meta()?.and_then(|m| m.changes) {
        Some(0) => Response::error("Đã đủ số passkey hoặc passkey đã có", 409),
        _ => Ok(Response::empty()?.with_status(204)),
    }
}
