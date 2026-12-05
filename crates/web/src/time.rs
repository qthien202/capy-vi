//! Ngày giờ theo múi giờ của máy (dùng `Date` của JS). Mốc thời gian là Unix ms.

use js_sys::Date;
use wasm_bindgen::JsValue;

const WEEKDAYS: [&str; 7] = ["Chủ nhật", "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy"];
pub const WEEKDAYS_SHORT: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

pub fn now() -> i64 {
    Date::now() as i64
}

fn at(ms: i64) -> Date {
    Date::new(&JsValue::from_f64(ms as f64))
}

/// Nửa đêm của ngày (năm, tháng 0-11, ngày). JS tự chuẩn hóa ngày âm/tràn tháng.
pub fn midnight(year: i32, month: i32, day: i32) -> i64 {
    Date::new_with_year_month_day(year as u32, month, day).get_time() as i64
}

/// Mốc thời gian của (năm, tháng 0-11, ngày, giờ, phút) theo giờ máy.
pub fn at_hm(year: i32, month: i32, day: i32, h: i32, min: i32) -> i64 {
    Date::new_with_year_month_day_hr_min(year as u32, month, day, h, min).get_time() as i64
}

/// (năm, tháng 0-11, ngày 1-31) của một mốc thời gian.
pub fn ymd(ms: i64) -> (i32, i32, i32) {
    let d = at(ms);
    (d.get_full_year() as i32, d.get_month() as i32, d.get_date() as i32)
}

/// `[đầu ngày, đầu ngày hôm sau)` chứa `ms`.
pub fn day_bounds(ms: i64) -> (i64, i64) {
    let (y, m, d) = ymd(ms);
    (midnight(y, m, d), midnight(y, m, d + 1))
}

/// `[thứ Hai, thứ Hai tuần sau)` chứa `ms`.
pub fn week_bounds(ms: i64) -> (i64, i64) {
    let (y, m, d) = ymd(ms);
    let back = weekday_mon0(ms);
    (midnight(y, m, d - back), midnight(y, m, d - back + 7))
}

pub fn month_bounds(year: i32, month: i32) -> (i64, i64) {
    (midnight(year, month, 1), midnight(year, month + 1, 1))
}

pub fn days_in_month(year: i32, month: i32) -> i32 {
    Date::new_with_year_month_day(year as u32, month + 1, 0).get_date() as i32
}

/// 0 = thứ Hai … 6 = Chủ nhật.
pub fn weekday_mon0(ms: i64) -> i32 {
    (at(ms).get_day() as i32 + 6) % 7
}

pub fn hour(ms: i64) -> u32 {
    at(ms).get_hours()
}

/// "15:40"
pub fn hhmm(ms: i64) -> String {
    let d = at(ms);
    format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
}

/// "2026-12-04T15:02" cho `<input type="datetime-local">` (giờ máy).
pub fn to_input(ms: i64) -> String {
    let d = at(ms);
    format!("{}-{:02}-{:02}T{:02}:{:02}", d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes())
}

/// Ngược lại `to_input`: JS hiểu chuỗi không có múi giờ là giờ máy. Rỗng/sai → `None`.
pub fn from_input(s: &str) -> Option<i64> {
    let t = Date::new(&JsValue::from_str(s)).get_time();
    (!t.is_nan()).then_some(t as i64)
}

/// "Hôm nay" / "Hôm qua" / "Thứ Bảy, 28/11"
pub fn relative_day(ms: i64) -> String {
    let (today, _) = day_bounds(now());
    let (day, _) = day_bounds(ms);
    if day == today {
        "Hôm nay".into()
    } else if day == day_bounds(today - 1).0 {
        "Hôm qua".into()
    } else {
        short_date(ms)
    }
}

/// "Thứ Sáu, 4 tháng 12"
pub fn long_date(ms: i64) -> String {
    let d = at(ms);
    format!("{}, {} tháng {}", WEEKDAYS[d.get_day() as usize], d.get_date(), d.get_month() + 1)
}

/// "Thứ Bảy, 28/11"
pub fn short_date(ms: i64) -> String {
    let d = at(ms);
    format!("{}, {}/{}", WEEKDAYS[d.get_day() as usize], d.get_date(), d.get_month() + 1)
}

pub fn weekday_name(mon0: usize) -> &'static str {
    WEEKDAYS[(mon0 + 1) % 7]
}
