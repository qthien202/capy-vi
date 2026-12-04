//! Đọc dữ liệu passkey (WebAuthn) phía server: clientDataJSON, authenticatorData, khóa COSE, chữ ký.
//! Chỉ phần phân tích (thuần Rust, có test); băm và kiểm chữ ký ECDSA làm bằng WebCrypto trong Worker.
//! Chỉ nhận ES256 (P-256) — loại khóa passkey của iCloud Keychain và Google Password Manager.

use serde::Deserialize;

/// Base64url không padding → bytes (nhận cả có padding).
pub fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut buf, mut bits) = (0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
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

pub fn b64url_encode(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::with_capacity(b.len() * 4 / 3 + 3);
    for c in b.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, &x)| n | (x as u32) << (16 - 8 * i));
        for i in 0..=c.len() {
            s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}

/// clientDataJSON: trình duyệt ghi loại thao tác, challenge và origin của trang.
#[derive(Debug, Deserialize)]
pub struct ClientData {
    #[serde(rename = "type")]
    pub kind: String,
    pub challenge: String,
    pub origin: String,
    /// Passkey gọi từ iframe trang khác.
    #[serde(rename = "crossOrigin", default)]
    pub cross_origin: bool,
}

impl ClientData {
    pub fn parse(json: &[u8]) -> Option<Self> {
        serde_json::from_slice(json).ok()
    }
}

/// authenticatorData đã tách.
#[derive(Debug)]
pub struct AuthData {
    pub rp_id_hash: [u8; 32],
    pub flags: u8,
    pub sign_count: u32,
    /// Có khi đăng ký (cờ AT): id passkey và khóa công khai P-256 dạng 0x04‖x‖y.
    pub credential: Option<(Vec<u8>, [u8; 65])>,
}

impl AuthData {
    /// Người dùng có mặt (UP) và đã xác minh bằng Face ID / vân tay / PIN (UV).
    pub fn user_verified(&self) -> bool {
        self.flags & 0x01 != 0 && self.flags & 0x04 != 0
    }

    pub fn parse(b: &[u8]) -> Option<Self> {
        let rp_id_hash = b.get(..32)?.try_into().ok()?;
        let flags = *b.get(32)?;
        let sign_count = u32::from_be_bytes(b.get(33..37)?.try_into().ok()?);
        let credential = if flags & 0x40 != 0 {
            // aaguid (16) ‖ độ dài id (2) ‖ id ‖ khóa COSE
            let len = u16::from_be_bytes(b.get(53..55)?.try_into().ok()?) as usize;
            let id = b.get(55..55 + len)?.to_vec();
            let (cose, _) = Cbor::read(b.get(55 + len..)?)?;
            Some((id, cose_p256(&cose)?))
        } else {
            None
        };
        Some(AuthData { rp_id_hash, flags, sign_count, credential })
    }
}

/// attestationObject (CBOR) → authData. Không kiểm attestation (đăng ký với `attestation: "none"`).
pub fn attestation_auth_data(att: &[u8]) -> Option<Vec<u8>> {
    match Cbor::read(att)?.0.get("authData")? {
        Cbor::Bytes(b) => Some(b.clone()),
        _ => None,
    }
}

/// Khóa COSE EC2 / ES256 / P-256 → điểm không nén 0x04‖x‖y.
fn cose_p256(key: &Cbor) -> Option<[u8; 65]> {
    let int = |k| match key.get_int(k)? {
        Cbor::Int(v) => Some(*v),
        _ => None,
    };
    if int(1)? != 2 || int(3)? != -7 || int(-1)? != 1 {
        return None;
    }
    let (Cbor::Bytes(x), Cbor::Bytes(y)) = (key.get_int(-2)?, key.get_int(-3)?) else { return None };
    if x.len() != 32 || y.len() != 32 {
        return None;
    }
    let mut p = [4u8; 65];
    p[1..33].copy_from_slice(x);
    p[33..].copy_from_slice(y);
    Some(p)
}

