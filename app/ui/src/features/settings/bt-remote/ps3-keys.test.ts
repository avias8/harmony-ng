import { describe, expect, it } from 'vitest';
import { B25_KEYS } from './b25-keys';
import { bdAddress, PS3_KEYS } from './ps3-keys';

describe('PS3_KEYS', () => {
  it('lists each key the B25 does not have, once', () => {
    const ids = PS3_KEYS.map((key) => key.id);
    expect(new Set(ids).size).toBe(ids.length);
    const b25 = new Set(B25_KEYS.map((key) => key.id));
    expect(ids.filter((id) => b25.has(id))).toEqual([]);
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
