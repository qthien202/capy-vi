// Luồng chụp → nhập → xong. Bước hiện tại nằm ở body[data-step].
const $ = (s) => document.querySelector(s);
const video = $('#video');
const amountInput = $('#amount');
const REMAINING_TODAY = 115000; // ponytail: số cứng cho prototype, bản thật lấy từ ngân sách

let stream = null;
let facing = 'environment';

const parse = (s) => Number(String(s).replace(/\D/g, '')) || 0;
const fmt = (n) => n.toLocaleString('vi-VN');

async function startCamera() {
  stopCamera();
  try {
    stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: facing }, audio: false });
    video.srcObject = stream;
    document.body.dataset.cam = 'on';
  } catch {
    document.body.dataset.cam = 'off'; // không có quyền / không có camera → chọn ảnh từ thư viện
  }
}

function stopCamera() {
  stream?.getTracks().forEach((t) => t.stop());
  stream = null;
}

function go(step) {
  document.body.dataset.step = step;
  if (step === 'camera') startCamera(); else stopCamera();
}

function showShot(src) {
  const img = $('#shot');
  if (src) img.src = src; else img.removeAttribute('src');
  document.body.dataset.shot = src ? 'yes' : 'no';
  go('form');
}

$('#shutter').addEventListener('click', () => {
  document.body.classList.remove('flashing');
  void document.body.offsetWidth; // restart animation
  document.body.classList.add('flashing');

  let src = null;
  if (video.videoWidth) {
    const c = document.createElement('canvas');
    c.width = video.videoWidth;
    c.height = video.videoHeight;
    c.getContext('2d').drawImage(video, 0, 0);
    src = c.toDataURL('image/jpeg', 0.85);
  }
  setTimeout(() => showShot(src), 250);
});

$('#pick').addEventListener('change', (e) => {
  const file = e.target.files[0];
  if (file) showShot(URL.createObjectURL(file));
});

$('#flip').addEventListener('click', () => {
  facing = facing === 'environment' ? 'user' : 'environment';
  startCamera();
});

$('#flash').addEventListener('click', (e) => {
  const btn = e.currentTarget;
  btn.setAttribute('aria-pressed', btn.getAttribute('aria-pressed') !== 'true');
});

amountInput.addEventListener('input', () => {
  amountInput.value = parse(amountInput.value) ? fmt(parse(amountInput.value)) : '';
});

document.querySelectorAll('[data-add]').forEach((b) => b.addEventListener('click', () => {
  const add = Number(b.dataset.add);
  amountInput.value = add ? fmt(parse(amountInput.value) + add) : '';
}));

$('#save').addEventListener('click', () => {
  const amount = parse(amountInput.value);
  if (!amount) { amountInput.focus(); return; }
  const cat = document.querySelector('input[name="cat"]:checked').value;
  $('#done-amount').textContent = `−${fmt(amount)}đ`;
  $('#done-detail').textContent = `${cat} · hôm nay còn ${fmt(REMAINING_TODAY - amount)}đ`;
  go('done');
});

document.querySelectorAll('[data-go]').forEach((b) => b.addEventListener('click', () => go(b.dataset.go)));

go('camera');
