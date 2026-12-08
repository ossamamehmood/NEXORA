(() => {
  const root = document.documentElement;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const fine = window.matchMedia('(pointer: fine)').matches;

  // ---------- Theme: system by default, remembered when chosen ----------
  const themeBtn = document.getElementById('theme');
  const setTheme = (t, save) => {
    root.dataset.theme = t;
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.content = t === 'light' ? '#f7f3ff' : '#140a2a';
    if (themeBtn) themeBtn.setAttribute('aria-label', t === 'light' ? 'Switch to dark mode' : 'Switch to light mode');
    if (save) try { localStorage.setItem('nexora-theme', t); } catch (e) { /* storage unavailable */ }
  };
  setTheme(root.dataset.theme || 'dark', false);
  if (themeBtn) themeBtn.addEventListener('click', () => setTheme(root.dataset.theme === 'light' ? 'dark' : 'light', true));

  // ---------- Nav: frosted after scrolling, hides while reading down ----------
  const nav = document.getElementById('nav');
  const bar = document.querySelector('.progress');
  // Only the elements that move get the scroll and pointer values, never <html>,
  // so a scroll frame restyles a handful of nodes instead of the whole page.
  const movers = [...document.querySelectorAll('.sky, .orbit')];
  let lastY = window.scrollY;
  let maxScroll = 1;
  const heroWin = document.querySelector('.window');
  const measure = () => {
    maxScroll = Math.max(1, document.documentElement.scrollHeight - innerHeight);
    // The scan line travels the window's height with a transform.
    if (heroWin) heroWin.style.setProperty('--scan-h', `${heroWin.offsetHeight}px`);
  };
  measure();
  window.addEventListener('resize', measure, { passive: true });
  window.addEventListener('load', measure);
  const onScroll = () => {
    const y = window.scrollY;
    if (nav) {
      nav.classList.toggle('scrolled', y > 12);
      nav.classList.toggle('hide', y > 400 && y > lastY + 4 && !nav.classList.contains('open'));
      if (y < lastY - 4) nav.classList.remove('hide');
    }
    lastY = y;
    const f = (y / maxScroll).toFixed(4);
    if (bar) bar.style.setProperty('--p', f);
    if (!reduced) movers.forEach((m) => m.style.setProperty('--sy', f));
  };

  const menu = document.getElementById('menu');
  if (menu) menu.addEventListener('click', () => {
    const open = nav.classList.toggle('open');
    menu.setAttribute('aria-expanded', String(open));
  });

  // Sky follows the pointer a little.
  if (!reduced && fine) {
    let mx = 0;
    let queued = false;
    window.addEventListener('pointermove', (e) => {
      mx = (e.clientX / innerWidth) * 2 - 1;
      if (queued) return;
      queued = true;
      requestAnimationFrame(() => { queued = false; movers.forEach((m) => m.style.setProperty('--mx', mx.toFixed(3))); });
    }, { passive: true });
  }

  // ---------- Hero title: words rise in one by one ----------
  document.querySelectorAll('[data-split]').forEach((el) => {
    let i = 0;
    el.querySelectorAll(':scope > span').forEach((part) => {
      const cls = part.className;
      part.outerHTML = part.textContent.trim().split(/\s+/).map((w) => `<span class="w ${cls}" style="--i:${i++}">${w}</span>`).join(' ');
    });
  });

  // ---------- Reveal on scroll ----------
  const io = new IntersectionObserver((entries) => {
    for (const e of entries) if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); }
  }, { rootMargin: '0px 0px -12% 0px' });
  document.querySelectorAll('.reveal, .line-mask, .meter').forEach((el) => io.observe(el));
  // Stagger siblings that reveal together.
  document.querySelectorAll('[data-stagger]').forEach((g) => [...g.children].forEach((c, i) => c.style.setProperty('--d', `${i * 0.08}s`)));

  // ---------- Hero window flattens, film grows as they scroll into view ----------
  const win = document.querySelector('.window');
  const film = document.querySelector('.film-card');
  // Only measure these while they're near the screen.
  const near = new Set();
  const nio = new IntersectionObserver((es) => es.forEach((e) => (e.isIntersecting ? near.add(e.target) : near.delete(e.target))), { rootMargin: '200px 0px' });
  [win, film].forEach((el) => el && nio.observe(el));
  const tick = () => {
    // Read everything first, then write, so the browser lays out once per frame.
    const wr = win && near.has(win) ? win.getBoundingClientRect() : null;
    const fr = film && near.has(film) ? film.getBoundingClientRect() : null;
    if (wr) {
      const p = Math.min(1, Math.max(0, 1 - (wr.top - 80) / (innerHeight * 0.7)));
      win.style.setProperty('--rx', `${20 * (1 - p)}deg`);
      win.style.setProperty('--sc', (0.92 + 0.08 * p).toFixed(3));
    }
    if (fr) {
      const p = Math.min(1, Math.max(0, 1 - (fr.top - innerHeight * 0.15) / (innerHeight * 0.75)));
      film.style.setProperty('--fs', (0.9 + 0.1 * p).toFixed(3));
    }
  };
  // One animation frame per scroll burst, however many scroll events arrive.
  let pending = false;
  const frame = () => { pending = false; onScroll(); if (!reduced) tick(); };
  frame();
  window.addEventListener('scroll', () => { if (!pending) { pending = true; requestAnimationFrame(frame); } }, { passive: true });

  // ---------- Scrollytelling: the pinned screen follows the active step ----------
  const steps = [...document.querySelectorAll('.story-step')];
  const shots = [...document.querySelectorAll('.story-screen .frame img')];
  const dots = [...document.querySelectorAll('.story-screen .dots i')];
  if (steps.length) {
    const activate = (i) => {
      steps.forEach((s, k) => s.classList.toggle('active', k === i));
      shots.forEach((s, k) => s.classList.toggle('on', k === i));
      dots.forEach((s, k) => s.classList.toggle('on', k === i));
    };
    activate(0);
    const sio = new IntersectionObserver((entries) => {
      for (const e of entries) if (e.isIntersecting) activate(steps.indexOf(e.target));
    }, { rootMargin: '-45% 0px -45% 0px' });
    steps.forEach((s) => sio.observe(s));
  }

  // ---------- Cards: soft 3D tilt and a glow that follows the pointer ----------
  if (!reduced && fine) {
    document.querySelectorAll('.cell, .dl').forEach((c) => {
      c.addEventListener('pointermove', (e) => {
        const r = c.getBoundingClientRect();
        const x = (e.clientX - r.left) / r.width;
        const y = (e.clientY - r.top) / r.height;
        c.style.setProperty('--gx', `${x * 100}%`);
        c.style.setProperty('--gy', `${y * 100}%`);
        c.style.transform = `perspective(900px) rotateX(${(0.5 - y) * 5}deg) rotateY(${(x - 0.5) * 6}deg) translateY(-3px)`;
      });
      c.addEventListener('pointerleave', () => { c.style.transform = ''; });
    });
    // Magnetic call-to-action orb.
    document.querySelectorAll('.orb').forEach((o) => {
      o.addEventListener('pointermove', (e) => {
        const r = o.getBoundingClientRect();
        o.style.transform = `translate(${(e.clientX - r.left - r.width / 2) * 0.25}px, ${(e.clientY - r.top - r.height / 2) * 0.25}px)`;
      });
      o.addEventListener('pointerleave', () => { o.style.transform = ''; });
    });
  }

  // ---------- Film: one play/pause button, nothing else ----------
  const card = document.querySelector('.film-card');
  const video = card && card.querySelector('video');
  const play = card && card.querySelector('.play');
  if (video && play) {
    const sync = () => {
      const on = !video.paused && !video.ended;
      card.classList.toggle('playing', on);
      play.setAttribute('aria-label', on ? 'Pause video' : 'Play video');
    };
    const toggle = () => { if (video.paused || video.ended) video.play().catch(() => {}); else video.pause(); };
    play.addEventListener('click', (e) => { e.stopPropagation(); toggle(); });
    video.addEventListener('click', toggle);
    ['play', 'pause', 'ended'].forEach((ev) => video.addEventListener(ev, sync));
    // Pause when scrolled away so the voice never plays off screen.
    new IntersectionObserver(([e]) => { if (!e.isIntersecting && !video.paused) video.pause(); }, { threshold: 0.2 }).observe(video);
    sync();
  }

  // ---------- Count-up numbers ----------
  document.querySelectorAll('[data-count]').forEach((el) => {
    const target = Number(el.dataset.count);
    const fmt = (n) => n.toLocaleString('en-US');
    if (reduced) { el.textContent = fmt(target); return; }
    el.textContent = '0';
    const cio = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      cio.disconnect();
      const t0 = performance.now();
      const step = (t) => {
        const p = Math.min(1, (t - t0) / 1400);
        el.textContent = fmt(Math.round(target * (1 - Math.pow(1 - p, 4))));
        if (p < 1) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    });
    cio.observe(el);
  });
})();
