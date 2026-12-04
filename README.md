# Capy Ví

<img src="crates/web/public/img/logo.png" alt="Capy Ví" width="300">

App ghi chi tiêu bằng ảnh cho iPhone. Là PWA viết bằng Rust, chạy trên Cloudflare.

- **Offline-first**: dữ liệu ghi vào IndexedDB trên máy trước, có mạng thì tự đồng bộ.
- **Cloudflare**: một Worker vừa phục vụ app vừa chạy API. Số liệu lưu ở D1, ảnh lưu ở R2 (nén ≈200 KB trước khi tải lên).
- **Đăng nhập** bằng Cloudflare Access (mã OTP qua email), không tự viết code đăng nhập.

## Cấu trúc

```
crates/
  core/  kiểu dữ liệu, định dạng tiền, thống kê, giao thức sync (có test)
  web/   app Leptos → WASM (Trunk): pages/, components/, db.rs (IndexedDB), camera.rs, sync.rs
  api/   Cloudflare Worker: /api/sync (D1), /api/photos/:id (R2), migrations/
prototype/  bản HTML phác thảo giao diện
```

## Chạy local

```sh
mise install                                  # Rust + Trunk
cd crates/web && trunk build                   # build app → crates/web/dist
cd ../api
npx wrangler d1 migrations apply capy-vi --local
npx wrangler dev                               # http://localhost:8787 (app + API, D1/R2 giả lập)
```

`crates/api/.dev.vars` đặt `DEV_USER` để chạy local mà không cần Access.
Test: `cargo test -p capy-core`.

## Deploy

```sh
cd crates/api
npx wrangler d1 create capy-vi                 # chép database_id vào wrangler.toml
npx wrangler r2 bucket create capy-vi-photos
npx wrangler d1 migrations apply capy-vi --remote
(cd ../web && trunk build --release) && npx wrangler deploy
```

Sau đó vào **Cloudflare dashboard → Workers → capy-vi → Settings → Domains & Routes** và bật
**Cloudflare Access** cho domain của Worker, rồi thêm email của bạn vào policy.
Nếu chưa bật Access thì API trả 401, nên không ai đọc được dữ liệu.

Trên iPhone: mở link bằng Safari → Chia sẻ → **Thêm vào MH chính**.
