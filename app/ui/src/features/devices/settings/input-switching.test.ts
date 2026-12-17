import { describe, expect, it } from 'vitest';
import { inputForm, inputProfile } from './input-switching';

describe('inputProfile', () => {
  const menu = { ...inputForm(null), mode: 'fixed' as const, list: 'TV\nHDMI 1', open: 'Source' };

  it('builds the fields the mode uses only', () => {
    expect(inputProfile({ ...menu, next: 'Down', previous: 'Up', confirm: 'OK' })).toEqual({
      profile: {
        mode: 'fixed',
        inputs: ['TV', 'HDMI 1'],
        stepDelayMs: 250,
        next: 'Down',
        open: 'Source',
        menuDelayMs: 600,
        confirm: 'OK',
      },
    });
    expect(
      inputProfile({ ...inputForm(null), mode: 'direct', direct: ['InputHdmi1'], open: 'X' }),
    ).toEqual({ profile: { mode: 'direct', inputs: ['InputHdmi1'], stepDelayMs: 250 } });
    expect(inputProfile(inputForm(null))).toEqual({ profile: null });
  });

  it('refuses what the Hub refuses', () => {
    const bad = { problem: 'input_switching.invalid' };
    expect(inputProfile({ ...menu, next: '' })).toEqual(bad);
    expect(inputProfile({ ...menu, next: 'Down', list: 'TV\nTV' })).toEqual(bad);
    expect(inputProfile({ ...menu, next: 'Down', list: 'TV' })).toEqual(bad);
    expect(inputProfile({ ...menu, next: 'Down', menuDelayMs: 50 })).toEqual(bad);
    expect(inputProfile({ ...menu, next: 'Down', stepDelayMs: 6000 })).toEqual(bad);
    expect(inputProfile({ ...menu, next: 'Down', list: `TV\n${'x'.repeat(64)}` })).toEqual(bad);
    expect(inputProfile({ ...inputForm(null), mode: 'direct' })).toEqual(bad);
  });

  it('reads a stored profile back into the form', () => {
    const form = inputForm({ mode: 'cycle', inputs: ['A', 'B'], next: 'Src', stepDelayMs: 300 });
    expect(form).toMatchObject({ mode: 'cycle', list: 'A\nB', next: 'Src', stepDelayMs: 300 });
    expect(inputProfile(form)).toEqual({
      profile: { mode: 'cycle', inputs: ['A', 'B'], next: 'Src', stepDelayMs: 300 },
    });
  });
});
