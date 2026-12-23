<script lang="ts">
  import type { PickHttp } from './pick-list';
  import Button from '../../lib/components/Button.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import type { InstalledPlugin, PluginConfigField, PluginPairing } from '../../lib/services/types';
  import { hasPickList } from './pick-list';
  import PickListSheet from './PickListSheet.svelte';

  /** The button under a setting with a pick list, and its sheet. Nothing for other settings. */
  interface Props {
    http: PickHttp;
    plugin: InstalledPlugin;
    pairing: PluginPairing;
    field: PluginConfigField;
    value: string;
    /** The port typed in the settings, which the search uses. */
    port?: unknown;
    onpick: (value: string) => void;
  }

  let { http, plugin, pairing, field, value, port, onpick }: Props = $props();

  let open = $state(false);
  const shown = $derived(field.picker?.source === 'pairing' && hasPickList(plugin, pairing));
  const portNumber = $derived.by(() => {
    const n = Number(port);
    return Number.isInteger(n) && n >= 1 && n <= 65535 ? n : undefined;
  });
</script>

{#if shown}
  <div>
    <Button variant="tonal" disabled={!plugin.enabled} onclick={() => (open = true)}>
      {field.picker?.button || t('plugins.pick_find')}
    </Button>
  </div>
  <PickListSheet
    {http}
    {open}
    pluginId={plugin.id}
    title={field.picker?.button || field.label || field.key}
    {pairing}
    {value}
    port={portNumber}
    {onpick}
    onclose={() => (open = false)}
  />
{/if}
