import { describe, expect, it } from 'vitest';
import {
  buildHubTarGz,
  buildTar,
  importHubTarGz,
  parseTar,
  sanitizePluginId,
  validatePluginPackage,
  type ThemeFile,
} from './archive';
import { buildThemeJson, DARK_PALETTE } from './theme';

const enc = new TextEncoder();
const dec = new TextDecoder();

describe('archive packaging (adapted from demrios-de/harmony-ng-theme-studio)', () => {
  it('sanitizes package IDs to firmware constraints', () => {
    expect(sanitizePluginId('My Awesome Theme!!')).toBe('my-awesome-theme');
    expect(sanitizePluginId('---Very Long Theme Identifier Name---')).toBe('very-long-theme');
    expect(sanitizePluginId('123_abc')).toBe('123-abc');
  });

  it('validates reserved IDs, semver, file limits, and JSON size', () => {
    const ok: ThemeFile[] = [{ path: 'theme.json', data: enc.encode('{}') }];
    expect(validatePluginPackage('aurora', 'Aurora', '1.0.0', ok)).toEqual([
      'Package ID "aurora" is reserved by the firmware.',
    ]);
    expect(validatePluginPackage('my-theme', 'My Theme', '1.2', ok).length).toBe(1);
    expect(validatePluginPackage('my-theme', 'My Theme', '300.0.0', ok).length).toBe(1);
    expect(
      validatePluginPackage('my-theme', 'My Theme', '1.0.0', [
        { path: 'a/b/c/d/e.png', data: new Uint8Array([1]) },
      ]).length,
    ).toBe(1);
    expect(
      validatePluginPackage('my-theme', 'My Theme', '1.0.0', [
        { path: 'big.json', data: new Uint8Array(65 * 1024) },
      ]).length,
    ).toBe(1);
    const tooMany = Array.from({ length: 161 }, (_, i) => ({
      path: `icons/i${i}.png`,
      data: new Uint8Array([1]),
    }));
    expect(validatePluginPackage('my-theme', 'My Theme', '1.0.0', tooMany).length).toBe(1);
  });

  it('builds POSIX USTAR tar with manifest.json as entry 0 and parses back losslessly', () => {
    const entries: ThemeFile[] = [
      { path: 'icons/tv.png', data: new Uint8Array([1, 2, 3, 4]) },
      { path: 'manifest.json', data: enc.encode('{"id":"demo"}\n') },
      { path: 'theme.json', data: enc.encode('{"name":"Demo"}\n') },
    ];
    const tar = buildTar(entries);
    const parsed = parseTar(tar);
    expect(parsed[0].path).toBe('manifest.json');
    expect(parsed.map((f) => f.path).sort()).toEqual([
      'icons/tv.png',
      'manifest.json',
      'theme.json',
    ]);
    expect([...parsed.find((f) => f.path === 'icons/tv.png')!.data]).toEqual([1, 2, 3, 4]);
    expect(dec.decode(parsed[0].data)).toBe('{"id":"demo"}\n');
  });

  it('round-trips a v4.1+ Hub .tar.gz package via CompressionStream/DecompressionStream', async () => {
    const themeJson = buildThemeJson({
      label: 'Midnight Mint',
      palette: DARK_PALETTE,
      paletteExtra: {},
      paletteRoles: null,
      layout: 'grid',
      navigation: 'footer',
      keypad: 'telephone',
      rows: 'flat',
      lineArt: '#54FFB8',
      footerOpacity: 85,
      gridStyle: 'textured',
      gridIconOffsetY: 3,
      gridUppercase: true,
      gridArtOutline: true,
      gridLabels: [{ id: 'watch_tv', label: 'TV' }],
      gridWideIcons: ['watch_tv'],
      largeText: ['activities'],
      fontPaths: {},
      hasWallpaper: false,
      wallpaperFallback: 'none',
      extra: {},
      keyOrder: [],
    });

    const pkg = await buildHubTarGz({
      id: 'midnight-mint',
      name: 'Midnight Mint',
      version: '1.2.3',
      description: 'Test package',
      author: 'demrios-de',
      files: [
        { path: 'theme.json', data: enc.encode(themeJson) },
        { path: 'grid/tile.png', data: new Uint8Array([137, 80, 78, 71]) },
      ],
      previewPng: new Uint8Array([137, 80, 78, 71, 13, 10]),
    });

    expect(pkg.size).toBeGreaterThan(0);
    expect(pkg.size).toBeLessThan(1024 * 1024);

    const imported = await importHubTarGz(pkg.bytes);
    expect(imported.id).toBe('midnight-mint');
    expect(imported.version).toBe('1.2.3');
    expect(imported.author).toBe('demrios-de');
    expect(imported.theme.label).toBe('Midnight Mint');
    expect(imported.theme.gridStyle).toBe('textured');
    expect(imported.theme.gridUppercase).toBe(true);
    expect(imported.theme.gridArtOutline).toBe(true);
    expect(imported.theme.gridIconOffsetY).toBe(3);
    expect(imported.theme.gridLabels).toEqual([{ id: 'watch_tv', label: 'TV' }]);
    expect(imported.files.has('grid/tile.png')).toBe(true);
    expect(imported.files.has('preview.png')).toBe(true);
  });
});
