use capy_core::sync::{MAX_CHANGES, PAGE_SIZE, SyncRequest, SyncResponse};
use capy_core::{Category, Expense};
use serde::Deserialize;
use worker::wasm_bindgen::JsValue;
use worker::{Request, Response, Result, RouteContext};

use crate::auth;

/// Ghi theo last-write-wins ngay trong SQL; mỗi dòng được ghi nhận một `seq` mới.
const UPSERT: &str = "
INSERT INTO expenses (user_id, id, amount, category, note, spent_at, photo_id, updated_at, deleted, items, seq)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
        (SELECT COALESCE(MAX(seq), 0) + 1 FROM expenses WHERE user_id = ?1))
ON CONFLICT (user_id, id) DO UPDATE SET
  amount = excluded.amount, category = excluded.category, note = excluded.note,
  spent_at = excluded.spent_at, photo_id = excluded.photo_id,
  updated_at = excluded.updated_at, deleted = excluded.deleted, items = excluded.items, seq = excluded.seq
WHERE excluded.updated_at > expenses.updated_at";

const PULL: &str = "
SELECT id, amount, category, note, spent_at, photo_id, updated_at, deleted, items, seq
FROM expenses WHERE user_id = ?1 AND seq > ?2 ORDER BY seq LIMIT ?3";

/// Dòng D1: số là f64 phía JS, `deleted` là 0/1.
#[derive(Deserialize)]
struct Row {
    id: String,
    amount: f64,
    category: Category,
    note: String,
    spent_at: f64,
    photo_id: Option<String>,
    updated_at: f64,
    deleted: f64,
    /// JSON `Vec<Item>`
    items: String,
    seq: f64,
}

pub async fn handle(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let user = match auth::user(&req, &ctx).await {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let Ok(body) = req.json::<SyncRequest>().await else {
        return Response::error("Dữ liệu không hợp lệ", 400);
    };
    if body.changes.len() > MAX_CHANGES {
        return Response::error("Quá nhiều thay đổi trong một lần", 413);
    }
    // Bỏ qua dòng hỏng thay vì từ chối cả gói: một dòng xấu không được chặn đồng bộ mãi mãi.
    let changes: Vec<&Expense> = body.changes.iter().filter(|e| e.is_valid()).collect();

    let db = ctx.d1("DB")?;

    if !changes.is_empty() {
        let stmts = changes
            .iter()
            .map(|e| db.prepare(UPSERT).bind(&upsert_args(&user, e)))
            .collect::<Result<Vec<_>>>()?;
        db.batch(stmts).await?; // batch chạy trong một transaction
    }

    let rows: Vec<Row> = db
        .prepare(PULL)
        .bind(&[user.as_str().into(), (body.since as f64).into(), (PAGE_SIZE as f64).into()])?
        .all()
        .await?
        .results()?;

    let cursor = rows.last().map_or(body.since, |r| r.seq as i64);
    let changes = rows.into_iter().map(Expense::from).collect();
    Response::from_json(&SyncResponse { cursor, changes })
}

fn upsert_args(user: &str, e: &Expense) -> [JsValue; 10] {
    [
        user.into(),
        e.id.as_str().into(),
        (e.amount as f64).into(),
        e.category.code().into(),
        e.note.as_str().into(),
        (e.spent_at as f64).into(),
        e.photo_id.as_deref().map_or(JsValue::NULL, JsValue::from),
        (e.updated_at as f64).into(),
        (u8::from(e.deleted) as f64).into(),
        serde_json::to_string(&e.items).unwrap_or_else(|_| "[]".into()).into(),
    ]
}

impl From<Row> for Expense {
    fn from(r: Row) -> Self {
        Expense {
            id: r.id,
            amount: r.amount as i64,
            category: r.category,
            note: r.note,
            spent_at: r.spent_at as i64,
            photo_id: r.photo_id,
            updated_at: r.updated_at as i64,
            deleted: r.deleted != 0.0,
            items: serde_json::from_str(&r.items).unwrap_or_default(),
        }
    }
}
