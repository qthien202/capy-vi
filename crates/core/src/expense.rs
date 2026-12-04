use serde::{Deserialize, Serialize};

use crate::{Category, id};

/// Số tiền tối đa một khoản chi (1.000 tỷ) — app và server dùng chung một giới hạn.
pub const MAX_AMOUNT: i64 = 1_000_000_000_000;
/// Ghi chú dài tối đa (ký tự).
pub const MAX_NOTE: usize = 500;
/// Số món tối đa trên một khoản chi, và độ dài tên món.
pub const MAX_ITEMS: usize = 50;
pub const MAX_ITEM_NAME: usize = 120;

/// Một món đã mua (thường đọc từ hóa đơn). `price` là thành tiền của dòng, đã nhân số lượng.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub qty: u32,
    pub price: i64,
}

impl Item {
    pub fn is_valid(&self) -> bool {
        self.name.chars().count() <= MAX_ITEM_NAME && (1..=9999).contains(&self.qty) && (0..=MAX_AMOUNT).contains(&self.price)
    }
}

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
    /// Id ảnh trên server (KV) / IndexedDB, nếu có chụp.
    #[serde(default)]
    pub photo_id: Option<String>,
    /// Lần sửa cuối ở client — dùng cho last-write-wins.
    pub updated_at: i64,
    /// Xóa mềm để việc xóa cũng đồng bộ được sang máy khác.
    #[serde(default)]
    pub deleted: bool,
    /// Các món đã mua; khoản chi cũ / nhập tay thì rỗng.
    #[serde(default)]
    pub items: Vec<Item>,
}

impl Expense {
    /// Bản ghi nào thắng khi hai máy cùng sửa: mới hơn thắng, hòa thì giữ bản cũ.
    pub fn newer_than(&self, other: &Expense) -> bool {
        self.updated_at > other.updated_at
    }

    /// Server chỉ nhận bản ghi hợp lệ; app kiểm tra trước khi lưu để không kẹt hàng chờ.
    pub fn is_valid(&self) -> bool {
        id::is_valid(&self.id)
            && self.photo_id.as_deref().is_none_or(id::is_valid)
            && (0..=MAX_AMOUNT).contains(&self.amount)
            && self.note.chars().count() <= MAX_NOTE
            && self.items.len() <= MAX_ITEMS
            && self.items.iter().all(Item::is_valid)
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
            items: vec![],
        }
    }

    #[test]
    fn total_skips_deleted() {
        assert_eq!(total(&[e(25_000, 1, false), e(41_000, 1, true), e(29_000, 1, false)]), 54_000);
    }

    #[test]
    fn validity() {
        let ok = Expense { id: "0b7e3c1a-2f4d-4c6e-9a8b-1c2d3e4f5a6b".into(), ..e(MAX_AMOUNT, 1, false) };
        assert!(ok.is_valid());
        assert!(!Expense { amount: MAX_AMOUNT + 1, ..ok.clone() }.is_valid());
        assert!(!Expense { amount: -1, ..ok.clone() }.is_valid());
        assert!(!Expense { note: "a".repeat(MAX_NOTE + 1), ..ok.clone() }.is_valid());
        let item = Item { name: "Trà sữa".into(), qty: 1, price: 45_000 };
        assert!(Expense { items: vec![item.clone(); MAX_ITEMS], ..ok.clone() }.is_valid());
        assert!(!Expense { items: vec![item.clone(); MAX_ITEMS + 1], ..ok.clone() }.is_valid());
        assert!(!Expense { items: vec![Item { qty: 0, ..item.clone() }], ..ok.clone() }.is_valid());
        assert!(!Expense { items: vec![Item { price: -1, ..item }], ..ok.clone() }.is_valid());
        assert!(!e(1, 1, false).is_valid()); // id không phải UUID
    }

    #[test]
    fn last_write_wins() {
        assert!(e(1, 2, false).newer_than(&e(1, 1, false)));
        assert!(!e(1, 1, false).newer_than(&e(1, 1, false)));
    }
}
