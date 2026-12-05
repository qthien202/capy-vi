//! Recap tuần / tháng: những con số đáng kể cho chuỗi thẻ kiểu story.

use crate::play::Day;
use crate::{Category, Expense, expense, stats};

#[derive(Clone, Debug, PartialEq)]
pub struct Recap {
    pub total: i64,
    /// Tổng của kỳ trước (kỳ đang dở: cùng khoảng thời gian đã qua) để so sánh.
    pub prev: i64,
    pub count: usize,
    pub top: Option<(Category, i64)>,
    pub biggest: Option<Expense>,
    /// Ngày đã xong, có ghi chi, không lố / số ngày đã xong của kỳ.
    pub under: usize,
    pub days: usize,
    pub grade: char,
}

/// `items`: các khoản của kỳ; `days`: các ngày của kỳ tới hôm nay (cuối là hôm nay nếu kỳ chưa hết,
/// `finished` = kỳ đã hết thì ngày cuối cũng tính). Không có khoản nào → `None`.
pub fn recap(items: &[Expense], prev: i64, days: &[Day], finished: bool, budget: i64) -> Option<Recap> {
    if items.is_empty() {
        return None;
    }
    let done = if finished { days } else { &days[..days.len().saturating_sub(1)] };
    let under = done.iter().filter(|d| d.logged && d.spent <= budget).count();
    let ratio = under as f64 / done.len().max(1) as f64;
    Some(Recap {
        total: expense::total(items),
        prev,
        count: items.len(),
        top: stats::by_category(items).first().copied(),
        biggest: items.iter().max_by_key(|e| e.amount).cloned(),
        under,
        days: done.len(),
        grade: match ratio {
            _ if done.is_empty() => '–', // ngày đầu của kỳ: chưa có ngày nào xong để chấm
            r if r >= 0.85 => 'A',
            r if r >= 0.6 => 'B',
            r if r >= 0.3 => 'C',
            _ => 'D',
        },
    })
}

/// "+12%" / "−30%" so với kỳ trước; kỳ trước trống thì không so.
pub fn change(total: i64, prev: i64) -> Option<i64> {
    (prev > 0).then(|| (total - prev) * 100 / prev)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(cat: Category, amount: i64) -> Expense {
        Expense {
            id: amount.to_string(),
            amount,
            category: cat,
            note: String::new(),
            spent_at: 0,
            photo_id: None,
            updated_at: 0,
            deleted: false,
            items: vec![],
        }
    }
    fn d(spent: i64) -> Day {
        Day { spent, logged: true }
    }

    #[test]
    fn sums_up_the_period() {
        let items = [e(Category::Food, 50), e(Category::Drink, 120), e(Category::Food, 100)];
        let r = recap(&items, 200, &[d(100), d(400), d(50)], false, 300).unwrap();
        assert_eq!((r.total, r.count), (270, 3));
        assert_eq!(r.top, Some((Category::Food, 150)));
        assert_eq!(r.biggest.unwrap().amount, 120);
        assert_eq!((r.under, r.days, r.grade), (1, 2, 'C')); // hôm nay chưa tính
        assert_eq!(recap(&items, 0, &[d(100), d(400), d(50)], true, 300).unwrap().days, 3);
        assert_eq!(recap(&[], 0, &[], true, 300), None);
        assert_eq!(recap(&items, 0, &[d(500)], false, 300).unwrap().grade, '–');
    }

    #[test]
    fn compares_with_last_period() {
        assert_eq!(change(270, 200), Some(35));
        assert_eq!(change(100, 200), Some(-50));
        assert_eq!(change(100, 0), None);
    }
}
