// Ported and adapted from demrios-de/harmony-ng-theme-studio (src/lib/theme.ts @ edc3469bd, MIT).
// See LICENSES/harmony-ng-theme-studio-MIT.txt and Discussion #970.
//
// The theme.json format as payload/source/remote/remote_theme.c (theme_load) reads it.
import { rgb565ToHex } from './color';

export const PALETTE_KEYS = [
  'bg',
  'card',
  'card_sel',
  'card_border',
  'divider',
  'outline',
  'text',
  'text_muted',
  'on_accent',
  'accent',
  'success',
  'danger',
  'danger_dim',
  'warning',
  'warning_bg',
  'info',
  'header',
  'status_bg',
  'icon_well',
  'icon_well_sel',
  'icon_well_border',
  'icon_outline',
] as const;

export type PaletteKey = (typeof PALETTE_KEYS)[number];
export type Palette = Record<PaletteKey, string>;

export interface PaletteRole {
  key: PaletteKey;
  label: string;
  hint: string;
}

// Hints follow the comments in remote_theme.h
export const PALETTE_GROUPS: { id: string; title: string; roles: PaletteRole[] }[] = [
  {
    id: 'surfaces',
    title: 'Background and cards',
    roles: [
      { key: 'bg', label: 'Background', hint: 'Screen background when no wallpaper is set' },
      { key: 'card', label: 'Card', hint: 'List card fill' },
      { key: 'card_sel', label: 'Card (selected)', hint: 'Selected card fill' },
      { key: 'card_border', label: 'Card border', hint: 'Border of cards and panels' },
      { key: 'divider', label: 'Divider', hint: 'Subtle horizontal rules' },
      { key: 'outline', label: 'Outline', hint: 'Idle card outline and progress bar frame' },
      { key: 'header', label: 'Header / footer', hint: 'Overlay header and footer bar' },
      {
        key: 'status_bg',
        label: 'Status bar',
        hint: 'Status bar fill when stock toolbar image is absent',
      },
    ],
  },
  {
    id: 'text_accent',
    title: 'Text and accent',
    roles: [
      { key: 'text', label: 'Text', hint: 'Primary foreground text' },
      { key: 'text_muted', label: 'Text (muted)', hint: 'Secondary labels and subtitles' },
      { key: 'accent', label: 'Accent', hint: 'Active selection and highlights' },
      { key: 'on_accent', label: 'On accent', hint: 'Glyphs drawn on an accent badge' },
    ],
  },
  {
    id: 'status',
    title: 'Status',
    roles: [
      { key: 'success', label: 'Success', hint: 'Positive status and active indicators' },
      { key: 'warning', label: 'Warning', hint: 'Caution text and icons' },
      {
        key: 'warning_bg',
        label: 'Warning background',
        hint: 'Card waiting for confirmation',
      },
      { key: 'danger', label: 'Danger', hint: 'Errors and destructive actions' },
      {
        key: 'danger_dim',
        label: 'Danger (dim)',
        hint: 'Idle outline of a destructive entry',
      },
      { key: 'info', label: 'Info', hint: 'Informational accents' },
    ],
  },
  {
    id: 'icons',
    title: 'Icon wells',
    roles: [
      { key: 'icon_well', label: 'Icon well', hint: 'Square behind a list icon' },
      { key: 'icon_well_sel', label: 'Icon well (selected)', hint: 'Selected list icon well' },
      { key: 'icon_well_border', label: 'Icon well border', hint: 'Icon well outline' },
      {
        key: 'icon_outline',
        label: 'Icon placeholder',
        hint: 'Placeholder when an icon is missing',
      },
    ],
  },
];

// Built-in Classic palette, RGB565 values from remote_theme.c (CLASSIC_PALETTE_INIT)
const CLASSIC_565: Record<PaletteKey, number> = {
  bg: 0x0000,
  card: 0x10a2,
  card_sel: 0x1945,
  card_border: 0x2965,
  divider: 0x2965,
  outline: 0x2945,
  text: 0xffff,
  text_muted: 0xd6da,
  on_accent: 0x0000,
  accent: 0x067a,
  success: 0x27e8,
  danger: 0xfa08,
  danger_dim: 0x8000,
  warning: 0xffe0,
  warning_bg: 0x2100,
  info: 0x2d7f,
  header: 0x0861,
  status_bg: 0x0841,
  icon_well: 0x18c3,
  icon_well_sel: 0x2125,
  icon_well_border: 0x31a6,
  icon_outline: 0x32a9,
};

export const CLASSIC_PALETTE = Object.fromEntries(
  PALETTE_KEYS.map((k) => [k, rgb565ToHex(CLASSIC_565[k])]),
) as Palette;

