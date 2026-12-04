use capy_core::sync::{MAX_CHANGES, PAGE_SIZE, Record, SyncRequest, SyncResponse};
use serde::Deserialize;
use worker::{Request, Response, Result, RouteContext};

use crate::auth;

/// Ghi theo last-write-wins ngay trong SQL; mỗi dòng được ghi nhận một `seq` mới.
const UPSERT: &str = "
INSERT INTO records (user_id, id, updated_at, data, seq)
VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(seq), 0) + 1 FROM records WHERE user_id = ?1))
ON CONFLICT (user_id, id) DO UPDATE SET
  updated_at = excluded.updated_at, data = excluded.data, seq = excluded.seq
WHERE excluded.updated_at > records.updated_at";

const PULL: &str = "SELECT id, updated_at, data, seq FROM records WHERE user_id = ?1 AND seq > ?2 ORDER BY seq LIMIT ?3";

/// Dòng D1: số là f64 phía JS.
#[derive(Deserialize)]
struct Row {
    id: String,
    updated_at: f64,
    data: String,
    seq: f64,
}

pub async fn handle(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let user = match auth::user_limited(&req, &ctx, "SYNC_LIMIT").await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let Ok(body) = req.json::<SyncRequest>().await else {
        return Response::error("Dữ liệu không hợp lệ", 400);
    };
    if body.changes.len() > MAX_CHANGES {
        return Response::error("Quá nhiều thay đổi trong một lần", 413);
    }
    let db = ctx.d1("DB")?;

    // D1 free: 5 triệu dòng đọc/ngày cho mọi người. Hết lượt tải về hôm nay → 403 trước khi đọc / ghi gì
    // (máy giữ hàng chờ và cursor, tiếp tục ngày mai). Có thể vượt tối đa một trang.
    let pull_key = format!("pull:{user}");
    if auth::quota_used(&db, &pull_key).await? >= auth::var_u32(&ctx, "PULL_ROWS_PER_DAY", 10_000) {
        return Response::error("Hôm nay đã tải về đủ dữ liệu, phần còn lại tải vào ngày mai", 403);
    }

    // Bỏ qua dòng hỏng thay vì từ chối cả gói: một dòng xấu không được chặn đồng bộ mãi mãi.
    let stmts = body
        .changes
        .iter()
        .filter(|r| r.is_valid())
        .map(|r| {
            db.prepare(UPSERT).bind(&[
                user.as_str().into(),
                r.id.as_str().into(),
                (r.updated_at as f64).into(),
                r.data.as_str().into(),
            ])
        })
        .collect::<Result<Vec<_>>>()?;
    if !stmts.is_empty() {
        // D1 free: 100.000 dòng ghi/ngày cho mọi người (mỗi khoản ≈ 3 dòng: bảng + 2 chỉ mục).
        let max = auth::var_u32(&ctx, "RECORDS_PER_DAY", 100);
        if !auth::take_quota(&db, &format!("records:{user}"), max, stmts.len() as u32).await? {
            return Response::error("Hôm nay đã gửi đủ thay đổi, phần còn lại gửi vào ngày mai", 403);
        }
        db.batch(stmts).await?; // batch chạy trong một transaction
    }

    let rows: Vec<Row> = db
        .prepare(PULL)
        .bind(&[user.as_str().into(), (body.since as f64).into(), (PAGE_SIZE as f64).into()])?
        .all()
        .await?
        .results()?;

    // Ghi nhận số dòng đã tải về (tối thiểu 100 mỗi lần có dữ liệu, để chính bộ đếm ít tốn lượt ghi).
    if !rows.is_empty() {
        auth::take_quota(&db, &pull_key, u32::MAX, rows.len().max(100) as u32).await?;
    }
    let cursor = rows.last().map_or(body.since, |r| r.seq as i64);
    let changes = rows.into_iter().map(|r| Record { id: r.id, updated_at: r.updated_at as i64, data: r.data }).collect();
    Response::from_json(&SyncResponse { cursor, changes })
}
