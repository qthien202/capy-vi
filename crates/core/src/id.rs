/// Id do client tạo: UUID dạng chuỗi 36 ký tự hex + gạch nối.
/// Kiểm tra chặt vì id ảnh được ghép thẳng vào khóa lưu ảnh.
pub fn is_valid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_uuid_rejects_paths() {
        assert!(is_valid("3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6b"));
        assert!(!is_valid("../../other-user/photo.jpg"));
        assert!(!is_valid("3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6"));
        assert!(!is_valid("3f2b8c1e/9a4d-4e6f-8b7a-1c2d3e4f5a6b"));
    }
}
