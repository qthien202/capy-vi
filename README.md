# Capy Ví

<img src="crates/web/public/img/logo.png" alt="Capy Ví" width="300">

A photo-first expense tracker for iPhone. It is a PWA written in Rust and runs on Cloudflare.

- **Offline-first**: expenses are written to IndexedDB on the device first and sync automatically when online.
- **Cloudflare**: Pages serves the app at `capy-vi.pages.dev` and proxies `/api/*` to a Worker over a service binding. Records live in D1; photos live in Workers KV, compressed to about 200 KB on the device before upload. Both fit the free plan, no payment card needed.
- **On-device OCR**: after a photo is taken, Tesseract.js (self-hosted in `crates/web/public/ocr`, Vietnamese model) reads the text on the phone itself, fills in the receipt total and lets you tap a line to use it as the note. Works offline; the photo never leaves the device for this.
- **Sign-in** is handled by Cloudflare Access (one-time code by email), so the app has no login code of its own.
- **End-to-end encryption**: expenses and photos are encrypted on the device (AES-GCM 256) before upload; the server only stores ids, edit times and ciphertext. The data key is wrapped with a key derived from the user's passkey (WebAuthn PRF, Face ID / fingerprint), so no password is needed and a new device unlocks with the same synced passkey (iCloud Keychain / Google Password Manager). Needs iOS 18+ or a recent Android Chrome. Losing every passkey means the server copy cannot be read; data still on a device stays readable there. A brand-new device trusts the newest version the server returns, so a malicious server could hand it an older copy of a record; devices that already hold the record keep the newer one. See `crates/web/public/vault.js`.

## Layout

```
crates/
  core/  shared types, money formatting, stats, sync protocol, JWT parsing (with tests)
  web/   Leptos → WASM app (Trunk): pages/, components/, db.rs (IndexedDB), camera.rs, sync.rs
         functions/api/[[path]].js forwards /api/* to the Worker (Pages Function)
  api/   Cloudflare Worker: /api/sync (D1), /api/photos/:id (KV), migrations/
```

## Run locally

```sh
mise install                                  # Rust + Trunk
cd crates/web && trunk build                   # builds the app into crates/web/dist
cd ../api
npx wrangler d1 migrations apply capy-vi --local
npx wrangler dev                               # http://localhost:8787 (app + API, local D1/KV)
```

`crates/api/.dev.vars` sets `DEV_USER` so the API works locally without Access.
Tests: `cargo test -p capy-core`.

## Deploy

```sh
cd crates/api
npx wrangler d1 create capy-vi                 # copy database_id into wrangler.toml
npx wrangler kv namespace create PHOTOS        # copy the id into [[kv_namespaces]] in wrangler.toml
npx wrangler d1 migrations apply capy-vi --remote
(cd ../web && trunk build --release)           # build first: wrangler.toml [assets] points at web/dist
npx wrangler deploy                            # API Worker (no public workers.dev URL)
cd ../web && npx wrangler pages deploy --branch main   # app at https://capy-vi.pages.dev
```

Turn on sign-in: **Zero Trust → Access → Applications → Add (Self-hosted)** for `capy-vi.pages.dev`
(or a custom domain), with a policy that allows only your email.
Then fill in `crates/api/wrangler.toml` and deploy the Worker again:

- `ACCESS_TEAM_DOMAIN` = `<team>.cloudflareaccess.com`
- `ACCESS_AUD` = the *Application Audience (AUD) Tag* of that Access application

The Worker verifies the signature of the `Cf-Access-Jwt-Assertion` JWT itself and never trusts the
email header, so any request that did not come through Access gets a 401, including before Access is
configured. Never set `DEV_USER` in production.

On iPhone: open the link in Safari → Share → **Add to Home Screen**, then open the app from the Home
Screen and sign in once inside it. Home Screen apps keep their own cookies, separate from Safari.
Set the Access **Session Duration** long (for example one month) to sign in less often. When the
session expires, the **Ngân sách** (Budget) tab shows a **Đăng nhập** (Sign in) button. If iOS has fully closed the
app and you reopen it while online, the sign-in page appears at launch; offline, the app still opens
and records expenses, and syncs once you sign in again.
