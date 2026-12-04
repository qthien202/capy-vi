-- Tên đăng nhập (chữ thường a-z 0-9 . _, 3–24 ký tự), không trùng. Tài khoản cũ để NULL.
ALTER TABLE users ADD COLUMN name TEXT;
CREATE UNIQUE INDEX users_name ON users (name);
