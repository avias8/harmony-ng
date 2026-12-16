<script lang="ts">
  import { untrack } from 'svelte';
  import type { BtHub } from '../../../lib/services/bluetooth';
  import { deviceHost } from '../../remote/bt-keys';
  import { BtMacroRun, DEFAULT_GAP_MS, parseBtScript } from '../tools/bt-macro.svelte';
  import { describe } from '../tools/script-error';
  import Button from '../../../lib/components/Button.svelte';
  import TextField from '../../../lib/components/TextField.svelte';
  import type { CommandFields } from '../../../lib/services/commands';
  import { t, type MessageKey } from '../../../lib/i18n/index.svelte';
  import { getRouter, guardUnsavedChanges } from '../../../lib/router/router.svelte';
  import type { Device } from '../../../lib/services/types';
  import { cleanCode } from '../command-codes';
  import { commandForm, typedCodeProblem } from '../command-form';
  import { nameKey, type TransportChoice } from '../devices';
  import { nameInSlot } from './add-command';
  import { BT_SUGGESTIONS } from './bt-keys';
  import CreatorStatus from './CreatorStatus.svelte';
  import Suggestions from './Suggestions.svelte';
  import { CreatorRequest } from './request.svelte';

  /**
   * A Bluetooth command of any HID usage, PS3 code, key name or script (UI_INVENTORY 7.4.06,
   * legacy `#addModeBtCustom`): `HID:<page>:<usage>` or `BT:SCRIPT:`, started from a suggestion,
   * tried on the host and saved.
   */
  interface Props {
    ws: BtHub;
    device: Device;
    choice: TransportChoice;
    test: (code: string) => Promise<string>;
    add: (fields: CommandFields) => Promise<string>;
  }

  let { ws, device, choice, test, add }: Props = $props();

  const SCRIPT = 'BT:SCRIPT:';
  const REFERENCE = 'https://github.com/iranl/harmony-ng/blob/main/docs/BLUETOOTH_HID_CODES.md';

  let name = $state('');
  let code = $state('');
  // What is wrong shows once a test or a save was asked for, and goes as it is put right.
  let checked = $state(false);
  const request = new CreatorRequest();
  const router = getRouter();
  const script = $derived(cleanCode(code).startsWith(SCRIPT));
  const raw = $derived(script ? code.trim() : cleanCode(code));
  const run = new BtMacroRun(untrack(() => ws));
  $effect(() => () => run.stop());
  async function testScript(value: string) {
    const parsed = parseBtScript(value.slice(SCRIPT.length));
    if (!Array.isArray(parsed)) throw new Error(describe(parsed));
    await run.start(parsed, DEFAULT_GAP_MS, deviceHost(device));
    const result = run.outcome;
    if (!result || result.kind === 'stopped') return t('bt_tool.run_stopped');
    if (result.kind === 'done') return t('bt_tool.run_done');
    if (result.kind === 'blocked') {
      const keys = {
        not_connected: 'bt_tool.run_not_connected',
        no_keyboard: 'bt_tool.run_no_keyboard',
        ps3: 'bt_tool.run_ps3',
      } as const;
      throw new Error(t(keys[result.reason], { host: device.name }));
    }
    throw new Error(
      t(result.kind === 'failed' ? 'bt_tool.run_failed' : 'bt_tool.run_unsure', {
        step: result.step,
        error: result.error,
      }),
    );
  }
  const nameProblem = $derived.by((): MessageKey | null => {
    if (!checked) return null;
    if (nameKey(name) === '') return 'commands.name_required';
    return nameInSlot(device, choice, name) ? 'commands.name_taken' : null;
  });
  const codeProblem = $derived(
    checked ? typedCodeProblem('bluetooth', commandForm({ name, raw: cleanCode(code) })) : null,
  );
  guardUnsavedChanges(() => name.trim() !== '' || code.trim() !== '');

  function suggest(picked: string): void {
    const suggestion = BT_SUGGESTIONS.find((key) => key.name === picked);
    if (!suggestion) return;
    name = suggestion.name;
    code = suggestion.code;
  }

  function tryCode(): void {
    checked = true;
    if (codeProblem) return;
    void request.run(() => (script ? testScript(raw) : test(raw)));
  }

  async function save(): Promise<void> {
    checked = true;
    if (nameProblem || codeProblem) return;
    if (await request.run(() => add({ name: name.trim(), raw }))) {
      name = code = '';
      checked = false;
      // Leaving was asked for while the save ran: nothing is unsaved any more.
      if (router.leavePending) router.confirmLeave();
    }
  }
</script>

<form
  onsubmit={(event) => {
    event.preventDefault();
    void save();
  }}
>
  <Suggestions
    label={t('command_add.suggestions')}
    names={BT_SUGGESTIONS.map((key) => key.name)}
    onpick={suggest}
  />
  <TextField
    label={t('commands.name_label')}
    error={nameProblem ? t(nameProblem) : undefined}
    autocomplete="off"
    bind:value={name}
  />
  <TextField
    label={t('command_add.bt_code')}
    rows={3}
    hint={script ? t('bt_tool.script_hint') : t('command_add.bt_code_hint')}
    error={codeProblem ? t(codeProblem) : undefined}
    code
    autocomplete="off"
    bind:value={code}
  />
  <a class="reference" href={REFERENCE} target="_blank" rel="noopener noreferrer">
    {t('command_add.bt_reference')}
  </a>
  <CreatorStatus {request} />
  <div class="actions">
    <Button variant="outlined" disabled={request.busy} onclick={tryCode}>
      {t('commands.test')}
    </Button>
    {#if run.running}<Button variant="outlined" onclick={() => run.stop()}>
        {t('bt_tool.stop')}
      </Button>{/if}
    <Button type="submit" loading={request.busy}>{t('actions.save')}</Button>
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .actions {
    justify-content: flex-end;
  }

  .reference {
    color: var(--primary);
    font-size: var(--size-subtitle);
  }
</style>
