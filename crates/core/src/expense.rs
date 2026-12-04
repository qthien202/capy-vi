use serde::{Deserialize, Serialize};

use crate::Category;

/// Một khoản chi. Thời gian là Unix milliseconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expense {
    /// UUID v4 do client tạo — cho phép tạo offline không cần server.
    pub id: String,
    /// Số tiền VND (nguyên, không có xu).
    pub amount: i64,
    pub category: Category,
    #[serde(default)]
    pub note: String,
    pub spent_at: i64,
    /// Id ảnh trong R2 / IndexedDB, nếu có chụp.
    #[serde(default)]
    pub photo_id: Option<String>,
    /// Lần sửa cuối ở client — dùng cho last-write-wins.
    pub updated_at: i64,
    /// Xóa mềm để việc xóa cũng đồng bộ được sang máy khác.
    #[serde(default)]
    pub deleted: bool,
}

impl Expense {
    /// Bản ghi nào thắng khi hai máy cùng sửa: mới hơn thắng, hòa thì giữ bản cũ.
    pub fn newer_than(&self, other: &Expense) -> bool {
        self.updated_at > other.updated_at
    }
}

/// Tổng tiền các khoản chưa bị xóa.
pub fn total<'a>(items: impl IntoIterator<Item = &'a Expense>) -> i64 {
    items.into_iter().filter(|e| !e.deleted).map(|e| e.amount).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(amount: i64, updated_at: i64, deleted: bool) -> Expense {
        Expense {
            id: "x".into(),
            amount,
            category: Category::Food,
            note: String::new(),
            spent_at: 0,
            photo_id: None,
            updated_at,
            deleted,
        }
    }

    #[test]
    fn total_skips_deleted() {
        assert_eq!(total(&[e(25_000, 1, false), e(41_000, 1, true), e(29_000, 1, false)]), 54_000);
    }

    #[test]
    fn last_write_wins() {
        assert!(e(1, 2, false).newer_than(&e(1, 1, false)));
        assert!(!e(1, 1, false).newer_than(&e(1, 1, false)));
    }
}
