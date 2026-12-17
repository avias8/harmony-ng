import type { MessageKey } from '../../../lib/i18n/index.svelte';
import type { InputSwitching } from '../../../lib/services/types';

/**
 * A device's input switching (docs/API.md 4.6a), as the old page's Devices Studio and the
 * Companion apps edit it: the form, and the profile the Hub takes from it.
 */
export type InputMode = InputSwitching['mode'];
export const INPUT_MODES: readonly InputMode[] = ['direct', 'current', 'fixed', 'cycle'];

export const DELAY = { min: 100, max: 5000 } as const;
const MAX_INPUTS = 32;
const NAME_BYTES = 63;

export interface InputForm {
  /** '' for off. */
  mode: InputMode | '';
  /** The direct commands, by name. */
  direct: string[];
  /** The menu's items, one per line. */
  list: string;
  open: string;
  next: string;
  previous: string;
  confirm: string;
  menuDelayMs: number;
  stepDelayMs: number;
}

export function inputForm(profile: InputSwitching | null | undefined): InputForm {
  return {
    mode: profile?.mode ?? '',
    direct: profile?.mode === 'direct' ? [...profile.inputs] : [],
    list: profile && profile.mode !== 'direct' ? profile.inputs.join('\n') : '',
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
    direct: mode === 'direct',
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

const encoder = new TextEncoder();
const inDelay = (ms: number) => Number.isInteger(ms) && ms >= DELAY.min && ms <= DELAY.max;

/**
 * The profile the form describes (null: off), or why the Hub would refuse it: 2 to 32 unique
 * names (1 to 32 direct) of at most 63 bytes, the commands the mode needs, delays of 100 to
 * 5000 ms.
 */
export function inputProfile(
  form: InputForm,
): { profile: InputSwitching | null } | { problem: MessageKey } {
  const { mode } = form;
  if (mode === '') return { profile: null };
  const uses = fieldsOf(mode);
  const inputs = uses.direct
    ? [...form.direct]
    : form.list
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean);
  const invalid =
    inputs.length < (uses.direct ? 1 : 2) ||
    inputs.length > MAX_INPUTS ||
    new Set(inputs).size !== inputs.length ||
    inputs.some((name) => encoder.encode(name).length > NAME_BYTES) ||
    !inDelay(form.stepDelayMs) ||
    (uses.next && !form.next) ||
    (uses.open && (!form.open || !inDelay(form.menuDelayMs)));
  if (invalid) return { problem: 'input_switching.invalid' };
  return {
    profile: {
      mode,
      inputs,
      stepDelayMs: form.stepDelayMs,
      ...(uses.next && { next: form.next }),
      ...(uses.open && { open: form.open, menuDelayMs: form.menuDelayMs }),
      ...(uses.confirm && form.confirm && { confirm: form.confirm }),
      ...(uses.previous && form.previous && { previous: form.previous }),
    },
  };
}
