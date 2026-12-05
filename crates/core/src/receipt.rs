//! Đoán số tiền phải trả từ chữ OCR đọc được trên hóa đơn.
//! OCR hay mất dấu tiếng Việt nên từ khóa có cả bản có dấu và không dấu.

use crate::Item;
use crate::expense::{MAX_AMOUNT, MAX_ITEM_NAME, MAX_ITEMS};

/// Nhãn của dòng tổng: dòng có nhãn mà có số thì lấy dòng cuối cùng (tổng cuối nằm dưới cùng).
const TOTAL: &[&str] = &[
    "tổng", "tong", "total", "thanh toán", "thanh toan", "phải trả", "phai tra", "cần trả", "can tra", "cộng", "cong tien",
];
/// Luôn bỏ, kể cả khi có nhãn: tạm tính, tiền khách đưa, tiền thối.
const NEVER: &[&str] = &[
    "tạm tính", "tam tinh", "subtotal", "sub total", "khách đưa", "khach dua", "tiền mặt", "tien mat",
    "cash", "trả lại", "tra lai", "thối", "thoi lai", "change", "tiền thừa", "tien thua", "trả khách", "tra khach",
    "tổng đài", "tong dai", "hotline",
];
/// Chỉ bỏ ở bước dự phòng (dòng không có nhãn tổng): giảm giá, thuế, số lượng.
const NOT_FALLBACK: &[&str] = &[
    "giảm", "giam gia", "discount", "chiết khấu", "chiet khau", "khuyến mãi", "khuyen mai", "số lượng", "so luong",
    "qty", "thuế", "vat", "tax",
];

/// Dòng thông tin hóa đơn (không phải món): mã số, ngày giờ, địa chỉ, tiêu đề cột.
const META: &[&str] = &[
    "sđt", "sdt", "điện thoại", "dien thoai", "đt:", "dt:", "mst", "mã số", "ma so", "số hđ", "so hd",
    "hóa đơn", "hoa don", "ngày", "ngay", "giờ", "thu ngân", "thu ngan", "nhân viên", "nhan vien",
    "wifi", "địa chỉ", "dia chi", "đơn giá", "don gia", "thành tiền", "thanh tien",
];

