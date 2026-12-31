import { describe, expect, it } from 'vitest';
import type { Activity, BtRemoteMap, BtRemoteStatus, Device } from '../../../lib/services/types';
import {
  activeKeyboardTargets,
  availableKeyboardSources,
  buildKeyboardRows,
  countActiveRoutes,
  defaultKeyboardSource,
  hasAnyKeyboardRouting,
  hasStaleKeyboardSource,
  keyboardDeviceReadiness,
  pairingGuideKind,
  withKeyboardTarget,
  withoutKeyboardRouting,
} from './keyboard-routing';

const PINNED = 'AA:BB:CC:DD:EE:FF';

const devices: Device[] = [
  {
    id: 'atv',
    name: 'Apple TV',
    type: 'BT',
    bdaddr: '11:11:11:11:11:11',
    commands: [],
  },
  {
    id: 'shield',
    name: 'Nvidia Shield',
    type: 'BTHID',
    bdaddr: '22:22:22:22:22:22',
    commands: [],
  },
  {
    id: 'mac',
    name: 'Mac Mini',
    type: 'Combined',
    transports: ['bt'],
    bdaddr: '33:33:33:33:33:33',
    commands: [],
  },
  {
    id: 'tv',
    name: 'LG OLED',
    type: 'IR',
    commands: [],
  },
];

const activities: Activity[] = [
  {
    id: 'act-atv',
    name: 'Apple TV',
    deviceIds: ['atv', 'tv'],
    order: 1,
    startSequence: [],
    stopSequence: [],
  },
  {
    id: 'act-shield',
    name: 'Shield TV',
    deviceIds: ['shield', 'tv'],
    order: 2,
    startSequence: [],
    stopSequence: [],
  },
  {
    id: 'act-mac',
    name: 'Mac Mini',
    deviceIds: ['mac'],
    order: 3,
    startSequence: [],
    stopSequence: [],
  },
  {
    id: 'act-tv',
    name: 'Broadcast TV',
    deviceIds: ['tv'],
    order: 4,
    startSequence: [],
    stopSequence: [],
  },
];

const status: BtRemoteStatus = {
  running: true,
  state: 'ready',
  bdaddr: PINNED,
  remote: { connected: true, addr: PINNED },
  hosts: [
    {
      addr: '11:11:11:11:11:11',
      name: 'Apple TV',
      connected: true,
      paired: true,
      profile: 'keyboard',
      pages: ['keyboard', 'media'],
      paired_pages: ['keyboard', 'media'],
    },
    {
      addr: '22:22:22:22:22:22',
      name: 'Shield',
      connected: false,
      paired: true,
      profile: 'keyboard',
      pages: ['keyboard'],
      paired_pages: ['keyboard'],
    },
    {
      addr: '33:33:33:33:33:33',
      name: 'Mac Mini',
      connected: false,
      paired: true,
      profile: 'ps3',
    },
  ],
};

