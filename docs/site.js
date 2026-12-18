(() => {
  const clamp = (n, min, max) => Math.min(max, Math.max(min, n));

  // Split-curtain image comparison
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

  // Platform Download Switcher with OS auto-detection + hash routing
  const detectPlatform = () => {
    const hashMap = {
      '#windows': 'win',
      '#macos': 'mac',
      '#linux': 'linux',
      '#ios': 'apple',
      '#apple': 'apple',
      '#android': 'android',
      '#pebble': 'pebble',
    };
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
      });
      panels.forEach((p) => { p.hidden = p.dataset.panel !== id; });
    };
    tabs.forEach((t) => t.addEventListener('click', () => select(t.dataset.tab)));
    window.addEventListener('hashchange', () => select(detectPlatform()));
    select(detectPlatform());
  });

  // Resolve latest uploaded desktop/app release assets from avias8/harmony-ng
  const resolveReleases = async () => {
    const badge = document.querySelector('[data-release-status]');
    try {
      const res = await fetch('https://api.github.com/repos/avias8/harmony-ng/releases?per_page=60', {
        credentials: 'omit',
        referrerPolicy: 'no-referrer',
        signal: AbortSignal.timeout(8000),
      });
      if (!res.ok) return;
      const releases = (await res.json()).filter(
        (r) => !r.draft && /^harmony-ng-0\.\d+\.\d+/.test(r.tag_name) && r.assets?.length,
      );
      if (!releases.length) return;

      // A platform can be missing from the newest release (e.g. Windows-only builds), so each
      // link takes its asset from the newest release that has one, not only from releases[0].
      if (badge) badge.textContent = `Live release: ${releases[0].tag_name}`;

      const matchAsset = (pattern) => {
        const re = new RegExp(pattern, 'i');
        for (const release of releases) {
          const asset = release.assets.find((a) => a.state === 'uploaded' && a.size > 0 && re.test(a.name));
          if (asset) return asset;
        }
        return null;
      };

      document.querySelectorAll('[data-asset-re]').forEach((link) => {
        const asset = matchAsset(link.dataset.assetRe);
        if (!asset) return;
        link.href = asset.browser_download_url;
        if (link.dataset.showSize === 'true') {
          const mib = (asset.size / 1048576).toFixed(1);
          const base = link.dataset.label || link.textContent;
          link.textContent = `${base} (${mib} MiB)`;
        }
      });
    } catch {
      // Static fallback links remain active
    }
  };

  resolveReleases();
})();
