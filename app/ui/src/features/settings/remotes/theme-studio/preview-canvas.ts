// Live 240×320 HTML5 Canvas preview renderer for Harmony-NG remote themes.
// Mirrors payload/source/remote/remote_theme.c and remote_ui_*.c layout geometry.
import { quantize565 } from './color';
import type { GridLabel, GridStyle, Keypad, Layout, Navigation, Palette, Rows } from './theme';

export const REMOTE_WIDTH = 240;
export const REMOTE_HEIGHT = 320;

export type PreviewScreen = 'home' | 'activity' | 'devices' | 'numpad' | 'settings';

export interface PreviewItem {
  id: string;
  label: string;
  kind?: string;
}

export interface PreviewState {
  screen: PreviewScreen;
  palette: Palette;
  lineArt: string;
  layout: Layout;
  navigation: Navigation;
  keypad: Keypad;
  rows: Rows;
  footerOpacity: number;
  gridStyle: GridStyle;
  gridIconOffsetY: number;
  gridUppercase: boolean;
  gridArtOutline: boolean;
  gridLabels: GridLabel[];
  gridWideIcons: string[];
  largeText: string[];
  simulate565: boolean;
  wallpaperImg: HTMLImageElement | ImageBitmap | null;
  tileImg: HTMLImageElement | ImageBitmap | null;
  overlayImg: HTMLImageElement | ImageBitmap | null;
  activities: PreviewItem[];
  devices: PreviewItem[];
  selectedIndex?: number;
}

export const DEMO_ACTIVITIES: PreviewItem[] = [
  { id: 'watch_tv', label: 'Watch TV', kind: 'tv' },
  { id: 'watch_movie', label: 'Watch Movie', kind: 'movie' },
  { id: 'listen_music', label: 'Listen to Music', kind: 'music' },
  { id: 'play_game', label: 'Play Game', kind: 'game' },
];

export const DEMO_DEVICES: PreviewItem[] = [
  { id: 'lg_oled', label: 'LG OLED TV', kind: 'tv' },
  { id: 'denon_avr', label: 'Denon AVR-X3800H', kind: 'avr' },
  { id: 'apple_tv', label: 'Apple TV 4K', kind: 'stream' },
  { id: 'sonos_arc', label: 'Sonos Arc', kind: 'speaker' },
];

function c(hex: string, sim565: boolean): string {
  return sim565 ? quantize565(hex) : hex;
}

function roundRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
): void {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}

