<script lang="ts">
  import bluetoothIcon from '@phosphor-icons/core/assets/regular/bluetooth.svg?raw';
  import caretIcon from '@phosphor-icons/core/assets/regular/caret-down.svg?raw';
  import checkCircleIcon from '@phosphor-icons/core/assets/regular/check-circle.svg?raw';
  import infoIcon from '@phosphor-icons/core/assets/regular/info.svg?raw';
  import keyboardIcon from '@phosphor-icons/core/assets/regular/keyboard.svg?raw';
  import plugIcon from '@phosphor-icons/core/assets/regular/plug.svg?raw';
  import prohibitIcon from '@phosphor-icons/core/assets/regular/prohibit.svg?raw';
  import warningIcon from '@phosphor-icons/core/assets/regular/warning.svg?raw';
  import Button from '../../../lib/components/Button.svelte';
  import Icon from '../../../lib/components/Icon.svelte';
  import ItemIcon from '../../../lib/components/ItemIcon.svelte';
  import Progress from '../../../lib/components/Progress.svelte';
  import SectionLabel from '../../../lib/components/SectionLabel.svelte';
  import { t } from '../../../lib/i18n/index.svelte';
  import { activityIconPaths } from '../../../lib/icons/item-icons';
  import { phosphorPaths } from '../../../lib/icons/phosphor';
  import type { Activity, BtRemoteMap, BtRemoteStatus, Device } from '../../../lib/services/types';
  import {
    availableKeyboardSources,
    buildKeyboardRows,
    countActiveRoutes,
    hasAnyKeyboardRouting,
    hasStaleKeyboardSource,
    type ActivityKeyboardRow,
    type KeyboardReadiness,
    type PairingGuideKind,
  } from './keyboard-routing';

  /**
   * Dedicated Bluetooth Keyboard routing card ("Type across activities"):
   * supports Classic BT keyboards (preferred) and BLE keyboards with an optional source selector
   * when both coexist, a clear tip explaining Bluetooth HID typing vs AVR/media keys, and an
   * inline guided "Pair <Device> as Keyboard Host" panel for every row that needs pairing or
   * lacks a Bluetooth-capable device.
   */
  interface Props {
    status: BtRemoteStatus | null;
    bleName: string;
    /** Pinned BLE remote/keyboard address ('' when none). */
    pinnedBle: string;
    /** Active keyboard source address (Classic BT or BLE). */
    sourceAddr: string;
    map: BtRemoteMap;
    activities: readonly Activity[];
    devices: readonly Device[];
    /** Currently selected activity in the Button Map panel below, if any. */
    selectedActivityId?: string;
    /** Device ID currently in live BT keyboard-host pairing mode, if started here. */
    pairingDeviceId?: string | null;
    pairingBusy?: boolean;
    pairingError?: string | null;
    onsource?: (addr: string) => void;
    ontarget: (activityId: string, deviceId: string) => void;
    onclear: () => void;
    onpairhost?: (device: Device) => void;
    onstoppairing?: () => void;
    onopenbluetooth?: () => void;
    onopendevice?: (deviceId: string) => void;
  }

  let {
    status,
    bleName,
    pinnedBle,
    sourceAddr,
    map,
    activities,
    devices,
    selectedActivityId = '',
    pairingDeviceId = null,
    pairingBusy = false,
    pairingError = null,
    onsource,
    ontarget,
    onclear,
    onpairhost,
    onstoppairing,
    onopenbluetooth,
    onopendevice,
  }: Props = $props();

  const keyboardPaths = phosphorPaths(keyboardIcon);
  const bluetoothPaths = phosphorPaths(bluetoothIcon);
  const caretPaths = phosphorPaths(caretIcon);
  const infoPaths = phosphorPaths(infoIcon);
  const readinessIcons: Record<KeyboardReadiness, readonly string[]> = {
    ready: phosphorPaths(checkCircleIcon),
    connect: phosphorPaths(plugIcon),
    needs_pairing: phosphorPaths(warningIcon),
    off: phosphorPaths(prohibitIcon),
  };

  let openGuideId = $state<string | null>(null);

  const sources = $derived(availableKeyboardSources(status, bleName, pinnedBle));
  const activeSource = $derived(
    sources.find((s) => s.addr.toUpperCase() === sourceAddr.toUpperCase()) ?? sources[0],
  );
  const hasSource = $derived(Boolean(activeSource));
  const linkTone = $derived(!activeSource ? 'none' : activeSource.connected ? 'live' : 'standby');
  const linkLabel = $derived(
    !activeSource
      ? t('b25.kbd_status_unpaired')
      : activeSource.connected
        ? t('b25.kbd_status_connected')
        : t('b25.kbd_status_standby'),
  );
  const sourceTitle = $derived(
    !activeSource ? t('b25.kbd_unpaired_title') : activeSource.name || t('b25.classic_unnamed'),
  );

  const rows = $derived(
    buildKeyboardRows(activities, devices, status, map, activeSource?.addr ?? ''),
  );
  const activeCount = $derived(countActiveRoutes(rows));
  const staleSource = $derived(hasStaleKeyboardSource(map, activeSource?.addr ?? ''));
  const canClear = $derived(hasAnyKeyboardRouting(map));

  function readinessLabel(readiness: KeyboardReadiness): string {
    switch (readiness) {
      case 'ready':
        return t('b25.kbd_ready_ready');
      case 'connect':
        return t('b25.kbd_ready_connect');
      case 'needs_pairing':
        return t('b25.kbd_ready_needs_pairing');
      default:
        return t('b25.kbd_ready_off');
    }
  }

  function guideText(kind: PairingGuideKind, deviceName: string): string {
    switch (kind) {
      case 'apple_tv':
        return t('b25.guide_apple_tv');
      case 'android_tv':
        return t('b25.guide_android_tv');
      case 'fire_tv':
        return t('b25.guide_fire_tv');
      case 'computer':
        return t('b25.guide_computer');
      default:
        return t('b25.guide_generic', { device: deviceName });
    }
  }

  function handlePairClick(row: ActivityKeyboardRow): void {
    const activityId = row.activity.id;
    openGuideId = activityId;
    if (row.canPairDirectly && row.pairCandidate && onpairhost) {
      onpairhost(row.pairCandidate);
    }
  }
