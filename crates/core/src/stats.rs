use crate::{Category, Expense};

/// Khoản chưa xóa có `spent_at` trong `[from, to)`, mới nhất trước.
pub fn in_range(items: &[Expense], from: i64, to: i64) -> Vec<Expense> {
    let mut out: Vec<Expense> = items
        .iter()
        .filter(|e| !e.deleted && (from..to).contains(&e.spent_at))
        .cloned()
        .collect();
    out.sort_by_key(|e| std::cmp::Reverse(e.spent_at));
    out
}

/// Tổng theo danh mục, lớn nhất trước, bỏ danh mục bằng 0.
pub fn by_category(items: &[Expense]) -> Vec<(Category, i64)> {
    let mut sums: Vec<(Category, i64)> = Category::ALL
        .into_iter()
        .map(|c| (c, items.iter().filter(|e| !e.deleted && e.category == c).map(|e| e.amount).sum()))
        .filter(|&(_, s)| s > 0)
        .collect();
    sums.sort_by_key(|&(_, s)| std::cmp::Reverse(s));
    sums
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(cat: Category, amount: i64, spent_at: i64, deleted: bool) -> Expense {
        Expense {
            id: spent_at.to_string(),
            amount,
            category: cat,
            note: String::new(),
            spent_at,
            photo_id: None,
            updated_at: 0,
            deleted,
            items: vec![],
        }
    }

    #[test]
    fn range_is_half_open_and_newest_first() {
        let items = [e(Category::Food, 1, 10, false), e(Category::Food, 1, 20, false), e(Category::Food, 1, 30, false)];
        let ids: Vec<_> = in_range(&items, 10, 30).into_iter().map(|e| e.spent_at).collect();
        assert_eq!(ids, [20, 10]);
    }

    #[test]
    fn groups_by_category_skipping_deleted() {
        let items = [
            e(Category::Food, 25_000, 1, false),
            e(Category::Drink, 45_000, 2, false),
            e(Category::Food, 30_000, 3, false),
            e(Category::Shop, 99_000, 4, true),
        ];
        assert_eq!(by_category(&items), [(Category::Food, 55_000), (Category::Drink, 45_000)]);
    }
}
