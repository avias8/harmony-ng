// Firmware-compatible asset path mapping for Remote Theme Studio packages.
// Matches payload/source/remote/remote_theme.c (`grid/tile_active_overlay.png`, `icons/<kw>_small.png`).
import type { ThemeFile } from './archive';

export const TILE_PATH = 'grid/tile.png';
export const ACTIVE_OVERLAY_PATH = 'grid/tile_active_overlay.png';
export const LEGACY_OVERLAY_PATH = 'grid/tile_overlay.png';

const KEYWORD_ICON_SMALL_RE = /^icons\/([a-z0-9][a-z0-9_-]*)_small\.png$/;

export interface CustomKeywordIcon {
  keyword: string;
  data: Uint8Array;
}

export interface ImportedThemeAssets {
  tile: Uint8Array | null;
  overlay: Uint8Array | null;
  customIcons: CustomKeywordIcon[];
  preservedFiles: ThemeFile[];
}

export function keywordIconPath(keyword: string): string {
  return `icons/${keyword}_small.png`;
}

export function extractImportedAssets(files: Map<string, Uint8Array>): ImportedThemeAssets {
  const tile = files.get(TILE_PATH) ?? null;
  const overlay = files.get(ACTIVE_OVERLAY_PATH) ?? files.get(LEGACY_OVERLAY_PATH) ?? null;
  const customIcons: CustomKeywordIcon[] = [];
  const preservedFiles: ThemeFile[] = [];

  for (const [path, data] of files.entries()) {
    if (
      path === 'theme.json' ||
      path === 'manifest.json' ||
      path === 'preview.png' ||
      path === 'wallpaper.png' ||
      path === TILE_PATH ||
      path === ACTIVE_OVERLAY_PATH ||
      path === LEGACY_OVERLAY_PATH
    ) {
      continue;
    }
    const match = KEYWORD_ICON_SMALL_RE.exec(path);
    if (match) {
      customIcons.push({ keyword: match[1], data });
    } else {
      preservedFiles.push({ path, data });
    }
  }

  return { tile, overlay, customIcons, preservedFiles };
}

export function appendThemeAssets(
  base: ThemeFile[],
  tile: Uint8Array | null,
  overlay: Uint8Array | null,
  customIcons: CustomKeywordIcon[],
  preservedFiles: ThemeFile[],
): ThemeFile[] {
  const out: ThemeFile[] = [...base];
  if (tile) out.push({ path: TILE_PATH, data: tile });
  if (overlay) out.push({ path: ACTIVE_OVERLAY_PATH, data: overlay });
  for (const ic of customIcons) {
    out.push({ path: keywordIconPath(ic.keyword), data: ic.data });
  }
  const used = new Set(out.map((f) => f.path));
  for (const pf of preservedFiles) {
    if (!used.has(pf.path) && pf.path !== 'manifest.json' && pf.path !== 'preview.png') {
      out.push(pf);
    }
  }
  return out;
}