/// Dòng có chứa từ khóa như một cụm từ trọn vẹn ("cash" không khớp "cashew").
fn has(line: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| {
        line.match_indices(k).any(|(i, _)| {
            let before = line[..i].chars().next_back();
            let after = line[i + k.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
    })
}

/// Các món đã mua: dòng có tên và kết thúc bằng giá ("Trà sữa (L) 55.000", "Bia Tiger 2 150.000",
/// "Coca x2 30.000"). Bỏ dòng tổng, giảm giá, thuế, tiền khách đưa và thông tin hóa đơn.
pub fn items(text: &str) -> Vec<Item> {
    text.lines().filter_map(item).take(MAX_ITEMS).collect()
}

fn item(line: &str) -> Option<Item> {
    let low = line.to_lowercase();
    if [NEVER, TOTAL, NOT_FALLBACK, META].iter().any(|keys| has(&low, keys)) {
        return None;
    }
    // Đuôi dòng toàn số (số lượng, đơn giá, thành tiền), phần trước là tên món.
    let is_num = |w: &&str| {
        matches!(*w, "x" | "X" | "×" | "*")
            || (w.chars().any(|c| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || ".,xX×đdĐ-".contains(c)))
    };
    let words: Vec<&str> = line.split_whitespace().collect();
    let cut = words.iter().rposition(|w| !is_num(w)).map_or(0, |i| i + 1);
    let name = words[..cut].join(" ");
    let name = name.trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')');
    let tail = &words[cut..];
    if name.chars().filter(|c| c.is_alphabetic()).count() < 2 {
        return None;
    }
    let &(price, grouped) = amounts(&tail.join(" ")).last()?;
    if !grouped && price % 1000 != 0 {
        return None; // số trần lẻ (mã, số điện thoại) không phải giá
    }
    let qty = tail.iter().filter_map(|w| w.trim_matches(['x', 'X', '×']).parse::<u32>().ok()).find(|q| (1..=99).contains(q));
    Some(Item { name: name.chars().take(MAX_ITEM_NAME).collect(), qty: qty.unwrap_or(1), price })
}

/// Số tiền phải trả: dòng "Tổng / Thanh toán" cuối cùng có số; không có thì lấy số lớn nhất được
/// viết theo kiểu tiền (có dấu phân cách nghìn), bỏ qua dòng tiền khách đưa / tiền thối / giảm giá.
pub fn total(text: &str) -> Option<i64> {
    let lines: Vec<String> = text.lines().map(str::to_lowercase).filter(|l| !has(l, NEVER)).collect();
    // Trên dòng có nhãn: ưu tiên số viết kiểu tiền (125.000) hơn số trần (năm 2026, số điện thoại).
    let labelled: Vec<(i64, bool)> = lines.iter().filter(|l| has(l, TOTAL)).filter_map(|l| amounts(l).last().copied()).collect();
    if let Some(&(a, _)) = labelled.iter().rfind(|(_, grouped)| *grouped).or(labelled.last()) {
        return Some(a);
    }
    // ponytail: đoán bằng số lớn nhất, đủ cho hóa đơn quán; người dùng sửa được trước khi lưu.
    lines.iter().filter(|l| !has(l, NOT_FALLBACK)).flat_map(|l| amounts(l)).filter(|&(_, grouped)| grouped).map(|(a, _)| a).max()
}

/// (năm, tháng 1-12, ngày, giờ:phút nếu có)
pub type Stamp = (i32, u32, u32, Option<(u32, u32)>);

/// Ngày giờ in trên hóa đơn: (năm, tháng 1-12, ngày, giờ:phút nếu có). Nhận 04/12/2026, 4-12-26,
/// 04.12.2026, 2026-12-04; giờ lấy trên cùng dòng với ngày, không có thì giờ đầu tiên trong hóa đơn.
pub fn when(text: &str) -> Option<Stamp> {
    let tokens = |l: &str| -> Vec<String> {
        l.split(|c: char| !(c.is_ascii_digit() || "/-.:".contains(c))).map(|t| t.trim_matches(|c: char| !c.is_ascii_digit()).to_string()).collect()
    };
    let time = |l: &str| tokens(l).iter().find_map(|t| clock(t));
    let (line, date) = text.lines().find_map(|l| tokens(l).iter().find_map(|t| date(t)).map(|d| (l, d)))?;
    let hm = time(line).or_else(|| text.lines().find_map(time));
    Some((date.0, date.1, date.2, hm))
}

fn date(t: &str) -> Option<(i32, u32, u32)> {
    let sep = t.chars().find(|c| "/-.".contains(*c))?;
    let p: Vec<&str> = t.split(sep).collect();
    if p.len() != 3 || p.iter().any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let (y, m, d) = match (p[0].len(), p[1].len(), p[2].len()) {
        (4, 1..=2, 1..=2) => (p[0], p[1], p[2]),
        (1..=2, 1..=2, 2 | 4) => (p[2], p[1], p[0]),
        _ => return None,
    };
    let y: i32 = y.parse().ok()?;
    let y = if y < 100 { 2000 + y } else { y };
    let (m, d): (u32, u32) = (m.parse().ok()?, d.parse().ok()?);
    ((1..=12).contains(&m) && (1..=31).contains(&d) && (2000..=2100).contains(&y)).then_some((y, m, d))
}

fn clock(t: &str) -> Option<(u32, u32)> {
    let p: Vec<&str> = t.split(':').collect();
    if !(2..=3).contains(&p.len()) || p[0].is_empty() || p[0].len() > 2 || p[1].len() != 2 {
        return None;
    }
    let (h, m): (u32, u32) = (p[0].parse().ok()?, p[1].parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// Các số tiền ≥ 1.000đ trên một dòng, kèm cờ "viết có dấu phân cách nghìn".
/// Một số chỉ dùng một loại dấu: 125.000 / 125,000 / 1 250 000; "2 150.000" là SL 2 và giá 150.000.
fn amounts(line: &str) -> Vec<(i64, bool)> {
    let mut out = Vec::new();
    for run in line.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | ' '))) {
        // Có cả khoảng trắng lẫn . , → khoảng trắng ngăn các số khác nhau.
        let mixed = run.contains(' ') && run.contains(['.', ',']);
        let pieces: Vec<&str> = if mixed { run.split(' ').collect() } else { vec![run] };
        for piece in pieces {
            match number(piece) {
                Some(n) => out.push(n),
                // "12 3" không phải một số nhóm nghìn → thử từng số
                None if piece.trim().contains(' ') => out.extend(piece.split(' ').filter_map(number)),
                None => {}
            }
        }
    }
    out
}

