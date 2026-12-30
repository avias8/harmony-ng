<script lang="ts">
  import bluetoothIcon from '@phosphor-icons/core/assets/regular/bluetooth.svg?raw';
  import broadcastIcon from '@phosphor-icons/core/assets/regular/broadcast.svg?raw';
  import gameControllerIcon from '@phosphor-icons/core/assets/regular/game-controller.svg?raw';
  import keyboardIcon from '@phosphor-icons/core/assets/regular/keyboard.svg?raw';
  import mouseIcon from '@phosphor-icons/core/assets/regular/mouse-simple.svg?raw';
  import Button from '../../../lib/components/Button.svelte';
  import Chip from '../../../lib/components/Chip.svelte';
  import Icon from '../../../lib/components/Icon.svelte';
  import ListGroup from '../../../lib/components/ListGroup.svelte';
  import ListRow from '../../../lib/components/ListRow.svelte';
  import Progress from '../../../lib/components/Progress.svelte';
  import SectionLabel from '../../../lib/components/SectionLabel.svelte';
  import StatusDot from '../../../lib/components/StatusDot.svelte';
  import { t } from '../../../lib/i18n/index.svelte';
  import { phosphorPaths } from '../../../lib/icons/phosphor';
  import type { BtRemoteStatus, BtScanDeviceKind } from '../../../lib/services/types';
  import BleSignalBars from './BleSignalBars.svelte';
  import { kindLabelKey, remoteLink, scanSummary, stateKey, type FoundRemote } from './b25-status';

  /**
   * The remote/keyboard status and BLE pairing picker (docs/UI_INVENTORY.md 10.01 and 10.02):
   * prioritizes HID keyboards and remotes with icons, kind badges, and RSSI signal bars while
   * gracefully falling back when an older Hub omits `is_hid` / `kind` / `appearance`.
   */
  interface Props {
    status: BtRemoteStatus | null;
    name: string;
    /** The pinned remote's address, '' when none is. */
    pinned: string;
    /** Highlights the paired device tile with a keyboard glyph. */
    pairedIsKeyboard?: boolean;
    /** What the last pairing or unpairing request did, until the next scan. */
    note: string | null;
    onscan: () => void;
    onstop: () => void;
    onpair: (addr: string) => void;
    onunpair: () => void;
  }

  let {
    status,
    name,
    pinned,
    pairedIsKeyboard = false,
    note,
    onscan,
    onstop,
    onpair,
    onunpair,
  }: Props = $props();

  const iconPaths = {
    keyboard: phosphorPaths(keyboardIcon),
    mouse: phosphorPaths(mouseIcon),
    gamepad: phosphorPaths(gameControllerIcon),
    remote: phosphorPaths(broadcastIcon),
    device: phosphorPaths(bluetoothIcon),
  } as const;

  const groupId = $props.id();
  const groupName = `${groupId}-ble-device`;

  let chosen = $state('');
  let filter = $state<'hid' | 'all'>('hid');

  const link = $derived(remoteLink(status, pinned));
  const scanning = $derived(status?.scanning === true);
  const summary = $derived(scanSummary(status));
  const running = $derived(status?.running !== false);
  const stateText = $derived.by(() => {
    const key = stateKey(status?.state);
    return key ? t(key) : status?.state;
  });
  const linkText = $derived(t(`b25.link_${link}`));

  /** Only offer the HID filter toggle when metadata or heuristic matches exist. */
  const showFilter = $derived(
    summary.all.length > 0 && (summary.hid.length > 0 || summary.hasHidMetadata),
  );
  /** If no HID devices match yet, automatically show all nearby devices so nothing is hidden. */
  const effectiveFilter = $derived<'hid' | 'all'>(summary.hid.length === 0 ? 'all' : filter);
  const visible = $derived(effectiveFilter === 'hid' ? summary.hid : summary.all);

  const line = $derived.by(() => {
    if (scanning) return t('b25.scanning');
    if (note) return note;
    if (!status?.devices) return t('b25.scan_hint');
    if (!summary.all.length) return t('b25.none_found');
    if (summary.hid.length === 0 && summary.hasHidMetadata) return t('b25.filter_hid_empty');
    return t('b25.found', { count: visible.length });
  });

  function kindPaths(kind: BtScanDeviceKind): readonly string[] {
    return iconPaths[kind];
  }

  function entryLabel(remote: FoundRemote): string {
    return t(remote.rssi === undefined ? 'b25.found_entry' : 'b25.found_entry_rssi', {
      name: remote.name || t('b25.unnamed'),
      addr: remote.addr,
      rssi: remote.rssi ?? '',
    });
  }
