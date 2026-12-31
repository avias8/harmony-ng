import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { BtRemoteStatus } from '../../../lib/services/types';
import B25PairingSection from './B25PairingSection.svelte';

describe('B25PairingSection', () => {
  it('defaults to Keyboards & remotes filter and reveals non-HID BLE devices on toggle', async () => {
    const status: BtRemoteStatus = {
      running: true,
      state: 'standby',
      scanning: false,
      devices: [
        {
          addr: 'AA:BB:CC:DD:EE:01',
          name: 'Arteck HB342',
          rssi: -52,
          is_hid: true,
          appearance: 0x03c1,
          kind: 'keyboard',
        },
        {
          addr: 'AA:BB:CC:DD:EE:02',
          name: 'Homatics B25',
          rssi: -66,
          is_hid: true,
          kind: 'remote',
        },
        {
          addr: 'AA:BB:CC:DD:EE:03',
          name: 'Govee LED Strip',
          rssi: -38,
          is_hid: false,
          kind: 'device',
        },
      ],
    };

    render(B25PairingSection, {
      status,
      name: 'Bluetooth remote',
      pinned: '',
      note: null,
      onscan: vi.fn(),
      onstop: vi.fn(),
      onpair: vi.fn(),
      onunpair: vi.fn(),
    });

    // HID filter active by default — LED strip hidden.
    expect(screen.getByText('Arteck HB342')).toBeInTheDocument();
    expect(screen.getByText('Homatics B25')).toBeInTheDocument();
    expect(screen.queryByText('Govee LED Strip')).not.toBeInTheDocument();

    // Switching to All nearby reveals the LED strip too.
    await userEvent.click(screen.getByRole('button', { name: 'All nearby (3)' }));
    expect(screen.getByText('Govee LED Strip')).toBeInTheDocument();
  });

  it('gracefully shows all devices on older Hubs that omit is_hid and kind', () => {
    const legacyStatus: BtRemoteStatus = {
      running: true,
      state: 'standby',
      scanning: false,
      devices: [
        { addr: '11:22:33:44:55:01', name: 'Unknown Peripheral', rssi: -64 },
        { addr: '11:22:33:44:55:02', name: 'Another Device', rssi: -78 },
      ],
    };

    render(B25PairingSection, {
      status: legacyStatus,
      name: 'Bluetooth remote',
      pinned: '',
      note: null,
      onscan: vi.fn(),
      onstop: vi.fn(),
      onpair: vi.fn(),
      onunpair: vi.fn(),
    });

    expect(screen.getByText('Unknown Peripheral')).toBeInTheDocument();
    expect(screen.getByText('Another Device')).toBeInTheDocument();
  });

  it('shows a helpful hint when an enriched scan finds only non-HID beacons', () => {
    render(B25PairingSection, {
      status: {
        running: true,
        state: 'standby',
        scanning: false,
        devices: [
          { addr: 'AA:BB:CC:DD:EE:09', name: 'Beacon', rssi: -72, is_hid: false, kind: 'device' },
        ],
      },
      name: 'Bluetooth remote',
      pinned: '',
      note: null,
      onscan: vi.fn(),
      onstop: vi.fn(),
      onpair: vi.fn(),
      onunpair: vi.fn(),
    });

    expect(
      screen.getByText('No keyboards or remotes detected yet — showing all nearby devices.'),
    ).toBeInTheDocument();
    expect(screen.getByText('Beacon')).toBeInTheDocument();
  });

  it('renders a paired Classic BT keyboard card with battery %, Reconnect, Forget, and transport chips', async () => {
    const onpairclassic = vi.fn();
    const onconnectclassic = vi.fn();
    const onforgetclassic = vi.fn();
    render(B25PairingSection, {
      status: {
        running: true,
        state: 'ready',
        scanning: false,
        classic_keyboard: {
          addr: 'CC:CC:CC:CC:CC:01',
          name: 'Arteck Classic',
          connected: false,
          pairing: false,
          battery: 74,
        },
        classic_devices: [
          {
            addr: 'DD:DD:DD:DD:DD:02',
            name: 'Logitech K380',
            rssi: -58,
            is_keyboard: true,
            transport: 'classic',
          },
        ],
        devices: [
          {
            addr: 'AA:BB:CC:DD:EE:02',
            name: 'Homatics B25',
            rssi: -64,
            is_hid: true,
            kind: 'remote',
          },
        ],
      },
      name: 'Homatics B25',
      pinned: 'AA:BB:CC:DD:EE:02',
      onscan: vi.fn(),
      onstop: vi.fn(),
      onpair: vi.fn(),
      onpairclassic,
      onconnectclassic,
      onforgetclassic,
      onunpair: vi.fn(),
      note: null,
    });

    expect(screen.getByText('Classic Bluetooth keyboard')).toBeInTheDocument();
    expect(screen.getByText('Arteck Classic')).toBeInTheDocument();
    expect(screen.getByText('74%')).toBeInTheDocument();
    expect(screen.getAllByText('Classic').length).toBeGreaterThanOrEqual(2);
    expect(screen.getByText('BLE')).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Reconnect' }));
    expect(onconnectclassic).toHaveBeenCalledTimes(1);

    await userEvent.click(screen.getByRole('button', { name: 'Forget' }));
    expect(onforgetclassic).toHaveBeenCalledTimes(1);

    await userEvent.click(screen.getByRole('radio', { name: /Logitech K380/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Pair' }));
    expect(onpairclassic).toHaveBeenCalledWith('DD:DD:DD:DD:DD:02');
  });
});
