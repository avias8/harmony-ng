import { describe, expect, it } from 'vitest';
import type { BtRemoteStatus } from '../../../lib/services/types';
import {
  APPEARANCE_GAMEPAD,
  APPEARANCE_KEYBOARD,
  APPEARANCE_MOUSE,
  classicKeyboardAddress,
  foundRemotes,
  inferDeviceKind,
  looksLikeKeyboardName,
  pinnedAddress,
  remoteLink,
  scanDeviceKey,
  scanSummary,
  signalLevel,
  stateKey,
} from './b25-status';

describe('B25 status', () => {
  it('takes the pinned address from the status, else from the map', () => {
    const map = { remote: { name: 'Homatics B25', bdaddr: '11:22:33:44:55:66' } };
    expect(pinnedAddress({ bdaddr: '11:22:33:44:55:77' }, map)).toBe('11:22:33:44:55:77');
    expect(pinnedAddress({ state: 'idle' }, map)).toBe('11:22:33:44:55:66');
    expect(pinnedAddress(null, { remote: { bdaddr: '' } })).toBe('');
    expect(pinnedAddress({ bdaddr: '00:00:00:00:00:00' }, null)).toBe('');
  });

  it('says whether the remote is connected, only paired, or not paired', () => {
    expect(remoteLink({ remote: { connected: true } }, '11:22:33:44:55:66')).toBe('connected');
    expect(remoteLink({ remote: { connected: false } }, '11:22:33:44:55:66')).toBe('paired');
    expect(remoteLink(null, '')).toBe('none');
  });

  it('names the known states', () => {
    expect(stateKey('ready')).toBe('b25.state_ready');
    expect(stateKey('warming')).toBeUndefined();
    expect(stateKey(undefined)).toBeUndefined();
  });

  it('infers device kind from enriched fields, appearance, or name heuristics', () => {
    expect(inferDeviceKind({ kind: 'keyboard', name: 'Generic' })).toBe('keyboard');
    expect(inferDeviceKind({ appearance: APPEARANCE_KEYBOARD })).toBe('keyboard');
    expect(inferDeviceKind({ appearance: APPEARANCE_MOUSE })).toBe('mouse');
    expect(inferDeviceKind({ appearance: APPEARANCE_GAMEPAD })).toBe('gamepad');
    expect(inferDeviceKind({ name: 'Arteck HB342' })).toBe('keyboard');
    expect(inferDeviceKind({ name: 'DualSense Wireless Controller' })).toBe('gamepad');
    expect(inferDeviceKind({ name: 'Magic Mouse' })).toBe('mouse');
    expect(inferDeviceKind({ name: 'Homatics B25' })).toBe('remote');
    expect(inferDeviceKind({ is_hid: true, name: 'Unnamed HID' })).toBe('remote');
    expect(inferDeviceKind({ is_hid: false, name: 'Govee LED Strip' })).toBe('device');
    expect(inferDeviceKind({ name: 'Unknown Beacon' })).toBe('device');
  });

  it('maps RSSI values to 0..4 signal levels', () => {
    expect(signalLevel(-45)).toBe(4);
    expect(signalLevel(-60)).toBe(3);
    expect(signalLevel(-75)).toBe(2);
    expect(signalLevel(-88)).toBe(1);
    expect(signalLevel(-99)).toBe(0);
    expect(signalLevel(undefined)).toBe(0);
  });

  it('lists HID devices first, then strongest signal first, including older Hubs', () => {
    const status: BtRemoteStatus = {
      scanning: false,
      devices: [
        { addr: 'AA:BB:CC:DD:EE:01', name: 'Govee LED', rssi: -35, is_hid: false, kind: 'device' },
        { addr: '11:22:33:44:55:01', name: 'B25', rssi: -80 },
        {
          bdaddr: '11:22:33:44:55:02',
          name: 'Arteck HB342',
          rssi: -52,
          is_hid: true,
          appearance: 0x03c1,
          kind: 'keyboard',
        },
        { name: 'No address' },
        { addr: '11:22:33:44:55:03', name: 'Far Beacon' },
      ],
    };
    const result = foundRemotes(status);
    expect(result.map((d) => [d.addr, d.kind, d.isHid, d.signal])).toEqual([
      ['11:22:33:44:55:02', 'keyboard', true, 4],
      ['11:22:33:44:55:01', 'remote', true, 2],
      ['AA:BB:CC:DD:EE:01', 'device', false, 4],
      ['11:22:33:44:55:03', 'device', false, 0],
    ]);
    expect(foundRemotes(null)).toEqual([]);
  });

  it('partitions scan results and detects whether firmware emitted HID metadata', () => {
    const legacy = scanSummary({
      devices: [
        { addr: '11:22:33:44:55:01', name: 'Mystery Device', rssi: -70 },
        { addr: '11:22:33:44:55:02', name: 'Other Sensor', rssi: -60 },
      ],
    });
    expect(legacy.hasHidMetadata).toBe(false);
    expect(legacy.hid).toHaveLength(0);
    expect(legacy.all).toHaveLength(2);

    const enriched = scanSummary({
      devices: [
        {
          addr: '11:22:33:44:55:01',
          name: 'Arteck HB342',
          rssi: -50,
          is_hid: true,
          kind: 'keyboard',
        },
        { addr: '11:22:33:44:55:02', name: 'LED Strip', rssi: -40, is_hid: false, kind: 'device' },
      ],
    });
    expect(enriched.hasHidMetadata).toBe(true);
    expect(enriched.hid).toHaveLength(1);
    expect(enriched.all).toHaveLength(2);
  });

  it('recognizes keyboard names', () => {
    expect(looksLikeKeyboardName('Arteck HB342')).toBe(true);
    expect(looksLikeKeyboardName('Bluetooth Keyboard (HID)')).toBe(true);
    expect(looksLikeKeyboardName('Homatics B25')).toBe(false);
  });

  it('merges Classic BT and BLE scan results with keyboards first and distinct keys', () => {
    const status: BtRemoteStatus = {
      classic_keyboard: {
        addr: 'CC:CC:CC:CC:CC:01',
        name: 'Logitech K380',
        connected: true,
        pairing: false,
        battery: 82,
      },
      devices: [
        {
          addr: 'AA:BB:CC:DD:EE:01',
          name: 'Homatics B25',
          rssi: -55,
          is_hid: true,
          kind: 'remote',
        },
        { addr: 'AA:BB:CC:DD:EE:02', name: 'LED Strip', rssi: -30, is_hid: false, kind: 'device' },
      ],
      classic_devices: [
        {
          addr: 'AA:BB:CC:DD:EE:01',
          name: 'Dual Mode K380',
          rssi: -68,
          is_keyboard: true,
          transport: 'classic',
        },
      ],
    };
    expect(classicKeyboardAddress(status)).toBe('CC:CC:CC:CC:CC:01');
    const merged = foundRemotes(status);
    expect(merged.map((d) => [scanDeviceKey(d), d.kind, d.transport])).toEqual([
      ['classic:AA:BB:CC:DD:EE:01', 'keyboard', 'classic'],
      ['ble:AA:BB:CC:DD:EE:01', 'remote', 'ble'],
      ['ble:AA:BB:CC:DD:EE:02', 'device', 'ble'],
    ]);
  });
});
