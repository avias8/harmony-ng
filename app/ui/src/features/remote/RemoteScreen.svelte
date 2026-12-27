<script lang="ts">
  import hubIcon from '@phosphor-icons/core/assets/regular/wifi-slash.svg?raw';
  import SleepTimerMenu from '../shell/SleepTimerMenu.svelte';
  import { getScreenStatus } from '../../lib/components/screen-status';
  import Button from '../../lib/components/Button.svelte';
  import EmptyState from '../../lib/components/EmptyState.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import ScreenTitle from '../../lib/components/ScreenTitle.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import EquipmentArt from '../devices/EquipmentArt.svelte';
  import { equipmentKind, equipmentPath } from '../devices/equipment-panel';
  import { activityIconKeyword, activityIconPaths } from '../../lib/icons/item-icons';
  import { phosphorPaths } from '../../lib/icons/phosphor';
  import {
    getActivityControl,
    type ActivityControl,
  } from '../../lib/services/activity-control.svelte';
  import { appHubHttp, appHubs, appInventory, appSession } from '../../lib/services/app-hub';
  import { getHub, type HubStore } from '../../lib/services/hub.svelte';
  import type { HubHttpClient } from '../../lib/services/http';
  import type { InventoryStore } from '../../lib/services/inventory.svelte';
  import { servedByHub } from '../../lib/services/platform';
  import type { SessionStore } from '../../lib/services/session.svelte';
  import type { Activity } from '../../lib/services/types';
  import InventoryGate from '../devices/InventoryGate.svelte';
  import EditRemotes from './EditRemotes.svelte';
  import FailureCard from './FailureCard.svelte';
  import { transitionTitle } from './transition';
  import RunningRemote from './RunningRemote.svelte';
  import TransitionCard from './TransitionCard.svelte';
  import { activityBarWindow } from './wide-window.svelte';

  interface Props {
    control?: ActivityControl;
    hub?: Pick<HubStore, 'connection' | 'snapshot' | 'activityState' | 'deviceStates'> &
      Partial<Pick<HubStore, 'rfStatus'>>;
    inventory?: Pick<InventoryStore, 'devices' | 'error' | 'device' | 'follow' | 'load'>;
    /**
     * Creating an activity, editing its remote and fixing a failed start are for
     * admins (docs/API.md 11.5). The role can arrive after the screen opens.
     */
    session?: Pick<SessionStore, 'role'>;
    /** No Hub to talk to: a wrapped app before the user added one (docs/UI_DESIGN.md 7.7). */
    noHub?: boolean;
    /** The running remote reads its layout and sends its keys with it. */
    http?: Pick<HubHttpClient, 'get' | 'post'>;
  }

  let {
    control = getActivityControl(),
    hub = getHub(),
    inventory = appInventory(),
    session = appSession(),
    noHub = !servedByHub() && appHubs().activeId === null,
    http = appHubHttp,
  }: Props = $props();

  const screenStatus = getScreenStatus();
  const isAdmin = $derived(session.role === 'admin');
  const noHubPaths = phosphorPaths(hubIcon);

  // The devices line of each activity; read again when the devices change on the Hub. The screen
  // follows the inventory it opened with: the shell never passes another one. With no Hub there
  // is nothing to read, and the bundle's own origin would answer with an error.
  // svelte-ignore state_referenced_locally
  if (!noHub) inventory.follow();

  function devicesLine(activity: Activity): string | undefined {
    const names = activity.deviceIds.flatMap((id) => inventory.device(id)?.name ?? []);
    return names.length > 0 ? names.join(', ') : undefined;
  }
</script>

