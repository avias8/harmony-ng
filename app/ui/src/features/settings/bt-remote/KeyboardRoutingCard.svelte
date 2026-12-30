<script lang="ts">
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
  import SectionLabel from '../../../lib/components/SectionLabel.svelte';
  import { t } from '../../../lib/i18n/index.svelte';
  import { activityIconPaths } from '../../../lib/icons/item-icons';
  import { phosphorPaths } from '../../../lib/icons/phosphor';
  import type { Activity, BtRemoteMap, BtRemoteStatus, Device } from '../../../lib/services/types';
  import { remoteLink } from './b25-status';
  import {
    buildKeyboardRows,
    countActiveRoutes,
    hasAnyKeyboardRouting,
    hasStaleKeyboardSource,
    type KeyboardReadiness,
  } from './keyboard-routing';

  /**
   * Dedicated BLE Keyboard routing card ("Type across activities"): shows the paired keyboard
   * status, a quick pairing/bypass tip, an "Off everywhere" one-tap reset, and one responsive row
   * per activity with its target Bluetooth host dropdown and live readiness badge.
   */
  interface Props {
    status: BtRemoteStatus | null;
    name: string;
    pinned: string;
    map: BtRemoteMap;
    activities: readonly Activity[];
    devices: readonly Device[];
    /** Currently selected activity in the Button Map panel below, if any. */
    selectedActivityId?: string;
    ontarget: (activityId: string, deviceId: string) => void;
    onclear: () => void;
  }

  let {
    status,
    name,
    pinned,
    map,
    activities,
    devices,
    selectedActivityId = '',
    ontarget,
    onclear,
  }: Props = $props();

  const keyboardPaths = phosphorPaths(keyboardIcon);
  const caretPaths = phosphorPaths(caretIcon);
  const infoPaths = phosphorPaths(infoIcon);
  const readinessIcons: Record<KeyboardReadiness, readonly string[]> = {
    ready: phosphorPaths(checkCircleIcon),
    connect: phosphorPaths(plugIcon),
    needs_pairing: phosphorPaths(warningIcon),
    off: phosphorPaths(prohibitIcon),
  };

  const link = $derived(remoteLink(status, pinned));
  const linkTone = $derived(link === 'connected' ? 'live' : link === 'paired' ? 'standby' : 'none');
  const linkLabel = $derived(
    link === 'connected'
      ? t('b25.kbd_status_connected')
      : link === 'paired'
        ? t('b25.kbd_status_standby')
        : t('b25.kbd_status_unpaired'),
  );

  const rows = $derived(buildKeyboardRows(activities, devices, status, map, pinned));
  const activeCount = $derived(countActiveRoutes(rows));
  const staleSource = $derived(hasStaleKeyboardSource(map, pinned));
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
</script>

<SectionLabel label={t('b25.kbd_title')} id="b25-keyboard-routing" />
<section class="card" aria-labelledby="b25-keyboard-routing">
  <header class="header">
    <div class="identity">
      <span
        class="hero-icon"
        class:live={link === 'connected' && activeCount > 0}
        aria-hidden="true"
      >
        <Icon paths={keyboardPaths} size={24} />
      </span>
      <div class="identity-text">
        <div class="title-line">
          <h3 class="title">{pinned ? name : t('b25.kbd_unpaired_title')}</h3>
          <span class="status-pill" data-tone={linkTone}>
            <span class="dot" aria-hidden="true"></span>
            <span>{linkLabel}</span>
          </span>
        </div>
        {#if pinned}
          <p class="addr">{pinned}</p>
        {/if}
      </div>
    </div>

    <div class="header-actions">
      {#if pinned && rows.length > 0}
        <span class="route-count" class:active={activeCount > 0}>
          {t('b25.kbd_active_count', { count: activeCount, total: rows.length })}
        </span>
      {/if}
      <Button size="small" variant="outlined" disabled={!canClear} onclick={onclear}>
        {t('b25.kbd_off_all')}
      </Button>
    </div>
  </header>

  <div class="tip" class:unpaired={!pinned}>
    <span class="tip-icon" aria-hidden="true"><Icon paths={infoPaths} size={20} /></span>
    <p class="tip-text">{pinned ? t('b25.kbd_hint_active') : t('b25.kbd_hint_pair')}</p>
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
        {@const disabled = !pinned || (!row.hasBtDevices && !row.targetId)}
        <li
          class="row"
          class:routed={row.targetId !== ''}
          class:editing
          data-readiness={row.readiness}
        >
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

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-3);
    border-radius: var(--radius-key);
    background: var(--key);
    border: 1px solid var(--divider);
    transition:
      border-color var(--dur-short) var(--ease-standard),
      background var(--dur-short) var(--ease-standard);
  }

  .row.routed[data-readiness='ready'] {
    border-color: color-mix(in srgb, var(--live) 40%, var(--divider));
    background: color-mix(in srgb, var(--live) 6%, var(--key));
  }

  .row.routed[data-readiness='connect'],
  .row.routed[data-readiness='needs_pairing'] {
    border-color: color-mix(in srgb, var(--warning) 40%, var(--divider));
  }

  .row.editing {
    box-shadow: inset 3px 0 0 var(--primary);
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

  .row.routed[data-readiness='ready'] .activity-icon {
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
