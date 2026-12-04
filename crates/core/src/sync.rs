//! Giao thức đồng bộ một endpoint: `POST /api/sync`.
//!
//! Client gửi các khoản đã sửa từ lần sync trước kèm con trỏ `since`;
//! server ghi theo last-write-wins rồi trả mọi bản ghi có `synced_at > since`.
//! Con trỏ dùng đồng hồ server nên không lệch giữa các máy.

use serde::{Deserialize, Serialize};

use crate::Expense;

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncRequest {
    pub since: i64,
    pub changes: Vec<Expense>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncResponse {
    /// Con trỏ mới — client lưu lại làm `since` cho lần sau.
    pub cursor: i64,
    pub changes: Vec<Expense>,
}

/// Giới hạn một lần gửi để vừa giới hạn batch của D1.
pub const MAX_CHANGES: usize = 200;

/// Số dòng tối đa server trả mỗi lần; nhận đủ số này thì client gọi tiếp.
pub const PAGE_SIZE: usize = 500;

/// Ảnh sau khi nén ở client khoảng 200 KB; quá mức này coi như chưa nén.
pub const MAX_PHOTO_BYTES: usize = 1024 * 1024;
