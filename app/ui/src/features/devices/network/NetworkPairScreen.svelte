<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Banner from '../../../lib/components/Banner.svelte';
  import Button from '../../../lib/components/Button.svelte';
  import ListGroup from '../../../lib/components/ListGroup.svelte';
  import ListRow from '../../../lib/components/ListRow.svelte';
  import TextField from '../../../lib/components/TextField.svelte';
  import SelectField from '../../../lib/components/SelectField.svelte';
  import { t } from '../../../lib/i18n/index.svelte';
  import { appHubHttp } from '../../../lib/services/app-hub';
  import { getHub, type HubStore } from '../../../lib/services/hub.svelte';
  import { HubError } from '../../../lib/services/http';
  import {
    getPairSession,
    pairSessionStep,
    type PairAction,
    type PairSessionHttp,
  } from '../../../lib/services/pair-session';
  import type { PairSession } from '../../../lib/services/types';
  import { errorMessage } from '../../../lib/util/errors';
  import {
    POLL_MS,
    ENDED_STAGES,
    activityModes,
    finishActivities,
    keptCommands,
    offeredActivities,
    startedElsewhere,
    suggestedMode,
    type ActivityMode,
  } from './network-pair';

  let {
    http = appHubHttp,
    hub = getHub(),
  }: { http?: PairSessionHttp; hub?: Pick<HubStore, 'pairSession'> } = $props();
  let current = $state.raw<PairSession>();
  let pin = $state('');
  let name = $state('');
  let modes = $state<Record<string, ActivityMode>>({});
  let problem = $state('');
  let unsupported = $state(false);
  let sending = $state(false);
  let polling = false;
  let closed = false;
  let revision = 0;
  // Ignore the cached event from before navigation. Read the session on entry.
  let seen = untrack(() => hub.pairSession);
  function show(s: PairSession) {
    revision++;
    if (
      current?.stage !== s.stage ||
      current.host !== s.host ||
      current.plugin !== s.plugin ||
      current.started_by !== s.started_by
    ) {
      pin = '';
      name = s.device_name ?? '';
      modes = {};
    }
    current = s;
    problem = '';
  }
  $effect(() => {
    const event = hub.pairSession;
    if (event && event !== seen)
      untrack(() => {
        seen = event;
        show(event);
      });
  });
  function failed(e: unknown) {
    if (e instanceof HubError) {
      if (e.status === 404) {
        unsupported = true;
        return;
      }
      if (
        e.status === 409 &&
        e.data &&
        typeof e.data === 'object' &&
        'stage' in e.data &&
        typeof e.data.stage === 'string'
      ) {
        show(e.data as PairSession);
        return;
      }
    }
    problem = errorMessage(e);
  }
  async function poll() {
    if (polling || sending || unsupported) return;
    polling = true;
    const at = revision;
    try {
      const s = await getPairSession(http);
      if (!closed && at === revision) show(s);
    } catch (e) {
      if (!closed && at === revision) failed(e);
    } finally {
      polling = false;
    }
  }
  function cancelOwned(s?: PairSession) {
    if (s?.started_by === 'app' && !ENDED_STAGES.has(s.stage))
      void pairSessionStep(http, 'cancel').catch(() => undefined);
  }
  async function step(action: PairAction, body: Record<string, unknown> = {}) {
    if (sending) return;
    sending = true;
    const at = ++revision;
    try {
      const s = await pairSessionStep(http, action, body);
      if (at !== revision) return;
      if (closed) {
        if (action === 'discover') cancelOwned(s);
        return;
      }
      show(s);
    } catch (e) {
      if (!closed && at === revision) failed(e);
    } finally {
      sending = false;
    }
  }
  onMount(() => {
    void poll();
    const timer = setInterval(() => void poll(), POLL_MS);
    return () => {
      closed = true;
      clearInterval(timer);
      cancelOwned(current);
    };
  });
  const search = () => void step('discover', { force: true });
</script>