</script>

<SectionLabel label={t('b25.status')} id="b25-status" />
<ListGroup labelledby="b25-status">
  <ListRow title={name} subtitle={pinned || t('b25.not_paired')}>
    {#snippet leading()}
      <span
        class="paired-tile"
        class:keyboard={pairedIsKeyboard}
        class:connected={link === 'connected'}
        aria-hidden="true"
      >
        <Icon paths={pairedIsKeyboard ? iconPaths.keyboard : iconPaths.remote} size={20} />
      </span>
    {/snippet}
    {#snippet trailing()}
      <StatusDot
        label={linkText}
        tone={link === 'connected' ? 'live' : link === 'paired' ? 'attention' : 'inactive'}
      />
    {/snippet}
  </ListRow>
  {#if stateText}
    <ListRow title={t('b25.state')} value={stateText} />
  {/if}
</ListGroup>

<SectionLabel label={t('b25.pairing')} />
<div class="pairing">
  <div class="buttons">
    {#if scanning}
      <Button variant="outlined" onclick={onstop}>{t('b25.stop_scan')}</Button>
    {:else}
      <Button variant="tonal" disabled={!running} onclick={onscan}>{t('b25.scan')}</Button>
    {/if}
    {#if pinned}
      <Button variant="outlined" disabled={!running} onclick={onunpair}>{t('b25.unpair')}</Button>
    {/if}
  </div>
  {#if scanning}
    <Progress label={t('b25.scanning')} />
  {/if}
  <p class="line" role="status">{line}</p>

  {#if showFilter}
    <div class="filters" role="group" aria-label={t('b25.filter_label')}>
      <Chip
        variant="filter"
        selected={effectiveFilter === 'hid'}
        disabled={summary.hid.length === 0}
        label={`${t('b25.filter_hid')} (${summary.hid.length})`}
        onchange={() => (filter = 'hid')}
      />
      <Chip
        variant="filter"
        selected={effectiveFilter === 'all'}
        label={`${t('b25.filter_all')} (${summary.all.length})`}
        onchange={() => (filter = 'all')}
      />
    </div>
  {/if}

  {#if visible.length}
    <div class="device-list" role="radiogroup" aria-label={t('b25.found_label')}>
      {#each visible as remote (remote.addr)}
        {@const selected = chosen === remote.addr}
        <label class="device-card" class:selected class:hid={remote.isHid}>
          <input
            type="radio"
            class="sr-only"
            name={groupName}
            value={remote.addr}
            checked={selected}
            aria-label={entryLabel(remote)}
            onchange={() => (chosen = remote.addr)}
          />
          <span class="device-icon" class:keyboard={remote.kind === 'keyboard'} aria-hidden="true">
            <Icon paths={kindPaths(remote.kind)} size={20} />
          </span>
          <span class="device-main">
            <span class="device-head">
              <span class="device-name">{remote.name || t('b25.unnamed')}</span>
              <span
                class="kind-pill"
                class:hid={remote.isHid}
                class:keyboard={remote.kind === 'keyboard'}
              >
                {t(kindLabelKey(remote.kind))}
              </span>
            </span>
            <span class="device-meta">
              <span class="addr">{remote.addr}</span>
              {#if remote.rssi !== undefined}
                <span class="signal">
                  <BleSignalBars level={remote.signal} />
                  <span>{t('b25.signal_dbm', { rssi: remote.rssi })}</span>
                </span>
              {/if}
            </span>
          </span>
          <span class="radio-mark" aria-hidden="true">
            <span class="radio-dot"></span>
          </span>
        </label>
      {/each}
    </div>
    <div class="pair-action">
      <Button
        disabled={!chosen || !visible.some((remote) => remote.addr === chosen)}
        onclick={() => onpair(chosen)}
      >
        {t('b25.pair')}
      </Button>
    </div>
  {/if}
</div>

<style>
  .paired-tile {
    display: inline-grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-key);
    background: var(--key);
    color: var(--text-variant);
    flex: 0 0 auto;
    border: 1px solid var(--divider);
  }

  .paired-tile.connected {
    background: var(--primary-container);
    color: var(--on-primary-container);
    border-color: transparent;
  }

  .paired-tile.keyboard:not(.connected) {
    color: var(--primary);
  }

  .pairing {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border-radius: var(--radius-card);
    background: var(--card);
    border: 1px solid var(--divider);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .line {
    margin: 0;
    color: var(--text-variant);
    font-size: var(--size-subtitle);
    line-height: 1.4;
  }

  /* Leave 16 px row gap so filter chip touch targets never overlap. */
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-2);
  }

  .device-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .device-card {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--row-min);
    padding: var(--space-3);
    border-radius: var(--radius-key);
    border: 1px solid var(--divider);
    background: var(--key);
    cursor: pointer;
    transition:
      background var(--dur-short) var(--ease-standard),
      border-color var(--dur-short) var(--ease-standard);
  }

  @media (hover: hover) {
    .device-card:hover {
      background: var(--key-raised);
      border-color: var(--outline);
    }
  }

  .device-card.selected {
    border-color: var(--primary);
    background: var(--running);
  }

  .device-card:has(input:focus-visible) {
    box-shadow: var(--focus-ring);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    border: 0;
  }

  .device-icon {
    display: inline-grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-chip);
    background: var(--card);
    color: var(--text-variant);
    flex: 0 0 auto;
    border: 1px solid var(--divider);
  }

  .device-card.hid .device-icon {
    color: var(--text);
  }

  .device-card.selected .device-icon,
  .device-icon.keyboard {
    background: var(--primary-container);
    color: var(--on-primary-container);
    border-color: transparent;
  }

  .device-main {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    flex: 1 1 auto;
  }

  .device-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .device-name {
    font-size: var(--size-label);
    font-weight: 600;
    line-height: 1.25;
    color: var(--text);
    overflow-wrap: anywhere;
  }

  .kind-pill {
    display: inline-flex;
    align-items: center;
    padding: 1px var(--space-2);
    border-radius: var(--radius-full);
    font-size: var(--size-overline);
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--text-variant);
    background: var(--card);
    border: 1px solid var(--divider);
    white-space: nowrap;
  }

  .kind-pill.hid {
    color: var(--text);
    border-color: var(--outline);
  }

  .kind-pill.keyboard {
    background: var(--primary-container);
    color: var(--on-primary-container);
    border-color: transparent;
  }

  .device-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-3);
    font-size: var(--size-caption);
    color: var(--text-variant);
  }

  .addr {
    font-family: var(--font-mono);
    letter-spacing: 0.01em;
  }

  .signal {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .radio-mark {
    display: inline-grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: var(--radius-full);
    border: 2px solid var(--outline);
    flex: 0 0 auto;
    transition: border-color var(--dur-short) var(--ease-standard);
  }

  .device-card.selected .radio-mark {
    border-color: var(--primary);
  }

  .radio-dot {
    width: 10px;
    height: 10px;
    border-radius: var(--radius-full);
    background: transparent;
    transition: background var(--dur-short) var(--ease-standard);
  }

  .device-card.selected .radio-dot {
    background: var(--primary);
  }

  .pair-action {
    display: flex;
    align-items: center;
    padding-top: var(--space-1);
  }

  @media (forced-colors: active) {
    .device-card.selected {
      forced-color-adjust: none;
      border-color: Highlight;
      background: Canvas;
    }

    .device-card.selected .radio-mark {
      border-color: Highlight;
    }

    .device-card.selected .radio-dot {
      background: Highlight;
    }
  }
</style>
