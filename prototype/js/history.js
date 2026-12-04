// Lịch ảnh tháng 11/2026 — dữ liệu mẫu, chạm một ngày để xem ảnh ngày đó.
const POOL = [
  ['food', 'Bánh mì', 25000], ['drink', 'Cà phê', 29000], ['boba', 'Trà sữa', 45000],
  ['food', 'Phở bò', 55000], ['ride', 'Grab', 41000], ['shop', 'Sổ tay', 60000],
  ['drink', 'Trà đào', 35000], ['food', 'Cơm tấm', 45000], ['shop', 'Kẹp tóc', 45000],
];
const EMPTY_DAYS = new Set([9, 17, 23]);
const FIRST_WEEKDAY = 6; // 1/11/2026 là Chủ nhật → ô thứ 7 khi tuần bắt đầu từ T2
const WEEKDAY_NAMES = ['Chủ nhật', 'Thứ Hai', 'Thứ Ba', 'Thứ Tư', 'Thứ Năm', 'Thứ Sáu', 'Thứ Bảy'];

const itemsFor = (d) => EMPTY_DAYS.has(d) ? []
  : Array.from({ length: 1 + (d % 3) }, (_, i) => POOL[(d * 7 + i * 3) % POOL.length]);

const fmt = (n) => n.toLocaleString('vi-VN') + 'đ';
const icon = (id) => `<svg class="i" aria-hidden="true"><use href="img/icons.svg#${id}"/></svg>`;
const tint = (cat) => `--c:var(--${cat});--i:var(--${cat}-ink)`;

const daysEl = document.getElementById('days');
let total = 0;
let html = '<span></span>'.repeat(FIRST_WEEKDAY);

for (let d = 1; d <= 30; d++) {
  const items = itemsFor(d);
  total += items.length;
  html += items.length
    ? `<button class="day has" type="button" data-day="${d}" aria-pressed="false" aria-label="Ngày ${d}, ${items.length} ảnh" style="${tint(items[0][0])};--d:${d * 18}ms">
         <span class="n">${d}</span>${icon(items[0][0])}${items.length > 1 ? `<span class="badge">${items.length}</span>` : ''}
       </button>`
    : `<span class="day">${d}</span>`;
}
daysEl.innerHTML = html;
document.getElementById('photo-days').textContent = 30 - EMPTY_DAYS.size;
document.getElementById('photo-count').textContent = total;

function select(d) {
  daysEl.querySelectorAll('[aria-pressed="true"]').forEach((b) => b.setAttribute('aria-pressed', 'false'));
  daysEl.querySelector(`[data-day="${d}"]`).setAttribute('aria-pressed', 'true');

  const items = itemsFor(d);
  const weekday = WEEKDAY_NAMES[new Date(2026, 10, d).getDay()];
  document.getElementById('day-title').textContent = `${weekday}, ${d}/11`;
  document.getElementById('day-total').textContent = fmt(items.reduce((s, it) => s + it[2], 0));
  document.getElementById('day-photos').innerHTML = items.map(([cat, label, price], i) => `
    <figure class="polaroid" style="--t:${i % 2 ? 3 : -3}deg;animation-delay:${i * 80}ms,${0.6 + i * 1.3}s">
      <div class="photo" style="${tint(cat)}"><svg aria-hidden="true"><use href="img/icons.svg#${cat}"/></svg></div>
      <figcaption>${label}<span class="price">${fmt(price)}</span></figcaption>
    </figure>`).join('');
}

daysEl.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-day]');
  if (btn) select(Number(btn.dataset.day));
});

select(28);