{#if noHub}
  <ScreenTitle title={t('nav.remote')} />
  <EmptyState message={t('remote.no_hub')} action={manageHubs}>
    {#snippet icon()}<Icon paths={noHubPaths} />{/snippet}
  </EmptyState>
{:else if control.activities === null}
  <ScreenTitle title={t('nav.remote')} />
  {#if control.hub.connection === 'unreachable'}
    <p class="note">{t('remote.unreachable')}</p>
  {:else if control.loadError !== null}
    <!-- The Hub answers but its list could not be read: the socket will not bring it. -->
    <p class="note" role="alert">{t('remote.load_failed', { error: control.loadError })}</p>
    <div>
      <Button variant="tonal" onclick={() => void control.load()}>{t('actions.retry')}</Button>
    </div>
  {:else}
    <p class="note" role="status">{t('app.loading')}</p>
  {/if}
{:else if control.transitioning}
  <div class="state">
    <ScreenTitle title={transitionTitle(control)} />
    <TransitionCard {control} detailed />
  </div>
{:else if control.phase === 'running'}
  {@const running = control.running}
  {#if running}
    {#if inventory.devices === null}
      <Button variant="power" onclick={() => void control.powerOff()}>{t('terms.turn_off')}</Button>
    {/if}
    <InventoryGate {inventory}>
      <!-- Another activity gets a remote of its own: its keys, its layout, its send log. -->
      {#key running.id}
        <RunningRemote
          {control}
          activity={running}
          inventory={inventory.devices ?? []}
          {devicesLine}
          {hub}
          notice={failure}
          {http}
          canEdit={isAdmin}
        >
          {#snippet timer()}
            {#if control.sleepTimerSupported}<SleepTimerMenu {control} compact header />{/if}
          {/snippet}
        </RunningRemote>
      {/key}
    </InventoryGate>
  {:else}
    <!-- An activity the list does not have yet (created elsewhere, read again on its way). -->
    <div class="state">
      <ScreenTitle
        title={control.currentId ?? ''}
        status="live"
        statusLabel={t('remote.running')}
      />
      {@render failure()}
    </div>
  {/if}
{:else}
  {@const visible = (inventory.devices ?? []).filter((d) => !d.hideInDevicesTab)}
  {@const unknown = control.phase === 'unknown'}
  <div class="state launcher">
    <ScreenTitle
      title={t(unknown ? 'remote.unknown_title' : 'remote.off_title')}
      subtitle={unknown
        ? t('remote.unknown_subtitle')
        : screenStatus()
          ? undefined
          : t('remote.off_subtitle')}
    />
    {@render failure()}
    <!-- An empty Hub offers one step at a time: a device, then an activity (UI_DESIGN.md 7.7). -->
    {#if control.activities.length === 0 && inventory.devices === null && inventory.error === null}
      <!-- Which step comes first is not known until the devices are read. -->
      <p class="note" role="status">{t('app.loading')}</p>
    {:else if control.activities.length === 0 && inventory.devices?.length === 0}
      <EmptyState message={t('remote.no_devices')} action={isAdmin ? addDevice : undefined} />
    {:else if control.activities.length === 0}
      <EmptyState
        message={t('remote.no_activities')}
        action={isAdmin ? createActivity : undefined}
      />
    {:else}
      <section>
        <h2>{t('nav.activities')}</h2>
        <ul class="tiles" aria-label={t('nav.activities')}>
          {#each control.activities as activity (activity.id)}
            {@const kind = activityIconKeyword(activity)}
            {@const audio = ['music', 'sonos', 'hifi', 'receiver', 'soundbar'].includes(kind)}
            <li>
              <button
                class:audio
                class:game={['game', 'ps', 'xbox', 'switch'].includes(kind)}
                type="button"
                disabled={unknown}
                onclick={() => void control.startActivity(activity.id)}
              >
                <span class="scene" aria-hidden="true">
                  {#if audio}
                    <span class="record"></span>
                  {:else}
                    <svg viewBox="0 0 240 152" preserveAspectRatio="xMaxYMax slice">
                      <circle cx="169" cy="53" r="31" fill="#ffe3ad" />
                      <path
                        d="M0 111 56 77 89 91 133 52 175 87 209 47 240 66V152H0Z"
                        fill="#fff"
                        opacity=".28"
                      />
                      <path
                        d="M0 128 83 84 123 104 188 66 211 92 240 79V152H0Z"
                        fill="#172854"
                        opacity=".5"
                      />
                      <path d="M0 133Q115 90 158 106T240 88V152H0Z" fill="#0a2549" opacity=".65" />
                      <path
                        d="M0 149 132 124 175 130 240 106V152H0Z"
                        fill="#0a193c"
                        opacity=".66"
                      />
                    </svg>
                  {/if}
                </span>
                <span class="symbol"><Icon paths={activityIconPaths(activity)} size={24} /></span>
                <strong>{activity.name}</strong>
                {#if devicesLine(activity)}<small>{devicesLine(activity)}</small>{/if}
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if visible.length}
      <section class="shortcuts">
        <h2>{t('nav.devices')}</h2>
        <ul class="equipment" aria-label={t('nav.devices')}>
          {#each visible as device (device.id)}
            <li>
              <a href={'#' + equipmentPath(device)}>
                <div class="mini"><EquipmentArt kind={equipmentKind(device)} /></div>
                <div>
                  <strong>{device.name}</strong>
                  {#if device.manufacturer || device.model}
                    <small>{[device.manufacturer, device.model].filter(Boolean).join(' ')}</small>
                  {/if}
                </div>
              </a>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if isAdmin}<EditRemotes status={hub.rfStatus} />{/if}
  </div>
{/if}

<!-- A failed power off shows on the off screen, a failed start on the running one. -->
{#snippet failure()}
  {#if control.failure}
    <FailureCard {control} failure={control.failure} canRepair={isAdmin} />
  {/if}
{/snippet}

{#snippet editRemotes()}<EditRemotes status={hub.rfStatus} iconOnly />{/snippet}

{#snippet manageHubs()}
  <Button href="#/settings/hubs">{t('remote.manage_hubs')}</Button>
{/snippet}

{#snippet addDevice()}
  <Button href="#/devices">{t('remote.add_first_device')}</Button>
{/snippet}

{#snippet createActivity()}
  <Button href="#/activities">{t('remote.create_activity')}</Button>
{/snippet}

<style>
  .launcher :global(.screen-title .title) {
    font-size: clamp(1.875rem, 3.2vw, 2.5rem);
    letter-spacing: -0.035em;
    font-weight: 650;
  }
  .launcher h2 {
    margin: 0 0 var(--space-3);
    font-size: 1.125rem;
    letter-spacing: -0.02em;
    font-weight: 600;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 17rem), 1fr));
    gap: var(--space-4);
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .tiles button {
    --base: #102c56;
    --sky: #439ee0;
    position: relative;
    isolation: isolate;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    align-items: flex-start;
    width: 100%;
    height: 100%;
    min-height: 9.5rem;
    padding: 20px;
    border: 0;
    border-radius: var(--radius-card);
    background: linear-gradient(115deg, var(--base), var(--sky));
    color: #fff;
    font: inherit;
    text-align: start;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .tiles .audio {
    --base: #371e5b;
    --sky: #c889cf;
  }
  .tiles .game {
    --base: #093d46;
    --sky: #24a995;
  }
  .scene,
  .scene::after {
    position: absolute;
    inset: 0;
    z-index: -1;
    pointer-events: none;
  }
  .scene::after {
    content: '';
    z-index: 1;
    background:
      linear-gradient(90deg, var(--base), transparent 88%),
      linear-gradient(transparent 18%, rgb(6 12 40 / 75%));
  }
  .scene svg {
    position: absolute;
    inset: 0 0 0 auto;
    height: 100%;
    width: min(72%, 340px);
  }
  .record {
    position: absolute;
    top: -15%;
    right: max(-12%, -64px);
    width: min(68%, 300px);
    aspect-ratio: 1;
    border-radius: 50%;
    background:
      radial-gradient(circle, #251331 2%, #ffbe99 2.5% 17%, #201335 17.5% 21%, transparent 21.5%),
      repeating-radial-gradient(circle, transparent 0 4px, #ffffff25 5px, transparent 6px),
      conic-gradient(from 10deg, #251433, #89569e, #1b112d, #281639, #a773b5, #190f2a, #251433);
    box-shadow:
      0 0 0 1px #ffffff50,
      0 14px 32px #18092555;
  }
  .symbol {
    display: grid;
    place-items: center;
    background: #ffffff20;
    border: 1px solid #ffffff38;
    border-radius: var(--radius-key);
    width: 46px;
    height: 46px;
    margin-bottom: auto;
  }
  @media (min-width: 768px) {
    .tiles button {
      min-height: 12rem;
      padding: var(--space-5);
    }
  }
  .tiles strong {
    font-size: var(--size-card-title);
    font-weight: 600;
    letter-spacing: -0.02em;
    margin-top: var(--space-3);
    line-height: 1.15;
  }
  .tiles small {
    font-size: var(--size-label);
    line-height: 1.45;
  }
  .tiles button:disabled {
    opacity: 0.6;
    cursor: default;
  }
  /* Forced colours drop the gradient: an outline keeps each tile a button. */
  @media (forced-colors: active) {
    .tiles button {
      border: 1px solid ButtonText;
    }
  }
  .tiles button:focus-visible {
    box-shadow: var(--focus-ring);
  }
  .tiles button:enabled:hover .symbol {
    background: #ffffff40;
  }
  .tiles button:active:enabled .symbol {
    background: #ffffff55;
  }

  .equipment {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 17rem), 1fr));
    gap: 12px;
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .equipment a {
    display: flex;
    height: 100%;
    align-items: center;
    gap: 14px;
    padding: 14px;
    border-radius: var(--radius-card);
    background: var(--card);
    border: 1px solid var(--divider);
    text-decoration: none;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .equipment a:hover {
    border-color: var(--primary);
  }
  .equipment a:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }
  .equipment strong {
    font-size: 1rem;
    font-weight: 600;
  }
  .equipment small {
    display: block;
    margin-top: 3px;
    color: var(--text-variant);
    font-size: var(--size-label);
  }
  .mini {
    width: 30%;
    max-width: 104px;
    min-width: 64px;
    min-height: 56px;
    flex: none;
    display: grid;
    align-items: center;
    justify-items: center;
    border-radius: 12px;
    padding: 5px;
    background: linear-gradient(140deg, var(--equipment-bg-start), var(--equipment-bg-end));
  }
  @media (min-width: 980px) {
    .equipment a {
      flex-direction: column;
      align-items: stretch;
      gap: 12px;
      padding: 12px 12px 16px;
    }
    .equipment a > div:last-child {
      padding-inline: 5px;
    }
    .mini {
      max-width: none;
      width: 100%;
      height: 108px;
      background:
        radial-gradient(ellipse at 80% -30%, var(--equipment-bg-glow), transparent 68%),
        linear-gradient(135deg, var(--equipment-bg-start), var(--equipment-bg-end));
    }
    .mini :global(svg) {
      max-width: 205px;
    }
  }

  /* The Remote route is wide for the running remote; its grids are on an expanded window only. */
  .state {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    max-width: var(--page);
    margin-inline: auto;
  }
  @media (min-width: 840px) and (min-height: 480px) {
    .state {
      max-width: none;
    }
  }

  .note {
    margin: 0;
    color: var(--text-variant);
    font-size: var(--size-body);
  }
</style>
