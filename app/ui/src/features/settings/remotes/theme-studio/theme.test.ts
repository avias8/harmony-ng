import { describe, expect, it } from 'vitest';
import { contrast, luminance, parseHex, quantize565, rgb565ToHex, toHex } from './color';
import {
  buildThemeJson,
  CLASSIC_PALETTE,
  DARK_PALETTE,
  parseThemeJson,
  validate,
  type ThemeFields,
} from './theme';

describe('color helpers (ported from demrios-de/harmony-ng-theme-studio)', () => {
  it('parses and formats hex colors cleanly', () => {
    expect(parseHex('#5aa9ff')).toEqual([0x5a, 0xa9, 0xff]);
    expect(parseHex('invalid')).toBeNull();
    expect(toHex(255, 0, 128)).toBe('#FF0080');
    expect(toHex(300, -10, 127.6)).toBe('#FF0080');
  });

  it('quantizes RGB565 round-trip consistently with remote firmware', () => {
    expect(rgb565ToHex(0x0000)).toBe('#000000');
    expect(rgb565ToHex(0xffff)).toBe('#FFFFFF');
    expect(quantize565('#123456')).toBe('#103452');
  });

  it('computes WCAG luminance and contrast ratios', () => {
    expect(luminance('#000000')).toBeCloseTo(0, 5);
    expect(luminance('#FFFFFF')).toBeCloseTo(1, 5);
    expect(contrast('#FFFFFF', '#000000')).toBeCloseTo(21, 2);
    expect(contrast(DARK_PALETTE.text, DARK_PALETTE.card)).toBeGreaterThan(10);
  });
});

describe('theme.json schema and lossless round-trip', () => {
  it('preserves unknown fields, extra palette roles, and key order', () => {
    const input = {
      name: 'Cinema',
      glass_controls: true,
      layout: 'list',
      custom_flag: 42,
      palette: {
        bg: '#080D1D',
        accent: '#54FFB8',
        future_role: '#112233',
      },
      fonts: { main: 'fonts/main.faa' },
      rows: 'flat',
      keypad: 'telephone',
      navigation: 'footer',
      line_art: '#AABBCC',
      footer_opacity: 75,
      grid_style: 'textured',
      grid_icon_offset_y: 4,
      grid_uppercase: true,
      grid_art_outline: true,
      grid_labels: { watch_tv: 'TV Time' },
      grid_wide_icons: ['watch_tv'],
      large_text: ['activities', 'device'],
      wallpaper: 'wallpaper.png',
    };

    const parsed = parseThemeJson(JSON.stringify(input));
    expect(parsed.paletteRoles).toEqual(['bg', 'accent']);
    expect(parsed.paletteExtra).toEqual({ future_role: '#112233' });
    expect(parsed.extra).toEqual({
      glass_controls: true,
      layout: 'list',
      custom_flag: 42,
    });

    const fields: ThemeFields = {
      label: parsed.label ?? '',
      palette: { ...CLASSIC_PALETTE, ...parsed.palette },
      paletteExtra: parsed.paletteExtra,
      paletteRoles: parsed.paletteRoles,
      layout: parsed.layout ?? 'list',
      navigation: parsed.navigation ?? 'default',
      keypad: parsed.keypad ?? 'default',
      rows: parsed.rows ?? 'default',
      lineArt: parsed.lineArt ?? '#F5F5FA',
      footerOpacity: parsed.footerOpacity ?? 100,
      gridStyle: parsed.gridStyle ?? 'default',
      gridIconOffsetY: parsed.gridIconOffsetY ?? 0,
      gridUppercase: parsed.gridUppercase ?? false,
      gridArtOutline: parsed.gridArtOutline ?? false,
      gridLabels: parsed.gridLabels,
      gridWideIcons: parsed.gridWideIcons,
      largeText: parsed.largeText,
      fontPaths: parsed.fontPaths,
      hasWallpaper: true,
      wallpaperFallback: 'none',
      extra: parsed.extra,
      keyOrder: parsed.keyOrder,
    };

    const out = JSON.parse(buildThemeJson(fields));
    expect(out).toEqual(input);
    expect(Object.keys(out)).toEqual(Object.keys(input));
  });

  it('reports blocking problems and textured grid warnings', () => {
    const res = validate({
      dir: 'classic',
      label: 'A'.repeat(25),
      keywords: ['Bad Key'],
      layout: 'list',
      gridStyle: 'textured',
      hasTile: false,
      gridLabels: [{ id: 'tv', label: '' }],
      gridWideIcons: [],
      artworkIds: ['bad/id'],
    });
    expect(res.problems.length).toBeGreaterThanOrEqual(4);
    expect(res.warnings.length).toBe(2);
  });
});
