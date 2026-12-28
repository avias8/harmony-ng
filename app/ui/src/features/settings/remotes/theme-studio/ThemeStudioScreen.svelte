<script lang="ts">
  // Built on demrios-de/harmony-ng-theme-studio (MIT License, Discussion #970).
  // Split-pane Remote Theme Studio with live 240×320 Canvas preview, lossless theme.json
  // round-trip, zero-dependency .tar.gz export/import, and 1-click Hub install/apply.
  import { onDestroy, onMount } from 'svelte';
  import Badge from '../../../../lib/components/Badge.svelte';
  import Banner from '../../../../lib/components/Banner.svelte';
  import Button from '../../../../lib/components/Button.svelte';
  import Disclosure from '../../../../lib/components/Disclosure.svelte';
  import EmptyState from '../../../../lib/components/EmptyState.svelte';
  import Progress from '../../../../lib/components/Progress.svelte';
  import SectionLabel from '../../../../lib/components/SectionLabel.svelte';
  import SegmentedTabs from '../../../../lib/components/SegmentedTabs.svelte';
  import SelectField from '../../../../lib/components/SelectField.svelte';
  import SwitchRow from '../../../../lib/components/SwitchRow.svelte';
  import TextField from '../../../../lib/components/TextField.svelte';
  import {
    appSnackbar,
    showFailure,
    type SnackbarService,
  } from '../../../../lib/components/snackbar.svelte.js';
  import { t } from '../../../../lib/i18n/index.svelte';
  import type { ScreenProps } from '../../../../lib/router/routes';
  import { getActivities } from '../../../../lib/services/activities';
  import { appHubHttp, appInventory } from '../../../../lib/services/app-hub';
  import type { HubHttpClient } from '../../../../lib/services/http';
  import {
    getRemotePluginProgress,
    getRemotePlugins,
    installRemoteArchive,
    progressPercent,
    setRemoteTheme,
    type RemotePluginProgress,
    type RemotePluginsState,
    type ThemeSlot,
  } from '../../../../lib/services/remote-plugins';
  import { RF_SLOT_COUNT } from '../../../../lib/services/rf-status';
  import { errorMessage } from '../../../../lib/util/errors';
  import {
    buildHubTarGz,
    estimatePackageStats,
    HUB_PKG_LIMITS,
    importHubTarGz,
    resizeImageToPng,
    sanitizePluginId,
    validatePluginPackage,
    type ThemeFile,
  } from './archive';
  import { contrast } from './color';
  import {
    canvasToPngBytes,
    DEMO_ACTIVITIES,
    DEMO_DEVICES,
    REMOTE_HEIGHT,
    REMOTE_WIDTH,
    renderRemotePreview,
    type PreviewItem,
    type PreviewScreen,
  } from './preview-canvas';
  import {
    buildThemeJson,
    CLASSIC_PALETTE,
    DARK_PALETTE,
    DEFAULT_LINE_ART,
    LARGE_TEXT_VIEWS,
    LIMITS,
    PALETTE_GROUPS,
    parseThemeJson,
    THEME_PRESETS,
    TILE_SIZE,
    validate,
    type GridLabel,
    type GridStyle,
    type Keypad,
    type Layout,
    type Navigation,
    type Palette,
    type PaletteKey,
    type ParsedTheme,
    type Rows,
  } from './theme';

  type EditorTab = 'presets' | 'colors' | 'layout' | 'assets' | 'export';

  interface Props extends ScreenProps {
    http?: HubHttpClient;
    snackbar?: Pick<SnackbarService, 'show'>;
  }

  let { params, http = appHubHttp, snackbar = appSnackbar() }: Props = $props();

  const slot = $derived(Number(params['slot']));
  const validSlot = $derived(Number.isInteger(slot) && slot >= 1 && slot <= RF_SLOT_COUNT);

  const enc = new TextEncoder();

  // Remote state (for capability banner & apply actions)
  let remoteState = $state.raw<RemotePluginsState | null>(null);
  let activities = $state.raw<PreviewItem[]>(DEMO_ACTIVITIES);
  let devices = $state.raw<PreviewItem[]>(DEMO_DEVICES);

  // Studio UI state
  let editorTab = $state<EditorTab>('presets');
  let previewScreen = $state<PreviewScreen>('home');
  let simulate565 = $state(false);
  let activePresetId = $state('dark');
  let canvasEl = $state<HTMLCanvasElement>();

  // Theme metadata
  let id = $state('my-custom-theme');
  let label = $state('My Custom Theme');
  let version = $state('1.0.0');
  let description = $state('');
  let author = $state('');
  let applySlot = $state<ThemeSlot>('now');

  // Theme fields (ported directly from demrios-de/harmony-ng-theme-studio)
  let palette = $state<Palette>({ ...DARK_PALETTE });
  let paletteExtra = $state<Record<string, string>>({});
  let paletteRoles = $state<string[] | null>(null);
  let layout = $state<Layout>('list');
  let navigation = $state<Navigation>('default');
  let keypad = $state<Keypad>('default');
  let rows = $state<Rows>('default');
  let lineArt = $state(DEFAULT_LINE_ART);
  let footerOpacity = $state(100);
  let gridStyle = $state<GridStyle>('default');
  let gridIconOffsetY = $state(0);
  let gridUppercase = $state(false);
  let gridArtOutline = $state(false);
  let gridLabels = $state<GridLabel[]>([]);
  let gridWideIconsText = $state('');
  let largeText = $state<string[]>([]);
  let fontPaths = $state<Record<string, string>>({});
  let wallpaperFallback = $state<string | null>('none');
  let extra = $state<Record<string, unknown>>({});
  let keyOrder = $state<string[]>([]);

  // Asset buffers + decoded preview bitmaps
  let wallpaperSourceBlob = $state<Blob | null>(null);
  let wallpaperDim = $state(0.3);
  let wallpaperPng = $state<Uint8Array | null>(null);
  let wallpaperImg = $state<ImageBitmap | null>(null);
  let tilePng = $state<Uint8Array | null>(null);
  let tileImg = $state<ImageBitmap | null>(null);
  let overlayPng = $state<Uint8Array | null>(null);
  let overlayImg = $state<ImageBitmap | null>(null);
  let customIcons = $state<{ keyword: string; large: Uint8Array; small: Uint8Array }[]>([]);
  let newIconKeyword = $state('');
  let preservedFiles = $state<ThemeFile[]>([]);

  // Import/export/install state
  let wallpaperInput = $state<HTMLInputElement>();
  let tileInput = $state<HTMLInputElement>();
  let overlayInput = $state<HTMLInputElement>();
  let iconInput = $state<HTMLInputElement>();
  let importInput = $state<HTMLInputElement>();
  let installing = $state(false);
  let progress = $state.raw<RemotePluginProgress | null>(null);
  let pollTimer: ReturnType<typeof setTimeout> | undefined;
  let destroyed = false;

  const gridWideIcons = $derived(
    gridWideIconsText
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean),
  );

  const themeJson = $derived(
    buildThemeJson({
      label,
      palette,
      paletteExtra,
      paletteRoles,
      layout,
      navigation,
      keypad,
      rows,
      lineArt,
      footerOpacity,
      gridStyle,
      gridIconOffsetY,
      gridUppercase,
      gridArtOutline,
      gridLabels,
      gridWideIcons,
      largeText,
      fontPaths,
      hasWallpaper: wallpaperPng !== null,
      wallpaperFallback,
      extra,
      keyOrder,
    }),
  );

  const packageFiles = $derived.by((): ThemeFile[] => {
    const out: ThemeFile[] = [{ path: 'theme.json', data: enc.encode(themeJson) }];
    if (wallpaperPng) out.push({ path: 'wallpaper.png', data: wallpaperPng });
    if (tilePng) out.push({ path: 'grid/tile.png', data: tilePng });
    if (overlayPng) out.push({ path: 'grid/tile_overlay.png', data: overlayPng });
    for (const ic of customIcons) {
      out.push({ path: `icons/${ic.keyword}.png`, data: ic.large });
      out.push({ path: `icons/small/${ic.keyword}.png`, data: ic.small });
    }
    const used = new Set(out.map((f) => f.path));
    for (const pf of preservedFiles) {
      if (!used.has(pf.path) && pf.path !== 'manifest.json' && pf.path !== 'preview.png') {
        out.push(pf);
      }
    }
    return out;
  });

  const stats = $derived(estimatePackageStats(packageFiles));

  const themeValidation = $derived(
    validate({
      dir: id,
      label,
      keywords: customIcons.map((i) => i.keyword),
      layout,
      gridStyle,
      hasTile: tilePng !== null,
      gridLabels,
      gridWideIcons,
      artworkIds: [],
    }),
  );

  const pkgErrors = $derived(validatePluginPackage(id, label, version, packageFiles));
  const allProblems = $derived([...new Set([...themeValidation.problems, ...pkgErrors])]);
  const allWarnings = $derived(themeValidation.warnings);
  const canInstall = $derived(allProblems.length === 0 && !installing);

  const primaryContrast = $derived(contrast(palette.text, palette.card));
  const mutedContrast = $derived(contrast(palette.text_muted, palette.card));
  const accentContrast = $derived(contrast(palette.on_accent, palette.accent));

  function contrastLabel(ratio: number): string {
    const grade = ratio >= 7 ? 'AAA' : ratio >= 4.5 ? 'AA' : ratio >= 3 ? 'AA+' : 'Low';
    return `${ratio.toFixed(1)}:1 · ${grade}`;
  }

  function applyPreset(presetId: string): void {
    const preset = THEME_PRESETS.find((p) => p.id === presetId);
    if (!preset) return;
    activePresetId = preset.id;
    palette = { ...preset.palette };
    paletteRoles = null;
    paletteExtra = {};
    lineArt = preset.lineArt;
  }

  function applyParsedTheme(parsed: ParsedTheme, importedId?: string): void {
    if (importedId) id = sanitizePluginId(importedId) || 'imported-theme';
    if (parsed.label) label = parsed.label;
    palette = { ...CLASSIC_PALETTE, ...parsed.palette };
    paletteRoles = parsed.paletteRoles;
    paletteExtra = { ...parsed.paletteExtra };
    layout = parsed.layout ?? 'list';
    navigation = parsed.navigation ?? 'default';
    keypad = parsed.keypad ?? 'default';
    rows = parsed.rows ?? 'default';
    lineArt = parsed.lineArt ?? DEFAULT_LINE_ART;
    footerOpacity = parsed.footerOpacity ?? 100;
    gridStyle = parsed.gridStyle ?? 'default';
    gridIconOffsetY = parsed.gridIconOffsetY ?? 0;
    gridUppercase = parsed.gridUppercase ?? false;
    gridArtOutline = parsed.gridArtOutline ?? false;
    gridLabels = parsed.gridLabels.map((l) => ({ ...l }));
    gridWideIconsText = parsed.gridWideIcons.join(', ');
    largeText = [...parsed.largeText];
    fontPaths = { ...parsed.fontPaths };
    wallpaperFallback = parsed.wallpaper && parsed.wallpaper !== 'wallpaper.png' ? parsed.wallpaper : 'none';
    extra = { ...parsed.extra };
    keyOrder = [...parsed.keyOrder];
    activePresetId = '';
  }

  async function decodeBitmap(bytes: Uint8Array): Promise<ImageBitmap | null> {
    if (typeof createImageBitmap === 'undefined') return null;
    try {
      return await createImageBitmap(new Blob([bytes as unknown as BlobPart], { type: 'image/png' }));
    } catch {
      return null;
    }
  }

  async function rebuildWallpaper(blob: Blob, dim: number): Promise<void> {
    const png = await resizeImageToPng(blob, {
      width: REMOTE_WIDTH,
      height: REMOTE_HEIGHT,
      fit: 'cover',
      dim,
    });
    wallpaperPng = png;
    wallpaperImg?.close();
    wallpaperImg = await decodeBitmap(png);
  }

  async function onWallpaperPick(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    try {
      wallpaperSourceBlob = file;
      await rebuildWallpaper(file, wallpaperDim);
    } catch (err) {
      showFailure(snackbar, errorMessage(err));
    }
  }

  async function onWallpaperDimChange(event: Event): Promise<void> {
    const val = Number((event.currentTarget as HTMLInputElement).value);
    wallpaperDim = val;
    if (wallpaperSourceBlob) {
      await rebuildWallpaper(wallpaperSourceBlob, val);
    }
  }

  function clearWallpaper(): void {
    wallpaperSourceBlob = null;
    wallpaperPng = null;
    wallpaperImg?.close();
    wallpaperImg = null;
  }

  async function onTilePick(event: Event, kind: 'tile' | 'overlay'): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    try {
      const png = await resizeImageToPng(file, {
        width: TILE_SIZE.w,
        height: TILE_SIZE.h,
        fit: 'cover',
      });
      const bmp = await decodeBitmap(png);
      if (kind === 'tile') {
        tilePng = png;
        tileImg?.close();
        tileImg = bmp;
      } else {
        overlayPng = png;
        overlayImg?.close();
        overlayImg = bmp;
      }
    } catch (err) {
      showFailure(snackbar, errorMessage(err));
    }
  }

  async function onIconPick(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const kw = newIconKeyword
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, '-');
    if (!kw) {
      showFailure(snackbar, t('themeStudio.icon_keyword_required'));
      return;
    }
    try {
      const large = await resizeImageToPng(file, {
        width: 48,
        height: 48,
        fit: 'contain',
        padding: 0.08,
      });
      const small = await resizeImageToPng(file, {
        width: 24,
        height: 24,
        fit: 'contain',
        padding: 0.08,
      });
      customIcons = [...customIcons.filter((c) => c.keyword !== kw), { keyword: kw, large, small }];
      newIconKeyword = '';
    } catch (err) {
      showFailure(snackbar, errorMessage(err));
    }
  }

  function removeIcon(keyword: string): void {
    customIcons = customIcons.filter((c) => c.keyword !== keyword);
  }

  function addGridLabel(): void {
    if (gridLabels.length >= LIMITS.gridEntries) return;
    const firstAct = activities[gridLabels.length]?.id ?? '';
    gridLabels = [...gridLabels, { id: firstAct, label: '' }];
  }

  function removeGridLabel(idx: number): void {
    gridLabels = gridLabels.filter((_, i) => i !== idx);
  }

  function toggleLargeText(viewId: string, checked: boolean): void {
    if (checked && !largeText.includes(viewId)) {
      largeText = [...largeText, viewId];
    } else if (!checked) {
      largeText = largeText.filter((v) => v !== viewId);
    }
  }

  function setPaletteColor(key: PaletteKey, value: string): void {
    palette = { ...palette, [key]: value.toUpperCase() };
    activePresetId = '';
  }

  function downloadBlob(blob: Blob, filename: string): void {
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  async function buildPackage(): Promise<Awaited<ReturnType<typeof buildHubTarGz>>> {
    let previewPng: Uint8Array | null = null;
    if (canvasEl) {
      try {
        previewPng = await canvasToPngBytes(canvasEl);
      } catch {
        // Keep export working even if preview encoding fails.
      }
    }
    return buildHubTarGz({
      id,
      name: label,
      version,
      description,
      author,
      files: packageFiles,
      previewPng,
    });
  }

  async function onDownloadTarGz(): Promise<void> {
    try {
      const pkg = await buildPackage();
      downloadBlob(pkg.blob, `${id}-${version}.tar.gz`);
      snackbar.show(t('themeStudio.downloaded_pkg', { file: `${id}-${version}.tar.gz` }));
    } catch (err) {
      showFailure(snackbar, errorMessage(err));
    }
  }

  function onDownloadJson(): void {
    const blob = new Blob([themeJson], { type: 'application/json' });
    downloadBlob(blob, 'theme.json');
  }

  async function onImportPick(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    try {
      if (file.name.endsWith('.json')) {
        const parsed = parseThemeJson(await file.text());
        applyParsedTheme(parsed, file.name.replace(/\.json$/i, ''));
        snackbar.show(t('themeStudio.imported_ok', { name: label }));
      } else {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const imported = await importHubTarGz(bytes);
        applyParsedTheme(imported.theme, imported.id);
        if (imported.version) version = imported.version;
        if (imported.description) description = imported.description;
        if (imported.author) author = imported.author;

        const wp = imported.files.get('wallpaper.png');
        if (wp) {
          wallpaperPng = wp;
          wallpaperSourceBlob = new Blob([wp as unknown as BlobPart], { type: 'image/png' });
          wallpaperImg?.close();
          wallpaperImg = await decodeBitmap(wp);
        } else {
          clearWallpaper();
        }
        const tile = imported.files.get('grid/tile.png');
        if (tile) {
          tilePng = tile;
          tileImg?.close();
          tileImg = await decodeBitmap(tile);
        }
        const overlay = imported.files.get('grid/tile_overlay.png');
        if (overlay) {
          overlayPng = overlay;
          overlayImg?.close();
          overlayImg = await decodeBitmap(overlay);
        }

        const other: ThemeFile[] = [];
        const iconsMap: Record<string, { large?: Uint8Array; small?: Uint8Array }> = {};
        for (const [p, data] of imported.files.entries()) {
          if (
            p === 'theme.json' ||
            p === 'manifest.json' ||
            p === 'preview.png' ||
            p === 'wallpaper.png' ||
            p === 'grid/tile.png' ||
            p === 'grid/tile_overlay.png'
          ) {
            continue;
          }
          const mLarge = /^icons\/([a-z0-9][a-z0-9_-]*)\.png$/.exec(p);
          const mSmall = /^icons\/small\/([a-z0-9][a-z0-9_-]*)\.png$/.exec(p);
          if (mLarge) {
            const cur = iconsMap[mLarge[1]] ?? {};
            cur.large = data;
            iconsMap[mLarge[1]] = cur;
          } else if (mSmall) {
            const cur = iconsMap[mSmall[1]] ?? {};
            cur.small = data;
            iconsMap[mSmall[1]] = cur;
          } else {
            other.push({ path: p, data });
          }
        }
        customIcons = Object.entries(iconsMap)
          .filter((entry): entry is [string, { large: Uint8Array; small: Uint8Array }] =>
            Boolean(entry[1].large && entry[1].small),
          )
          .map(([keyword, pair]) => ({ keyword, large: pair.large, small: pair.small }));
        preservedFiles = other;
        snackbar.show(t('themeStudio.imported_ok', { name: label }));
      }
    } catch (err) {
      showFailure(snackbar, errorMessage(err));
    }
  }

  function followInstall(applyAfter: boolean): void {
    clearTimeout(pollTimer);
    if (destroyed) return;
    pollTimer = setTimeout(async () => {
      try {
        progress = await getRemotePluginProgress(http);
      } catch {
        // Keep polling across transient radio hiccups.
      }
      const res = progress?.result;
      if (res && res.state !== 'running') {
        if (res.state === 'done') {
          if (applyAfter) {
            try {
              await setRemoteTheme(http, slot, id, applySlot);
              snackbar.show(t('themeStudio.installed_and_applied', { name: label }));
            } catch (err) {
              showFailure(snackbar, errorMessage(err));
            }
          } else {
            snackbar.show(t('remote_plugins.installed_ok', { name: res.name || res.id }));
          }
        } else {
          showFailure(snackbar, t('remote_plugins.install_failed', { error: res.error ?? '' }));
        }
        installing = false;
        progress = null;
        return;
      }
      followInstall(applyAfter);
    }, 1000);
  }

  async function onInstallToRemote(applyAfter: boolean): Promise<void> {
    if (!canInstall || !validSlot) return;
    installing = true;
    progress = { ok: true, state: 'preparing' };
    try {
      const pkg = await buildPackage();
      const reply = await installRemoteArchive(http, slot, pkg.bytes, false);
      if (!reply.ok && reply.status === 'needs_acceptance') {
        await installRemoteArchive(http, slot, pkg.bytes, true);
      }
      followInstall(applyAfter);
    } catch (err) {
      installing = false;
      progress = null;
      showFailure(snackbar, t('remote_plugins.install_failed', { error: errorMessage(err) }));
    }
  }

  // Redraw live 240×320 preview whenever theme state changes.
  $effect(() => {
    const canvas = canvasEl;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    renderRemotePreview(ctx, {
      screen: previewScreen,
      palette,
      lineArt,
      layout,
      navigation,
      keypad,
      rows,
      footerOpacity,
      gridStyle,
      gridIconOffsetY,
      gridUppercase,
      gridArtOutline,
      gridLabels,
      gridWideIcons,
      largeText,
      simulate565,
      wallpaperImg,
      tileImg,
      overlayImg,
      activities,
      devices,
    });
  });

  onMount(async () => {
    if (!validSlot) return;
    try {
      remoteState = await getRemotePlugins(http, slot, false);
    } catch {
      // Studio remains usable offline for local theme editing & export.
    }
    try {
      const acts = await getActivities(http);
      if (acts.activities.length > 0) {
        activities = acts.activities.map((a) => ({
          id: a.id,
          label: a.name || a.id,
          kind: /movie|film|cinema/i.test(a.name)
            ? 'movie'
            : /music|audio|spotify|sonos/i.test(a.name)
              ? 'music'
              : /game|ps5|xbox|switch/i.test(a.name)
                ? 'game'
                : 'tv',
        }));
      }
    } catch {
      // Keep demo activities when Hub has none or is unreachable.
    }
    try {
      const inv = appInventory();
      await inv.load();
      if (inv.devices && inv.devices.length > 0) {
        devices = inv.devices.map((d) => ({
          id: d.id,
          label: d.name || d.id,
          kind: /tv|oled|display/i.test(d.type ?? d.name)
            ? 'tv'
            : /speaker|sonos|sound/i.test(d.type ?? d.name)
              ? 'speaker'
              : 'avr',
        }));
      }
    } catch {
      // Keep demo devices.
    }
  });

  onDestroy(() => {
    destroyed = true;
    clearTimeout(pollTimer);
    wallpaperImg?.close();
    tileImg?.close();
    overlayImg?.close();
  });
</script>

{#if !validSlot}
  <EmptyState message={t('remote_settings.no_remote', { slot: params['slot'] ?? '' })} />
{:else}
  <div class="studio">
    <div class="preview-col">
      <div class="bezel" aria-label={t('themeStudio.preview_label')}>
        <div class="bezel-top">
          <span class="bezel-title">{label || t('themeStudio.title')}</span>
          <Badge active={simulate565} label={simulate565 ? 'RGB565' : '24-bit'} />
        </div>
        <canvas
          bind:this={canvasEl}
          class="screen"
          width={REMOTE_WIDTH}
          height={REMOTE_HEIGHT}
        ></canvas>
      </div>

      <SegmentedTabs
        label={t('themeStudio.preview_screen')}
        wrap
        segments={[
          { id: 'home', label: t('themeStudio.screen_home') },
          { id: 'activity', label: t('themeStudio.screen_activity') },
          { id: 'devices', label: t('themeStudio.screen_devices') },
          { id: 'numpad', label: t('themeStudio.screen_numpad') },
          { id: 'settings', label: t('themeStudio.screen_settings') },
        ]}
        selected={previewScreen}
        onselect={(s) => (previewScreen = s as PreviewScreen)}
      />

      <div class="preview-toggles">
        <SwitchRow
          label={t('themeStudio.simulate_565')}
          description={t('themeStudio.simulate_565_hint')}
          bind:checked={simulate565}
        />
      </div>

      <div class="contrast-card">
        <span class="contrast-title">{t('themeStudio.contrast_title')}</span>
        <div class="contrast-row">
          <span>{t('themeStudio.contrast_text')}</span>
          <Badge active={primaryContrast >= 4.5} label={contrastLabel(primaryContrast)} />
        </div>
        <div class="contrast-row">
          <span>{t('themeStudio.contrast_muted')}</span>
          <Badge active={mutedContrast >= 4.5} label={contrastLabel(mutedContrast)} />
        </div>
        <div class="contrast-row">
          <span>{t('themeStudio.contrast_accent')}</span>
          <Badge active={accentContrast >= 4.5} label={contrastLabel(accentContrast)} />
        </div>
      </div>

      <div class="quick-actions">
        <Button variant="filled" disabled={!canInstall} loading={installing} onclick={() => onInstallToRemote(true)}>
          {t('themeStudio.install_apply')}
        </Button>
        <Button variant="outlined" onclick={() => importInput?.click()}>
          {t('themeStudio.import_file')}
        </Button>
        <input
          bind:this={importInput}
          class="hidden-file"
          type="file"
          accept=".tar.gz,.tgz,.json,application/gzip,application/json"
          onchange={onImportPick}
        />
      </div>
    </div>

    <div class="editor-col">
      {#if remoteState && !remoteState.remote.themes}
        <Banner tone="warning" message={t('remote_plugins.unsupported')} />
      {/if}

      {#if installing && progress}
        <div class="progress-box" aria-live="polite">
          <p class="muted">
            {progress.state === 'installing'
              ? t('remote_plugins.checking')
              : t('remote_plugins.sending', { percent: progressPercent(progress) })}
          </p>
          {#if progress.state === 'installing'}
            <Progress label={t('themeStudio.install_apply')} variant="indeterminate" />
          {:else}
            <Progress
              label={t('themeStudio.install_apply')}
              variant="stepped"
              value={progressPercent(progress)}
              max={100}
            />
          {/if}
        </div>
      {/if}

      <SegmentedTabs
        label={t('themeStudio.title')}
        wrap
        segments={[
          { id: 'presets', label: t('themeStudio.tab_presets') },
          { id: 'colors', label: t('themeStudio.tab_colors') },
          { id: 'layout', label: t('themeStudio.tab_layout') },
          { id: 'assets', label: t('themeStudio.tab_assets') },
          { id: 'export', label: t('themeStudio.tab_export') },
        ]}
        selected={editorTab}
        onselect={(tab) => (editorTab = tab as EditorTab)}
      />

      <div class="panel">
        {#if editorTab === 'presets'}
          <SectionLabel label={t('themeStudio.presets_heading')} id="ts-presets" />
          <div class="preset-grid" aria-labelledby="ts-presets">
            {#each THEME_PRESETS as preset (preset.id)}
              <button
                type="button"
                class="preset-card"
                class:active={activePresetId === preset.id}
                onclick={() => applyPreset(preset.id)}
              >
                <div class="preset-swatches" aria-hidden="true">
                  <span style:background={preset.palette.bg}></span>
                  <span style:background={preset.palette.card}></span>
                  <span style:background={preset.palette.card_sel}></span>
                  <span style:background={preset.palette.accent}></span>
                  <span style:background={preset.palette.success}></span>
                </div>
                <strong>{preset.label}</strong>
                <span>{preset.description}</span>
              </button>
            {/each}
          </div>

          <SectionLabel label={t('themeStudio.metadata_heading')} id="ts-meta" />
          <div class="form-grid">
            <TextField
              label={t('themeStudio.field_name')}
              bind:value={label}
              hint={t('themeStudio.field_name_hint')}
              maxlength={23}
            />
            <TextField
              label={t('themeStudio.field_id')}
              bind:value={id}
              code
              hint={t('themeStudio.field_id_hint')}
              onblur={() => (id = sanitizePluginId(id) || id)}
            />
            <TextField
              label={t('themeStudio.field_version')}
              bind:value={version}
              code
              hint="x.y.z"
            />
            <TextField
              label={t('themeStudio.field_author')}
              bind:value={author}
            />
            <div class="full-span">
              <TextField
                label={t('themeStudio.field_description')}
                bind:value={description}
              />
            </div>
          </div>
        {:else if editorTab === 'colors'}
          {#each PALETTE_GROUPS as group (group.id)}
            <SectionLabel label={group.title} id={`ts-col-${group.id}`} />
            <div class="color-grid">
              {#each group.roles as role (role.key)}
                <div class="color-row">
                  <label class="color-meta" for={`color-${role.key}`}>
                    <span class="color-label">{role.label}</span>
                    {#if role.hint}<span class="color-hint">{role.hint}</span>{/if}
                  </label>
                  <div class="color-inputs">
                    <input
                      id={`color-${role.key}`}
                      type="color"
                      class="swatch-input"
                      value={palette[role.key]}
                      oninput={(e) =>
                        setPaletteColor(role.key, (e.currentTarget as HTMLInputElement).value)}
                    />
                    <input
                      type="text"
                      class="hex-input"
                      aria-label={`${role.label} hex`}
                      value={palette[role.key]}
                      onchange={(e) => {
                        const v = (e.currentTarget as HTMLInputElement).value.trim();
                        if (/^#[0-9a-f]{6}$/i.test(v)) setPaletteColor(role.key, v);
                      }}
                    />
                  </div>
                </div>
              {/each}
            </div>
          {/each}

          <SectionLabel label={t('themeStudio.line_art')} id="ts-line-art" />
          <div class="color-row">
            <label class="color-meta" for="color-line-art">
              <span class="color-label">{t('themeStudio.line_art')}</span>
              <span class="color-hint">{t('themeStudio.line_art_hint')}</span>
            </label>
            <div class="color-inputs">
              <input
                id="color-line-art"
                type="color"
                class="swatch-input"
                value={lineArt}
                oninput={(e) => (lineArt = (e.currentTarget as HTMLInputElement).value.toUpperCase())}
              />
              <input
                type="text"
                class="hex-input"
                aria-label="Line art hex"
                value={lineArt}
                onchange={(e) => {
                  const v = (e.currentTarget as HTMLInputElement).value.trim();
                  if (/^#[0-9a-f]{6}$/i.test(v)) lineArt = v.toUpperCase();
                }}
              />
            </div>
          </div>
        {:else if editorTab === 'layout'}
          <SectionLabel label={t('themeStudio.layout_heading')} id="ts-layout" />
          <div class="form-grid">
            <SelectField
              label={t('themeStudio.field_layout')}
              bind:value={layout}
              options={[
                { value: 'list', label: t('themeStudio.layout_list') },
                { value: 'grid', label: t('themeStudio.layout_grid') },
                { value: 'carousel', label: t('themeStudio.layout_carousel') },
              ]}
            />
            <SelectField
              label={t('themeStudio.field_navigation')}
              bind:value={navigation}
              options={[
                { value: 'default', label: t('themeStudio.nav_header') },
                { value: 'footer', label: t('themeStudio.nav_footer') },
              ]}
            />
            <SelectField
              label={t('themeStudio.field_rows')}
              bind:value={rows}
              options={[
                { value: 'default', label: t('themeStudio.rows_card') },
                { value: 'flat', label: t('themeStudio.rows_flat') },
              ]}
            />
            <SelectField
              label={t('themeStudio.field_keypad')}
              bind:value={keypad}
              options={[
                { value: 'default', label: t('themeStudio.keypad_default') },
                { value: 'telephone', label: t('themeStudio.keypad_telephone') },
              ]}
            />
          </div>

          <div class="slider-row">
            <label for="footer-opacity">
              {t('themeStudio.footer_opacity', { percent: footerOpacity })}
            </label>
            <input
              id="footer-opacity"
              type="range"
              min="0"
              max="100"
              step="5"
              bind:value={footerOpacity}
            />
          </div>

          <SectionLabel label={t('themeStudio.textured_grid_heading')} id="ts-grid" />
          <SelectField
            label={t('themeStudio.field_grid_style')}
            bind:value={gridStyle}
            options={[
              { value: 'default', label: t('themeStudio.grid_default') },
              { value: 'textured', label: t('themeStudio.grid_textured') },
            ]}
          />
          <SwitchRow
            label={t('themeStudio.grid_uppercase')}
            bind:checked={gridUppercase}
          />
          <SwitchRow
            label={t('themeStudio.grid_art_outline')}
            bind:checked={gridArtOutline}
          />
          <div class="slider-row">
            <label for="grid-offset-y">
              {t('themeStudio.grid_offset_y', { px: gridIconOffsetY })}
            </label>
            <input
              id="grid-offset-y"
              type="range"
              min="0"
              max={LIMITS.offsetMax}
              step="1"
              bind:value={gridIconOffsetY}
            />
          </div>
          <TextField
            label={t('themeStudio.grid_wide_icons')}
            bind:value={gridWideIconsText}
            hint={t('themeStudio.grid_wide_icons_hint')}
            code
          />

          <div class="grid-labels-head">
            <span class="subhead">{t('themeStudio.grid_labels')}</span>
            <Button size="small" variant="tonal" disabled={gridLabels.length >= LIMITS.gridEntries} onclick={addGridLabel}>
              {t('themeStudio.add_override')}
            </Button>
          </div>
          {#each gridLabels as entry, idx (idx)}
            <div class="override-row">
              <TextField label="ID" bind:value={entry.id} code />
              <TextField label={t('themeStudio.override_label')} bind:value={entry.label} />
              <Button size="small" variant="text" onclick={() => removeGridLabel(idx)}>
                {t('remote_plugins.remove')}
              </Button>
            </div>
          {/each}

          <SectionLabel label={t('themeStudio.large_text_heading')} id="ts-large" />
          {#each LARGE_TEXT_VIEWS as view (view.id)}
            <SwitchRow
              label={view.label}
              checked={largeText.includes(view.id)}
              onchange={(checked) => toggleLargeText(view.id, checked)}
            />
          {/each}
        {:else if editorTab === 'assets'}
          <SectionLabel label={t('themeStudio.budget_heading')} id="ts-budget" />
          <div class="budget-card">
            <div class="budget-row">
              <span>{t('themeStudio.budget_files')}</span>
              <strong>{stats.fileCount} / {HUB_PKG_LIMITS.maxFiles}</strong>
            </div>
            <div class="budget-row">
              <span>{t('themeStudio.budget_unpacked')}</span>
              <strong>{(stats.unpackedBytes / 1024).toFixed(1)} KB / 3,072 KB</strong>
            </div>
            <Progress
              label={t('themeStudio.budget_unpacked')}
              variant="stepped"
              value={Math.min(stats.unpackedBytes, HUB_PKG_LIMITS.maxUnpackedBytes)}
              max={HUB_PKG_LIMITS.maxUnpackedBytes}
            />
          </div>

          <SectionLabel label={t('themeStudio.wallpaper_heading')} id="ts-wp" />
          <div class="asset-actions">
            <Button variant="outlined" onclick={() => wallpaperInput?.click()}>
              {t('themeStudio.upload_wallpaper')}
            </Button>
            {#if wallpaperPng}
              <Button variant="text" onclick={clearWallpaper}>{t('themeStudio.clear')}</Button>
            {/if}
            <input
              bind:this={wallpaperInput}
              class="hidden-file"
              type="file"
              accept="image/*"
              onchange={onWallpaperPick}
            />
          </div>
          {#if wallpaperPng}
            <div class="slider-row">
              <label for="wp-dim">
                {t('themeStudio.wallpaper_dim', { percent: Math.round(wallpaperDim * 100) })}
              </label>
              <input
                id="wp-dim"
                type="range"
                min="0"
                max="0.85"
                step="0.05"
                value={wallpaperDim}
                oninput={onWallpaperDimChange}
              />
            </div>
          {/if}

          <SectionLabel label={t('themeStudio.tile_assets_heading')} id="ts-tiles" />
          <div class="asset-actions">
            <Button variant="outlined" onclick={() => tileInput?.click()}>
              {tilePng ? t('themeStudio.replace_tile') : t('themeStudio.upload_tile')}
            </Button>
            <Button variant="outlined" onclick={() => overlayInput?.click()}>
              {overlayPng ? t('themeStudio.replace_overlay') : t('themeStudio.upload_overlay')}
            </Button>
            {#if tilePng}
              <Button
                variant="text"
                onclick={() => {
                  tilePng = null;
                  tileImg?.close();
                  tileImg = null;
                }}
              >
                {t('themeStudio.clear_tile')}
              </Button>
            {/if}
            {#if overlayPng}
              <Button
                variant="text"
                onclick={() => {
                  overlayPng = null;
                  overlayImg?.close();
                  overlayImg = null;
                }}
              >
                {t('themeStudio.clear_overlay')}
              </Button>
            {/if}
            <input
              bind:this={tileInput}
              class="hidden-file"
              type="file"
              accept="image/*"
              onchange={(e) => onTilePick(e, 'tile')}
            />
            <input
              bind:this={overlayInput}
              class="hidden-file"
              type="file"
              accept="image/*"
              onchange={(e) => onTilePick(e, 'overlay')}
            />
          </div>

          <SectionLabel label={t('themeStudio.icons_heading')} id="ts-icons" />
          <div class="override-row">
            <TextField
              label={t('themeStudio.icon_keyword')}
              bind:value={newIconKeyword}
              code
              hint="tv, movie, netflix…"
            />
            <Button variant="tonal" onclick={() => iconInput?.click()}>
              {t('themeStudio.upload_icon')}
            </Button>
            <input
              bind:this={iconInput}
              class="hidden-file"
              type="file"
              accept="image/*"
              onchange={onIconPick}
            />
          </div>
          {#each customIcons as ic (ic.keyword)}
            <div class="icon-item">
              <code>icons/{ic.keyword}.png</code>
              <span class="muted">{((ic.large.length + ic.small.length) / 1024).toFixed(1)} KB</span>
              <Button size="small" variant="text" onclick={() => removeIcon(ic.keyword)}>
                {t('remote_plugins.remove')}
              </Button>
            </div>
          {/each}
        {:else if editorTab === 'export'}
          {#if allProblems.length > 0}
            {#each allProblems as msg (msg)}
              <Banner tone="error" message={msg} />
            {/each}
          {/if}
          {#if allWarnings.length > 0}
            {#each allWarnings as msg (msg)}
              <Banner tone="warning" message={msg} />
            {/each}
          {/if}
          {#if allProblems.length === 0 && allWarnings.length === 0}
            <Banner tone="info" message={t('themeStudio.validation_ok')} />
          {/if}

          <SectionLabel label={t('themeStudio.deploy_heading')} id="ts-deploy" />
          <SelectField
            label={t('themeStudio.apply_slot')}
            bind:value={applySlot}
            options={[
              { value: 'now', label: t('remote_plugins.use_now') },
              { value: 'day', label: t('remote_plugins.use_day') },
              { value: 'night', label: t('remote_plugins.use_night') },
            ]}
          />
          <div class="asset-actions">
            <Button
              variant="filled"
              disabled={!canInstall}
              loading={installing}
              onclick={() => onInstallToRemote(true)}
            >
              {t('themeStudio.install_apply')}
            </Button>
            <Button
              variant="tonal"
              disabled={!canInstall}
              loading={installing}
              onclick={() => onInstallToRemote(false)}
            >
              {t('themeStudio.install_only')}
            </Button>
            <Button variant="outlined" disabled={allProblems.length > 0} onclick={onDownloadTarGz}>
              {t('themeStudio.download_pkg')}
            </Button>
            <Button variant="text" onclick={onDownloadJson}>
              {t('themeStudio.download_json')}
            </Button>
          </div>

          <Disclosure title={t('themeStudio.json_preview')}>
            <pre class="json-pre">{themeJson}</pre>
          </Disclosure>
        {/if}

        <p class="credit">
          {t('themeStudio.credit_prefix')}
          <a
            href="https://github.com/demrios-de/harmony-ng-theme-studio"
            target="_blank"
            rel="noopener noreferrer"
          >
            demrios-de/harmony-ng-theme-studio
          </a>
          (MIT)
        </p>
      </div>
    </div>
  </div>
{/if}

<style>
  .studio {
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr);
    gap: var(--space-5);
    align-items: start;
  }

  .preview-col {
    position: sticky;
    top: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .bezel {
    background: var(--card);
    border: 1px solid var(--divider);
    border-radius: var(--radius-card);
    padding: var(--space-3);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
  }

  .bezel-top {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-2);
  }

  .bezel-title {
    font-size: var(--size-caption);
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .screen {
    width: 240px;
    height: 320px;
    border-radius: 10px;
    border: 2px solid var(--outline);
    background: var(--canvas);
    display: block;
    image-rendering: auto;
  }

  .preview-toggles,
  .contrast-card {
    background: var(--card);
    border: 1px solid var(--divider);
    border-radius: var(--radius-card);
    padding: var(--space-2) var(--space-3);
  }

  .contrast-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .contrast-title {
    font-size: var(--size-overline);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-variant);
    font-weight: 600;
  }

  .contrast-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: var(--size-caption);
    color: var(--text);
  }

  .quick-actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .editor-col {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .preset-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(175px, 1fr));
    gap: var(--space-2);
  }

  .preset-card {
    text-align: left;
    background: var(--card);
    border: 1px solid var(--divider);
    border-radius: var(--radius-card);
    padding: var(--space-3);
    color: var(--text);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font: inherit;
    font-size: var(--size-caption);
  }

  .preset-card strong {
    font-size: var(--size-label);
  }

  .preset-card span {
    color: var(--text-variant);
  }

  .preset-card.active {
    border-color: var(--primary);
    box-shadow: 0 0 0 1px var(--primary);
  }

  .preset-swatches {
    display: flex;
    gap: 4px;
    margin-bottom: var(--space-1);
  }

  .preset-swatches span {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    border: 1px solid var(--divider);
  }

  .form-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
  }

  .full-span {
    grid-column: 1 / -1;
  }

  .color-grid {
    display: flex;
    flex-direction: column;
    background: var(--card);
    border: 1px solid var(--divider);
    border-radius: var(--radius-card);
    overflow: hidden;
  }

  .color-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--divider);
  }

  .color-grid .color-row:last-child {
    border-bottom: 0;
  }

  .color-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .color-label {
    font-size: var(--size-label);
    color: var(--text);
  }

  .color-hint {
    font-size: var(--size-caption);
    color: var(--text-variant);
  }

  .color-inputs {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-shrink: 0;
  }

  .swatch-input {
    width: 34px;
    height: 28px;
    border: 1px solid var(--divider);
    border-radius: 6px;
    background: transparent;
    padding: 0;
    cursor: pointer;
  }

  .hex-input {
    width: 82px;
    padding: 4px 6px;
    border: 1px solid var(--divider);
    border-radius: 6px;
    background: var(--key);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: var(--size-caption);
  }

  .slider-row {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-size: var(--size-label);
    color: var(--text);
  }

  .slider-row input[type='range'] {
    width: 100%;
    accent-color: var(--primary);
  }

  .grid-labels-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .subhead {
    font-size: var(--size-label);
    font-weight: 600;
    color: var(--text);
  }

  .override-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
    gap: var(--space-2);
    align-items: end;
  }

  .budget-card {
    background: var(--card);
    border: 1px solid var(--divider);
    border-radius: var(--radius-card);
    padding: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .budget-row {
    display: flex;
    justify-content: space-between;
    font-size: var(--size-caption);
    color: var(--text);
  }

  .asset-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
  }

  .icon-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: var(--space-2) var(--space-3);
    background: var(--card);
    border: 1px solid var(--divider);
    border-radius: var(--radius-card);
    font-size: var(--size-caption);
  }

  .json-pre {
    margin: 0;
    padding: var(--space-2);
    background: var(--canvas);
    border-radius: 6px;
    font-family: var(--font-mono);
    font-size: var(--size-caption);
    overflow-x: auto;
    max-height: 360px;
    color: var(--text);
  }

  .progress-box {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .muted {
    margin: 0;
    color: var(--text-variant);
    font-size: var(--size-caption);
  }

  .hidden-file {
    display: none;
  }

  .credit {
    margin: var(--space-4) 0 0;
    font-size: var(--size-caption);
    color: var(--text-variant);
  }

  .credit a {
    color: var(--primary);
  }

  @media (max-width: 860px) {
    .studio {
      grid-template-columns: 1fr;
    }

    .preview-col {
      position: static;
    }

    .form-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