// The palette of the shipped "dark" theme (remote/themes/dark/theme.json)
export const DARK_PALETTE: Palette = {
  bg: '#0E1116',
  card: '#171B22',
  card_sel: '#1F2A36',
  card_border: '#2A303A',
  divider: '#2A303A',
  outline: '#262C35',
  text: '#F2F4F8',
  text_muted: '#B4BCC8',
  on_accent: '#0E1116',
  accent: '#5AA9FF',
  success: '#3DDC84',
  danger: '#FF5A5A',
  danger_dim: '#5A2328',
  warning: '#FFC857',
  warning_bg: '#3A2F12',
  info: '#5AA9FF',
  header: '#12161C',
  status_bg: '#12161C',
  icon_well: '#11151B',
  icon_well_sel: '#1B2633',
  icon_well_border: '#262C35',
  icon_outline: '#3A424E',
};

// Built-in firmware starting palettes from remote/themes/*/theme.json
export const LIGHT_PALETTE: Palette = {
  bg: '#EFF3F7',
  card: '#FFFFFF',
  card_sel: '#D3EAFE',
  card_border: '#A4B9CC',
  divider: '#C7D5E1',
  outline: '#B6CADA',
  text: '#0A2036',
  text_muted: '#40566E',
  on_accent: '#FFFFFF',
  accent: '#00569C',
  success: '#005E43',
  danger: '#A81835',
  danger_dim: '#FFD9E0',
  warning: '#7E3B00',
  warning_bg: '#FFF0CD',
  info: '#0081CC',
  header: '#E1EFF9',
  status_bg: '#FFFFFF',
  icon_well: '#EFF3F7',
  icon_well_sel: '#D4EAFA',
  icon_well_border: '#BBCEE0',
  icon_outline: '#495E72',
};

export const AURORA_PALETTE: Palette = {
  ...CLASSIC_PALETTE,
  bg: '#080D1D',
  card: '#101D37',
  card_sel: '#08333E',
  card_border: '#6E9C9C',
  divider: '#253553',
  outline: '#254551',
  text_muted: '#C1CCE8',
  on_accent: '#07231E',
  accent: '#54FFB8',
  info: '#9893FF',
  header: '#102854',
  status_bg: '#05563D',
  icon_well_sel: '#105450',
  success: '#71FFCE',
  danger: '#FF7C77',
};

export const DUSK_PALETTE: Palette = {
  ...CLASSIC_PALETTE,
  bg: '#100911',
  card: '#25152A',
  card_sel: '#4D263E',
  card_border: '#A478A2',
  divider: '#4A3041',
  outline: '#50374F',
  text_muted: '#DBC4DA',
  on_accent: '#341321',
  accent: '#FFBDA6',
  info: '#FF8994',
  header: '#3A264D',
  status_bg: '#512960',
  icon_well_sel: '#492D45',
  success: '#86F4D2',
  danger: '#FF757B',
};

export const TIDE_PALETTE: Palette = {
  ...CLASSIC_PALETTE,
  bg: '#031317',
  card: '#0A1E31',
  card_sel: '#0B344E',
  card_border: '#668FAD',
  divider: '#17444D',
  outline: '#214B66',
  text_muted: '#B7D2E4',
  on_accent: '#062138',
  accent: '#66DEFF',
  info: '#19ECE1',
  header: '#0A3254',
  status_bg: '#0D437D',
  icon_well_sel: '#143F5F',
  success: '#5FF4C9',
  danger: '#FF7675',
};

export interface ThemePreset {
  id: string;
  label: string;
  description: string;
  palette: Palette;
  lineArt: string;
}

export const DEFAULT_LINE_ART = '#F5F5FA';

export const THEME_PRESETS: readonly ThemePreset[] = [
  {
    id: 'dark',
    label: 'Dark',
    description: 'Clean slate surfaces with soft blue highlights',
    palette: DARK_PALETTE,
    lineArt: DEFAULT_LINE_ART,
  },
  {
    id: 'classic',
    label: 'Classic',
    description: 'Built-in Harmony-NG RGB565 dark palette',
    palette: CLASSIC_PALETTE,
    lineArt: DEFAULT_LINE_ART,
  },
  {
    id: 'light',
    label: 'Light',
    description: 'High-contrast daylight cards with cobalt accents',
    palette: LIGHT_PALETTE,
    lineArt: '#124B72',
  },
  {
    id: 'aurora',
    label: 'Aurora',
    description: 'Midnight navy with mint and violet accents',
    palette: AURORA_PALETTE,
    lineArt: DEFAULT_LINE_ART,
  },
  {
    id: 'dusk',
    label: 'Dusk',
    description: 'Deep plum cards with warm peach highlights',
    palette: DUSK_PALETTE,
    lineArt: DEFAULT_LINE_ART,
  },
  {
    id: 'tide',
    label: 'Tide',
    description: 'Oceanic teal surfaces with bright cyan focus',
    palette: TIDE_PALETTE,
    lineArt: DEFAULT_LINE_ART,
  },
];

