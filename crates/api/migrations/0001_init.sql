-- Khoản chi của từng người dùng (user_id = email từ Cloudflare Access).
CREATE TABLE expenses (
  user_id    TEXT    NOT NULL,
  id         TEXT    NOT NULL,
  amount     INTEGER NOT NULL,
  category   TEXT    NOT NULL,
  note       TEXT    NOT NULL DEFAULT '',
  spent_at   INTEGER NOT NULL,
  photo_id   TEXT,
  updated_at INTEGER NOT NULL,
  deleted    INTEGER NOT NULL DEFAULT 0,
  -- Số thứ tự tăng dần theo người dùng, gán lúc ghi: client kéo các dòng có seq > con trỏ.
  seq        INTEGER NOT NULL,
  PRIMARY KEY (user_id, id)
);

CREATE INDEX expenses_user_seq ON expenses (user_id, seq);