fn number(s: &str) -> Option<(i64, bool)> {
    let s = s.trim_matches(|c| matches!(c, ' ' | '.' | ','));
    // "125,000.00" / "1.250.000,00": bỏ phần lẻ khi số dùng cả hai loại dấu.
    let s = match s.len().checked_sub(3).and_then(|i| s.get(i..).map(|t| (i, t))) {
        Some((i, ".00" | ",00")) if s.contains('.') && s.contains(',') => &s[..i],
        _ => s,
    };
    let mut seps = s.chars().filter(|c| !c.is_ascii_digit());
    let grouped = match seps.next() {
        None => false,
        Some(sep) => {
            let groups: Vec<&str> = s.split(sep).collect();
            if seps.any(|c| c != sep) || groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3) {
                return None;
            }
            true
        }
    };
    let digits: String = s.chars().filter(char::is_ascii_digit).collect();
    if digits.len() > 13 {
        return None; // dài hơn MAX_AMOUNT: mã số, không phải tiền
    }
    let v: i64 = digits.parse().ok()?;
    (1000..=MAX_AMOUNT).contains(&v).then_some((v, grouped))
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
        // Dòng tổng nhắc tới VAT / giảm giá vẫn là dòng tổng
        assert_eq!(total("Cộng tiền hàng 100.000\nThuế VAT 10% 10.000\nTổng cộng thanh toán (đã gồm VAT) 110.000"), Some(110_000));
        assert_eq!(total("Tổng tiền hàng 135.000\nTổng sau giảm giá 125.000"), Some(125_000));
    }

    #[test]
    fn skips_hotline_dates_and_decimals() {
        assert_eq!(total("Tổng cộng 125.000\nTổng đài góp ý: 1800 6779"), Some(125_000));
        assert_eq!(total("Tổng cộng 125.000\nThời gian thanh toán: 04/12/2026 15:02"), Some(125_000));
        assert_eq!(total("TOTAL 125,000.00"), Some(125_000));
        assert_eq!(total("Tổng thanh toán 1.250.000,00"), Some(1_250_000));
    }

    #[test]
    fn lists_purchased_items() {
        let it = |name: &str, qty, price| Item { name: name.into(), qty, price };
        assert_eq!(items(BILL), vec![
            it("Trà sữa (L)", 1, 55_000),
            it("Trà đào (M)", 1, 45_000),
            it("Bánh croissant", 1, 35_000),
        ]);
        assert_eq!(items("Bia Tiger 2 150.000\nCoca x2 30.000\nCơm gà 2 x 45.000 90.000đ\nSố HĐ: 000482\nSĐT 0909123456"), vec![
            it("Bia Tiger", 2, 150_000),
            it("Coca", 2, 30_000),
            it("Cơm gà", 2, 90_000),
        ]);
        assert_eq!(items("PHÚC LONG COFFEE\n123 Nguyễn Huệ, Q.1\nCảm ơn quý khách!"), vec![]);
    }

    #[test]
    fn understands_pos_checkout_wording() {
        let bill = "Cà phê sữa 2 58,000\nBạc xỉu 1 32,000\nTổng tiền hàng 90,000\nChiết khấu 10,000\nKhách cần trả 80,000\nTiền thừa 20,000";
        assert_eq!(total(bill), Some(80_000));
        let names: Vec<String> = items(bill).into_iter().map(|i| i.name).collect();
        assert_eq!(names, ["Cà phê sữa", "Bạc xỉu"]);
        // Từ khóa khớp nguyên từ, không cắt nhầm tên món
        let names: Vec<String> = items("Bàn chải 25.000\nHạt điều cashew 120.000").into_iter().map(|i| i.name).collect();
        assert_eq!(names, ["Bàn chải", "Hạt điều cashew"]);
    }

    #[test]
    fn keeps_quantity_and_price_apart() {
        assert_eq!(amounts("bia tiger 2 150.000"), vec![(150_000, true)]);
        assert_eq!(total("Bia Tiger 2 150.000\nKhô mực 1 85.000"), Some(150_000));
        assert_eq!(amounts("1 250 000 và 2 x 45,000"), vec![(1_250_000, true), (45_000, true)]);
    }

    #[test]
    fn falls_back_to_the_largest_money_like_number() {
        assert_eq!(total("Bún bò 45.000\nTrà đá 5.000\nSĐT 0909123456\nTiền khách đưa 100.000"), Some(45_000));
    }

    #[test]
    fn reads_the_receipt_date() {
        assert_eq!(when(BILL), Some((2026, 12, 4, Some((15, 2)))));
        assert_eq!(when("Ngay 4-12-26\nGio: 9:05:33"), Some((2026, 12, 4, Some((9, 5)))));
        assert_eq!(when("2026-12-04 21:40 POS 3"), Some((2026, 12, 4, Some((21, 40)))));
        assert_eq!(when("Date: 04.12.2026"), Some((2026, 12, 4, None)));
        // Tiền, số điện thoại, giờ không có ngày: không phải ngày
        assert_eq!(when("Tổng 1.250.000\nSĐT 0909-123-456\n15:02"), None);
        assert_eq!(when("32/13/2026"), None);
    }

    #[test]
    fn ignores_noise() {
        assert_eq!(total(""), None);
        assert_eq!(total("con mèo ngồi trên ghế"), None);
        assert_eq!(total("Ngày 04/12/2026 lúc 15:02, SL 2"), None);
        assert_eq!(amounts("12.5 kg 1.234.567 3,45"), vec![(1_234_567, true)]);
    }
}