export type Layout = 'list' | 'grid' | 'carousel';
export type Navigation = 'default' | 'footer';
export type Keypad = 'default' | 'telephone';
export type Rows = 'default' | 'flat';
export type GridStyle = 'default' | 'textured';

/** Views a theme can switch to its large fonts (`large_text`), names as remote_theme.c reads them. */
export const LARGE_TEXT_VIEWS = [
  { id: 'activities', label: 'Home (activities)' },
  { id: 'activity', label: 'Active activity' },
  { id: 'devices', label: 'Devices list' },
  { id: 'device', label: 'Device controls' },
  { id: 'settings', label: 'Settings' },
] as const;

// Buffer sizes in remote_theme.h: grid_wide_icons[16][32], grid_labels[16] { id[32], label[48] }
export const LIMITS = { gridEntries: 16, idChars: 31, labelBytes: 47, offsetMax: 12 } as const;

export const TILE_SIZE = { w: 112, h: 86 } as const;

export interface GridLabel {
  id: string;
  label: string;
}

export interface ThemeFields {
  label: string;
  palette: Palette;
  /** Palette roles this version does not know, passed through. */
  paletteExtra: Record<string, string>;
  /** Roles an imported theme.json named; those at the Classic default are written only for these. null = all. */
  paletteRoles: string[] | null;
  layout: Layout;
  navigation: Navigation;
  keypad: Keypad;
  rows: Rows;
  lineArt: string;
  footerOpacity: number;
  gridStyle: GridStyle;
  gridIconOffsetY: number;
  gridUppercase: boolean;
  gridArtOutline: boolean;
  gridLabels: GridLabel[];
  gridWideIcons: string[];
  largeText: string[];
  /** Font role -> path inside the theme, for every role the theme names. */
  fontPaths: Record<string, string>;
  hasWallpaper: boolean;
  /** What "wallpaper" says when the theme has no wallpaper image: "none", or what an import said; null = omit. */
  wallpaperFallback: string | null;
  /** Every other top-level key of an imported theme.json, kept as it was. */
  extra: Record<string, unknown>;
  /** Key order of the imported theme.json, so an unchanged theme comes back as it was. */
  keyOrder: string[];
}

/**
 * theme.json text. Keys the editor models are written from the editor's state; everything else of an
 * imported file (`extra`) is written back unchanged. A modelled option at its default is left out, so
 * what the imported file said about it (an explicit default, or a value this version cannot model)
 * stays.
 */
export function buildThemeJson(t: ThemeFields): string {
  // A role at its Classic default is left out when the import did not name it: a variant theme that only
  // lists the roles it changes must not suddenly override its parent's other roles.
  const palette: Record<string, string> = {};
  for (const k of PALETTE_KEYS) {
    const named = t.paletteRoles === null || t.paletteRoles.includes(k);
    if (named || t.palette[k].toUpperCase() !== CLASSIC_PALETTE[k].toUpperCase()) {
      palette[k] = t.palette[k];
    }
  }
  const v: Record<string, unknown> = { name: t.label, palette: { ...palette, ...t.paletteExtra } };
  if (Object.keys(t.fontPaths).length) v.fonts = { ...t.fontPaths };
  if (t.layout !== 'list') v.layout = t.layout;
  if (t.rows === 'flat') v.rows = 'flat';
  if (t.keypad === 'telephone') v.keypad = 'telephone';
  if (t.navigation === 'footer') v.navigation = 'footer';
  // #F5F5FA is what the firmware uses when the key is missing.
  if (t.lineArt.toUpperCase() !== DEFAULT_LINE_ART) v.line_art = t.lineArt;
  if (t.footerOpacity !== 100) v.footer_opacity = t.footerOpacity;
  if (t.gridStyle === 'textured') v.grid_style = 'textured';
  if (t.gridIconOffsetY > 0) v.grid_icon_offset_y = t.gridIconOffsetY;
  if (t.gridUppercase) v.grid_uppercase = true;
  if (t.gridArtOutline) v.grid_art_outline = true;
  const labels = t.gridLabels.filter((l) => l.id && l.label);
  if (labels.length) v.grid_labels = Object.fromEntries(labels.map((l) => [l.id, l.label]));
  const wide = t.gridWideIcons.filter(Boolean);
  if (wide.length) v.grid_wide_icons = wide;
  if (t.largeText.length) v.large_text = [...t.largeText];
  if (t.hasWallpaper) v.wallpaper = 'wallpaper.png';
  else if (t.wallpaperFallback !== null) v.wallpaper = t.wallpaperFallback;

  for (const [k, val] of Object.entries(t.extra)) if (!(k in v)) v[k] = val;

  const out: Record<string, unknown> = {};
  for (const k of [...t.keyOrder, ...Object.keys(v)]) if (k in v && !(k in out)) out[k] = v[k];
  return JSON.stringify(out, null, 2) + '\n';
}

