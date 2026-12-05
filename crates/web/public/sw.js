// Service worker: giữ vỏ app (HTML, WASM, CSS, ảnh tĩnh) để mở được khi không có mạng.
// Dữ liệu đã nằm trong IndexedDB nên không cần cache API.
// (Service worker bắt buộc là JS; logic app vẫn ở Rust/WASM.)
const CACHE = 'capy-v1';
// Thư viện OCR (~5 MB) không đổi giữa các bản build → cache riêng, không xóa khi deploy.
// Đổi tên (v2…) khi thay file trong public/ocr.
const OCR = 'capy-ocr-v1';

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(
  caches.keys()
    .then((keys) => Promise.all(keys.filter((k) => k !== CACHE && k !== OCR).map((k) => caches.delete(k))))
    .then(() => self.clients.claim()),
));

self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.origin !== location.origin || url.pathname.startsWith('/api/')) return;
  // Kiểm bản mới (update.js) phải hỏi thẳng server, không lấy vỏ app trong cache.
  if (e.request.cache === 'no-store') return;

  // Trang: ưu tiên mạng để có bản mới, mất mạng thì dùng bản đã lưu.
  // File tĩnh (tên có hash từ Trunk): ưu tiên cache.
  const networkFirst = e.request.mode === 'navigate';
  e.respondWith(networkFirst ? fromNetwork(e.request) : fromCache(e.request, url.pathname.startsWith('/ocr/') ? OCR : CACHE));
});

async function fromNetwork(req) {
  let res;
  try {
    res = await fetch(req);
  } catch {
    return (await caches.match('/')) ?? Response.error();
  }
  // Chỉ lưu vỏ app thật: không lưu trang lỗi 5xx/404 hay chuyển hướng đăng nhập của Access.
  if (res.ok && res.type === 'basic') {
    const html = await res.clone().text();
    const old = await caches.match('/');
    // HTML đổi = bản build mới (tên file hash mới) → xóa file cũ để cache không phình qua mỗi lần deploy.
    if (!old || (await old.text()) !== html) {
      await caches.delete(CACHE);
      await (await caches.open(CACHE)).put('/', res.clone());
    }
  }
  return res;
}

async function fromCache(req, name) {
  const hit = await caches.match(req);
  if (hit) return hit;
  const res = await fetch(req);
  if (res.ok) await (await caches.open(name)).put(req, res.clone());
  return res;
}
