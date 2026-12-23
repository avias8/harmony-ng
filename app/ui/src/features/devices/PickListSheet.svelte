<script lang="ts">
  import type { PickHttp } from './pick-list';
  import { untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import Button from '../../lib/components/Button.svelte';
  import Sheet from '../../lib/components/Sheet.svelte';
  import SwitchRow from '../../lib/components/SwitchRow.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import type { PluginPairing, PluginPairItem } from '../../lib/services/types';
  import { errorMessage } from '../../lib/util/errors';
  import { pickedIds, pickItems, searchPlugin, writePicked } from './pick-list';

  /**
   * A setting's pick list (docs/PLUGINS.md, "Pick lists"): what the setting names together with
   * what the plugin's search finds now. The setting changes only with "Use selection"; an id the
   * search did not find stays until it is switched off.
   */
  interface Props {
    http: PickHttp;
    open: boolean;
    pluginId: string;
    title: string;
    pairing: PluginPairing;
    value: string;
    port?: number;
    onpick: (value: string) => void;
    onclose: () => void;
    pollMs?: number;
  }

  let {
    http,
    open,
    pluginId,
    title,
    pairing,
    value,
    port,
    onpick,
    onclose,
    pollMs = 1000,
  }: Props = $props();

  let searching = $state(false);
  let error = $state('');
  let saved = $state.raw<string[]>([]);
  let found = $state.raw<PluginPairItem[]>([]);
  const chosen = new SvelteSet<string>();
  // Bumped when the sheet closes or searches again: an older search's answer is dropped.
  let run = 0;

  const rows = $derived([
    ...found,
    ...saved.filter((id) => !found.some((item) => item.id === id)).map((id) => ({ id })),
  ] as PluginPairItem[]);

  $effect(() => {
    if (!open) return;
    untrack(() => {
      saved = pickedIds(value);
      found = [];
      chosen.clear();
      for (const id of saved) chosen.add(id);
      void search();
    });
    return () => (run += 1);
  });

  async function search(): Promise<void> {
    const current = ++run;
    searching = true;
    error = '';
    try {
      const status = await searchPlugin(
        http,
        pluginId,
        pairing,
        port,
        pollMs,
        () => current === run,
      );
      if (!status) return;
      if (status.ok === false || status.stage === 'error')
        error = status.message || t('plugins.pair_timeout');
      else found = pickItems(status);
    } catch (caught) {
      if (current === run) error = errorMessage(caught);
    }
    if (current === run) searching = false;
  }

  function describe(item: PluginPairItem): string | undefined {
    if (!searching && !found.some((each) => each.id === item.id))
      return t('plugins.pick_saved_missing');
    return item.detail === item.label ? undefined : item.detail;
  }

  function use(): void {
    onpick(writePicked(value, chosen));
    onclose();
  }
</script>

<Sheet {open} {title} closeLabel={t('actions.close')} {onclose}>
  <div class="body">
    {#if searching}
      <p class="text" role="status">{t('plugins.pick_searching')}</p>
    {:else if error}
      <p class="error" role="alert">{error}</p>
    {:else if found.length === 0}
      <p class="text" role="status">{t('plugins.pick_none')}</p>
    {/if}

    {#if rows.length > 0}
      <div>
        {#each rows as item (item.id)}
          <SwitchRow
            label={item.label || item.id}
            description={describe(item)}
            checked={chosen.has(item.id)}
            onchange={(on) => (on ? chosen.add(item.id) : chosen.delete(item.id))}
          />
        {/each}
      </div>
    {/if}

    <div class="buttons">
      <Button variant="tonal" disabled={searching} onclick={() => void search()}>
        {t('plugins.pick_again')}
      </Button>
      <Button disabled={searching} onclick={use}>{t('plugins.pick_use')}</Button>
    </div>
  </div>
</Sheet>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .text,
  .error {
    margin: 0;
  }

  .error {
    color: var(--error);
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
  }
</style>
