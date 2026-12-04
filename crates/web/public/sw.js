// Service worker: giữ vỏ app (HTML, WASM, CSS, ảnh tĩnh) để mở được khi không có mạng.
// Dữ liệu đã nằm trong IndexedDB nên không cần cache API.
// (Service worker bắt buộc là JS; logic app vẫn ở Rust/WASM.)
const CACHE = 'capy-v1';

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(
  caches.keys()
    .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
    .then(() => self.clients.claim()),
));

self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.origin !== location.origin || url.pathname.startsWith('/api/')) return;

  // Trang: ưu tiên mạng để có bản mới, mất mạng thì dùng bản đã lưu.
  // File tĩnh (tên có hash từ Trunk): ưu tiên cache.
  const networkFirst = e.request.mode === 'navigate';
  e.respondWith(networkFirst ? fromNetwork(e.request) : fromCache(e.request));
});

async function fromNetwork(req) {
  try {
    const res = await fetch(req);
    (await caches.open(CACHE)).put('/', res.clone());
    return res;
  } catch {
    return (await caches.match('/')) ?? Response.error();
  }
}

async function fromCache(req) {
  const hit = await caches.match(req);
  if (hit) return hit;
  const res = await fetch(req);
  if (res.ok) (await caches.open(CACHE)).put(req, res.clone());
  return res;
}
