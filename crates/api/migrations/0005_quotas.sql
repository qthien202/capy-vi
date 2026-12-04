-- Hạn mức theo ngày (UTC) cho đăng ký mở: mọi người dùng chung gói free của D1/KV.
-- key: "photo:<id tài khoản>" (ảnh tải lên) hoặc "signup:<sha256 IP>" (tài khoản mới).
CREATE TABLE quotas (
  key TEXT    NOT NULL,
  day INTEGER NOT NULL,
  n   INTEGER NOT NULL,
  PRIMARY KEY (key, day)
);
