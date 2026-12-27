<script lang="ts">
  import RadioGroup from '../../../lib/components/RadioGroup.svelte';
  import SectionLabel from '../../../lib/components/SectionLabel.svelte';
  import { t } from '../../../lib/i18n/index.svelte';
  import type { Device } from '../../../lib/services/types';
  import {
    chosenInput,
    draftDevices,
    inputChoices,
    inputInCondition,
    inputTarget,
    listedInputs,
    MAX_INPUT_TARGETS,
    withInput,
    type ActivityDraft,
  } from '../draft';

  /**
   * The input each device switches to when the activity starts: one of the device's listed inputs,
   * which the Hub selects after the turn-on steps (docs/API.md 4.6a), else an input step. The
   * editor announces the inputs it proposed, with an undo.
   */
  interface Props {
    draft: ActivityDraft;
    devices: Device[];
  }

  let { draft = $bindable(), devices }: Props = $props();

  const NONE = '';
  const chosen = $derived(draftDevices(draft, devices));
  const hasInputs = (device: Device) => inputChoices(draft, device).length > 0;
  const withInputs = $derived(chosen.filter(hasInputs));
  const withoutInputs = $derived(chosen.filter((device) => !hasInputs(device)));
  const targets = $derived(chosen.filter((device) => inputTarget(draft, device) !== null).length);
  /** The Hub takes no further target, which this device would need. */
  const full = (device: Device) =>
    listedInputs(device).length > 0 &&
    inputTarget(draft, device) === null &&
    targets >= MAX_INPUT_TARGETS;
</script>

<div class="inputs-step">
  {#each withInputs as device (device.id)}
    <div class="device">
      <SectionLabel label={device.name} level={3} />
      <RadioGroup
        label={device.name}
        value={chosenInput(draft, device) ?? NONE}
        options={[
          {
            value: NONE,
            label: t(
              inputInCondition(draft, device)
                ? 'activity_editor.input_in_condition'
                : 'activity_editor.no_input',
            ),
          },
          ...inputChoices(draft, device).map((input) => ({
            value: input,
            label: input,
            disabled: full(device) && input !== chosenInput(draft, device),
          })),
        ]}
        onchange={(value) =>
          (draft = withInput(draft, device, value === NONE ? null : String(value)))}
      />
    </div>
  {:else}
    <p class="note">{t('activity_editor.no_inputs_at_all')}</p>
  {/each}

  {#if withInputs.length > 0 && withoutInputs.length > 0}
    <p class="note">
      {t('activity_editor.without_inputs', {
        names: withoutInputs.map((device) => device.name).join(', '),
      })}
    </p>
  {/if}
</div>

<style>
  .inputs-step {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .device {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .note {
    margin: 0;
    color: var(--text-variant);
  }
</style>
