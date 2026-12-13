<script lang="ts">
  import { untrack } from 'svelte';
  import Button from '../../lib/components/Button.svelte';
  import ListGroup from '../../lib/components/ListGroup.svelte';
  import ListRow from '../../lib/components/ListRow.svelte';
  import ScreenTitle from '../../lib/components/ScreenTitle.svelte';
  import SectionLabel from '../../lib/components/SectionLabel.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { appHubHttp } from '../../lib/services/app-hub';
  import { getHub } from '../../lib/services/hub.svelte';
  import type { ActivitiesResponse, Activity, Device, Inventory } from '../../lib/services/types';
  import { activityDevices, commandNames, sortedActivities } from './remote-model';

  /**
   * First slice of the Remote tab (roadmap 5.4): the activities, start and turn off, and the
   * commands of the running activity's devices as keys. The designed remote (key map, more keys,
   * keyboard) replaces the command grid later.
   */
  const hub = getHub();
  const http = appHubHttp;

  let activities = $state<Activity[]>([]);
  let devices = $state<Device[]>([]);
  let loaded = $state(false);
  let loadError = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let pending = $state<string | null>(null);

  const currentId = $derived(hub.currentActivityId);
  const stateCode = $derived(hub.activityState?.state ?? 0);
  const running = $derived(activities.find((activity) => activity.id === currentId) ?? null);
  const runningDevices = $derived(running ? activityDevices(running, devices) : []);
  const others = $derived(activities.filter((activity) => activity.id !== currentId));

  const statusLabel = $derived(
    stateCode === 1
      ? t('remote.starting')
      : stateCode === 3
        ? t('remote.stopping')
        : running
          ? t('remote.running')
          : t('remote.idle'),
  );

  function message(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }

  async function load(): Promise<void> {
    try {
      const [list, inventory] = await Promise.all([
        http.get<ActivitiesResponse>('/api/activities'),
        http.get<Inventory>('/api/inventory'),
      ]);
      activities = sortedActivities(list?.activities ?? []);
      devices = inventory?.devices ?? [];
      loadError = null;
      loaded = true;
      hub.markFresh?.(['activities', 'devices']);
    } catch (error) {
      loadError = t('remote.load_failed', { error: message(error) });
    }
  }

  // Load once the Hub answers, and again when its activities or devices change.
  $effect(() => {
    if (hub.isConnected) void load();
  });
  let handledChange: unknown = null;
  $effect(() => {
    const change = hub.configChanged;
    const stale = (hub.staleFiles ?? []).some(
      (file) => file === 'activities' || file === 'devices',
    );
    if (!untrack(() => loaded)) return;
    const changed =
      change !== handledChange &&
      (change?.files ?? []).some((file) => file === 'activities' || file === 'devices');
    if (changed || stale) {
      handledChange = change;
      void load();
    }
  });

  async function start(activity: Activity): Promise<void> {
    actionError = null;
    pending = activity.id;
    try {
      await http.post('/api/activity', { activity: activity.id });
    } catch (error) {
      actionError = t('remote.start_failed', { name: activity.name, error: message(error) });
    } finally {
      pending = null;
    }
  }

  async function turnOff(): Promise<void> {
    actionError = null;
    pending = '-1';
    try {
      await http.post('/api/poweroff', {});
    } catch (error) {
      actionError = t('remote.stop_failed', { error: message(error) });
    } finally {
      pending = null;
    }
  }

  async function send(device: Device, command: string): Promise<void> {
    actionError = null;
    try {
      // `live`: a person's press, sent at once like a remote key (docs/API.md 5.1).
      await http.post('/api/ir-send', { deviceId: device.id, command, live: true });
    } catch (error) {
      actionError = t('remote.send_failed', { command, error: message(error) });
    }
  }
</script>

<ScreenTitle
  title={running ? running.name : t('nav.remote')}
  statusLabel={hub.isConnected ? statusLabel : undefined}
  status={running ? 'live' : 'inactive'}
>
  {#snippet action()}
    {#if running || stateCode === 1}
      <Button variant="power" loading={pending === '-1' || stateCode === 3} onclick={turnOff}>
        {t('terms.turn_off')}
      </Button>
    {/if}
  {/snippet}
</ScreenTitle>

{#if actionError}
  <p class="error" role="alert">{actionError}</p>
{/if}

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
  <Button variant="tonal" onclick={() => void load()}>{t('actions.retry')}</Button>
{:else if !loaded}
  <p class="status" role="status">{t('app.loading')}</p>
{:else if activities.length === 0}
  <p class="status">{t('remote.none')}</p>
{:else}
  {#if running}
    {#each runningDevices as device (device.id)}
      {@const names = commandNames(device)}
      <section class="device">
        <SectionLabel label={device.name} />
        {#if names.length === 0}
          <p class="status">{t('remote.no_commands')}</p>
        {:else}
          <div class="keys">
            {#each names as name (name)}
              <Button variant="tonal" size="small" onclick={() => void send(device, name)}>
                {name}
              </Button>
            {/each}
          </div>
        {/if}
      </section>
    {/each}
  {/if}

  <section class="device">
    <SectionLabel
      id="remote-activities"
      label={running ? t('remote.switch') : t('remote.choose')}
    />
    <ListGroup labelledby="remote-activities">
      {#each others as activity (activity.id)}
        <ListRow
          title={activity.name}
          chevron
          disabled={pending !== null}
          onclick={() => void start(activity)}
        />
      {/each}
    </ListGroup>
  </section>
{/if}

<style>
  .device {
    margin-top: var(--space-5);
  }

  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .status {
    margin: var(--space-4) 0;
    color: var(--text-variant);
    font-size: var(--size-body);
  }

  .error {
    margin: var(--space-3) 0;
    color: var(--error);
    font-size: var(--size-body);
  }
</style>
