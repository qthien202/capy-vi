// App mở từ Màn hình chính trên iOS không tải lại khi quay về từ nền, nên cứ chạy bản cũ trong bộ nhớ.
// Mỗi lần app hiện lại (cách lần kiểm trước ≥ 1 phút): tải trang chủ, so các file có hash của bản build
// (WASM, JS, CSS); khác → tải lại app. Không tải lại khi đang chụp / sửa khoản chi, mở sheet hay đang gõ.
(() => {
  // Tên file Trunk gắn hash 16 ký tự: capy-web-<hash>.js, app-<hash>.css, …_bg.wasm
  const hashed = (html) => [...html.matchAll(/(?:href|src)="(\/[^"]+-[0-9a-f]{16}[^"]*)"/g)].map((m) => m[1]).sort().join(' ');
  const busy = () => /^\/(capture|expense\/)/.test(location.pathname) || document.querySelector('dialog[open]')
    || document.activeElement?.matches('input, textarea');
  let last = Date.now();

  async function check() {
    if (document.visibilityState !== 'visible' || Date.now() - last < 60_000 || busy()) return;
    last = Date.now();
    try {
      const html = await (await fetch('/', { cache: 'no-store' })).text();
      const live = hashed(html), mine = hashed(document.documentElement.outerHTML);
      if (live && mine && live !== mine) location.reload();
    } catch { /* offline: thử lại lần sau */ }
  }

  document.addEventListener('visibilitychange', check);
})();