/// Chữ ký ECDSA dạng DER (WebAuthn) → r‖s 64 byte (WebCrypto).
pub fn der_to_raw(sig: &[u8]) -> Option<[u8; 64]> {
    let mut out = [0u8; 64];
    // SEQUENCE { INTEGER r, INTEGER s }, độ dài một byte (chữ ký P-256 luôn < 128 byte)
    if sig.first()? != &0x30 || *sig.get(1)? as usize != sig.len() - 2 {
        return None;
    }
    let mut at = 2;
    for half in 0..2 {
        if sig.get(at)? != &0x02 {
            return None;
        }
        let len = *sig.get(at + 1)? as usize;
        let int = sig.get(at + 2..at + 2 + len)?;
        let int = match int {
            [0, rest @ ..] => rest, // số 0 đứng đầu để giữ dấu dương
            _ => int,
        };
        if int.len() > 32 {
            return None;
        }
        out[half * 32 + 32 - int.len()..(half + 1) * 32].copy_from_slice(int);
        at += 2 + len;
    }
    (at == sig.len()).then_some(out)
}

/// CBOR tối thiểu cho attestationObject và khóa COSE.
#[derive(Debug, Clone, PartialEq)]
enum Cbor {
    Int(i64),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Cbor>),
    Map(Vec<(Cbor, Cbor)>),
    Simple(u8),
}

impl Cbor {
    fn get(&self, key: &str) -> Option<&Cbor> {
        match self {
            Cbor::Map(m) => m.iter().find(|(k, _)| matches!(k, Cbor::Text(t) if t == key)).map(|(_, v)| v),
            _ => None,
        }
    }

