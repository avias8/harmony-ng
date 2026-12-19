<script lang="ts">
  import Button from '../../../lib/components/Button.svelte';
  import ListGroup from '../../../lib/components/ListGroup.svelte';
  import ListRow from '../../../lib/components/ListRow.svelte';
  import SectionLabel from '../../../lib/components/SectionLabel.svelte';
  import { appSnackbar } from '../../../lib/components/snackbar.svelte.js';
  import { t } from '../../../lib/i18n/index.svelte';
  import { deviceTransports } from '../../../lib/services/devices';
  import type { HubHttpClient } from '../../../lib/services/http';
  import type { Device } from '../../../lib/services/types';
  import { errorMessage } from '../../../lib/util/errors';
  import { IR_PORTS_ALL, irPortLabels } from '../../devices/settings/device-form';

  /**
   * Lists every physical IR emitter on the Hub (3 on a standard Hub, 7 on a Harmony Pro 2400),
   * which devices route to it, and sends a visible test pulse to trace cables (issue #827).
   */
  interface Props {
    http: Pick<HubHttpClient, 'post'>;
    outputs: number;
    devices: readonly Device[] | null;
    disabled?: boolean;
  }

  let { http, outputs, devices, disabled = false }: Props = $props();

  let pulsing = $state<number | null>(null);

  const count = $derived(outputs >= 7 ? 7 : 3);
  const labels = $derived(irPortLabels(count));

  const irDevices = $derived(
    (devices ?? []).filter(
      (device) =>
        typeof device.controlPort === 'number' || deviceTransports(device).includes('ir'),
    ),
  );

  const rows = $derived(
    labels.map((name, bit) => {
      const mask = 1 << bit;
      const assigned = irDevices
        .filter((device) => ((device.controlPort ?? IR_PORTS_ALL) & mask) !== 0)
        .map((device) => device.name);
      return {
        bit,
        mask,
        name,
        subtitle:
          assigned.length > 0 ? assigned.join(', ') : t('system.ir_output_unused'),
      };
    }),
  );

  async function pulse(mask: number, name: string): Promise<void> {
    pulsing = mask;
    try {
      await http.post('/api/ir-raw', {
        frequency: 38000,
        timings: [9000, -4500, 9000, -4500, 9000, -4500],
        port: mask,
        repeats: 4,
      });
      appSnackbar().show(t('system.ir_pulse_sent', { output: name }));
    } catch (error) {
      appSnackbar().show(t('system.ir_pulse_failed', { error: errorMessage(error) }));
    } finally {
      pulsing = null;
    }
  }
</script>

<SectionLabel label={t('system.ir_outputs')} id="ir-outputs-label" />
<p class="intro">{t('system.ir_outputs_intro')}</p>
<ListGroup labelledby="ir-outputs-label">
  {#each rows as row (row.bit)}
    <ListRow title={row.name} subtitle={row.subtitle}>
      {#snippet trailing()}
        <Button
          variant="text"
          size="small"
          disabled={disabled || pulsing !== null}
          loading={pulsing === row.mask}
          aria-label="{t('system.ir_pulse')} {row.name}"
          onclick={() => void pulse(row.mask, row.name)}
        >
          {t('system.ir_pulse')}
        </Button>
      {/snippet}
    </ListRow>
  {/each}
</ListGroup>

<style>
  .intro {
    margin: 0 0 var(--space-2);
    color: var(--text-variant);
    font-size: var(--size-label);
  }
</style>
