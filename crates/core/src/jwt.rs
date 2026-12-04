//! Phần thuần của việc xác thực JWT Cloudflare Access (`Cf-Access-Jwt-Assertion`):
//! tách token, giải mã, kiểm tra claim. Chữ ký RS256 do Worker kiểm bằng WebCrypto.

use serde::Deserialize;

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: String,
}

#[derive(Deserialize)]
pub struct Claims {
    pub email: String,
    /// Access gửi mảng; chuẩn JWT cho phép cả chuỗi.
    aud: serde_json::Value,
    exp: i64,
    iss: String,
}

pub struct Token {
    pub kid: String,
    /// `header.payload` — dữ liệu được ký.
    pub signed: Vec<u8>,
    pub signature: Vec<u8>,
    pub claims: Claims,
}

/// Tách và giải mã token RS256; `None` nếu sai định dạng.
pub fn parse(token: &str) -> Option<Token> {
    let mut it = token.split('.');
    let (h, p, s) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() {
        return None;
    }
    let header: Header = serde_json::from_slice(&b64url(h)?).ok()?;
    if header.alg != "RS256" {
        return None;
    }
    Some(Token {
        kid: header.kid,
        signed: format!("{h}.{p}").into_bytes(),
        signature: b64url(s)?,
        claims: serde_json::from_slice(&b64url(p)?).ok()?,
    })
}

impl Claims {
    /// Đúng ứng dụng Access (`aud`), đúng team (`iss`), chưa hết hạn.
    pub fn check(&self, aud: &str, iss: &str, now_secs: i64) -> bool {
        let aud_ok = match &self.aud {
            serde_json::Value::String(a) => a == aud,
            serde_json::Value::Array(v) => v.iter().any(|a| a.as_str() == Some(aud)),
            _ => false,
        };
        aud_ok && self.iss == iss && self.exp > now_secs && !self.email.is_empty()
    }
}

/// Base64url không padding → bytes.
fn b64url(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut buf, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(b: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut s = String::new();
        for c in b.chunks(3) {
            let n = c.iter().enumerate().fold(0u32, |n, (i, &x)| n | (x as u32) << (16 - 8 * i));
            for i in 0..=c.len() {
                s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            }
        }
        s
    }

    #[test]
    fn parses_and_checks() {
        let h = enc(br#"{"alg":"RS256","kid":"k1"}"#);
        let p = enc(br#"{"email":"a@b.vn","aud":["app"],"exp":2000,"iss":"https://t.cloudflareaccess.com"}"#);
        let t = parse(&format!("{h}.{p}.{}", enc(b"sig"))).unwrap();
        assert_eq!(t.kid, "k1");
        assert_eq!(t.signature, b"sig");
        assert_eq!(t.signed, format!("{h}.{p}").into_bytes());
        let iss = "https://t.cloudflareaccess.com";
        assert!(t.claims.check("app", iss, 1999));
        assert!(!t.claims.check("app", iss, 2000)); // hết hạn
        assert!(!t.claims.check("other", iss, 1999));
        assert!(!t.claims.check("app", "https://evil.cloudflareaccess.com", 1999));

        let none = enc(br#"{"alg":"none","kid":"k1"}"#);
        assert!(parse(&format!("{none}.{p}.")).is_none());
        assert!(parse("a.b").is_none());
    }
}
