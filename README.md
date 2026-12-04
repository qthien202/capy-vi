# Capy Ví

<img src="crates/web/public/img/logo.png" alt="Capy Ví" width="300">

App ghi chi tiêu bằng ảnh cho iPhone. Là PWA viết bằng Rust, chạy trên Cloudflare.

- **Offline-first**: dữ liệu ghi vào IndexedDB trên máy trước, có mạng thì tự đồng bộ.
- **Cloudflare**: một Worker vừa phục vụ app vừa chạy API. Số liệu lưu ở D1, ảnh lưu ở Workers KV (nén ≈200 KB trước khi tải lên). Cả hai nằm trong gói free, không cần thẻ.
- **Đăng nhập** bằng Cloudflare Access (mã OTP qua email), không tự viết code đăng nhập.

## Cấu trúc

```
crates/
  core/  kiểu dữ liệu, định dạng tiền, thống kê, giao thức sync (có test)
  web/   app Leptos → WASM (Trunk): pages/, components/, db.rs (IndexedDB), camera.rs, sync.rs
  api/   Cloudflare Worker: /api/sync (D1), /api/photos/:id (KV), migrations/
prototype/  bản HTML phác thảo giao diện
```

## Chạy local

```sh
mise install                                  # Rust + Trunk
cd crates/web && trunk build                   # build app → crates/web/dist
cd ../api
npx wrangler d1 migrations apply capy-vi --local
npx wrangler dev                               # http://localhost:8787 (app + API, D1/KV giả lập)
```

`crates/api/.dev.vars` đặt `DEV_USER` để chạy local mà không cần Access.
Test: `cargo test -p capy-core`.

## Deploy

```sh
cd crates/api
npx wrangler d1 create capy-vi                 # chép database_id vào wrangler.toml
npx wrangler kv namespace create PHOTOS        # chép id vào [[kv_namespaces]] trong wrangler.toml
npx wrangler d1 migrations apply capy-vi --remote
(cd ../web && trunk build --release) && npx wrangler deploy
```

Bật đăng nhập: **Zero Trust → Access → Applications → Add (Self-hosted)** cho domain của Worker
(`capy-vi.<subdomain>.workers.dev` hoặc domain riêng), policy chỉ cho email của bạn. Rồi điền vào
`crates/api/wrangler.toml` và deploy lại:

- `ACCESS_TEAM_DOMAIN` = `<team>.cloudflareaccess.com`
- `ACCESS_AUD` = *Application Audience (AUD) Tag* của app vừa tạo

Worker tự kiểm chữ ký JWT `Cf-Access-Jwt-Assertion` (không tin header email), nên request không qua
Access — kể cả trong lúc chưa cấu hình xong — đều bị trả 401. Không đặt `DEV_USER` trên production.

Trên iPhone: mở link bằng Safari → Chia sẻ → **Thêm vào MH chính**, rồi mở app từ màn hình chính và
đăng nhập một lần ngay trong app. App trên MH chính có cookie riêng, không dùng chung với Safari.
Nên đặt **Session Duration** của Access dài (vd. 1 tháng) để ít phải đăng nhập lại. Khi hết phiên, tab
Ngân sách hiện nút **Đăng nhập**. Nếu app bị iOS tắt hẳn rồi mở lại khi có mạng, trang đăng nhập hiện
ngay lúc mở; khi offline thì app vẫn mở và ghi chi tiêu bình thường, đồng bộ sau khi đăng nhập lại.
