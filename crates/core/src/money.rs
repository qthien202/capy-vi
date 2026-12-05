use crate::expense::MAX_AMOUNT;

/// 45000 → "45.000đ" (dấu chấm ngăn nghìn kiểu Việt Nam).
pub fn vnd(amount: i64) -> String {
    format!("{}đ", group(amount))
}

/// 45000 → "45.000"
pub fn group(amount: i64) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if amount < 0 {
        out.push('−');
    }
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// 1_520_000 → "1.520k" — dùng cho nhãn biểu đồ chật chỗ.
pub fn short(amount: i64) -> String {
    match amount.abs() {
        a if a < 1000 => vnd(amount),
        a if a < 1_000_000 => format!("{}k", amount / 1000),
        // 1tr, 1,5tr, 12tr: một chữ số lẻ (cắt bớt), bỏ ",0"
        _ => match (amount / 1_000_000, (amount.abs() % 1_000_000) / 100_000) {
            (m, 0) => format!("{m}tr"),
            (m, d) => format!("{m},{d}tr"),
        },
    }
}

/// "45.000", "45000", "45,000đ" → 45000. Bỏ mọi ký tự không phải số, tối đa `MAX_AMOUNT`.
pub fn parse(input: &str) -> i64 {
    input
        .chars()
        .filter(char::is_ascii_digit)
        .take(15) // chặn tràn i64
        .fold(0, |acc, d| acc * 10 + (d as i64 - '0' as i64))
        .min(MAX_AMOUNT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(vnd(0), "0đ");
        assert_eq!(vnd(999), "999đ");
        assert_eq!(vnd(45_000), "45.000đ");
        assert_eq!(vnd(4_320_000), "4.320.000đ");
        assert_eq!(group(-70_000), "−70.000");
        assert_eq!(short(1_520_000), "1,5tr");
        assert_eq!(short(2_000_000), "2tr");
        assert_eq!(short(250_000), "250k");
        assert_eq!(short(500), "500đ");
    }

    #[test]
    fn parses() {
        assert_eq!(parse("45.000"), 45_000);
        assert_eq!(parse("45,000đ"), 45_000);
        assert_eq!(parse(""), 0);
        assert_eq!(parse("9999999999999999999999"), MAX_AMOUNT);
    }
}
