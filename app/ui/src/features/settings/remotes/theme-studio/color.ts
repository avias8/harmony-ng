// Ported from demrios-de/harmony-ng-theme-studio (src/lib/color.ts @ edc3469bd, MIT License).
// See LICENSES/harmony-ng-theme-studio-MIT.txt and Discussion #970.
//
// Colour helpers. The remote stores every palette role as RGB565, so what it shows is the
// colour rounded to 5/6/5 bits. quantize565() gives that rounded colour back as "#RRGGBB".

export type RGB = [number, number, number];

export function parseHex(hex: string): RGB | null {
  const m = /^#([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function toHex(r: number, g: number, b: number): string {
  const h = (v: number) =>
    Math.max(0, Math.min(255, Math.round(v)))
      .toString(16)
      .padStart(2, '0');
  return `#${h(r)}${h(g)}${h(b)}`.toUpperCase();
}

/** The colour as the remote's display shows it (RGB565 expanded back to 8 bits per channel). */
export function quantize565(hex: string): string {
  const rgb = parseHex(hex);
  if (!rgb) return hex;
  const r5 = rgb[0] >> 3;
  const g6 = rgb[1] >> 2;
  const b5 = rgb[2] >> 3;
  return toHex((r5 << 3) | (r5 >> 2), (g6 << 2) | (g6 >> 4), (b5 << 3) | (b5 >> 2));
}

/** RGB565 value (as in remote_theme.c) to "#RRGGBB". */
export function rgb565ToHex(v: number): string {
  const r5 = (v >> 11) & 31;
  const g6 = (v >> 5) & 63;
  const b5 = v & 31;
  return toHex((r5 << 3) | (r5 >> 2), (g6 << 2) | (g6 >> 4), (b5 << 3) | (b5 >> 2));
}

function channel(v: number): number {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
}

export function luminance(hex: string): number {
  const rgb = parseHex(hex);
  if (!rgb) return 0;
  return 0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2]);
}

/** WCAG contrast ratio of two colours, 1 to 21. */
export function contrast(a: string, b: string): number {
  const la = luminance(a);
  const lb = luminance(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}
