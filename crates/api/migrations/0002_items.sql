-- Các món đã mua của khoản chi (JSON: [{"name","qty","price"}]), đọc từ hóa đơn hoặc nhập tay.
ALTER TABLE expenses ADD COLUMN items TEXT NOT NULL DEFAULT '[]';