describe('keyboard-routing', () => {
  it('matches active keyboard targets case-insensitively', () => {
    const map: BtRemoteMap = {
      keyboard: { source: PINNED.toLowerCase(), targets: { 'act-atv': 'atv' } },
    };
    expect(activeKeyboardTargets(map, PINNED)).toEqual({ 'act-atv': 'atv' });
    expect(activeKeyboardTargets(map, '99:99:99:99:99:99')).toEqual({});
    expect(activeKeyboardTargets(map, '')).toEqual({});
  });

  it('detects stale keyboard sources and any saved routing', () => {
    const map: BtRemoteMap = {
      keyboard: { source: '11:22:33:44:55:66', targets: { 'act-atv': 'atv' } },
    };
    expect(hasStaleKeyboardSource(map, PINNED)).toBe(true);
    expect(hasStaleKeyboardSource(map, '11:22:33:44:55:66')).toBe(false);
    expect(hasAnyKeyboardRouting(map)).toBe(true);
    expect(hasAnyKeyboardRouting({})).toBe(false);
  });

  it('reports exact readiness for each target device state', () => {
    expect(keyboardDeviceReadiness(devices[0], status).readiness).toBe('ready');
    expect(keyboardDeviceReadiness(devices[1], status).readiness).toBe('connect');
    expect(keyboardDeviceReadiness(devices[2], status).readiness).toBe('needs_pairing');
    expect(keyboardDeviceReadiness(undefined, status).readiness).toBe('needs_pairing');
  });

  it('builds one matrix row per activity with all BT devices selectable', () => {
    const map: BtRemoteMap = {
      keyboard: {
        source: PINNED,
        targets: {
          'act-atv': 'atv',
          'act-shield': 'shield',
          'act-mac': 'mac',
        },
      },
    };
    const rows = buildKeyboardRows(activities, devices, status, map, PINNED);
    expect(rows.map((r) => [r.activity.id, r.targetId, r.readiness, r.hasBtDevices])).toEqual([
      ['act-atv', 'atv', 'ready', true],
      ['act-shield', 'shield', 'connect', true],
      ['act-mac', 'mac', 'needs_pairing', true],
      ['act-tv', '', 'off', false],
    ]);
    expect(countActiveRoutes(rows)).toBe(3);
  });

  it('keeps a previously saved target visible even if missing from the activity', () => {
    const map: BtRemoteMap = {
      keyboard: { source: PINNED, targets: { 'act-tv': 'ghost-dev' } },
    };
    const rows = buildKeyboardRows(activities, devices, status, map, PINNED);
    const tvRow = rows.find((r) => r.activity.id === 'act-tv')!;
    expect(tvRow.readiness).toBe('needs_pairing');
    expect(tvRow.options).toHaveLength(1);
    expect(tvRow.options[0].missing).toBe(true);
  });

  it('sets, removes, and clears keyboard routes cleanly without mutating input', () => {
    const base: BtRemoteMap = { activities: { '-1': { power: { action: 'activity_stop' } } } };
    const one = withKeyboardTarget(base, PINNED, 'act-atv', 'atv');
    expect(one.keyboard).toEqual({ source: PINNED, targets: { 'act-atv': 'atv' } });
    expect(base.keyboard).toBeUndefined();

    const two = withKeyboardTarget(one, PINNED, 'act-shield', 'shield');
    expect(two.keyboard?.targets).toEqual({ 'act-atv': 'atv', 'act-shield': 'shield' });

    const back = withKeyboardTarget(two, PINNED, 'act-atv', '');
    expect(back.keyboard?.targets).toEqual({ 'act-shield': 'shield' });

    const cleared = withoutKeyboardRouting(two);
    expect(cleared.keyboard).toBeUndefined();
    expect(cleared.activities).toEqual(base.activities);
  });

  it('prefers Classic BT keyboard source when present alongside a BLE remote', () => {
    const dualStatus: BtRemoteStatus = {
      ...status,
      classic_keyboard: {
        addr: 'CC:CC:CC:CC:CC:99',
        name: 'Arteck Classic',
        connected: true,
        pairing: false,
        battery: 90,
      },
    };
    const sources = availableKeyboardSources(dualStatus, 'Homatics B25', PINNED);
    expect(sources.map((s) => [s.transport, s.addr, s.battery])).toEqual([
      ['classic', 'CC:CC:CC:CC:CC:99', 90],
      ['ble', PINNED, undefined],
    ]);
    expect(defaultKeyboardSource(dualStatus, PINNED)).toBe('CC:CC:CC:CC:CC:99');
    expect(defaultKeyboardSource(dualStatus, PINNED, PINNED)).toBe(PINNED);
  });

  it('surfaces guided pairing metadata for plugin-only Apple TV activities', () => {
    const pluginAtv: Device = {
      id: 'atv-plugin',
      name: 'Apple TV 4K',
      type: 'plugin:apple-tv',
      plugin: 'apple-tv',
      commands: [],
    };
    const pluginAct: Activity = {
      id: 'act-plugin-atv',
      name: 'Watch Apple TV',
      deviceIds: ['atv-plugin'],
      order: 1,
      startSequence: [],
      stopSequence: [],
    };
    const rows = buildKeyboardRows([pluginAct], [pluginAtv], status, {}, PINNED);
    expect(rows[0].needsGuidedPair).toBe(true);
    expect(rows[0].canPairDirectly).toBe(false);
    expect(rows[0].pairCandidate?.id).toBe('atv-plugin');
    expect(rows[0].guideKind).toBe('apple_tv');
    expect(pairingGuideKind('Nvidia Shield')).toBe('android_tv');
    expect(pairingGuideKind('Fire TV Cube')).toBe('fire_tv');
    expect(pairingGuideKind('Mac Mini')).toBe('computer');
  });
});
