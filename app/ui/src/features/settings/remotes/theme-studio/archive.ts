// Ported and adapted from demrios-de/harmony-ng-theme-studio (src/lib/zip.ts @ edc3469bd, MIT).
// See LICENSES/harmony-ng-theme-studio-MIT.txt and Discussion #970.
//
// Zero-dependency USTAR tar + native CompressionStream/DecompressionStream gzip packager
// for v4.1+ Hub .tar.gz remote theme packages, plus native Canvas image resizing.
import { parseThemeJson, type ParsedTheme } from './theme';

export interface ThemeFile {
  path: string;
  data: Uint8Array;
}

export const RESERVED_PLUGIN_IDS = new Set([
  'classic',
  'colourful',
  'dark',
  'light',
  'original',
  'icons',
  'custom',
  'aurora',
  'dusk',
  'tide',
  'original-aurora',
  'original-dusk',
  'original-tide',
]);

export const HUB_PKG_LIMITS = {
  maxCompressedBytes: 1024 * 1024, // 1 MB
  maxUnpackedBytes: 3 * 1024 * 1024, // 3 MB
  maxFiles: 160,
  maxJsonBytes: 64 * 1024,
} as const;

export function sanitizePluginId(raw: string): string {
  return raw
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 16)
    .replace(/-+$/g, '');
}

export function validatePluginPackage(
  id: string,
  name: string,
  version: string,
  files: ThemeFile[],
): string[] {
  const errors: string[] = [];
  if (!/^[a-z0-9](?:[a-z0-9-]{0,14}[a-z0-9])?$/.test(id)) {
    errors.push(
      'Package ID must be 1–16 characters (a–z, 0–9, and "-", not starting or ending with "-").',
    );
  }
  if (RESERVED_PLUGIN_IDS.has(id)) {
    errors.push(`Package ID "${id}" is reserved by the firmware.`);
  }
  const nameBytes = new TextEncoder().encode(name.trim()).length;
  if (nameBytes < 1 || nameBytes > 40) {
    errors.push('Theme name must be 1–40 UTF-8 bytes.');
  }
  if (!/^(?:0|[1-9]\d{0,2})\.(?:0|[1-9]\d{0,2})\.(?:0|[1-9]\d{0,2})$/.test(version.trim())) {
    errors.push('Version must use x.y.z format (for example 1.0.0, each number 0–255).');
  } else {
    const parts = version.trim().split('.').map(Number);
    if (parts.some((n) => n > 255)) {
      errors.push('Version numbers cannot exceed 255.');
    }
  }
  if (files.length > HUB_PKG_LIMITS.maxFiles) {
    errors.push(`Too many files (${files.length} of max ${HUB_PKG_LIMITS.maxFiles}).`);
  }
  const unpacked = files.reduce((sum, f) => sum + f.data.length, 0);
  if (unpacked > HUB_PKG_LIMITS.maxUnpackedBytes) {
    errors.push(`Unpacked size exceeds 3 MB (${(unpacked / 1024 / 1024).toFixed(2)} MB).`);
  }
  for (const f of files) {
    if (f.path.split('/').length > 4) {
      errors.push(`Path too deep (max 4 levels): ${f.path}`);
    }
    if (f.path.endsWith('.json') && f.data.length > HUB_PKG_LIMITS.maxJsonBytes) {
      errors.push(`JSON file exceeds 64 KB: ${f.path}`);
    }
  }
  return errors;
}

export interface PackageStats {
  fileCount: number;
  unpackedBytes: number;
  jsonBytes: number;
}

export function estimatePackageStats(files: ThemeFile[]): PackageStats {
  let unpackedBytes = 0;
  let jsonBytes = 0;
  for (const f of files) {
    unpackedBytes += f.data.length;
    if (f.path.endsWith('.json')) jsonBytes += f.data.length;
  }
  return { fileCount: files.length, unpackedBytes, jsonBytes };
}

