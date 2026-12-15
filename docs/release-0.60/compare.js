(() => {
  const clamp = (n, min, max) => Math.min(max, Math.max(min, n));

  // Cap-style hover/drag/touch/keyboard split-curtain image comparison
  document.querySelectorAll('[data-compare]').forEach((el) => {
    let pct = Number(el.dataset.initial || 50);
    let dragging = false;

    const render = (next) => {
      pct = clamp(next, 2, 98);
      el.style.setProperty('--pos', `${pct.toFixed(2)}%`);
      el.setAttribute('aria-valuenow', String(Math.round(pct)));
    };

    const fromClientX = (clientX) => {
      const rect = el.getBoundingClientRect();
      if (!rect.width) return;
      render(((clientX - rect.left) / rect.width) * 100);
    };

    render(pct);

    el.addEventListener('pointerdown', (e) => {
      dragging = true;
      el.setPointerCapture?.(e.pointerId);
      fromClientX(e.clientX);
    });

    el.addEventListener('pointermove', (e) => {
      if (e.pointerType === 'mouse' || dragging) fromClientX(e.clientX);
    });

    const stop = () => { dragging = false; };
    el.addEventListener('pointerup', stop);
    el.addEventListener('pointercancel', stop);

    el.addEventListener('keydown', (e) => {
      const step = e.shiftKey ? 10 : 4;
      if (e.key === 'ArrowLeft') { e.preventDefault(); render(pct - step); }
      else if (e.key === 'ArrowRight') { e.preventDefault(); render(pct + step); }
      else if (e.key === 'Home') { e.preventDefault(); render(10); }
      else if (e.key === 'End') { e.preventDefault(); render(90); }
    });
  });

  // Interactive Platform Download Switcher with visitor OS auto-detection + hash routing
  const detectPlatform = () => {
    const hashMap = { '#windows': 'win', '#macos': 'mac', '#linux': 'linux', '#ios': 'apple', '#apple': 'apple', '#android': 'android', '#pebble': 'pebble' };
    if (hashMap[location.hash]) return hashMap[location.hash];
    const ua = navigator.userAgent || '';
    if (/iPhone|iPad|iPod/i.test(ua) || (/Macintosh/i.test(ua) && navigator.maxTouchPoints > 1)) return 'apple';
    if (/Android|Quest/i.test(ua)) return 'android';
    if (/Mac OS X|Macintosh/i.test(ua)) return 'mac';
    if (/Linux/i.test(ua)) return 'linux';
    return 'win';
  };

  document.querySelectorAll('[data-tabs]').forEach((root) => {
    const tabs = [...root.querySelectorAll('[role="tab"]')];
    const panels = [...root.querySelectorAll('[role="tabpanel"]')];
    const select = (id) => {
      if (!tabs.some((t) => t.dataset.tab === id)) return;
      tabs.forEach((t) => {
        const active = t.dataset.tab === id;
        t.setAttribute('aria-selected', String(active));
        t.classList.toggle('is-active', active);
      });
      panels.forEach((p) => { p.hidden = p.dataset.panel !== id; });
    };
    tabs.forEach((t) => t.addEventListener('click', () => select(t.dataset.tab)));
    select(detectPlatform());
  });

  // Interactive PR Convergence Tracker filter tabs
  document.querySelectorAll('[data-pr-tracker]').forEach((root) => {
    const buttons = root.querySelectorAll('[data-pr-filter]');
    const rows = root.querySelectorAll('[data-pr-status]');
    const apply = (filter) => {
      buttons.forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.prFilter === filter)));
      rows.forEach((r) => { r.hidden = filter !== 'all' && r.dataset.prStatus !== filter; });
    };
    buttons.forEach((b) => b.addEventListener('click', () => apply(b.dataset.prFilter)));
  });
})();
