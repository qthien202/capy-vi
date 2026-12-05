// App mở từ Màn hình chính trên iOS không tải lại khi quay về từ nền, nên cứ chạy bản cũ trong bộ nhớ.
// Mỗi lần app hiện lại (cách lần kiểm trước ≥ 1 phút): tải trang chủ, so tên file WASM (có hash của bản
// build); khác → tải lại app. Không tải lại giữa lúc đang chụp / sửa một khoản chi để khỏi mất dữ liệu đang nhập.
(() => {
  const mine = () => document.querySelector('link[href$="_bg.wasm"]')?.getAttribute('href');
  const busy = () => /^\/(capture|expense\/)/.test(location.pathname) || document.querySelector('dialog[open]');
  let last = Date.now();

  async function check() {
    if (document.visibilityState !== 'visible' || Date.now() - last < 60_000 || busy()) return;
    last = Date.now();
    try {
      const html = await (await fetch('/', { cache: 'no-store' })).text();
      const live = html.match(/href="([^"]+_bg\.wasm)"/)?.[1];
      if (live && mine() && live !== mine()) location.reload();
    } catch { /* offline: thử lại lần sau */ }
  }

  document.addEventListener('visibilitychange', check);
})();
