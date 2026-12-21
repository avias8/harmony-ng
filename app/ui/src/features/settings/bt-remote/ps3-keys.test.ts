import { describe, expect, it } from 'vitest';
import { BT_KEYS } from './bt-layouts';
import { bdAddress, PS3_KEYS, ps3Keys } from './ps3-keys';

describe('PS3_KEYS', () => {
  it('lists each key the B25 picture did not have, once', () => {
    const ids = PS3_KEYS.map((key) => key.id);
    expect(new Set(ids).size).toBe(ids.length);
    const bt = new Set(BT_KEYS.map((key) => key.id));
    expect(ids.filter((id) => bt.has(id))).toEqual(['rewind', 'stop']);
    // The names docs/API.md 6.2b gives for the keys only the BD Remote has.
    for (const id of ['return', 'play', 'pause', 'stop', 'triangle', 'topmenu', 'popupmenu']) {
      expect(ids).toContain(id);
    }
  });

  it('reads a registered address, not an empty or zero one', () => {
    expect(bdAddress({ addr: '01:23:45:67:89:ab' })).toBe('01:23:45:67:89:ab');
    expect(bdAddress({ addr: '00:00:00:00:00:00' })).toBe('');
    expect(bdAddress({ addr: '' })).toBe('');
    expect(bdAddress(undefined)).toBe('');
  });
});

describe('ps3Keys', () => {
  it('names the keys under ps3: on a Hub that maps the remote apart', () => {
    expect(ps3Keys(false)).toBe(PS3_KEYS);
    expect(ps3Keys(true).map((key) => key.id)).toEqual(PS3_KEYS.map((key) => `ps3:${key.id}`));
    expect(ps3Keys(true)[0]!.text).toBe(PS3_KEYS[0]!.text);
  });
});
