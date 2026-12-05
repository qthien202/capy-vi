// Vẽ thẻ recap thành ảnh PNG (1080×1350) rồi mở bảng chia sẻ của máy; không chia sẻ được thì tải về.
(() => {
  const INK = '#1B2340', BG = '#FBF6EC';

  const img = (svg) => new Promise((ok, fail) => {
    const i = new Image();
    i.onload = () => ok(i);
    i.onerror = fail;
    i.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  });

  // Thẻ đồ chơi: nền màu, viền mực, bóng cứng phía dưới.
  function toy(c, x, y, w, h, r, fill) {
    c.fillStyle = INK;
    c.beginPath(); c.roundRect(x, y + 14, w, h, r); c.fill();
    c.fillStyle = fill;
    c.beginPath(); c.roundRect(x, y, w, h, r); c.fill();
    c.lineWidth = 7; c.strokeStyle = INK; c.stroke();
  }

  async function recap({ period, total, change, grade, lines, svg, color }) {
    await document.fonts.ready;
    const cv = document.createElement('canvas');
    cv.width = 1080; cv.height = 1350;
    const c = cv.getContext('2d');
    c.fillStyle = BG; c.fillRect(0, 0, 1080, 1350);
    toy(c, 80, 80, 920, 1150, 72, color);

    c.fillStyle = INK; c.textAlign = 'center';
    c.font = '800 54px Nunito, system-ui, sans-serif';
    c.fillText('Recap ' + period, 540, 200);
    c.drawImage(await img(svg), 390, 240, 300, 285);
    c.font = '800 132px "Baloo 2", system-ui, sans-serif';
    c.fillText(total, 540, 680);
    c.font = '700 46px Nunito, system-ui, sans-serif';
    if (change) c.fillText(change, 540, 760);

    // Điểm của Capy
    c.beginPath(); c.arc(540, 900, 86, 0, Math.PI * 2);
    c.fillStyle = '#FFFFFF'; c.fill(); c.lineWidth = 7; c.stroke();
    c.fillStyle = INK; c.font = '800 110px "Baloo 2", system-ui, sans-serif';
    c.textBaseline = 'middle'; c.fillText(grade, 540, 910); c.textBaseline = 'alphabetic';

    c.font = '700 42px Nunito, system-ui, sans-serif';
    lines.slice(0, 3).forEach((l, i) => c.fillText(l, 540, 1060 + i * 60));
    c.font = '800 40px "Baloo 2", system-ui, sans-serif';
    c.fillText('Capy Ví · chụp là nhớ, tiêu là biết', 540, 1305);

    const blob = await new Promise((ok) => cv.toBlob(ok, 'image/png'));
    const file = new File([blob], `capy-recap.png`, { type: 'image/png' });
    if (navigator.canShare?.({ files: [file] })) {
      try {
        await navigator.share({ files: [file] });
        return;
      } catch (e) {
        if (e.name === 'AbortError') return; // người dùng hủy
        // NotAllowedError: Safari hết "lượt chạm" trong lúc vẽ ảnh → tải về thay vì im lặng.
      }
    }
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob); a.download = file.name; a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
  }

  window.capyShare = { recap };
})();
