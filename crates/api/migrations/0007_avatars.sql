-- Avatar hoạt hình người dùng chọn (số thứ tự trong bộ /img/avatars/<n>.svg).
ALTER TABLE users ADD COLUMN avatar INTEGER NOT NULL DEFAULT 0;