function truncateText(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string {
  if (ctx.measureText(text).width <= maxWidth) return text;
  let out = text;
  while (out.length > 1 && ctx.measureText(out + '…').width > maxWidth) {
    out = out.slice(0, -1);
  }
  return out + '…';
}

function drawGlyph(
  ctx: CanvasRenderingContext2D,
  kind: string | undefined,
  cx: number,
  cy: number,
  size: number,
  strokeColor: string,
  outline = false,
): void {
  ctx.save();
  ctx.translate(cx, cy);
  const s = size / 2;

  const paint = () => {
    ctx.beginPath();
    switch (kind) {
      case 'movie':
      case 'tv':
        ctx.roundRect(-s, -s * 0.7, s * 2, s * 1.25, 2);
        ctx.moveTo(-s * 0.45, s * 0.78);
        ctx.lineTo(s * 0.45, s * 0.78);
        break;
      case 'music':
      case 'speaker':
        ctx.arc(-s * 0.35, s * 0.4, s * 0.25, 0, Math.PI * 2);
        ctx.moveTo(-s * 0.1, s * 0.4);
        ctx.lineTo(-s * 0.1, -s * 0.65);
        ctx.lineTo(s * 0.6, -s * 0.45);
        ctx.lineTo(s * 0.6, s * 0.25);
        break;
      case 'game':
        ctx.roundRect(-s * 0.9, -s * 0.45, s * 1.8, s * 0.9, 4);
        ctx.moveTo(-s * 0.45, -s * 0.15);
        ctx.lineTo(-s * 0.45, s * 0.15);
        ctx.moveTo(-s * 0.6, 0);
        ctx.lineTo(-s * 0.3, 0);
        break;
      default:
        ctx.arc(0, 0, s * 0.65, 0, Math.PI * 2);
        ctx.moveTo(0, -s * 0.65);
        ctx.lineTo(0, 0);
        ctx.lineTo(s * 0.35, s * 0.2);
        break;
    }
    if (outline) {
      ctx.strokeStyle = 'rgba(0,0,0,0.65)';
      ctx.lineWidth = 3.5;
      ctx.stroke();
    }
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = 1.8;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.stroke();
  };

  paint();
  ctx.restore();
}

export function renderRemotePreview(ctx: CanvasRenderingContext2D, state: PreviewState): void {
  const s565 = state.simulate565;
  const p = state.palette;
  const col = (k: keyof Palette) => c(p[k], s565);
  const lineArt = c(state.lineArt, s565);
  const large = (view: string) => state.largeText.includes(view);

  ctx.save();
  ctx.clearRect(0, 0, REMOTE_WIDTH, REMOTE_HEIGHT);

  // 1. Background / wallpaper
  ctx.fillStyle = col('bg');
  ctx.fillRect(0, 0, REMOTE_WIDTH, REMOTE_HEIGHT);
  if (state.wallpaperImg) {
    ctx.drawImage(state.wallpaperImg, 0, 0, REMOTE_WIDTH, REMOTE_HEIGHT);
  }

  // 2. Status bar (20px)
  ctx.fillStyle = col('status_bg');
  ctx.fillRect(0, 0, REMOTE_WIDTH, 20);
  ctx.fillStyle = col('text_muted');
  ctx.font = '600 10px system-ui, -apple-system, sans-serif';
  ctx.textBaseline = 'middle';
  ctx.textAlign = 'left';
  ctx.fillText('9:41', 8, 10);
  ctx.textAlign = 'right';
  ctx.fillText('Wi-Fi  88%', REMOTE_WIDTH - 8, 10);

  // 3. Header or Footer nav chrome
  const footerMode = state.navigation === 'footer';
  const topY = footerMode ? 24 : 52;
  const bottomY = footerMode ? REMOTE_HEIGHT - 36 : REMOTE_HEIGHT - 6;

  if (!footerMode) {
    ctx.fillStyle = col('header');
    ctx.fillRect(0, 20, REMOTE_WIDTH, 28);
    ctx.strokeStyle = col('divider');
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, 48.5);
    ctx.lineTo(REMOTE_WIDTH, 48.5);
    ctx.stroke();

    const titles: Record<PreviewScreen, string> = {
      home: 'Activities',
      activity: 'Watch TV',
      devices: 'Devices',
      numpad: 'Keypad',
      settings: 'Settings',
    };
    ctx.fillStyle = col('text');
    ctx.font = '600 13px system-ui, -apple-system, sans-serif';
    ctx.textAlign = 'left';
    ctx.fillText(titles[state.screen], 10, 34);
    ctx.fillStyle = col('accent');
    ctx.font = '500 11px system-ui, -apple-system, sans-serif';
    ctx.textAlign = 'right';
    ctx.fillText(state.screen === 'home' ? 'Devices ›' : 'Back', REMOTE_WIDTH - 10, 34);
  }

  const acts = state.activities.length ? state.activities : DEMO_ACTIVITIES;
  const devs = state.devices.length ? state.devices : DEMO_DEVICES;
  const selIdx = state.selectedIndex ?? 0;

  // 4. Screen content
  if (state.screen === 'home') {
    const isLarge = large('activities');
    if (state.layout === 'grid') {
      const cols = 2;
      const tileW = 112;
      const tileH = 86;
      const gapX = 8;
      const gapY = 8;
      const startX = (REMOTE_WIDTH - (cols * tileW + gapX)) / 2;
      const startY = topY + 6;
      const labelMap = new Map(state.gridLabels.map((l) => [l.id, l.label]));
      const wideSet = new Set(state.gridWideIcons);

      acts.slice(0, 4).forEach((item, idx) => {
        const colIdx = idx % 2;
        const rowIdx = Math.floor(idx / 2);
        const x = startX + colIdx * (tileW + gapX);
        const y = startY + rowIdx * (tileH + gapY);
        if (y + tileH > bottomY) return;
        const selected = idx === selIdx;
        const textured = state.gridStyle === 'textured' && state.tileImg !== null;

        ctx.save();
        roundRect(ctx, x, y, tileW, tileH, 8);
        ctx.clip();
        if (textured && state.tileImg) {
          ctx.drawImage(state.tileImg, x, y, tileW, tileH);
          if (state.overlayImg) ctx.drawImage(state.overlayImg, x, y, tileW, tileH);
        } else {
          ctx.fillStyle = selected ? col('card_sel') : col('card');
          ctx.fillRect(x, y, tileW, tileH);
        }
        ctx.restore();

        roundRect(ctx, x + 0.5, y + 0.5, tileW - 1, tileH - 1, 8);
        ctx.strokeStyle = selected ? col('accent') : col('card_border');
        ctx.lineWidth = selected ? 2 : 1;
        ctx.stroke();

        const isWide = wideSet.has(item.id);
        const iconY = y + 32 + state.gridIconOffsetY;
        drawGlyph(
          ctx,
          item.kind,
          x + tileW / 2,
          iconY,
          isWide ? 34 : 24,
          selected ? col('accent') : lineArt,
          state.gridStyle === 'textured' && state.gridArtOutline,
        );

        const rawLabel = labelMap.get(item.id) || item.label;
        const displayLabel = state.gridUppercase ? rawLabel.toUpperCase() : rawLabel;
        ctx.fillStyle = col('text');
        ctx.font = `${isLarge ? 13 : 11}px system-ui, -apple-system, sans-serif`;
        ctx.textAlign = 'center';
        ctx.fillText(truncateText(ctx, displayLabel, tileW - 12), x + tileW / 2, y + tileH - 14);
      });
    } else if (state.layout === 'carousel') {
      const item = acts[selIdx % acts.length];
      const cardW = 174;
      const cardH = 180;
      const cx = (REMOTE_WIDTH - cardW) / 2;
      const cy = topY + Math.max(8, (bottomY - topY - cardH) / 2 - 8);

      // Peek neighbors
      ctx.fillStyle = col('card');
      ctx.strokeStyle = col('outline');
      ctx.lineWidth = 1;
      roundRect(ctx, -18, cy + 20, 42, cardH - 40, 10);
      ctx.fill();
      ctx.stroke();
      roundRect(ctx, REMOTE_WIDTH - 24, cy + 20, 42, cardH - 40, 10);
      ctx.fill();
      ctx.stroke();

      // Main focused card
      roundRect(ctx, cx, cy, cardW, cardH, 12);
      ctx.fillStyle = col('card_sel');
      ctx.fill();
      ctx.strokeStyle = col('accent');
      ctx.lineWidth = 2;
      ctx.stroke();

      // Icon well
      roundRect(ctx, cx + (cardW - 64) / 2, cy + 32, 64, 64, 14);
      ctx.fillStyle = col('icon_well_sel');
      ctx.fill();
      ctx.strokeStyle = col('icon_well_border');
      ctx.lineWidth = 1;
      ctx.stroke();
      drawGlyph(ctx, item.kind, cx + cardW / 2, cy + 64, 34, col('accent'));

      ctx.fillStyle = col('text');
      ctx.font = `600 ${isLarge ? 17 : 15}px system-ui, -apple-system, sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillText(truncateText(ctx, item.label, cardW - 20), cx + cardW / 2, cy + 128);

      // Dots
      acts.slice(0, 4).forEach((_, i) => {
        ctx.beginPath();
        const dx = REMOTE_WIDTH / 2 + (i - 1.5) * 12;
        ctx.arc(dx, cy + cardH + 16, i === selIdx % 4 ? 3.5 : 2.5, 0, Math.PI * 2);
        ctx.fillStyle = i === selIdx % 4 ? col('accent') : col('outline');
        ctx.fill();
      });
    } else {
      // List layout
      const rowH = isLarge ? 56 : 48;
      acts.slice(0, 5).forEach((item, idx) => {
        const y = topY + 2 + idx * (rowH + (state.rows === 'flat' ? 0 : 6));
        if (y + rowH > bottomY) return;
        const selected = idx === selIdx;
        if (state.rows === 'flat') {
          ctx.fillStyle = selected ? col('card_sel') : 'transparent';
          ctx.fillRect(0, y, REMOTE_WIDTH, rowH);
          ctx.strokeStyle = col('divider');
          ctx.lineWidth = 1;
          ctx.beginPath();
          ctx.moveTo(10, y + rowH - 0.5);
          ctx.lineTo(REMOTE_WIDTH - 10, y + rowH - 0.5);
          ctx.stroke();
        } else {
          roundRect(ctx, 8, y, REMOTE_WIDTH - 16, rowH, 8);
          ctx.fillStyle = selected ? col('card_sel') : col('card');
          ctx.fill();
          ctx.strokeStyle = selected ? col('accent') : col('card_border');
          ctx.lineWidth = selected ? 1.5 : 1;
          ctx.stroke();
        }

        const wellX = 16;
        const wellY = y + (rowH - 32) / 2;
        roundRect(ctx, wellX, wellY, 32, 32, 7);
        ctx.fillStyle = selected ? col('icon_well_sel') : col('icon_well');
        ctx.fill();
        ctx.strokeStyle = col('icon_well_border');
        ctx.lineWidth = 1;
        ctx.stroke();
        drawGlyph(ctx, item.kind, wellX + 16, wellY + 16, 18, selected ? col('accent') : lineArt);

        ctx.fillStyle = col('text');
        ctx.font = `500 ${isLarge ? 15 : 13}px system-ui, -apple-system, sans-serif`;
        ctx.textAlign = 'left';
        ctx.fillText(truncateText(ctx, item.label, REMOTE_WIDTH - 80), 58, y + rowH / 2 - 5);
        ctx.fillStyle = selected ? col('success') : col('text_muted');
        ctx.font = '400 10px system-ui, -apple-system, sans-serif';
        ctx.fillText(selected ? 'Active' : 'Tap to start', 58, y + rowH / 2 + 10);
      });
    }
  } else if (state.screen === 'activity') {
    const isLarge = large('activity');
    roundRect(ctx, 10, topY + 4, REMOTE_WIDTH - 20, 76, 10);
    ctx.fillStyle = col('card');
    ctx.fill();
    ctx.strokeStyle = col('card_border');
    ctx.lineWidth = 1;
    ctx.stroke();

    ctx.fillStyle = col('accent');
    ctx.font = '600 11px system-ui, -apple-system, sans-serif';
    ctx.textAlign = 'left';
    ctx.fillText('NOW PLAYING', 22, topY + 24);
    ctx.fillStyle = col('text');
    ctx.font = `600 ${isLarge ? 17 : 15}px system-ui, -apple-system, sans-serif`;
    ctx.fillText('Living Room TV', 22, topY + 46);
    ctx.fillStyle = col('text_muted');
    ctx.font = '400 11px system-ui, -apple-system, sans-serif';
    ctx.fillText('Apple TV 4K · HDMI 2', 22, topY + 64);

    // Progress bar
    const barY = topY + 94;
    roundRect(ctx, 14, barY, REMOTE_WIDTH - 28, 8, 4);
    ctx.fillStyle = col('card');
    ctx.fill();
    ctx.strokeStyle = col('outline');
    ctx.stroke();
    roundRect(ctx, 14, barY, (REMOTE_WIDTH - 28) * 0.58, 8, 4);
    ctx.fillStyle = col('accent');
    ctx.fill();

    // Soft buttons
    const labels = ['Guide', 'Menu', 'Info', 'Exit'];
    labels.forEach((lbl, idx) => {
      const colIdx = idx % 2;
      const rowIdx = Math.floor(idx / 2);
      const bx = 10 + colIdx * 114;
      const by = topY + 116 + rowIdx * 44;
      roundRect(ctx, bx, by, 106, 36, 8);
      ctx.fillStyle = idx === 0 ? col('card_sel') : col('card');
      ctx.fill();
      ctx.strokeStyle = idx === 0 ? col('accent') : col('card_border');
      ctx.stroke();
      ctx.fillStyle = col('text');
      ctx.font = `500 ${isLarge ? 14 : 12}px system-ui, -apple-system, sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillText(lbl, bx + 53, by + 19);
    });

    // Destructive off button
    roundRect(ctx, 10, topY + 206, REMOTE_WIDTH - 20, 34, 8);
    ctx.fillStyle = col('card');
    ctx.fill();
    ctx.strokeStyle = col('danger_dim');
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.fillStyle = col('danger');
    ctx.font = '600 12px system-ui, -apple-system, sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText('Power Off', REMOTE_WIDTH / 2, topY + 224);
  } else if (state.screen === 'devices') {
    const isLarge = large('devices');
    const rowH = isLarge ? 52 : 44;
    devs.slice(0, 5).forEach((dev, idx) => {
      const y = topY + 2 + idx * (rowH + 6);
      if (y + rowH > bottomY) return;
      const selected = idx === 0;
      roundRect(ctx, 8, y, REMOTE_WIDTH - 16, rowH, 8);
      ctx.fillStyle = selected ? col('card_sel') : col('card');
      ctx.fill();
      ctx.strokeStyle = selected ? col('accent') : col('card_border');
      ctx.stroke();

      roundRect(ctx, 16, y + (rowH - 28) / 2, 28, 28, 6);
      ctx.fillStyle = col('icon_well');
      ctx.fill();
      ctx.strokeStyle = col('icon_outline');
      ctx.stroke();
      drawGlyph(ctx, dev.kind, 30, y + rowH / 2, 16, selected ? col('accent') : lineArt);

      ctx.fillStyle = col('text');
      ctx.font = `500 ${isLarge ? 14 : 12}px system-ui, -apple-system, sans-serif`;
      ctx.textAlign = 'left';
      ctx.fillText(truncateText(ctx, dev.label, REMOTE_WIDTH - 76), 54, y + rowH / 2 + 1);
    });
  } else if (state.screen === 'numpad') {
    const keys = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '∗', '0', '#'];
    const sub: Record<string, string> =
      state.keypad === 'telephone'
        ? {
            '2': 'ABC',
            '3': 'DEF',
            '4': 'GHI',
            '5': 'JKL',
            '6': 'MNO',
            '7': 'PQRS',
            '8': 'TUV',
            '9': 'WXYZ',
          }
        : {};
    const bw = 68;
    const bh = 46;
    const gap = 8;
    const sx = (REMOTE_WIDTH - (bw * 3 + gap * 2)) / 2;
    const sy = topY + 10;

    keys.forEach((k, idx) => {
      const colIdx = idx % 3;
      const rowIdx = Math.floor(idx / 3);
      const x = sx + colIdx * (bw + gap);
      const y = sy + rowIdx * (bh + gap);
      roundRect(ctx, x, y, bw, bh, 8);
      ctx.fillStyle = idx === 4 ? col('card_sel') : col('card');
      ctx.fill();
      ctx.strokeStyle = idx === 4 ? col('accent') : col('card_border');
      ctx.stroke();

      ctx.fillStyle = col('text');
      ctx.font = '600 18px system-ui, -apple-system, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(k, x + bw / 2, y + (sub[k] ? 18 : 24));
      if (sub[k]) {
        ctx.fillStyle = col('text_muted');
        ctx.font = '500 8px system-ui, -apple-system, sans-serif';
        ctx.fillText(sub[k], x + bw / 2, y + 34);
      }
    });
  } else if (state.screen === 'settings') {
    const isLarge = large('settings');
    const items = [
      { label: 'Theme', value: 'Custom', tone: col('accent') },
      { label: 'Brightness', value: '80%', tone: col('text_muted') },
      { label: 'Warning banner', value: 'Confirm', tone: col('warning'), bg: col('warning_bg') },
      { label: 'Hub connection', value: 'Online', tone: col('success') },
      { label: 'Remote API', value: 'v1 · OK', tone: col('info') },
    ];
    items.forEach((item, idx) => {
      const y = topY + 2 + idx * 44;
      if (y + 38 > bottomY) return;
      roundRect(ctx, 8, y, REMOTE_WIDTH - 16, 38, 8);
      ctx.fillStyle = item.bg || col('card');
      ctx.fill();
      ctx.strokeStyle = col('card_border');
      ctx.stroke();
      ctx.fillStyle = col('text');
      ctx.font = `500 ${isLarge ? 14 : 12}px system-ui, -apple-system, sans-serif`;
      ctx.textAlign = 'left';
      ctx.fillText(item.label, 18, y + 19);
      ctx.fillStyle = item.tone;
      ctx.font = '600 11px system-ui, -apple-system, sans-serif';
      ctx.textAlign = 'right';
      ctx.fillText(item.value, REMOTE_WIDTH - 18, y + 19);
    });
  }

  // 5. Optional footer navigation bar with footerOpacity
  if (footerMode) {
    ctx.save();
    ctx.globalAlpha = Math.max(0, Math.min(1, state.footerOpacity / 100));
    ctx.fillStyle = col('header');
    ctx.fillRect(0, REMOTE_HEIGHT - 32, REMOTE_WIDTH, 32);
    ctx.restore();
    ctx.strokeStyle = col('divider');
    ctx.beginPath();
    ctx.moveTo(0, REMOTE_HEIGHT - 31.5);
    ctx.lineTo(REMOTE_WIDTH, REMOTE_HEIGHT - 31.5);
    ctx.stroke();

    const tabs = ['Home', 'Devices', 'Menu'];
    tabs.forEach((lbl, idx) => {
      const tx = (REMOTE_WIDTH / 3) * idx + REMOTE_WIDTH / 6;
      const active =
        (idx === 0 && state.screen === 'home') ||
        (idx === 1 && state.screen === 'devices') ||
        (idx === 2 && state.screen === 'settings');
      ctx.fillStyle = active ? col('accent') : col('text_muted');
      ctx.font = `${active ? 600 : 500} 11px system-ui, -apple-system, sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillText(lbl, tx, REMOTE_HEIGHT - 16);
    });
  }

  ctx.restore();
}

export async function canvasToPngBytes(canvas: HTMLCanvasElement): Promise<Uint8Array> {
  const blob = await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((b) => {
      if (b) resolve(b);
      else reject(new Error('Could not encode preview.png from canvas.'));
    }, 'image/png');
  });
  return new Uint8Array(await blob.arrayBuffer());
}
