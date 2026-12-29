import { describe, expect, it } from 'vitest';
import {
  ACTIVE_OVERLAY_PATH,
  LEGACY_OVERLAY_PATH,
  TILE_PATH,
  appendThemeAssets,
  extractImportedAssets,
  keywordIconPath,
} from './assets';

const enc = new TextEncoder();

describe('theme studio firmware asset paths', () => {
  it('exports active tile overlay and keyword icons at firmware-compatible paths', () => {
    const out = appendThemeAssets(
      [{ path: 'theme.json', data: enc.encode('{}') }],
      new Uint8Array([1]),
      new Uint8Array([2]),
      [{ keyword: 'tv', data: new Uint8Array([3]) }],
      [{ path: 'icons/custom_art.png', data: new Uint8Array([4]) }],
    );

    expect(out.map((f) => f.path)).toEqual([
      'theme.json',
      TILE_PATH,
      ACTIVE_OVERLAY_PATH,
      keywordIconPath('tv'),
      'icons/custom_art.png',
    ]);
    expect(ACTIVE_OVERLAY_PATH).toBe('grid/tile_active_overlay.png');
    expect(keywordIconPath('tv')).toBe('icons/tv_small.png');
  });

  it('imports active overlay and falls back to legacy tile_overlay.png without leaking it', () => {
    const active = extractImportedAssets(
      new Map([
        ['theme.json', new Uint8Array([0])],
        [ACTIVE_OVERLAY_PATH, new Uint8Array([9])],
      ]),
    );
    expect([...active.overlay!]).toEqual([9]);
    expect(active.preservedFiles).toEqual([]);

    const legacy = extractImportedAssets(
      new Map([
        ['theme.json', new Uint8Array([0])],
        [LEGACY_OVERLAY_PATH, new Uint8Array([7])],
      ]),
    );
    expect([...legacy.overlay!]).toEqual([7]);
    expect(legacy.preservedFiles).toEqual([]);
  });

  it('preserves unmatched imported icons instead of dropping them', () => {
    const imported = extractImportedAssets(
      new Map([
        ['theme.json', new Uint8Array([0])],
        ['icons/tv_small.png', new Uint8Array([1])],
        ['icons/movie.png', new Uint8Array([2])],
        ['icons/small/music.png', new Uint8Array([3])],
      ]),
    );

    expect(imported.customIcons).toEqual([{ keyword: 'tv', data: new Uint8Array([1]) }]);
    expect(imported.preservedFiles.map((f) => f.path)).toEqual([
      'icons/movie.png',
      'icons/small/music.png',
    ]);
  });

  it('returns null for missing tile and overlay so callers clear stale assets', () => {
    const imported = extractImportedAssets(new Map([['theme.json', new Uint8Array([0])]]));
    expect(imported.tile).toBeNull();
    expect(imported.overlay).toBeNull();
  });
});
