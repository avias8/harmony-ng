import type { MessageKey } from '../../../lib/i18n/index.svelte';
import type { DeviceChanges } from '../../../lib/services/devices';
import type { Device, InputSwitching } from '../../../lib/services/types';
import { filledInputs, fold, hasInputProblems, inputProblems, readInputs } from './device-inputs';

/**
 * A device's input switching (docs/API.md 4.6a): the form, and what a save sends for it. The menu's
 * items are the device's `inputs` (3.2), so a save sends both. An input with a command of its own
 * needs no profile: it is set in the Inputs section.
 */
export type InputMode = InputSwitching['mode'];
export const INPUT_MODES: readonly InputMode[] = ['current', 'fixed', 'cycle'];

export const DELAY = { min: 100, max: 5000 } as const;

export interface InputForm {
  /** '' for off. */
  mode: InputMode | '';
  /** The menu's items, one per line. */
  list: string;
  open: string;
  next: string;
  previous: string;
  confirm: string;
  menuDelayMs: number;
  stepDelayMs: number;
}

export function inputForm(device: Pick<Device, 'inputs' | 'inputSwitching'>): InputForm {
  const profile = device.inputSwitching;
  return {
    mode: profile?.mode ?? '',
    list: readInputs(device)
      .map(({ name }) => name)
      .join('\n'),
    open: profile?.open ?? '',
    next: profile?.next ?? '',
    previous: profile?.previous ?? '',
    confirm: profile?.confirm ?? '',
    menuDelayMs: profile?.menuDelayMs ?? 600,
    stepDelayMs: profile?.stepDelayMs ?? 250,
  };
}

/** Which fields a mode uses. */
export function fieldsOf(mode: InputMode | '') {
  const menu = mode === 'current' || mode === 'fixed';
  return {
    list: menu || mode === 'cycle',
    open: menu,
    next: menu || mode === 'cycle',
    previous: mode === 'current',
    confirm: menu,
    menuDelay: menu,
    stepDelay: mode !== '',
  };
}

/** Whether the Hub estimates the input shown, which a sync corrects. */
export const tracksPosition = (mode: InputMode | '' | undefined) =>
  mode === 'current' || mode === 'cycle';

const inDelay = (ms: number) => Number.isInteger(ms) && ms >= DELAY.min && ms <= DELAY.max;

/**
 * What a save sends for the form, or why the Hub would refuse it: a menu of 2 to 32 unique names of
 * at most 63 bytes, the commands the mode needs, delays of 100 to 5000 ms. An input the device
 * already lists keeps its command. Off removes the inputs without one, which nothing reaches then.
 */
export function inputChanges(
  form: InputForm,
  device: Pick<Device, 'inputs'>,
): { changes: Pick<DeviceChanges, 'inputs' | 'inputSwitching'> } | { problem: MessageKey } {
  const { mode } = form;
  const stored = readInputs(device);
  if (mode === '') {
    const inputs = filledInputs(stored.filter(({ command }) => command !== ''));
    return { changes: { inputSwitching: null, inputs } };
  }
  const uses = fieldsOf(mode);
  const commandOfInput = new Map(stored.map(({ name, command }) => [fold(name), command]));
  const rows = form.list
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
    .map((name) => ({ name, command: commandOfInput.get(fold(name)) ?? '' }));
  // A stored command the device lost is the Inputs section's to report.
  const known = stored.map(({ command }) => command);
  const invalid =
    rows.length < 2 ||
    hasInputProblems(inputProblems(rows, known, true)) ||
    !inDelay(form.stepDelayMs) ||
    (uses.next && !form.next) ||
    (uses.open && (!form.open || !inDelay(form.menuDelayMs)));
  if (invalid) return { problem: 'input_switching.invalid' };
  return {
    changes: {
      inputSwitching: {
        mode,
        stepDelayMs: form.stepDelayMs,
        ...(uses.next && { next: form.next }),
        ...(uses.open && { open: form.open, menuDelayMs: form.menuDelayMs }),
        ...(uses.confirm && form.confirm && { confirm: form.confirm }),
        ...(uses.previous && form.previous && { previous: form.previous }),
      },
      inputs: filledInputs(rows),
    },
  };
}