/** Build a POSIX USTAR tar archive with manifest.json placed first and sorted directories. */
export function buildTar(entries: ThemeFile[]): Uint8Array {
  const enc = new TextEncoder();
  const blocks: Uint8Array[] = [];
  const dirSet = new Set<string>();

  for (const e of entries) {
    const parts = e.path.split('/');
    for (let i = 1; i < parts.length; i++) {
      dirSet.add(parts.slice(0, i).join('/') + '/');
    }
  }

  const writeHeader = (name: string, size: number, isDir: boolean) => {
    const hdr = new Uint8Array(512);
    const nameBytes = enc.encode(name);
    if (nameBytes.length > 99) {
      throw new Error(`File path too long for TAR header: ${name}`);
    }
    hdr.set(nameBytes, 0);
    hdr.set(enc.encode(isDir ? '0000755\0' : '0000644\0'), 100);
    hdr.set(enc.encode('0000000\0'), 108);
    hdr.set(enc.encode('0000000\0'), 116);
    hdr.set(enc.encode(size.toString(8).padStart(11, '0') + '\0'), 124);
    const mtime = Math.floor(Date.now() / 1000);
    hdr.set(enc.encode(mtime.toString(8).padStart(11, '0') + '\0'), 136);
    hdr.set(enc.encode('        '), 148);
    hdr[156] = isDir ? 53 : 48;
    hdr.set(enc.encode('ustar\0'), 257);
    hdr.set(enc.encode('00'), 263);

    let sum = 0;
    for (let i = 0; i < 512; i++) sum += hdr[i];
    hdr.set(enc.encode(sum.toString(8).padStart(6, '0') + '\0 '), 148);
    blocks.push(hdr);
  };

  const writeFile = (e: ThemeFile) => {
    writeHeader(e.path, e.data.length, false);
    blocks.push(e.data);
    const rem = e.data.length % 512;
    if (rem !== 0) blocks.push(new Uint8Array(512 - rem));
  };

  // manifest.json must be the very first entry in the archive.
  const manifestEntry = entries.find((e) => e.path === 'manifest.json');
  const otherEntries = entries.filter((e) => e.path !== 'manifest.json');

  if (manifestEntry) writeFile(manifestEntry);

  for (const d of [...dirSet].sort()) {
    writeHeader(d, 0, true);
  }
  for (const e of otherEntries) {
    writeFile(e);
  }
  blocks.push(new Uint8Array(1024));

  const total = blocks.reduce((n, b) => n + b.length, 0);
  const out = new Uint8Array(total);
  let off = 0;
  for (const b of blocks) {
    out.set(b, off);
    off += b.length;
  }
  return out;
}

function readCString(bytes: Uint8Array, start: number, maxLen: number): string {
  let end = start;
  const limit = Math.min(bytes.length, start + maxLen);
  while (end < limit && bytes[end] !== 0) end++;
  return new TextDecoder().decode(bytes.subarray(start, end));
}

