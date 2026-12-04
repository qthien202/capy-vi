# Capy Ví

<img src="crates/web/public/img/logo.png" alt="Capy Ví" width="300">

A photo-first expense tracker for iPhone. It is a PWA written in Rust and runs on Cloudflare.

- **Offline-first**: expenses are written to IndexedDB on the device first and sync automatically when online.
- **Cloudflare**: Pages serves the app at `capy-vi.pages.dev` and proxies `/api/*` to a Worker over a service binding. Records live in D1; photos live in Workers KV, compressed to about 200 KB on the device before upload. Both fit the free plan, no payment card needed.
- **On-device OCR**: after a photo is taken, Tesseract.js (self-hosted in `crates/web/public/ocr`, Vietnamese model) reads the text on the phone itself, fills in the receipt total and lets you tap a line to use it as the note. Works offline; the photo never leaves the device for this.
- **Sign-in** uses passkeys only (Face ID on iPhone, fingerprint / screen lock on Android): no email, no password. One prompt signs in and unlocks the encrypted data. The Worker checks the passkey's ES256 signature itself and keeps a session cookie (HttpOnly, one year; D1 stores only its SHA-256). A sign-in screen appears at launch when the server reports no session: pick a username (3–24 chars, a-z 0-9 . _, unique; it also names the passkey in the Passwords app) to sign up, or sign in with one tap (typing the username is optional and must match). Offline, the app opens normally and signs in later.
- **Open sign-up on the free plan**: everyone shares one Cloudflare free quota (KV: 1,000 photo writes a day), so the Worker limits sign-in calls per IP (IPv6 per /64) and API calls per account (Cloudflare rate limiting, no D1 writes), and sets daily quotas on new accounts (per IP and in total), changes and photos per account, plus totals for accounts and photos per account. Sign-in challenges are HMAC-signed, so handing one out writes nothing. Tune them in `crates/api/wrangler.toml` (`[vars]`, `[[ratelimits]]`). Over a limit, data stays on the device and is sent later.
- **End-to-end encryption**: expenses and photos are encrypted on the device (AES-GCM 256) before upload; the server only stores ids, edit times and ciphertext. The data key is wrapped with a key derived from the user's passkey (WebAuthn PRF, Face ID / fingerprint), so no password is needed and a new device unlocks with the same synced passkey (iCloud Keychain / Google Password Manager). Needs iOS 18+ or a recent Android Chrome. Losing every passkey means the server copy cannot be read; data still on a device stays readable there. A brand-new device trusts the newest version the server returns, so a malicious server could hand it an older copy of a record; devices that already hold the record keep the newer one. See `crates/web/public/vault.js`.

## Layout

```
crates/
  core/  shared types, money formatting, stats, sync protocol, WebAuthn parsing (with tests)
  web/   Leptos → WASM app (Trunk): pages/, components/, db.rs (IndexedDB), camera.rs, sync.rs
         functions/api/[[path]].js forwards /api/* to the Worker (Pages Function)
  api/   Cloudflare Worker: /api/auth/* (passkeys), /api/sync (D1), /api/photos/:id (KV), migrations/
```

## Run locally

```sh
mise install                                  # Rust + Trunk
cd crates/web && trunk build                   # builds the app into crates/web/dist
cd ../api
npx wrangler d1 migrations apply capy-vi --local
npx wrangler dev                               # http://localhost:8787 (app + API, local D1/KV)
```

Passkeys need a secure origin: use `http://localhost:8787`, not an IP address.
Put `AUTH_SECRET=<random hex>` in `crates/api/.dev.vars` (not committed).
Tests: `cargo test -p capy-core`.

## Deploy

```sh
cd crates/api
npx wrangler d1 create capy-vi                 # copy database_id into wrangler.toml
npx wrangler kv namespace create PHOTOS        # copy the id into [[kv_namespaces]] in wrangler.toml
npx wrangler d1 migrations apply capy-vi --remote
openssl rand -hex 32 | npx wrangler secret put AUTH_SECRET   # signs sign-in challenges; once
(cd ../web && trunk build --release)           # build first: wrangler.toml [assets] points at web/dist
npx wrangler deploy                            # API Worker (no public workers.dev URL)
cd ../web && npx wrangler pages deploy --branch main   # app at https://capy-vi.pages.dev
```

On iPhone: open the link in Safari → Share → **Add to Home Screen**, then open the app from the Home
Screen and sign in once inside it. Home Screen apps keep their own cookies, separate from Safari, but
the passkey itself is shared through iCloud Keychain. Passkeys are tied to the domain: moving to a
custom domain means creating new passkeys.
