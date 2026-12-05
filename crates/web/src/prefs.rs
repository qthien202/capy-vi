//! Cài đặt nhỏ, chỉ trên máy này (localStorage).
// ponytail: ngân sách chưa đồng bộ giữa các máy — thêm bảng settings ở D1 khi cần.

use web_sys::Storage;

const ONBOARDED: &str = "capy.onboarded";
const BUDGET: &str = "capy.daily_budget";
const CURSOR: &str = "capy.sync_cursor";
const USERNAME: &str = "capy.username";
const AVATAR: &str = "capy.avatar";
const WEAR: &str = "capy.wear";
const SEEN: &str = "capy.seen_wears";
const RECAP: &str = "capy.recap_seen";
const JAR: &str = "capy.jar";
pub const DEFAULT_BUDGET: i64 = 300_000;

fn storage() -> Option<Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn get(key: &str) -> Option<String> {
    storage()?.get_item(key).ok()?
}

fn set(key: &str, value: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item(key, value);
    }
}

pub fn onboarded() -> bool {
    get(ONBOARDED).is_some()
}

pub fn set_onboarded() {
    set(ONBOARDED, "1");
}

pub fn daily_budget() -> i64 {
    get(BUDGET).and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_BUDGET)
}

pub fn set_daily_budget(amount: i64) {
    set(BUDGET, &amount.to_string());
}

pub fn sync_cursor() -> i64 {
    get(CURSOR).and_then(|v| v.parse().ok()).unwrap_or(0)
}

pub fn set_sync_cursor(cursor: i64) {
    set(CURSOR, &cursor.to_string());
}

/// Tên đăng nhập gần nhất trên máy này (điền sẵn ở màn hình đăng nhập).
pub fn username() -> String {
    get(USERNAME).unwrap_or_default()
}

pub fn set_username(name: &str) {
    set(USERNAME, name);
}

/// Avatar đã chọn (số trong bộ `/img/avatars/<n>.svg`).
pub fn avatar() -> u8 {
    get(AVATAR).and_then(|v| v.parse().ok()).unwrap_or(0)
}

pub fn set_avatar(n: u8) {
    set(AVATAR, &n.to_string());
}

/// Món Capy đang đội (key trong `play::WEARS`).
pub fn wear() -> String {
    get(WEAR).unwrap_or_else(|| "quyt".into())
}

pub fn set_wear(key: &str) {
    set(WEAR, key);
}

/// Các món đã báo "mở khóa" (để chỉ ăn mừng một lần).
pub fn seen_wears() -> Vec<String> {
    get(SEEN).map(|v| v.split(',').map(String::from).collect()).unwrap_or_default()
}

pub fn set_seen_wears(keys: &[&str]) {
    set(SEEN, &keys.join(","));
}

/// Tuần (play::week_no) đã xem lời mời recap tuần trước.
pub fn recap_seen() -> i64 {
    get(RECAP).and_then(|v| v.parse().ok()).unwrap_or(i64::MIN)
}

pub fn set_recap_seen(week: i64) {
    set(RECAP, &week.to_string());
}

/// Hũ tiết kiệm: mục tiêu, số tiền, ngày bắt đầu góp (ms).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Jar {
    pub name: String,
    pub target: i64,
    pub start: i64,
}

pub fn jar() -> Option<Jar> {
    serde_json::from_str(&get(JAR)?).ok()
}

pub fn set_jar(jar: Option<&Jar>) {
    match jar.and_then(|j| serde_json::to_string(j).ok()) {
        Some(v) => set(JAR, &v),
        None => {
            if let Some(s) = storage() {
                let _ = s.remove_item(JAR);
            }
        }
    }
}

/// Đăng xuất: quên tài khoản trên máy này (giữ ngân sách và đã xem giới thiệu).
pub fn forget_account() {
    if let Some(s) = storage() {
        for k in [CURSOR, USERNAME, AVATAR, WEAR, SEEN, RECAP, JAR] {
            let _ = s.remove_item(k);
        }
    }
}
