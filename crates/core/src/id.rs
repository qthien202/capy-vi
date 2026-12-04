/// Id do client tạo: UUID dạng chuỗi 36 ký tự hex + gạch nối.
/// Kiểm tra chặt vì id ảnh được ghép thẳng vào khóa lưu ảnh.
pub fn is_valid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// Tên đăng nhập: bỏ khoảng trắng hai đầu, chữ thường; 3–24 ký tự a-z 0-9 . _ (dễ gõ, không nhầm).
/// Số avatar trong bộ có sẵn (`/img/avatars/0.svg` … `7.svg`).
pub const AVATARS: u8 = 8;

/// Avatar mặc định của tài khoản mới: theo tên, để mỗi người một con khác nhau.
pub fn default_avatar(name: &str) -> u8 {
    (name.bytes().map(u32::from).sum::<u32>() % u32::from(AVATARS)) as u8
}

pub fn username(raw: &str) -> Option<String> {
    let name = raw.trim().to_lowercase();
    let ok = (3..=24).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_');
    ok.then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_usernames() {
        assert_eq!(username("  Capy.Thien_01 "), Some("capy.thien_01".into()));
        assert_eq!(username("ab"), None);
        assert_eq!(username("thiện"), None);
        assert_eq!(username("a b c"), None);
        assert_eq!(username(&"x".repeat(25)), None);
        assert!((0..100).all(|i| default_avatar(&format!("u{i}")) < AVATARS));
    }

    #[test]
    fn accepts_uuid_rejects_paths() {
        assert!(is_valid("3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6b"));
        assert!(!is_valid("../../other-user/photo.jpg"));
        assert!(!is_valid("3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6"));
        assert!(!is_valid("3f2b8c1e/9a4d-4e6f-8b7a-1c2d3e4f5a6b"));
    }
}