export interface ParsedTheme {
  label?: string;
  palette: Partial<Palette>;
  paletteRoles: string[];
  paletteExtra: Record<string, string>;
  layout?: Layout;
  navigation?: Navigation;
  keypad?: Keypad;
  rows?: Rows;
  lineArt?: string;
  footerOpacity?: number;
  gridStyle?: GridStyle;
  gridIconOffsetY?: number;
  gridUppercase?: boolean;
  gridArtOutline?: boolean;
  gridLabels: GridLabel[];
  gridWideIcons: string[];
  largeText: string[];
  fontPaths: Record<string, string>;
  wallpaper?: string;
  extra: Record<string, unknown>;
  keyOrder: string[];
}

const HEX = /^#[0-9a-f]{6}$/i;
const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v);

export function parseThemeJson(text: string): ParsedTheme {
  const j: unknown = JSON.parse(text);
  if (!isObject(j)) throw new Error('theme.json must be a JSON object.');
  const extra: Record<string, unknown> = { ...j };
  const take = (k: string) => {
    delete extra[k];
  };
  const t: ParsedTheme = {
    palette: {},
    paletteRoles: [],
    paletteExtra: {},
    gridLabels: [],
    gridWideIcons: [],
    largeText: [],
    fontPaths: {},
    extra,
    keyOrder: Object.keys(j),
  };

  if (typeof j.name === 'string') {
    t.label = j.name;
    take('name');
  }

  if (isObject(j.palette)) {
    const known = new Set<string>(PALETTE_KEYS);
    for (const [k, v] of Object.entries(j.palette)) {
      if (typeof v !== 'string') continue;
      if (!known.has(k)) t.paletteExtra[k] = v;
      else if (HEX.test(v)) {
        t.palette[k as PaletteKey] = v.toUpperCase();
        t.paletteRoles.push(k);
      }
    }
    take('palette');
  }

  if (isObject(j.fonts)) {
    for (const [k, v] of Object.entries(j.fonts)) if (typeof v === 'string') t.fontPaths[k] = v;
    take('fonts');
  }

  // "list" is the default and stays in `extra`, so a theme that says it explicitly keeps saying it.
  if (j.layout === 'grid' || j.layout === 'carousel') {
    t.layout = j.layout;
    take('layout');
  }
  if (j.rows === 'flat') {
    t.rows = 'flat';
    take('rows');
  }
  if (j.keypad === 'telephone') {
    t.keypad = 'telephone';
    take('keypad');
  }
  if (j.navigation === 'footer') {
    t.navigation = 'footer';
    take('navigation');
  }

  if (
    typeof j.line_art === 'string' &&
    HEX.test(j.line_art) &&
    j.line_art.toUpperCase() !== DEFAULT_LINE_ART
  ) {
    t.lineArt = j.line_art.toUpperCase();
    take('line_art');
  }
  if (
    typeof j.footer_opacity === 'number' &&
    Number.isInteger(j.footer_opacity) &&
    j.footer_opacity >= 0 &&
    j.footer_opacity < 100
  ) {
    t.footerOpacity = j.footer_opacity;
    take('footer_opacity');
  }
  if (j.grid_style === 'textured') {
    t.gridStyle = 'textured';
    take('grid_style');
  }
  if (
    typeof j.grid_icon_offset_y === 'number' &&
    Number.isInteger(j.grid_icon_offset_y) &&
    j.grid_icon_offset_y >= 1 &&
    j.grid_icon_offset_y <= LIMITS.offsetMax
  ) {
    t.gridIconOffsetY = j.grid_icon_offset_y;
    take('grid_icon_offset_y');
  }
  if (j.grid_uppercase === true) {
    t.gridUppercase = true;
    take('grid_uppercase');
  }
  if (j.grid_art_outline === true) {
    t.gridArtOutline = true;
    take('grid_art_outline');
  }

  if (isObject(j.grid_labels)) {
    // The firmware skips entries with an empty id or text, so these hold nothing.
    for (const [id, label] of Object.entries(j.grid_labels)) {
      if (id && typeof label === 'string' && label) t.gridLabels.push({ id, label });
    }
    if (t.gridLabels.length) take('grid_labels');
  }
  if (Array.isArray(j.grid_wide_icons)) {
    t.gridWideIcons = j.grid_wide_icons.filter(
      (x): x is string => typeof x === 'string' && x !== '',
    );
    if (t.gridWideIcons.length) take('grid_wide_icons');
  }
  if (Array.isArray(j.large_text)) {
    t.largeText = j.large_text.filter((x): x is string => typeof x === 'string');
    if (t.largeText.length) take('large_text');
  }

  if (typeof j.wallpaper === 'string') {
    t.wallpaper = j.wallpaper;
    take('wallpaper');
  }
  return t;
}

