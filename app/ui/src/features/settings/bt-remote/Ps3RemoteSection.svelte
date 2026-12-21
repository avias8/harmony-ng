<script lang="ts">
  import { onDestroy } from 'svelte';
  import Button from '../../../lib/components/Button.svelte';
  import Dialog from '../../../lib/components/Dialog.svelte';
  import Progress from '../../../lib/components/Progress.svelte';
  import SectionLabel from '../../../lib/components/SectionLabel.svelte';
  import StatusDot from '../../../lib/components/StatusDot.svelte';
  import { t } from '../../../lib/i18n/index.svelte';
  import { bdRemoteAction, type BtRemoteHttp } from '../../../lib/services/bt-remote';
  import { HubError } from '../../../lib/services/http';
  import type { BtRemoteStatus } from '../../../lib/services/types';
  import { errorMessage } from '../../../lib/util/errors';
  import { keyName, type BtKey } from './b25-keys';
  import type { KeyState } from './b25-map';
  import { bdAddress, PAIR_LIMIT_MS, ps3Keys, SEARCH_MS } from './ps3-keys';

  /**
   * The PlayStation 3's BD Remote as a second Bluetooth input (docs/API.md 6.2b), as the
   * Companion apps have it: pair it (START + ENTER held), forget it, and map the keys the B25 does
   * not have. Its other keys share the B25's names, so the picture maps them for both remotes.
   */
  interface Props {
    http: BtRemoteHttp;
    status: BtRemoteStatus | null;
    describe: (key: BtKey) => { state: KeyState; action: string | null };
    onpick: (key: BtKey) => void;
    /** Reads the status again; the screen polls it too. */
    onrefresh: () => Promise<void>;
  }

  let { http, status, describe, onpick, onrefresh }: Props = $props();

  let started = $state<number | null>(null);
  let now = $state(Date.now());
  let line = $state<string | null>(null);
  let failed = $state(false);
  let confirmForget = $state(false);
  let clock: ReturnType<typeof setInterval> | undefined;

  const remote = $derived(status?.bd_remote);
  const addr = $derived(bdAddress(remote));
  const keys = $derived(ps3Keys(remote?.scoped_mapping === true));
  const running = $derived(status?.running !== false);
  const searching = $derived(started !== null);
  const left = $derived(started === null ? 0 : Math.max(0, SEARCH_MS - (now - started)));

  function stop(text: string, failure: boolean): void {
    started = null;
    line = text;
    failed = failure;
    clearInterval(clock);
  }

  // A request only starts the search: the remote counts as paired once the status has its address.
  $effect(() => {
    if (started === null) return;
    const elapsed = now - started;
    if (addr) stop(t('ps3_remote.paired'), false);
    else if (elapsed >= PAIR_LIMIT_MS || (remote?.pairing !== true && elapsed >= SEARCH_MS)) {
      stop(t('ps3_remote.not_found'), true);
    }
  });

  function why(error: unknown): string {
    if (error instanceof HubError && error.status === 409) return t('ps3_remote.no_profile');
    if (error instanceof HubError && (error.status === 404 || error.status === 501)) {
      return t('ps3_remote.unsupported');
    }
    return t('ps3_remote.failed', { error: errorMessage(error) });
  }

  async function pair(): Promise<void> {
    line = null;
    failed = false;
    try {
      await bdRemoteAction(http, 'pair');
    } catch (error) {
      stop(why(error), true);
      return;
    }
    started = now = Date.now();
    clock = setInterval(() => (now = Date.now()), 1000);
    await onrefresh();
  }

  async function forget(): Promise<void> {
    confirmForget = false;
    try {
      await bdRemoteAction(http, 'forget');
      line = t('ps3_remote.forgotten');
      failed = false;
    } catch (error) {
      line = why(error);
      failed = true;
    }
    await onrefresh();
  }

  /** As the Bluetooth remote grid names its keys. */
  function label(key: BtKey, state: KeyState, action: string | null): string {
    const name = keyName(key);
    if (state === 'unmapped' || !action) return t('b25.key_unmapped', { key: name });
    return t(state === 'mapped' ? 'b25.key_mapped' : 'b25.key_inherited', { key: name, action });
  }

  onDestroy(() => clearInterval(clock));
</script>

<SectionLabel label={t('ps3_remote.title')} />
<div class="card">
  <div class="head">
    <span class="address">{addr || t('ps3_remote.not_paired')}</span>
    {#if addr}
      <StatusDot
        label={remote?.connected ? t('ps3_remote.connected') : t('ps3_remote.registered')}
        tone={remote?.connected ? 'live' : 'attention'}
      />
    {/if}
  </div>
  {#if searching}
    <p class="hint">{t('ps3_remote.keep_holding')}</p>
    <Progress
      label={left > 0
        ? t('ps3_remote.searching', { seconds: Math.ceil(left / 1000) })
        : t('ps3_remote.checking')}
    />
  {:else if !addr}
    <p class="hint">{t('ps3_remote.hint')}</p>
  {/if}
  {#if line}
    <p class={['line', failed && 'failed']} role="status">{line}</p>
  {/if}
  <div class="buttons">
    {#if addr}
      <Button variant="outlined" onclick={() => (confirmForget = true)}>
        {t('ps3_remote.forget')}
      </Button>
    {:else}
      <Button variant="tonal" disabled={searching || !running} onclick={() => void pair()}>
        {failed ? t('ps3_remote.pair_again') : t('ps3_remote.pair')}
      </Button>
    {/if}
  </div>

  {#if addr}
    <p class="hint">{t('ps3_remote.keys_hint')}</p>
    <ul class="keys" aria-label={t('ps3_remote.keys')}>
      {#each keys as key (key.id)}
        {@const shown = describe(key)}
        <li>
          <button
            type="button"
            class="key"
            data-state={shown.state}
            aria-label={label(key, shown.state, shown.action)}
            onclick={() => onpick(key)}
          >
            <span class="printed">{keyName(key)}</span>
            <span class="action">{shown.action ?? '—'}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

{#if confirmForget}
  <Dialog
    open
    title={t('ps3_remote.forget_title')}
    message={t('ps3_remote.forget_message')}
    confirmLabel={t('ps3_remote.forget')}
    cancelLabel={t('actions.cancel')}
    destructive
    onconfirm={() => void forget()}
    oncancel={() => (confirmForget = false)}
  />
{/if}

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border-radius: var(--radius-card);
    background: var(--card);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .address {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .hint,
  .line {
    margin: 0;
    color: var(--text-variant);
    font-size: var(--size-subtitle);
    line-height: 1.4;
  }

  .failed {
    color: var(--error);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .keys {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .key {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    width: 100%;
    min-height: 48px;
    padding: var(--space-2);
    border: 1px solid var(--outline);
    border-radius: var(--radius-key);
    background: none;
    color: inherit;
    font: inherit;
    text-align: start;
    cursor: pointer;
  }

  .key[data-state='mapped'] {
    border-color: var(--primary);
  }

  .printed {
    font-weight: 600;
  }

  .action {
    overflow: hidden;
    max-width: 100%;
    color: var(--text-variant);
    font-size: var(--size-caption);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
