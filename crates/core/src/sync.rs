//! Giao thức đồng bộ, mã hóa đầu-cuối: server chỉ thấy id, thời điểm sửa và bản mã.
//!
//! `POST /api/sync`: client gửi các bản ghi đã sửa kèm con trỏ `since`; server ghi theo
//! last-write-wins (`updated_at`) rồi trả mọi bản ghi có `seq > since`.
//! `GET/POST /api/keys`: khóa dữ liệu đã bọc bằng passkey của người dùng (server không mở được).

use serde::{Deserialize, Serialize};

use crate::id;

/// Một khoản chi đã mã hóa. `data` = base64(iv ‖ AES-GCM(JSON khoản chi)), gắn với `id` qua AAD.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub updated_at: i64,
    pub data: String,
}

impl Record {
    pub fn is_valid(&self) -> bool {
        id::is_valid(&self.id) && self.updated_at > 0 && !self.data.is_empty() && self.data.len() <= MAX_RECORD_DATA
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncRequest {
    pub since: i64,
    pub changes: Vec<Record>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncResponse {
    /// Con trỏ mới — client lưu lại làm `since` cho lần sau.
    pub cursor: i64,
    pub changes: Vec<Record>,
}

/// Khóa dữ liệu bọc bằng một passkey: `credential` = base64 id passkey, `wrapped` = base64 khóa đã bọc.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KeySlot {
    pub credential: String,
    pub wrapped: String,
}

impl KeySlot {
    pub fn is_valid(&self) -> bool {
        let ok = |s: &str, max| !s.is_empty() && s.len() <= max;
        ok(&self.credential, 512) && ok(&self.wrapped, 256)
    }
}

/// `GET /api/keys`: email đăng nhập (đặt tên passkey) và các khóa đã bọc.
#[derive(Debug, Serialize, Deserialize)]
pub struct Keys {
    pub user: String,
    /// Tên đăng nhập (để máy chưa có khóa biết đang giữ phiên của ai).
    #[serde(default)]
    pub name: Option<String>,
    pub slots: Vec<KeySlot>,
}

/// Giới hạn một lần gửi để vừa giới hạn batch của D1.
pub const MAX_CHANGES: usize = 50;

/// Số dòng tối đa server trả mỗi lần; nhận đủ số này thì client gọi tiếp.
pub const PAGE_SIZE: usize = 500;

/// Bản mã một khoản chi (tối đa 50 món) vẫn nhỏ hơn nhiều mức này.
pub const MAX_RECORD_DATA: usize = 64 * 1024;

/// Ảnh sau khi nén ở client khoảng 200 KB (cộng 28 byte mã hóa); quá mức này coi như chưa nén.
pub const MAX_PHOTO_BYTES: usize = 512 * 1024;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_records_and_slots() {
        let r = |id: &str, data: &str| Record { id: id.into(), updated_at: 1, data: data.into() };
        assert!(r("8b3c6f2e-1d4a-4c5b-9e7f-0a1b2c3d4e5f", "abc").is_valid());
        assert!(!r("x", "abc").is_valid());
        assert!(!r("8b3c6f2e-1d4a-4c5b-9e7f-0a1b2c3d4e5f", "").is_valid());
        assert!(!r("8b3c6f2e-1d4a-4c5b-9e7f-0a1b2c3d4e5f", &"a".repeat(MAX_RECORD_DATA + 1)).is_valid());
        assert!(KeySlot { credential: "Y3JlZA==".into(), wrapped: "d3JhcA==".into() }.is_valid());
        assert!(!KeySlot { credential: String::new(), wrapped: "d3JhcA==".into() }.is_valid());
    }
}