export interface CheckInput {
  dir: string;
  label: string;
  keywords: string[];
  layout: Layout;
  gridStyle: GridStyle;
  hasTile: boolean;
  gridLabels: GridLabel[];
  gridWideIcons: string[];
  /** IDs of per-item artwork. */
  artworkIds: string[];
}

const utf8 = (s: string) => new TextEncoder().encode(s).length;
const ID_CHARS = /^[0-9A-Za-z_-]+$/;

/**
 * Problems block export/install; warnings explain what may not look as expected.
 * Limits from remote_theme.c / remote_theme.h (name[32], label[24], grid_labels[16], grid_wide_icons[16]).
 */
export function validate(i: CheckInput): { problems: string[]; warnings: string[] } {
  const problems: string[] = [];
  const warnings: string[] = [];
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]{0,30}$/.test(i.dir)) {
    problems.push(
      'Folder ID must be 1 to 31 characters using letters, digits, ".", "_" or "-", not starting with ".".',
    );
  }
  if (i.dir === 'classic') {
    problems.push('The folder ID "classic" is reserved for the built-in theme.');
  }
  if (i.label.length < 1 || i.label.length > 23) {
    problems.push('Display name must be 1 to 23 characters (firmware buffer limit).');
  }
  for (const k of i.keywords) {
    if (!/^[a-z0-9][a-z0-9_-]*$/.test(k)) {
      problems.push(`Icon keyword "${k}" must contain only a–z, 0–9, "_" and "-".`);
    }
  }

  const rows = i.gridLabels.filter((l) => l.id || l.label);
  if (rows.length > LIMITS.gridEntries) {
    problems.push(`Grid labels: maximum ${LIMITS.gridEntries} entries.`);
  }
  for (const l of rows) {
    if (!l.id) problems.push(`Grid label "${l.label}": activity ID is missing.`);
    else if (l.id.length > LIMITS.idChars) {
      problems.push(`Grid label ${l.id}: ID exceeds ${LIMITS.idChars} characters.`);
    }
    if (!l.label) {
      problems.push(
        `Grid label ${l.id}: text is empty (the firmware skips empty labels and shows the activity name).`,
      );
    } else if (utf8(l.label) > LIMITS.labelBytes) {
      problems.push(`Grid label ${l.id}: maximum ${LIMITS.labelBytes} UTF-8 bytes.`);
    }
  }
  if (i.gridWideIcons.length > LIMITS.gridEntries) {
    problems.push(`Wide icons: maximum ${LIMITS.gridEntries} IDs.`);
  }
  for (const id of i.gridWideIcons) {
    if (id.length > LIMITS.idChars) {
      problems.push(`Wide icon ${id}: ID exceeds ${LIMITS.idChars} characters.`);
    }
  }
  for (const id of i.artworkIds) {
    if (!ID_CHARS.test(id)) {
      problems.push(
        `Artwork ID "${id}" must contain only letters, digits, "_" and "-" so the firmware can locate it.`,
      );
    }
  }

  const gridFields = rows.length > 0 || i.gridWideIcons.length > 0;
  if (i.gridStyle === 'textured' && !i.hasTile) {
    warnings.push(
      'Textured grid is selected without grid/tile.png; the remote will fall back to the standard grid.',
    );
  }
  if (i.gridStyle !== 'textured' && gridFields) {
    warnings.push('Grid label and wide icon overrides only apply when grid style is "textured".');
  }
  if (i.gridStyle === 'textured' && i.layout === 'list') {
    warnings.push(
      'Home layout is "list": textured tiles will only appear if the user switches to Grid on the remote.',
    );
  }
  return { problems, warnings };
}