</script>

<SectionLabel label={t('b25.kbd_title')} id="b25-keyboard-routing" />
<section class="card" aria-labelledby="b25-keyboard-routing">
  <header class="header">
    <div class="identity">
      <span
        class="hero-icon"
        class:live={Boolean(activeSource?.connected) && activeCount > 0}
        aria-hidden="true"
      >
        <Icon paths={keyboardPaths} size={24} />
      </span>
      <div class="identity-text">
        <div class="title-line">
          <h3 class="title">{sourceTitle}</h3>
          {#if activeSource}
            <span class="transport-badge" class:classic={activeSource.transport === 'classic'}>
              {t(
                activeSource.transport === 'classic'
                  ? 'b25.transport_classic'
                  : 'b25.transport_ble',
              )}
            </span>
          {/if}
          <span class="status-pill" data-tone={linkTone}>
            <span class="dot" aria-hidden="true"></span>
            <span>{linkLabel}</span>
          </span>
        </div>
        {#if activeSource}
          <p class="addr">{activeSource.addr}</p>
        {/if}
      </div>
    </div>

    <div class="header-actions">
      {#if hasSource && rows.length > 0}
        <span class="route-count" class:active={activeCount > 0}>
          {t('b25.kbd_active_count', { count: activeCount, total: rows.length })}
        </span>
      {/if}
      <Button size="small" variant="outlined" disabled={!canClear} onclick={onclear}>
        {t('b25.kbd_off_all')}
      </Button>
    </div>
  </header>

  {#if sources.length > 1 && onsource}
    <div class="source-switch">
      <label class="source-label" for="b25-kbd-source">{t('b25.kbd_source_label')}</label>
      <div class="select-shell">
        <select
          id="b25-kbd-source"
          class="target-select"
          value={activeSource?.addr ?? ''}
          onchange={(e) => onsource((e.currentTarget as HTMLSelectElement).value)}
        >
          {#each sources as src (src.addr)}
            <option value={src.addr}>
              {src.transport === 'classic' ? t('b25.transport_classic') : t('b25.transport_ble')} ·
              {src.name || t('b25.classic_unnamed')} ({src.addr})
            </option>
          {/each}
        </select>
        <span class="caret" aria-hidden="true"><Icon paths={caretPaths} size={20} /></span>
      </div>
    </div>
  {/if}

  <div class="tip" class:unpaired={!hasSource}>
    <span class="tip-icon" aria-hidden="true"><Icon paths={infoPaths} size={20} /></span>
    <p class="tip-text">{hasSource ? t('b25.kbd_hint_active') : t('b25.kbd_hint_pair')}</p>
  </div>

  {#if staleSource && map.keyboard?.source}
    <div class="stale" role="status">
      <span class="stale-icon" aria-hidden="true">
        <Icon paths={readinessIcons.needs_pairing} size={20} />
      </span>
      <p class="stale-text">
        {t('b25.kbd_stale_source', { addr: map.keyboard.source })}
      </p>
    </div>
  {/if}

  {#if rows.length === 0}
    <p class="empty">{t('b25.kbd_no_activities')}</p>
  {:else}
    <ul class="matrix" aria-label={t('b25.kbd_matrix_label')}>
      {#each rows as row (row.activity.id)}
        {@const editing = selectedActivityId === row.activity.id}
        {@const disabled = !hasSource || (!row.hasBtDevices && !row.targetId)}
        {@const guideOpen = openGuideId === row.activity.id}
        {@const candidateName = row.pairCandidate?.name || row.activity.name}
        {@const isPairingThis =
          Boolean(pairingDeviceId) &&
          Boolean(row.pairCandidate) &&
          pairingDeviceId === row.pairCandidate?.id}
        <li
          class="row-card"
          class:routed={row.targetId !== ''}
          class:editing
          data-readiness={row.readiness}
        >
          <div class="row">
            <div class="activity-col">
              <span class="activity-icon" aria-hidden="true">
                <ItemIcon
                  icon={row.activity.icon}
                  paths={activityIconPaths(row.activity)}
                  size={20}
                />
              </span>
              <div class="activity-text">
                <div class="activity-name-line">
                  <span class="activity-name">{row.activity.name}</span>
                  {#if editing}
                    <span class="editing-chip">{t('b25.kbd_selected_activity')}</span>
                  {/if}
                </div>
                {#if !row.hasBtDevices && !row.targetId}
                  <span class="activity-sub">{t('b25.kbd_no_bt_device')}</span>
                {/if}
              </div>
            </div>

            <div class="target-col">
              <div class="select-shell" class:disabled>
                <select
                  class="target-select"
                  aria-label={t('b25.kbd_target_for', { activity: row.activity.name })}
                  value={row.targetId}
                  {disabled}
                  onchange={(event) =>
                    ontarget(row.activity.id, (event.currentTarget as HTMLSelectElement).value)}
                >
                  <option value="">{t('b25.typing_off')}</option>
                  {#each row.options as option (option.id)}
                    <option value={option.id}>{option.name}</option>
                  {/each}
                </select>
                <span class="caret" aria-hidden="true"><Icon paths={caretPaths} size={20} /></span>
              </div>
            </div>

            <div class="status-col">
              <span class="readiness" data-state={row.readiness}>
                <span class="readiness-icon" aria-hidden="true">
                  <Icon paths={readinessIcons[row.readiness]} size={20} />
                </span>
                <span>{readinessLabel(row.readiness)}</span>
              </span>
            </div>
          </div>

          {#if row.needsGuidedPair}
            <div class="guide-cta">
              <span class="guide-callout">
                {row.canPairDirectly
                  ? t('b25.pair_host_needed_bt', { device: candidateName })
                  : t('b25.pair_host_needed_non_bt', { device: candidateName })}
              </span>
              <Button
                size="small"
                variant={row.canPairDirectly ? 'tonal' : 'outlined'}
                disabled={pairingBusy && row.canPairDirectly}
                onclick={() => handlePairClick(row)}
              >
                {t('b25.pair_as_host', { device: candidateName })}
              </Button>
            </div>
          {/if}

          {#if guideOpen}
            <div
              class="guide-panel"
              role="region"
              aria-label={t('b25.guide_title', { device: candidateName })}
            >
              <div class="guide-head">
                <span class="guide-bt-icon" aria-hidden="true">
                  <Icon paths={bluetoothPaths} size={20} />
                </span>
                <div class="guide-head-text">
                  <p class="guide-title">{t('b25.guide_title', { device: candidateName })}</p>
                  <p class="guide-step">{guideText(row.guideKind, candidateName)}</p>
                </div>
              </div>

              {#if isPairingThis}
                <Progress label={t('b25.guide_pairing_active')} />
                <p class="guide-live" role="status">{t('b25.guide_pairing_active')}</p>
              {:else if pairingError && row.canPairDirectly}
                <p class="guide-error" role="alert">{pairingError}</p>
              {:else if !row.canPairDirectly}
                <p class="guide-explain">
                  {t('b25.guide_non_bt_explain', { device: candidateName })}
                </p>
              {/if}

              <div class="guide-actions">
                {#if isPairingThis && onstoppairing}
                  <Button size="small" variant="outlined" onclick={onstoppairing}>
                    {t('b25.guide_stop_pairing')}
                  </Button>
                {/if}
                {#if onopenbluetooth}
                  <Button size="small" variant="tonal" onclick={onopenbluetooth}>
                    {t('b25.guide_open_bt')}
                  </Button>
                {/if}
                {#if row.pairCandidate && onopendevice}
                  <Button
                    size="small"
                    variant="text"
                    onclick={() => onopendevice(row.pairCandidate!.id)}
                  >
                    {t('b25.guide_open_device')}
                  </Button>
                {/if}
                <Button size="small" variant="text" onclick={() => (openGuideId = null)}>
                  {t('actions.done')}
                </Button>
              </div>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .card {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-4);
    border-radius: var(--radius-card);
    background: var(--card);
    border: 1px solid var(--divider);
    min-width: 0;
  }

  .header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .identity {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
  }

  .hero-icon {
    display: inline-grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border-radius: var(--radius-key);
    background: var(--key);
    color: var(--text-variant);
    border: 1px solid var(--divider);
    flex: 0 0 auto;
    transition:
      background var(--dur-short) var(--ease-standard),
      color var(--dur-short) var(--ease-standard),
      border-color var(--dur-short) var(--ease-standard);
  }

  .hero-icon.live {
    background: var(--primary-container);
    color: var(--on-primary-container);
    border-color: var(--primary);
  }

  .identity-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .title {
    margin: 0;
    font-size: var(--size-row);
    font-weight: 600;
    line-height: 1.3;
    color: var(--text);
  }

  .transport-badge {
    display: inline-flex;
    align-items: center;
    padding: 1px var(--space-2);
    border-radius: var(--radius-full);
    font-size: var(--size-overline);
    font-weight: 600;
    color: var(--text-variant);
    background: var(--key);
    border: 1px solid var(--divider);
    white-space: nowrap;
  }

  .transport-badge.classic {
    color: var(--primary);
    border-color: color-mix(in srgb, var(--primary) 45%, transparent);
    background: color-mix(in srgb, var(--primary) 10%, transparent);
  }

  .addr {
    margin: 0;
    font-family: var(--font-mono);
    font-size: var(--size-caption);
    color: var(--text-variant);
  }

  .status-pill {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: 22px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-full);
    font-size: var(--size-caption);
    font-weight: 600;
    line-height: 1.2;
    border: 1px solid var(--divider);
    background: var(--key);
    color: var(--text-variant);
    white-space: nowrap;
  }

  .status-pill .dot {
    width: 7px;
    height: 7px;
    border-radius: var(--radius-full);
    background: var(--text-variant);
    flex: 0 0 auto;
  }

  .status-pill[data-tone='live'] {
    border-color: color-mix(in srgb, var(--live) 45%, transparent);
    background: color-mix(in srgb, var(--live) 14%, transparent);
    color: var(--live);
  }

  .status-pill[data-tone='live'] .dot {
    background: var(--live);
  }

  .status-pill[data-tone='standby'] {
    border-color: color-mix(in srgb, var(--warning) 45%, transparent);
    background: color-mix(in srgb, var(--warning) 12%, transparent);
    color: var(--warning);
  }

  .status-pill[data-tone='standby'] .dot {
    background: var(--warning);
  }

  .header-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .route-count {
    display: inline-flex;
    align-items: center;
    min-height: 26px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-full);
    font-size: var(--size-caption);
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    background: var(--key);
    color: var(--text-variant);
    border: 1px solid var(--divider);
  }

  .route-count.active {
    background: var(--primary-container);
    color: var(--on-primary-container);
    border-color: transparent;
  }

  .source-switch {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .source-label {
    font-size: var(--size-caption);
    font-weight: 600;
    color: var(--text-variant);
  }

  .tip,
  .stale {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    padding: var(--space-3);
    border-radius: var(--radius-key);
    background: var(--key);
    border: 1px solid var(--divider);
  }

  .tip.unpaired {
    background: var(--running);
    border-color: color-mix(in srgb, var(--primary) 35%, transparent);
  }

  .stale {
    background: color-mix(in srgb, var(--warning) 10%, var(--key));
    border-color: color-mix(in srgb, var(--warning) 40%, transparent);
  }

  .tip-icon {
    color: var(--primary);
    flex: 0 0 auto;
    margin-top: 1px;
  }

  .stale-icon {
    color: var(--warning);
    flex: 0 0 auto;
    margin-top: 1px;
  }

  .tip-text,
  .stale-text {
    margin: 0;
    font-size: var(--size-subtitle);
    line-height: 1.4;
    color: var(--text-variant);
  }

  .empty {
    margin: 0;
    padding: var(--space-4);
    text-align: center;
    font-size: var(--size-subtitle);
    color: var(--text-variant);
    background: var(--key);
    border-radius: var(--radius-key);
  }

  .matrix {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .row-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-3);
    border-radius: var(--radius-key);
    background: var(--key);
    border: 1px solid var(--divider);
    transition:
      border-color var(--dur-short) var(--ease-standard),
      background var(--dur-short) var(--ease-standard);
  }

  .row-card.routed[data-readiness='ready'] {
    border-color: color-mix(in srgb, var(--live) 40%, var(--divider));
    background: color-mix(in srgb, var(--live) 6%, var(--key));
  }

  .row-card.routed[data-readiness='connect'],
  .row-card.routed[data-readiness='needs_pairing'] {
    border-color: color-mix(in srgb, var(--warning) 40%, var(--divider));
  }

  .row-card.editing {
    box-shadow: inset 3px 0 0 var(--primary);
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-3);
    align-items: center;
  }

  .activity-col {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
  }

  .activity-icon {
    display: inline-grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: var(--radius-chip);
    background: var(--card);
    color: var(--text);
    border: 1px solid var(--divider);
    flex: 0 0 auto;
  }

  .row-card.routed[data-readiness='ready'] .activity-icon {
    border-color: color-mix(in srgb, var(--live) 40%, transparent);
    color: var(--live);
  }

  .activity-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .activity-name-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .activity-name {
    font-size: var(--size-label);
    font-weight: 600;
    color: var(--text);
    line-height: 1.3;
    overflow-wrap: anywhere;
  }

  .editing-chip {
    font-size: var(--size-overline);
    font-weight: 600;
    padding: 0 var(--space-2);
    border-radius: var(--radius-full);
    background: var(--primary-container);
    color: var(--on-primary-container);
    line-height: 1.5;
  }

  .activity-sub {
    font-size: var(--size-caption);
    color: var(--text-variant);
    line-height: 1.3;
  }

  .target-col {
    min-width: 0;
  }

  .select-shell {
    position: relative;
    display: flex;
    align-items: center;
    min-height: var(--touch-min);
    border-radius: var(--radius-chip);
    border: 1px solid var(--outline);
    background: var(--card);
    transition: border-color var(--dur-short) var(--ease-standard);
  }

  .select-shell:focus-within {
    border-color: var(--primary);
    box-shadow: var(--focus-ring);
  }

  .select-shell.disabled {
    opacity: 0.52;
    border-color: var(--divider);
  }

  .target-select {
    appearance: none;
    width: 100%;
    min-height: var(--touch-min);
    padding: 0 calc(var(--space-3) + 24px) 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-chip);
    background: transparent;
    color: var(--text);
    font-size: var(--size-label);
    cursor: pointer;
    min-width: 0;
  }

  .target-select:focus-visible {
    outline: none;
    box-shadow: none;
  }

  .target-select:disabled {
    cursor: not-allowed;
  }

  .caret {
    position: absolute;
    inset-inline-end: var(--space-3);
    display: inline-grid;
    place-items: center;
    pointer-events: none;
    color: var(--text-variant);
  }

  .status-col {
    display: flex;
    align-items: center;
    justify-content: flex-start;
  }

  .readiness {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: 28px;
    padding: 2px var(--space-3);
    border-radius: var(--radius-full);
    font-size: var(--size-caption);
    font-weight: 600;
    line-height: 1.25;
    border: 1px solid var(--divider);
    background: var(--card);
    color: var(--text-variant);
  }

  .readiness-icon {
    display: inline-grid;
    place-items: center;
    flex: 0 0 auto;
    transform: scale(0.82);
  }

  .readiness[data-state='ready'] {
    border-color: color-mix(in srgb, var(--live) 45%, transparent);
    background: color-mix(in srgb, var(--live) 14%, transparent);
    color: var(--live);
  }

  .readiness[data-state='connect'] {
    border-color: color-mix(in srgb, var(--warning) 45%, transparent);
    background: color-mix(in srgb, var(--warning) 14%, transparent);
    color: var(--warning);
  }

  .readiness[data-state='needs_pairing'] {
    border-color: color-mix(in srgb, var(--error) 45%, transparent);
    background: color-mix(in srgb, var(--error) 12%, transparent);
    color: var(--error);
  }

  .guide-cta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding-top: var(--space-2);
    border-top: 1px solid var(--divider);
  }

  .guide-callout {
    font-size: var(--size-caption);
    color: var(--text-variant);
    line-height: 1.35;
  }

  .guide-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-3);
    border-radius: var(--radius-chip);
    background: var(--card);
    border: 1px solid color-mix(in srgb, var(--primary) 40%, var(--divider));
  }

  .guide-head {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
  }

  .guide-bt-icon {
    display: inline-grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--radius-chip);
    background: var(--primary-container);
    color: var(--on-primary-container);
    flex: 0 0 auto;
  }

  .guide-head-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .guide-title {
    margin: 0;
    font-size: var(--size-label);
    font-weight: 600;
    color: var(--text);
  }

  .guide-step,
  .guide-explain,
  .guide-live,
  .guide-error {
    margin: 0;
    font-size: var(--size-caption);
    line-height: 1.45;
    color: var(--text-variant);
  }

  .guide-live {
    color: var(--primary);
    font-weight: 600;
  }

  .guide-error {
    color: var(--error);
  }

  .guide-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  /* Tablet and wide desktop cards: razor-sharp aligned columns based on card width. */
  @container (min-width: 580px) {
    .row {
      grid-template-columns: minmax(140px, 1.1fr) minmax(150px, 1fr) 224px;
    }

    .readiness {
      white-space: nowrap;
    }

    .status-col {
      justify-content: flex-end;
    }
  }

  @media (forced-colors: active) {
    .readiness[data-state='ready'] {
      border-color: Highlight;
    }
  }
</style>
