//! Gom khoản chi theo ngày (giờ máy) cho phần nuôi Capy / thử thách / hũ tiết kiệm.

use std::collections::HashMap;

use capy_core::Expense;
use capy_core::play::Day;

use crate::time;

const DAY: i64 = 86_400_000;

/// Các ngày từ ngày chứa `from` tới hôm nay, cũ → mới (phần tử cuối là hôm nay).
pub fn days(items: &[Expense], from: i64, now: i64) -> Vec<Day> {
    let mut by_day: HashMap<i64, i64> = HashMap::new();
    for e in items.iter().filter(|e| !e.deleted) {
        *by_day.entry(time::day_bounds(e.spent_at).0).or_default() += e.amount;
    }
    let (y, m, d) = time::ymd(from.min(now));
    let today = time::day_bounds(now).0;
    (0..)
        .map(|i| time::midnight(y, m, d + i))
        .take_while(|&t| t <= today)
        .map(|t| by_day.get(&t).map_or(Day::default(), |&spent| Day { spent, logged: true }))
        .collect()
}

/// Từ ngày có khoản chi đầu tiên (tối đa hơn một năm trước) tới hôm nay.
pub fn all_days(items: &[Expense], now: i64) -> Vec<Day> {
    let first = items.iter().filter(|e| !e.deleted).map(|e| e.spent_at).min().unwrap_or(now);
    days(items, first.max(now - 400 * DAY), now)
}

pub fn photos(items: &[Expense], from: i64, to: i64) -> usize {
    items.iter().filter(|e| !e.deleted && e.photo_id.is_some() && (from..to).contains(&e.spent_at)).count()
}

/// Số thứ tự của tuần chứa `now` (đổi mỗi thứ Hai), để xoay vòng thử thách.
pub fn week_no(now: i64) -> i64 {
    (time::week_bounds(now).0 + 12 * 3_600_000).div_euclid(7 * DAY)
}