<section>
  {#if unsupported}
    <Banner tone="warning" message={t('pair.old_hub')} />
  {:else}
    {#if problem}<Banner tone="error" message={problem} />{/if}
    {#if current}
      {@const s = current}
      {@const who = startedElsewhere(s)}
      {#if who}<p>{t('pair.started_by', { who })}</p>{/if}
      {#if s.device_name || s.plugin_name}<strong>{s.device_name || s.plugin_name}</strong>{/if}
      {#if s.stage === 'idle'}
        <p>{t('pair.intro')}</p>
        <Button disabled={sending} onclick={() => void step('discover')}>{t('pair.search')}</Button>
      {:else if s.stage === 'choose'}
        {#if s.candidates?.length}
          <ListGroup label={t('pair.pick')}>
            {#each s.candidates as c, i (c.index ?? i)}
              <ListRow
                title={c.name}
                subtitle={[
                  c.plugin_name,
                  c.model,
                  c.host,
                  c.device_id && t('pair.already', { name: c.device_name || c.device_id }),
                ]
                  .filter(Boolean)
                  .join(' · ')}
                disabled={sending}
                onclick={() => void step('start', { candidate: c.index ?? i })}
                chevron
              />
            {/each}
          </ListGroup>
        {:else}<p>{t('pair.none')}</p>{/if}
        <Button variant="outlined" disabled={sending} onclick={search}>
          {t('pair.search_again')}
        </Button>
      {:else if s.stage === 'pin_required'}
        <form
          onsubmit={(e) => {
            e.preventDefault();
            if (pin.trim()) void step('pin', { pin: pin.trim() });
          }}
        >
          <TextField
            label={s.message || t('pair.enter_code')}
            bind:value={pin}
            inputmode="numeric"
            maxlength={s.pin_length || 8}
            autocomplete="one-time-code"
            hint={t('pair.code_remote')}
          />
          <Button type="submit" disabled={sending || !pin.trim()}>{t('pair.send_code')}</Button>
        </form>
      {:else if s.stage === 'paired'}
        {@const acts = offeredActivities(s)}
        <TextField label={t('pair.name')} bind:value={name} />
        {#if acts.length}<strong>{t('pair.activities')}</strong>{/if}
        {#each acts as a (a.id)}
          <SelectField
            label={a.name}
            value={modes[a.id] ?? suggestedMode(a)}
            options={activityModes(a).map((value) => ({
              value,
              label: t(
                value === 'replace' ? 'pair.replace' : value === 'add' ? 'pair.add' : 'pair.skip',
              ),
            }))}
            onchange={(v) => (modes[a.id] = v as ActivityMode)}
          />
        {/each}
        <Button
          disabled={sending}
          onclick={() =>
            void step('finish', {
              name: name.trim() || s.device_name,
              activities: finishActivities(acts, modes),
            })}
        >
          {t('pair.save')}
        </Button>
      {:else if s.stage === 'done'}
        {@const kept = keptCommands(s.result)}
        <p role="status">{t('pair.done')}</p>
        {#if kept.length}<p>{t('pair.kept', { list: kept.join(', ') })}</p>{/if}
        <Button disabled={sending} onclick={search}>{t('pair.another')}</Button>
      {:else if s.stage === 'error'}
        <Banner tone="error" message={s.error || s.message || t('pair.failed')} />
        <Button disabled={sending} onclick={search}>{t('pair.try_again')}</Button>
      {:else}
        <p role="status">
          {s.stage === 'discovering'
            ? t('pair.searching')
            : s.stage === 'pairing'
              ? t('pair.connecting')
              : s.stage === 'applying'
                ? t('pair.saving')
                : s.message || t('pair.confirm')}
        </p>
      {/if}
      {#if !ENDED_STAGES.has(s.stage)}
        <Button variant="outlined" disabled={sending} onclick={() => void step('cancel')}>
          {t('actions.cancel')}
        </Button>
      {/if}
    {:else if !problem}<p role="status">{t('app.loading')}</p>{/if}
  {/if}
</section>

<style>
  section,
  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    overflow-wrap: anywhere;
  }
</style>
