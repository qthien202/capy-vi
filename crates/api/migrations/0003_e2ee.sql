-- Mã hóa đầu-cuối: server chỉ giữ id, thời điểm sửa và bản mã; không còn cột số tiền/ghi chú.
-- Bảng cũ chưa từng có dữ liệu trên production (Access chưa bật, đã kiểm: 0 dòng) nên bỏ luôn.
DROP TABLE expenses;

CREATE TABLE records (
  user_id    TEXT    NOT NULL,
  id         TEXT    NOT NULL,
  updated_at INTEGER NOT NULL,
  data       TEXT    NOT NULL,
  seq        INTEGER NOT NULL,
  PRIMARY KEY (user_id, id)
);
CREATE INDEX records_user_seq ON records (user_id, seq);

-- Khóa dữ liệu của người dùng, bọc bằng từng passkey (server không mở được).
CREATE TABLE key_slots (
  user_id    TEXT NOT NULL,
  credential TEXT NOT NULL,
  wrapped    TEXT NOT NULL,
  PRIMARY KEY (user_id, credential)
);
