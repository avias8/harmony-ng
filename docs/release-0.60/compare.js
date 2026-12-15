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

  // Interactive Platform Download Switcher
  document.querySelectorAll('[data-tabs]').forEach((root) => {
    const tabs = root.querySelectorAll('[role="tab"]');
    const panels = root.querySelectorAll('[role="tabpanel"]');
    const select = (id) => {
      tabs.forEach((t) => t.setAttribute('aria-selected', String(t.dataset.tab === id)));
      panels.forEach((p) => { p.hidden = p.dataset.panel !== id; });
    };
    tabs.forEach((t) => t.addEventListener('click', () => select(t.dataset.tab)));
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
