(() => {
  const nav = document.getElementById('nav');
  const onScroll = () => nav && nav.classList.toggle('scrolled', window.scrollY > 12);
  onScroll();
  window.addEventListener('scroll', onScroll, { passive: true });

  const menu = document.getElementById('menu');
  if (menu) menu.addEventListener('click', () => {
    const open = nav.classList.toggle('open');
    menu.setAttribute('aria-expanded', String(open));
  });

  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // Reveal sections once.
  const io = new IntersectionObserver((entries) => {
    for (const e of entries) if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); }
  }, { rootMargin: '0px 0px -10% 0px' });
  document.querySelectorAll('.reveal').forEach((el) => io.observe(el));

  // Hero window tilts back to flat as you scroll.
  const win = document.querySelector('.window');
  if (win && !reduced) {
    const tick = () => {
      const p = Math.min(1, window.scrollY / 520);
      win.style.transform = `rotateX(${18 * (1 - p)}deg) scale(${0.94 + 0.06 * p})`;
    };
    tick();
    window.addEventListener('scroll', () => requestAnimationFrame(tick), { passive: true });
  }

  // Film: plays muted while on screen, pauses when off screen.
  const video = document.querySelector('.film-card video');
  const toggle = document.getElementById('film-toggle');
  if (video) {
    let userPaused = false;
    const vio = new IntersectionObserver(([e]) => {
      if (e.isIntersecting && !userPaused && !reduced) video.play().catch(() => {});
      else video.pause();
    }, { threshold: 0.35 });
    vio.observe(video);
    const label = () => { if (toggle) toggle.textContent = video.paused ? '▶ Play' : '❚❚ Pause'; };
    video.addEventListener('play', label);
    video.addEventListener('pause', label);
    if (toggle) toggle.addEventListener('click', () => {
      if (video.paused) { userPaused = false; video.play(); } else { userPaused = true; video.pause(); }
    });
    label();
  }

  // Count-up numbers.
  document.querySelectorAll('[data-count]').forEach((el) => {
    const target = Number(el.dataset.count);
    if (reduced) { el.textContent = target; return; }
    const cio = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      cio.disconnect();
      const t0 = performance.now();
      const step = (t) => {
        const p = Math.min(1, (t - t0) / 900);
        el.textContent = Math.round(target * (1 - Math.pow(1 - p, 3)));
        if (p < 1) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    });
    cio.observe(el);
  });
})();
