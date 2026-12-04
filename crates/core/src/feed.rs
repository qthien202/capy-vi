//! Bộ lọc của Feed: thời gian (app tính mốc theo giờ máy), danh mục, khoảng tiền.

use crate::{Category, Expense};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Amount {
    #[default]
    Any,
    Under50k,
    From50kTo200k,
    Over200k,
}

impl Amount {
    pub const ALL: [Amount; 4] = [Amount::Any, Amount::Under50k, Amount::From50kTo200k, Amount::Over200k];

    pub fn label(self) -> &'static str {
        match self {
            Amount::Any => "Mọi mức",
            Amount::Under50k => "Dưới 50k",
            Amount::From50kTo200k => "50k – 200k",
            Amount::Over200k => "Trên 200k",
        }
    }

    pub fn contains(self, amount: i64) -> bool {
        match self {
            Amount::Any => true,
            Amount::Under50k => amount < 50_000,
            Amount::From50kTo200k => (50_000..=200_000).contains(&amount),
            Amount::Over200k => amount > 200_000,
        }
    }
}

/// Khoản chưa xóa khớp cả ba điều kiện, mới nhất trước. `range` = `[from, to)` hoặc mọi lúc;
/// `cats` rỗng = mọi danh mục.
pub fn filter(items: &[Expense], range: Option<(i64, i64)>, cats: &[Category], amount: Amount) -> Vec<Expense> {
    let mut out: Vec<Expense> = items
        .iter()
        .filter(|e| !e.deleted)
        .filter(|e| range.is_none_or(|(from, to)| (from..to).contains(&e.spent_at)))
        .filter(|e| cats.is_empty() || cats.contains(&e.category))
        .filter(|e| amount.contains(e.amount))
        .cloned()
        .collect();
    out.sort_by_key(|e| std::cmp::Reverse(e.spent_at));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(id: &str, cat: &str, amount: i64, spent_at: i64, deleted: bool) -> Expense {
        serde_json::from_value(serde_json::json!({
            "id": id, "amount": amount, "category": cat, "spent_at": spent_at, "updated_at": 0, "deleted": deleted
        }))
        .unwrap()
    }

    #[test]
    fn filters_by_time_category_and_amount() {
        let all = [
            e("a", "food", 45_000, 10, false),
            e("b", "drink", 60_000, 20, false),
            e("c", "shop", 350_000, 30, false),
            e("d", "food", 200_000, 40, false),
            e("x", "food", 10_000, 50, true),
        ];
        let ids = |v: Vec<Expense>| v.into_iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(ids(filter(&all, None, &[], Amount::Any)), ["d", "c", "b", "a"]);
        assert_eq!(ids(filter(&all, Some((20, 40)), &[], Amount::Any)), ["c", "b"]);
        assert_eq!(ids(filter(&all, None, &[Category::Food, Category::Shop], Amount::Any)), ["d", "c", "a"]);
        assert_eq!(ids(filter(&all, None, &[], Amount::Under50k)), ["a"]);
        assert_eq!(ids(filter(&all, None, &[], Amount::From50kTo200k)), ["d", "b"]);
        assert_eq!(ids(filter(&all, None, &[Category::Food], Amount::Over200k)), Vec::<String>::new());
    }
}
