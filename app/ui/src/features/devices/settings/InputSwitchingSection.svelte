<script lang="ts">
  import { untrack } from 'svelte';
  import Button from '../../../lib/components/Button.svelte';
  import SectionLabel from '../../../lib/components/SectionLabel.svelte';
  import SelectField from '../../../lib/components/SelectField.svelte';
  import TextField from '../../../lib/components/TextField.svelte';
  import { t } from '../../../lib/i18n/index.svelte';
  import { inputPosition, saveDevice } from '../../../lib/services/devices';
  import type { HubHttpClient } from '../../../lib/services/http';
  import type { Device } from '../../../lib/services/types';
  import { errorMessage } from '../../../lib/util/errors';
  import {
    DELAY,
    fieldsOf,
    INPUT_MODES,
    inputForm,
    inputChanges,
    tracksPosition,
    type InputForm,
  } from './input-switching';
  import { readInputs } from './device-inputs';

  /**
   * Input switching (docs/API.md 4.6a): how the Hub selects an input of this device when an
   * activity starts, saved at once with its own button, and the sync of the input the Hub thinks
   * the device shows. The menu's items are the device's inputs, which the Inputs section edits too.
   * Each activity then picks its input beside the device.
   */
  interface Props {
    device: Device;
    http: Pick<HubHttpClient, 'post'>;
    /** Reads the devices again after a save. */
    onsaved: () => Promise<void>;
  }

  let { device, http, onsaved }: Props = $props();

  /** The form as last read from the device: a field that differs from it was edited here. */
  let base: InputForm = inputForm({});
  let form = $state<InputForm>(inputForm({}));
  let estimate = $state('');
  let position = $state('');
  let line = $state('');
  let failed = $state(false);
  let busy = $state(false);

  const commands = $derived([
    ...new Set(
      (device.commands ?? [])
        .map((command) => (typeof command === 'string' ? command : command.name))
        .filter((name) => typeof name === 'string' && name !== ''),
    ),
  ]);
  const uses = $derived(fieldsOf(form.mode));
  const saved = $derived(device.inputSwitching ?? null);
  const listed = $derived(readInputs(device).map(({ name }) => name));
  const choice = (none: string) => [
    { value: '', label: none },
    ...commands.map((name) => ({ value: name, label: name })),
  ];

  function say(text: string, failure = false): void {
    line = text;
    failed = failure;
  }

  async function readEstimate(): Promise<void> {
    if (!tracksPosition(saved?.mode)) return;
    try {
      estimate = position = await inputPosition(http, device.id);
    } catch {
      estimate = '';
    }
  }

  // The device is read again after a save, here or in the Inputs section: fields not edited here
  // follow it, so a save never sends an old list. The Hub forgets the input shown when they change.
  let read = '';
  $effect(() => {
    const next = inputForm(device);
    const text = JSON.stringify(next);
    if (text === read) return;
    read = text;
    untrack(() => {
      const edited = Object.entries($state.snapshot(form)).filter(
        ([field, value]) => value !== base[field as keyof InputForm],
      );
      base = next;
      form = { ...next, ...Object.fromEntries(edited) };
      void readEstimate();
    });
  });

  async function save(): Promise<void> {
    const built = inputChanges(form, device);
    if ('problem' in built) return say(t(built.problem), true);
    busy = true;
    try {
      await saveDevice(http, device.id, built.changes);
      say(t('input_switching.saved'));
      base = $state.snapshot(form);
      await onsaved();
    } catch (error) {
      say(t('input_switching.failed', { error: errorMessage(error) }), true);
    } finally {
      busy = false;
    }
  }

  async function sync(): Promise<void> {
    busy = true;
    try {
      estimate = position = await inputPosition(http, device.id, position);
      say(estimate || t('input_switching.unknown'));
    } catch (error) {
      say(t('input_switching.failed', { error: errorMessage(error) }), true);
    } finally {
      busy = false;
    }
  }
</script>

<section class="inputs" aria-labelledby="ds-input-switching">
  <SectionLabel label={t('input_switching.title')} id="ds-input-switching" />
  <div class="panel">
    {#if tracksPosition(saved?.mode) && listed.length}
      <p class="note">{t('input_switching.sync_hint')}</p>
      <div class="row">
        <SelectField
          label={t('input_switching.sync')}
          bind:value={position}
          options={[
            { value: '', label: t('input_switching.unknown') },
            ...listed.map((name) => ({ value: name, label: name })),
          ]}
        />
        <Button
          variant="outlined"
          disabled={busy || position === estimate}
          onclick={() => void sync()}
        >
          {t('input_switching.sync')}
        </Button>
      </div>
    {/if}

    <SelectField
      label={t('input_switching.mode')}
      bind:value={form.mode}
      options={[
        { value: '', label: t('input_switching.off') },
        ...INPUT_MODES.map((mode) => ({ value: mode, label: t(`input_switching.mode_${mode}`) })),
      ]}
    />

    {#if uses.list}
      <TextField
        label={t('input_switching.order_label')}
        hint={t('input_switching.order')}
        rows={4}
        bind:value={form.list}
      />
    {/if}
    <div class="grid">
      {#if uses.open}
        <SelectField
          label={t('input_switching.open')}
          bind:value={form.open}
          options={choice('—')}
        />
      {/if}
      {#if uses.next}
        <SelectField
          label={t('input_switching.next')}
          bind:value={form.next}
          options={choice('—')}
        />
      {/if}
      {#if uses.previous}
        <SelectField
          label={t('input_switching.previous')}
          bind:value={form.previous}
          options={choice('—')}
        />
      {/if}
      {#if uses.confirm}
        <SelectField
          label={t('input_switching.confirm')}
          bind:value={form.confirm}
          options={choice('—')}
        />
      {/if}
      {#if uses.menuDelay}
        <TextField
          type="number"
          label={t('input_switching.wait')}
          min={DELAY.min}
          max={DELAY.max}
          bind:value={form.menuDelayMs}
        />
      {/if}
      {#if uses.stepDelay}
        <TextField
          type="number"
          label={t('input_switching.gap')}
          min={DELAY.min}
          max={DELAY.max}
          bind:value={form.stepDelayMs}
        />
      {/if}
    </div>

    {#if line}
      <p class={['note', failed && 'failed']} role="status">{line}</p>
    {/if}
    <div>
      <Button variant="tonal" disabled={busy} onclick={() => void save()}>
        {t('input_switching.save')}
      </Button>
    </div>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-4);
    border-radius: var(--radius-card);
    background: var(--card);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: var(--space-3);
  }

  .note {
    margin: 0;
    color: var(--text-variant);
    font-size: var(--size-caption);
  }

  .failed {
    color: var(--error);
  }
</style>
