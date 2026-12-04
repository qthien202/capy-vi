// Đọc chữ trong ảnh ngay trên máy bằng Tesseract.js (tự host trong /ocr nên chạy được khi offline,
// ảnh không rời máy). Thư viện (~5 MB) chỉ được nạp ở lần dùng đầu; service worker giữ lại sau đó.
// window.capyOcr(blob) → Promise<string>; window.capyOcrWarm() nạp sẵn khi mở màn chụp.
let ready;

function worker() {
  ready ??= new Promise((ok, fail) => {
    const s = document.createElement('script');
    s.src = '/ocr/tesseract.min.js';
    s.onload = ok;
    s.onerror = fail;
    document.head.append(s);
  })
    .then(() => Tesseract.createWorker('vie', 1, {
      workerPath: '/ocr/worker.min.js',
      corePath: '/ocr',
      langPath: '/ocr',
      cacheMethod: 'none', // service worker đã cache file; khỏi chép thêm vào IndexedDB
    }))
    .catch((e) => { ready = undefined; throw e; });
  return ready;
}

window.capyOcrWarm = () => { worker().catch(() => {}); };
window.capyOcr = async (blob) => (await (await worker()).recognize(blob)).data.text;
