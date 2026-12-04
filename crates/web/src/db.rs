//! IndexedDB trên máy — nguồn dữ liệu chính, kể cả khi offline.
//!
//! - `expenses`: khoản chi (key = id)
//! - `photos`: ảnh đã nén dạng Blob (key = photo id)
//! - `outbox` / `photo_outbox`: id chờ đẩy lên server

use std::cell::RefCell;
use std::rc::Rc;

use capy_core::Expense;
use rexie::{ObjectStore, Rexie, TransactionMode};
use serde::Serialize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Blob;

const EXPENSES: &str = "expenses";
const PHOTOS: &str = "photos";
const OUTBOX: &str = "outbox";
const PHOTO_OUTBOX: &str = "photo_outbox";

pub type Res<T> = Result<T, String>;

thread_local! {
    static DB: RefCell<Option<Rc<Rexie>>> = const { RefCell::new(None) };
}

async fn db() -> Res<Rc<Rexie>> {
    if let Some(db) = DB.with(|d| d.borrow().clone()) {
        return Ok(db);
    }
    let db = Rexie::builder("capy")
        .version(1)
        .add_object_store(ObjectStore::new(EXPENSES).key_path("id"))
        .add_object_store(ObjectStore::new(PHOTOS))
        .add_object_store(ObjectStore::new(OUTBOX))
        .add_object_store(ObjectStore::new(PHOTO_OUTBOX))
        .build()
        .await
        .map_err(err)?;
    let db = Rc::new(db);
    DB.with(|d| *d.borrow_mut() = Some(db.clone()));
    Ok(db)
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn to_js(e: &Expense) -> Res<JsValue> {
    e.serialize(&serde_wasm_bindgen::Serializer::json_compatible()).map_err(err)
}

pub async fn all_expenses() -> Res<Vec<Expense>> {
    let db = db().await?;
    let tx = db.transaction(&[EXPENSES], TransactionMode::ReadOnly).map_err(err)?;
    let rows = tx.store(EXPENSES).map_err(err)?.get_all(None, None).await.map_err(err)?;
    Ok(rows.into_iter().filter_map(|v| serde_wasm_bindgen::from_value(v).ok()).collect())
}

pub async fn expense(id: &str) -> Res<Option<Expense>> {
    let db = db().await?;
    let tx = db.transaction(&[EXPENSES], TransactionMode::ReadOnly).map_err(err)?;
    let row = tx.store(EXPENSES).map_err(err)?.get(id.into()).await.map_err(err)?;
    Ok(row.and_then(|v| serde_wasm_bindgen::from_value(v).ok()))
}

/// Lưu khoản chi; `pending = true` khi do người dùng sửa (cần đẩy lên server).
pub async fn save_expense(e: &Expense, pending: bool) -> Res<()> {
    let db = db().await?;
    let tx = db.transaction(&[EXPENSES, OUTBOX], TransactionMode::ReadWrite).map_err(err)?;
    tx.store(EXPENSES).map_err(err)?.put(&to_js(e)?, None).await.map_err(err)?;
    if pending {
        let id: JsValue = e.id.as_str().into();
        tx.store(OUTBOX).map_err(err)?.put(&id, Some(&id)).await.map_err(err)?;
    }
    tx.done().await.map_err(err)?;
    Ok(())
}

/// Server đã nhận `sent`: bỏ khỏi hàng chờ, trừ khi người dùng vừa sửa tiếp.
/// Đọc và xóa trong cùng một transaction để một lần lưu không chen vào giữa.
pub async fn ack_sent(sent: &Expense) -> Res<()> {
    let db = db().await?;
    let tx = db.transaction(&[EXPENSES, OUTBOX], TransactionMode::ReadWrite).map_err(err)?;
    let key: JsValue = sent.id.as_str().into();
    let cur = tx.store(EXPENSES).map_err(err)?.get(key.clone()).await.map_err(err)?;
    let cur: Option<Expense> = cur.and_then(|v| serde_wasm_bindgen::from_value(v).ok());
    if cur.is_none_or(|c| c.updated_at == sent.updated_at) {
        tx.store(OUTBOX).map_err(err)?.delete(key).await.map_err(err)?;
    }
    tx.done().await.map_err(err)?;
    Ok(())
}

/// Nhận bản từ máy khác nếu không cũ hơn bản trên máy (một transaction). Trả về `true` nếu đã ghi.
pub async fn merge_incoming(e: &Expense) -> Res<bool> {
    let db = db().await?;
    let tx = db.transaction(&[EXPENSES], TransactionMode::ReadWrite).map_err(err)?;
    let store = tx.store(EXPENSES).map_err(err)?;
    let local = store.get(e.id.as_str().into()).await.map_err(err)?;
    let local: Option<Expense> = local.and_then(|v| serde_wasm_bindgen::from_value(v).ok());
    let apply = local.is_none_or(|l| !l.newer_than(e));
    if apply {
        store.put(&to_js(e)?, None).await.map_err(err)?;
    }
    tx.done().await.map_err(err)?;
    Ok(apply)
}

/// Id mới cho khoản chi / ảnh: UUID v4 từ `crypto.randomUUID()` (cần HTTPS hoặc localhost).
pub fn new_id() -> String {
    leptos::prelude::window().crypto().expect("crypto").random_uuid()
}

pub async fn save_photo(id: &str, blob: &Blob) -> Res<()> {
    let db = db().await?;
    let tx = db.transaction(&[PHOTOS, PHOTO_OUTBOX], TransactionMode::ReadWrite).map_err(err)?;
    let key: JsValue = id.into();
    tx.store(PHOTOS).map_err(err)?.put(blob, Some(&key)).await.map_err(err)?;
    tx.store(PHOTO_OUTBOX).map_err(err)?.put(&key, Some(&key)).await.map_err(err)?;
    tx.done().await.map_err(err)?;
    Ok(())
}

/// Ảnh tải từ server: lưu vào máy nhưng không tải lên lại.
pub async fn cache_photo(id: &str, blob: &Blob) -> Res<()> {
    let db = db().await?;
    let tx = db.transaction(&[PHOTOS], TransactionMode::ReadWrite).map_err(err)?;
    tx.store(PHOTOS).map_err(err)?.put(blob, Some(&id.into())).await.map_err(err)?;
    tx.done().await.map_err(err)?;
    Ok(())
}

pub async fn photo(id: &str) -> Res<Option<Blob>> {
    let db = db().await?;
    let tx = db.transaction(&[PHOTOS], TransactionMode::ReadOnly).map_err(err)?;
    let row = tx.store(PHOTOS).map_err(err)?.get(id.into()).await.map_err(err)?;
    Ok(row.and_then(|v| v.dyn_into().ok()))
}

async fn ids(store: &str) -> Res<Vec<String>> {
    let db = db().await?;
    let tx = db.transaction(&[store], TransactionMode::ReadOnly).map_err(err)?;
    let keys = tx.store(store).map_err(err)?.get_all_keys(None, None).await.map_err(err)?;
    Ok(keys.into_iter().filter_map(|k| k.as_string()).collect())
}

async fn remove(store: &str, id: &str) -> Res<()> {
    let db = db().await?;
    let tx = db.transaction(&[store], TransactionMode::ReadWrite).map_err(err)?;
    tx.store(store).map_err(err)?.delete(id.into()).await.map_err(err)?;
    tx.done().await.map_err(err)?;
    Ok(())
}

pub async fn outbox() -> Res<Vec<String>> {
    ids(OUTBOX).await
}

pub async fn outbox_done(id: &str) -> Res<()> {
    remove(OUTBOX, id).await
}

pub async fn photo_outbox() -> Res<Vec<String>> {
    ids(PHOTO_OUTBOX).await
}

pub async fn photo_outbox_done(id: &str) -> Res<()> {
    remove(PHOTO_OUTBOX, id).await
}

/// Đăng xuất: xóa mọi dữ liệu của tài khoản trên máy này.
pub async fn wipe() -> Res<()> {
    let stores = [EXPENSES, PHOTOS, OUTBOX, PHOTO_OUTBOX];
    let db = db().await?;
    let tx = db.transaction(&stores, TransactionMode::ReadWrite).map_err(err)?;
    for store in stores {
        tx.store(store).map_err(err)?.clear().await.map_err(err)?;
    }
    tx.done().await.map_err(err)?;
    Ok(())
}
