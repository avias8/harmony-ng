import { describe, expect, it } from 'vitest';
import { inputChanges, inputForm } from './input-switching';

describe('inputChanges', () => {
  const none = {};
  const menu = { ...inputForm(none), mode: 'fixed' as const, list: 'TV\nHDMI 1', open: 'Source' };

  it('sends the fields the mode uses only, and the menu as the device’s inputs', () => {
    expect(inputChanges({ ...menu, next: 'Down', previous: 'Up', confirm: 'OK' }, none)).toEqual({
      changes: {
        inputSwitching: {
          mode: 'fixed',
          stepDelayMs: 250,
          next: 'Down',
          open: 'Source',
          menuDelayMs: 600,
          confirm: 'OK',
        },
        inputs: [{ name: 'TV' }, { name: 'HDMI 1' }],
      },
    });
  });

  it('refuses what the Hub refuses', () => {
    const bad = { problem: 'input_switching.invalid' };
    const refused = (change: Partial<typeof menu>) =>
      expect(inputChanges({ ...menu, next: 'Down', ...change }, none)).toEqual(bad);
    refused({ next: '' });
    refused({ list: 'TV\ntv' });
    refused({ list: 'TV' });
    refused({ list: Array.from({ length: 33 }, (_, n) => `In ${n}`).join('\n') });
    refused({ list: `TV\n${'x'.repeat(64)}` });
    refused({ menuDelayMs: 50 });
    refused({ stepDelayMs: 6000 });
  });

  it('reads the stored profile back, and keeps the command of an input it still lists', () => {
    const device = {
      inputs: [{ name: 'A', command: 'InputA' }, { name: 'B' }, { name: 'C', command: 'InputC' }],
      inputSwitching: { mode: 'cycle' as const, next: 'Src', stepDelayMs: 300 },
    };
    const form = inputForm(device);
    expect(form).toMatchObject({ mode: 'cycle', list: 'A\nB\nC', next: 'Src', stepDelayMs: 300 });
    expect(inputChanges(form, device)).toEqual({ changes: device });
    expect(inputChanges({ ...form, list: 'New\nB\na' }, device)).toMatchObject({
      changes: { inputs: [{ name: 'New' }, { name: 'B' }, { name: 'a', command: 'InputA' }] },
    });
    // Off: only an input with a command can still be selected.
    expect(inputChanges({ ...form, mode: '' }, device)).toEqual({
      changes: {
        inputSwitching: null,
        inputs: [
          { name: 'A', command: 'InputA' },
          { name: 'C', command: 'InputC' },
        ],
      },
    });
  });
});
