// <tab-bar active="home|history|stats|budget"> — thanh tab Liquid Glass dùng chung.
{ // block scope: tránh đụng tên với script của từng trang
const TABS = [
  ['home', 'Hôm nay', 'index.html', 'home'],
  ['history', 'Lịch ảnh', 'history.html', 'calendar'],
  ['stats', 'Thống kê', 'stats.html', 'chart'],
  ['budget', 'Ngân sách', '#', 'wallet'], // ponytail: chưa có trang
];

const icon = (id) => `<svg class="i" aria-hidden="true"><use href="img/icons.svg#${id}"/></svg>`;

customElements.define('tab-bar', class extends HTMLElement {
  connectedCallback() {
    const activeIdx = TABS.findIndex((t) => t[0] === this.getAttribute('active'));
    this.innerHTML = `
      <nav class="tabs glass" aria-label="Điều hướng chính" style="--idx:${activeIdx}">
        <span class="lens" aria-hidden="true"></span>
        ${TABS.map(([id, label, href, ic], i) =>
          `<a href="${href}" data-idx="${i}"${i === activeIdx ? ' aria-current="page"' : ''}>${icon(ic)}<span>${label}</span></a>`).join('')}
      </nav>
      <a class="cam glass" href="capture.html" aria-label="Chụp chi tiêu">${icon('camera')}</a>`;

    const tabs = this.querySelector('.tabs');
    const lens = this.querySelector('.lens');

    // Trượt bong bóng kính sang tab mới rồi mới chuyển trang, như tab bar native.
    tabs.addEventListener('click', (e) => {
      const a = e.target.closest('a');
      if (!a || a.hasAttribute('aria-current')) return;
      e.preventDefault();
      if (a.getAttribute('href') === '#') return;
      tabs.style.setProperty('--idx', a.dataset.idx);
      lens.classList.remove('moving');
      void lens.offsetWidth;
      lens.classList.add('moving');
      setTimeout(() => { location.href = a.href; }, 260);
    });

    // Quay lại bằng nút Back (bfcache) → đặt bong bóng về đúng tab.
    addEventListener('pageshow', () => tabs.style.setProperty('--idx', activeIdx));
  }
});
}
