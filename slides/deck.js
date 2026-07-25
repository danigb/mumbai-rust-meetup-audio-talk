/* deck.js — slide navigation only.
   Dark mode ('d') and the invideo lockup are handled by theme.js.
   Keys: → / space / ↓  next · ← / ↑  back · Home/End · f fullscreen · o overview */
(function () {
  const deck = document.querySelector('.deck');
  const slides = [...deck.querySelectorAll('.slide')];
  const hud = document.querySelector('.hud');
  const prog = document.querySelector('.progress');
  let i = 0;

  function show(n) {
    i = Math.max(0, Math.min(slides.length - 1, n));
    slides.forEach((s, k) => s.classList.toggle('active', k === i));
    if (hud) hud.textContent = (i + 1) + ' / ' + slides.length;
    if (prog) prog.style.width = ((i + 1) / slides.length * 100) + '%';
    if (!document.body.classList.contains('overview')) location.hash = i + 1;
  }

  function overview() {
    document.body.classList.toggle('overview');
    if (!document.body.classList.contains('overview')) show(i);
  }

  addEventListener('keydown', function (e) {
    if (['ArrowRight', ' ', 'ArrowDown', 'PageDown'].includes(e.key)) { e.preventDefault(); show(i + 1); }
    else if (['ArrowLeft', 'ArrowUp', 'PageUp'].includes(e.key)) { e.preventDefault(); show(i - 1); }
    else if (e.key === 'Home') show(0);
    else if (e.key === 'End') show(slides.length - 1);
    else if (e.key === 'f') { document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen(); }
    else if (e.key === 'o') overview();
    else if (e.key === 'Escape' && document.body.classList.contains('overview')) overview();
  });

  deck.addEventListener('click', function (e) {
    if (document.body.classList.contains('overview')) {
      const s = e.target.closest('.slide');
      if (s) { const idx = slides.indexOf(s); overview(); show(idx); }
      return;
    }
    // let demo-command text be selected/copied and audio players be clicked
    if (e.target.closest('.code, audio')) return;
    if (e.clientX < innerWidth * 0.25) show(i - 1); else show(i + 1);
  });

  // ---- build the fake waveform + spectrogram on slide 18 (no images) ----
  const wave = document.getElementById('wave');
  if (wave) {
    for (let k = 0; k < 90; k++) {
      const b = document.createElement('i');
      const env = Math.sin(k / 90 * Math.PI);
      const h = (18 + Math.abs(Math.sin(k * 0.7) + Math.sin(k * 0.31) * 0.6) * 60) * (0.35 + env);
      b.style.height = h + '%';
      wave.appendChild(b);
    }
  }
  const spec = document.getElementById('spec');
  if (spec) {
    for (let k = 0; k < 24 * 10; k++) {
      const cell = document.createElement('i');
      const row = Math.floor(k / 24), col = k % 24;
      const v = Math.max(0, Math.sin(col * 0.5) * (1 - row / 10) + Math.sin(col * 1.7 + row) * 0.3);
      cell.style.background = 'color-mix(in srgb, var(--magenta) ' + Math.round(v * 90) + '%, transparent)';
      spec.appendChild(cell);
    }
  }

  const start = parseInt(location.hash.slice(1)) - 1;
  show(isNaN(start) ? 0 : start);
})();
