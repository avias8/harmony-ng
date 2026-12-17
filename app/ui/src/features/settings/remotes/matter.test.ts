import { beforeEach, describe, expect, it } from 'vitest';
import { setLocale } from '../../../lib/i18n/index.svelte';
import type { Device } from '../../../lib/services/types';
import { buildAction, formFor, summarizeBinding } from './button-map';
import { isMatter, matterOffer } from './matter';

const running = { id: 'harmony-matter', enabled: true, running: true, compatible: true };
const bridge = (over: Partial<Device> = {}) =>
  ({
    id: '7',
    name: 'Matter buttons',
    type: 'plugin',
    plugin: 'harmony-matter',
    commands: [
      { name: 'Button1', label: 'Movie lights', keyCode: 'PLUGIN:harmony-matter:Button1' },
      { name: 'Button2', id: 12, plugin: 'harmony-matter' },
      { name: 'Button3', keyCode: 'PLUGIN:other:Button3' },
      { name: 'Button8' },
      { name: 'Button4', plugin: 'other' },
    ],
    ...over,
  }) as unknown as Device;

describe('matter', () => {
  beforeEach(async () => {
    await setLocale('en');
  });

  it('knows the bridge by its plugin, never by its name', () => {
    expect(isMatter(bridge())).toBe(true);
    expect(isMatter({ type: 'plugin:harmony-matter' })).toBe(true);
    expect(isMatter({ type: 'plugin:harmony-matter', plugin: 'other' })).toBe(false);
    expect(isMatter({ type: 'ir' })).toBe(false);
  });

  it("offers Button1 to Button7 that are the bridge's own, while one bridge runs", () => {
    const offer = matterOffer([bridge()], [running]);
    expect(offer.ids).toEqual(['7']);
    expect(offer.buttons.map((b) => b.label)).toEqual(['Button 1 · Movie lights', 'Button 2']);
    expect(offer.buttons[1]!.action).toEqual({
      type: 'command',
      action: 'device_cmd',
      deviceId: '7',
      command: 'Button2',
      commandId: '12',
      plugin: 'harmony-matter',
    });
    expect(matterOffer([bridge()], [{ ...running, running: false }]).buttons).toEqual([]);
    expect(matterOffer([bridge()], [running, running]).buttons).toEqual([]);
    expect(matterOffer([bridge()], [{ ...running, compatible: false }]).buttons).toEqual([]);
    expect(matterOffer([bridge(), bridge()], [running]).buttons).toEqual([]);
  });

  it('names another Matter device in each label', () => {
    const [first] = matterOffer([bridge({ name: 'Lounge' })], [running]).buttons;
    expect(first!.label).toBe('Lounge · Button 1 · Movie lights');
  });

  it('reopens a Matter binding as one, and keeps it when the bridge is away', () => {
    const devices = [bridge()];
    const offer = matterOffer(devices, [running]);
    const stored = { ...offer.buttons[0]!.action };
    const form = formFor(stored, 'short', [], [], offer);
    expect(form.action).toBe('matter');
    expect(buildAction(form, { devices: [], existing: stored, matter: offer })).toEqual(stored);

    const away = matterOffer(devices, []);
    const kept = formFor(stored, 'short', [], [], away);
    expect(kept.action).toBe('matter');
    expect(buildAction(kept, { devices: [], existing: stored, matter: away })).toEqual(stored);
    expect(summarizeBinding(stored, { devices, activities: [] })).toBe(
      'Matter · Button 1 · Movie lights',
    );
  });
});
