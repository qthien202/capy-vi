//! Đoán số tiền phải trả từ chữ OCR đọc được trên hóa đơn.
//! OCR hay mất dấu tiếng Việt nên từ khóa có cả bản có dấu và không dấu.

use crate::expense::MAX_AMOUNT;

/// Dòng chứa tổng phải trả.
const TOTAL: &[&str] = &[
    "tổng", "tong", "total", "thanh toán", "thanh toan", "phải trả", "phai tra", "cộng", "cong tien",
];
/// Dòng có số tiền nhưng không phải tổng: tạm tính, tiền khách đưa, tiền thối, giảm giá, số lượng.
const NOT_TOTAL: &[&str] = &[
    "tạm tính", "tam tinh", "subtotal", "sub total", "khách đưa", "khach dua", "tiền mặt", "tien mat",
    "cash", "trả lại", "tra lai", "thối", "thoi lai", "change", "giảm", "giam gia", "discount",
    "số lượng", "so luong", "qty", "thuế", "vat", "tax",
];

/// Số tiền phải trả: dòng "Tổng / Thanh toán" cuối cùng có số; không có thì lấy số lớn nhất được
/// viết theo kiểu tiền (có dấu phân cách nghìn), bỏ qua dòng tiền khách đưa / tiền thối.
pub fn total(text: &str) -> Option<i64> {
    let lines: Vec<String> = text.lines().map(str::to_lowercase).collect();
    let usable = |l: &&String| !NOT_TOTAL.iter().any(|k| l.contains(k));
    let labelled = lines.iter().filter(usable).filter(|l| TOTAL.iter().any(|k| l.contains(k)));
    if let Some((a, _)) = labelled.filter_map(|l| amounts(l).last().copied()).next_back() {
        return Some(a);
    }
    // ponytail: đoán bằng số lớn nhất, đủ cho hóa đơn quán; người dùng sửa được trước khi lưu.
    lines.iter().filter(usable).flat_map(|l| amounts(l)).filter(|&(_, grouped)| grouped).map(|(a, _)| a).max()
}

/// Các số tiền trên một dòng, kèm cờ "viết có dấu phân cách nghìn" (125.000 / 125,000 / 125 000).
/// Số < 1.000đ (số lượng, phần trăm, giờ) bị bỏ.
fn amounts(line: &str) -> Vec<(i64, bool)> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // Gom một cụm: chữ số, và dấu . , hoặc khoảng trắng đơn nằm giữa các nhóm 3 chữ số.
        let mut groups = vec![String::new()];
        while i < chars.len() {
            let c = chars[i];
            if c.is_ascii_digit() {
                groups.last_mut().unwrap().push(c);
                i += 1;
            } else if matches!(c, '.' | ',' | ' ')
                && chars.get(i + 1..i + 4).is_some_and(|n| n.iter().all(char::is_ascii_digit))
                && !chars.get(i + 4).is_some_and(char::is_ascii_digit)
            {
                groups.push(String::new());
                i += 1;
            } else {
                break;
            }
        }
        let grouped = groups.len() > 1 && groups[0].len() <= 3;
        let digits: String = groups.concat();
        if digits.len() <= 13 && (grouped || groups.len() == 1)
            && let Ok(v) = digits.parse::<i64>()
                && (1000..=MAX_AMOUNT).contains(&v) {
                    out.push((v, grouped));
                }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BILL: &str = "PHÚC LONG COFFEE & TEA\n123 Nguyễn Huệ, Q.1\nNgày: 04/12/2026 15:02\n\
        Trà sữa (L) 1 55.000\nTrà đào (M) 1 45.000\nBánh croissant 35.000\nTạm tính 135.000\n\
        Giảm giá -10.000\nTỔNG CỘNG 125.000đ\nTiền khách đưa 200.000\nTiền thối 75.000\nCảm ơn quý khách!";

    #[test]
    fn picks_the_labelled_total() {
        assert_eq!(total(BILL), Some(125_000));
        // OCR mất dấu, dấu phẩy thay dấu chấm, khoảng trắng phân cách
        assert_eq!(total("TONG CONG: 125,000 d\nTIEN MAT 200,000"), Some(125_000));
        assert_eq!(total("Thanh toan 1 250 000"), Some(1_250_000));
        assert_eq!(total("Total 89000"), Some(89_000));
    }

    #[test]
    fn falls_back_to_the_largest_money_like_number() {
        assert_eq!(total("Bún bò 45.000\nTrà đá 5.000\nSĐT 0909123456\nTiền khách đưa 100.000"), Some(45_000));
    }

    #[test]
    fn ignores_noise() {
        assert_eq!(total(""), None);
        assert_eq!(total("con mèo ngồi trên ghế"), None);
        assert_eq!(total("Ngày 04/12/2026 lúc 15:02, SL 2"), None);
        assert_eq!(amounts("12.5 kg 1.234.567 3,45"), vec![(1_234_567, true)]);
    }
}
