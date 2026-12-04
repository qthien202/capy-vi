-- Đăng nhập bằng passkey thay Cloudflare Access: tài khoản là id ngẫu nhiên, không email.
CREATE TABLE users (
  id         TEXT    PRIMARY KEY,
  created_at INTEGER NOT NULL
);

-- Passkey của từng tài khoản: khóa công khai P-256 (base64url 0x04‖x‖y).
CREATE TABLE credentials (
  id         TEXT    PRIMARY KEY,
  user_id    TEXT    NOT NULL,
  public_key TEXT    NOT NULL,
  sign_count INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE INDEX credentials_user ON credentials (user_id);

-- Phiên đăng nhập: chỉ lưu SHA-256 của token trong cookie (lộ DB không lộ phiên).
CREATE TABLE sessions (
  token_hash TEXT    PRIMARY KEY,
  user_id    TEXT    NOT NULL,
  expires    INTEGER NOT NULL
);

-- Challenge dùng một lần cho mỗi lần đăng ký / đăng nhập, hết hạn sau 5 phút.
CREATE TABLE challenges (
  value   TEXT    PRIMARY KEY,
  expires INTEGER NOT NULL
);