    fn get_int(&self, key: i64) -> Option<&Cbor> {
        match self {
            Cbor::Map(m) => m.iter().find(|(k, _)| *k == Cbor::Int(key)).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Đọc một giá trị; trả kèm số byte đã dùng.
    fn read(b: &[u8]) -> Option<(Cbor, usize)> {
        Self::read_depth(b, 0)
    }

    fn read_depth(b: &[u8], depth: u8) -> Option<(Cbor, usize)> {
        if depth > 8 {
            return None;
        }
        let head = *b.first()?;
        let (major, info) = (head >> 5, head & 0x1f);
        let (arg, mut at) = match info {
            0..=23 => (info as u64, 1),
            24 => (*b.get(1)? as u64, 2),
            25 => (u16::from_be_bytes(b.get(1..3)?.try_into().ok()?) as u64, 3),
            26 => (u32::from_be_bytes(b.get(1..5)?.try_into().ok()?) as u64, 5),
            27 => (u64::from_be_bytes(b.get(1..9)?.try_into().ok()?), 9),
            _ => return None, // độ dài không xác định: authenticator không dùng
        };
        let take = |at: usize, n: u64| b.get(at..at.checked_add(usize::try_from(n).ok()?)?);
        let value = match major {
            0 => Cbor::Int(i64::try_from(arg).ok()?),
            1 => Cbor::Int(-1 - i64::try_from(arg).ok()?),
            2 => {
                let v = take(at, arg)?.to_vec();
                at += v.len();
                Cbor::Bytes(v)
            }
            3 => {
                let v = take(at, arg)?;
                at += v.len();
                Cbor::Text(String::from_utf8(v.to_vec()).ok()?)
            }
            4 | 5 => {
                if arg > 1024 {
                    return None;
                }
                let mut items = Vec::new();
                let n = if major == 5 { arg * 2 } else { arg };
                for _ in 0..n {
                    let (v, used) = Self::read_depth(b.get(at..)?, depth + 1)?;
                    items.push(v);
                    at += used;
                }
                if major == 4 {
                    Cbor::Array(items)
                } else {
                    let mut it = items.into_iter();
                    let mut m = Vec::new();
                    while let (Some(k), Some(v)) = (it.next(), it.next()) {
                        m.push((k, v));
                    }
                    Cbor::Map(m)
                }
            }
            7 => Cbor::Simple(arg as u8),
            _ => return None, // tag (6) không có trong dữ liệu passkey
        };
        Some((value, at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Khóa COSE mẫu: {1: 2, 3: -7, -1: 1, -2: x(32), -3: y(32)}
    fn cose(x: u8, y: u8) -> Vec<u8> {
        let mut c = vec![0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x58, 0x20];
        c.extend([x; 32]);
        c.extend([0x22, 0x58, 0x20]);
        c.extend([y; 32]);
        c
    }

    fn auth_data(flags: u8, cred: Option<&[u8]>) -> Vec<u8> {
        let mut a = vec![7u8; 32];
        a.push(flags);
        a.extend(5u32.to_be_bytes());
        if let Some(id) = cred {
            a.extend([0u8; 16]);
            a.extend((id.len() as u16).to_be_bytes());
            a.extend(id);
            a.extend(cose(1, 2));
        }
        a
    }

    #[test]
    fn base64url_round_trips() {
        for len in 0..40 {
            let b: Vec<u8> = (0..len).map(|i| (i * 37 % 256) as u8).collect();
            assert_eq!(b64url_decode(&b64url_encode(&b)).unwrap(), b);
        }
        assert_eq!(b64url_decode("aGk="), Some(b"hi".to_vec()));
        assert_eq!(b64url_decode("a+b"), None);
    }

    #[test]
    fn reads_registration() {
        let auth = auth_data(0x45, Some(b"cred-1"));
        // attestationObject: {"fmt": "none", "attStmt": {}, "authData": bytes}
        let mut att = vec![0xa3, 0x63];
        att.extend(b"fmt");
        att.extend([0x64]);
        att.extend(b"none");
        att.extend([0x67]);
        att.extend(b"attStmt");
        att.extend([0xa0, 0x68]);
        att.extend(b"authData");
        att.extend([0x59]);
        att.extend((auth.len() as u16).to_be_bytes());
        att.extend(&auth);

        let parsed = AuthData::parse(&attestation_auth_data(&att).unwrap()).unwrap();
        assert!(parsed.user_verified());
        assert_eq!(parsed.sign_count, 5);
        let (id, key) = parsed.credential.unwrap();
        assert_eq!(id, b"cred-1");
        assert_eq!(key[0], 4);
        assert_eq!(&key[1..33], &[1u8; 32]);
        assert_eq!(&key[33..], &[2u8; 32]);
    }

    #[test]
    fn reads_login_and_flags() {
        let a = AuthData::parse(&auth_data(0x05, None)).unwrap();
        assert!(a.user_verified() && a.credential.is_none());
        assert!(!AuthData::parse(&auth_data(0x01, None)).unwrap().user_verified()); // thiếu UV
        assert!(AuthData::parse(&[0; 36]).is_none()); // ngắn quá
    }

    #[test]
    fn rejects_non_p256_keys() {
        let mut rs = cose(1, 2);
        rs[4] = 0x27; // alg = -8 (EdDSA), không nhận
        assert!(cose_p256(&Cbor::read(&rs).unwrap().0).is_none());
    }

    #[test]
    fn converts_der_signatures() {
        // r có số 0 đứng đầu (33 byte), s ngắn (31 byte)
        let mut der = vec![0x30, 0x44, 0x02, 0x21, 0x00];
        der.extend([0x80; 32]);
        der.extend([0x02, 0x1f]);
        der.extend([0x11; 31]);
        let raw = der_to_raw(&der).unwrap();
        assert_eq!(&raw[..32], &[0x80; 32]);
        assert_eq!(raw[32], 0);
        assert_eq!(&raw[33..], &[0x11; 31]);
        assert!(der_to_raw(&der[..10]).is_none());
    }

    #[test]
    fn parses_client_data() {
        let c = ClientData::parse(br#"{"type":"webauthn.get","challenge":"abc","origin":"https://x.dev","crossOrigin":false}"#).unwrap();
        assert_eq!((c.kind.as_str(), c.challenge.as_str(), c.origin.as_str()), ("webauthn.get", "abc", "https://x.dev"));
    }
}