/** Parse a POSIX USTAR tar archive into file entries (skips directories and EOF padding). */
export function parseTar(tar: Uint8Array): ThemeFile[] {
  const files: ThemeFile[] = [];
  let offset = 0;

  while (offset + 512 <= tar.length) {
    const hdr = tar.subarray(offset, offset + 512);
    let empty = true;
    for (let i = 0; i < 512; i++) {
      if (hdr[i] !== 0) {
        empty = false;
        break;
      }
    }
    if (empty) break;

    const rawName = readCString(hdr, 0, 100);
    const prefix = readCString(hdr, 345, 155);
    const name = prefix ? `${prefix}/${rawName}` : rawName;
    const sizeText = readCString(hdr, 124, 12).trim();
    const size = sizeText ? parseInt(sizeText, 8) : 0;
    const typeFlag = hdr[156];

    offset += 512;
    if (!Number.isFinite(size) || size < 0 || offset + size > tar.length) {
      throw new Error(`Invalid TAR entry size for "${name}".`);
    }

    const isFile = typeFlag === 0 || typeFlag === 48; // '\0' or '0'
    if (isFile && name && !name.endsWith('/')) {
      const cleanPath = name.replace(/^\.\//, '');
      files.push({ path: cleanPath, data: tar.slice(offset, offset + size) });
    }
    offset += Math.ceil(size / 512) * 512;
  }

  return files;
}

export interface HubTarGzOptions {
  id: string;
  name: string;
  version: string;
  description?: string;
  author?: string;
  files: ThemeFile[];
  previewPng?: Uint8Array | null;
}

export interface BuiltHubPackage {
  blob: Blob;
  bytes: Uint8Array;
  size: number;
  manifest: Record<string, unknown>;
}

export async function buildHubTarGz(opts: HubTarGzOptions): Promise<BuiltHubPackage> {
  const manifest: Record<string, unknown> = {
    target: 'remote',
    type: 'theme',
    api: 1,
    id: opts.id,
    name: opts.name.trim(),
    version: opts.version.trim(),
    theme_api: 1,
    min_harmony_version: '4.1.0',
  };
  if (opts.description?.trim()) manifest.description = opts.description.trim();
  if (opts.author?.trim()) manifest.author = opts.author.trim();

  const pkgFiles: ThemeFile[] = [
    {
      path: 'manifest.json',
      data: new TextEncoder().encode(JSON.stringify(manifest, null, 2) + '\n'),
    },
    ...opts.files.filter((f) => f.path !== 'manifest.json' && f.path !== 'preview.png'),
  ];
  if (opts.previewPng) {
    pkgFiles.push({ path: 'preview.png', data: opts.previewPng });
  }

  const errors = validatePluginPackage(opts.id, opts.name, opts.version, pkgFiles);
  if (errors.length) throw new Error(errors.join(' '));

  if (typeof CompressionStream === 'undefined') {
    throw new Error('This browser does not support CompressionStream("gzip").');
  }

  const tarBytes = buildTar(pkgFiles);
  const cs = new CompressionStream('gzip');
  const gzPromise = new Response(cs.readable).arrayBuffer();
  const writer = cs.writable.getWriter();
  void writer.write(tarBytes as unknown as BufferSource);
  void writer.close();
  const gzBuf = await gzPromise;

  if (gzBuf.byteLength > HUB_PKG_LIMITS.maxCompressedBytes) {
    throw new Error(
      `Compressed .tar.gz is ${(gzBuf.byteLength / 1024).toFixed(0)} KB — maximum is 1,024 KB (1 MB) for radio transfer.`,
    );
  }

  const bytes = new Uint8Array(gzBuf);
  return {
    blob: new Blob([gzBuf], { type: 'application/gzip' }),
    bytes,
    size: bytes.byteLength,
    manifest,
  };
}

export interface ImportedThemePackage {
  id: string;
  version?: string;
  description?: string;
  author?: string;
  theme: ParsedTheme;
  files: Map<string, Uint8Array>;
}

/** Import a v4.1+ remote theme .tar.gz package using native DecompressionStream('gzip'). */
export async function importHubTarGz(gzBytes: Uint8Array): Promise<ImportedThemePackage> {
  if (typeof DecompressionStream === 'undefined') {
    throw new Error('This browser does not support DecompressionStream("gzip").');
  }
  const ds = new DecompressionStream('gzip');
  const tarPromise = new Response(ds.readable).arrayBuffer();
  const writer = ds.writable.getWriter();
  void writer.write(gzBytes as unknown as BufferSource);
  void writer.close();
  const tarBuf = await tarPromise;
  const entries = parseTar(new Uint8Array(tarBuf));

  const jsonEntries = entries
    .filter((e) => /(^|\/)theme\.json$/.test(e.path))
    .sort((a, b) => a.path.split('/').length - b.path.split('/').length);
  const jsonEntry = jsonEntries[0];
  if (!jsonEntry) {
    throw new Error('No theme.json found inside the .tar.gz archive.');
  }

  const prefix = jsonEntry.path.slice(0, jsonEntry.path.length - 'theme.json'.length);
  const files = new Map<string, Uint8Array>();
  for (const e of entries) {
    if (e.path.startsWith(prefix)) {
      files.set(e.path.slice(prefix.length), e.data);
    } else if (e.path === 'manifest.json') {
      files.set('manifest.json', e.data);
    }
  }

  let id = sanitizePluginId(prefix.replace(/\/$/, '').split('/').pop() || '') || 'imported';
  let version: string | undefined;
  let description: string | undefined;
  let author: string | undefined;

  const manifestData = files.get('manifest.json');
  if (manifestData) {
    try {
      const m = JSON.parse(new TextDecoder().decode(manifestData)) as Record<string, unknown>;
      if (typeof m.id === 'string' && m.id) id = m.id;
      if (typeof m.version === 'string') version = m.version;
      if (typeof m.description === 'string') description = m.description;
      if (typeof m.author === 'string') author = m.author;
    } catch {
      // Ignore malformed optional metadata when theme.json itself is valid.
    }
  }

  const theme = parseThemeJson(new TextDecoder().decode(jsonEntry.data));
  return { id, version, description, author, theme, files };
}

export interface ResizeImageOptions {
  width: number;
  height: number;
  fit: 'cover' | 'contain';
  /** Darken overlay opacity 0..1 (useful for wallpapers). */
  dim?: number;
  /** Inner fractional padding 0..0.4 for contain mode (useful for icons). */
  padding?: number;
}

/** Resize an uploaded image blob into a PNG byte array using native browser Canvas APIs. */
export async function resizeImageToPng(blob: Blob, opts: ResizeImageOptions): Promise<Uint8Array> {
  const bitmap = await createImageBitmap(blob);
  try {
    const canvas = document.createElement('canvas');
    canvas.width = opts.width;
    canvas.height = opts.height;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas 2D context is unavailable.');

    ctx.clearRect(0, 0, opts.width, opts.height);
    const padX = opts.fit === 'contain' ? opts.width * (opts.padding ?? 0) : 0;
    const padY = opts.fit === 'contain' ? opts.height * (opts.padding ?? 0) : 0;
    const targetW = Math.max(1, opts.width - padX * 2);
    const targetH = Math.max(1, opts.height - padY * 2);

    const scale =
      opts.fit === 'cover'
        ? Math.max(targetW / bitmap.width, targetH / bitmap.height)
        : Math.min(targetW / bitmap.width, targetH / bitmap.height);
    const drawW = bitmap.width * scale;
    const drawH = bitmap.height * scale;
    const drawX = (opts.width - drawW) / 2;
    const drawY = (opts.height - drawH) / 2;

    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(bitmap, drawX, drawY, drawW, drawH);

    if (opts.dim && opts.dim > 0) {
      ctx.fillStyle = `rgba(0, 0, 0, ${Math.max(0, Math.min(1, opts.dim))})`;
      ctx.fillRect(0, 0, opts.width, opts.height);
    }

    const pngBlob = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((out) => {
        if (out) resolve(out);
        else reject(new Error('Failed to encode resized image as PNG.'));
      }, 'image/png');
    });
    return new Uint8Array(await pngBlob.arrayBuffer());
  } finally {
    bitmap.close();
  }
}
