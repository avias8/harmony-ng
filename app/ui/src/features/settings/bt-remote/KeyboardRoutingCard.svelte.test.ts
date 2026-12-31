import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { Activity, BtRemoteStatus, Device } from '../../../lib/services/types';
import KeyboardRoutingCard from './KeyboardRoutingCard.svelte';

const PINNED = 'AA:BB:CC:DD:EE:FF';

const devices: Device[] = [
  { id: 'atv', name: 'Apple TV', type: 'BT', bdaddr: '11:11:11:11:11:11', commands: [] },
  { id: 'shield', name: 'Shield', type: 'BTHID', bdaddr: '22:22:22:22:22:22', commands: [] },
  {
    id: 'mac',
    name: 'Mac Mini',
    type: 'Combined',
    transports: ['bt'],
    bdaddr: '33:33:33:33:33:33',
    commands: [],
  },
  { id: 'tv', name: 'LG OLED', type: 'IR', commands: [] },
];

const activities: Activity[] = [
  {
    id: 'act-atv',
    name: 'Watch Apple TV',
    deviceIds: ['atv', 'tv'],
    order: 1,
    startSequence: [],
    stopSequence: [],
  },
  {
    id: 'act-shield',
    name: 'Watch Shield',
    deviceIds: ['shield', 'tv'],
    order: 2,
    startSequence: [],
    stopSequence: [],
  },
  {
    id: 'act-mac',
    name: 'Use Mac',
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

const connectedStatus: BtRemoteStatus = {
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
      pages: ['keyboard'],
      paired_pages: ['keyboard'],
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
  ],
};

describe('KeyboardRoutingCard', () => {
  it('shows the pairing hint and disables dropdowns when no keyboard is paired', () => {
    render(KeyboardRoutingCard, {
      status: { state: 'idle', running: true },
      bleName: 'Bluetooth remote',
      pinnedBle: '',
      sourceAddr: '',
      map: {},
      activities,
      devices,
      ontarget: vi.fn(),
      onclear: vi.fn(),
    });
    expect(screen.getByText('No keyboard paired')).toBeInTheDocument();
    expect(screen.getByText(/Fn \+ C/)).toBeInTheDocument();
    expect(screen.getByLabelText('Keyboard target for Watch Apple TV')).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Off everywhere' })).toBeDisabled();
  });

  it('displays all four readiness badges, handles target changes, Off everywhere, and guided pairing', async () => {
    const ontarget = vi.fn();
    const onclear = vi.fn();
    const onpairhost = vi.fn();
    render(KeyboardRoutingCard, {
      status: connectedStatus,
      bleName: 'Arteck HB342',
      pinnedBle: PINNED,
      sourceAddr: PINNED,
      map: {
        keyboard: {
          source: PINNED,
          targets: {
            'act-atv': 'atv',
            'act-shield': 'shield',
            'act-mac': 'mac',
          },
        },
      },
      activities,
      devices,
      selectedActivityId: 'act-atv',
      ontarget,
      onclear,
      onpairhost,
    });

    const matrix = screen.getByRole('list', { name: 'Activity keyboard routing' });
    expect(within(matrix).getByText('Ready — Keyboard host')).toBeInTheDocument();
    expect(within(matrix).getByText('Connect host to type')).toBeInTheDocument();
    expect(within(matrix).getByText('Needs BT keyboard pairing')).toBeInTheDocument();
    expect(within(matrix).getByText('Off', { selector: '.readiness span' })).toBeInTheDocument();
    expect(screen.getByText('3 of 4 active')).toBeInTheDocument();
    expect(
      screen.getByText(/Typing goes over Bluetooth HID to the selected host/),
    ).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Pair Mac Mini as Keyboard Host' }));
    expect(onpairhost).toHaveBeenCalledWith(devices[2]);
    expect(
      screen.getByText(/Open Bluetooth settings on your computer or media box/),
    ).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByLabelText('Keyboard target for Watch Apple TV'), '');
    expect(ontarget).toHaveBeenCalledWith('act-atv', '');

    await userEvent.click(screen.getByRole('button', { name: 'Off everywhere' }));
    expect(onclear).toHaveBeenCalledTimes(1);
  });

  it('offers a source selector when Classic BT keyboard and BLE remote coexist and guided instructions for plugin-only Apple TV', async () => {
    const pluginAtv: Device = {
      id: 'atv-plugin',
      name: 'Apple TV 4K',
      type: 'plugin:apple-tv',
      plugin: 'apple-tv',
      commands: [],
    };
    const pluginAct: Activity = {
      id: 'act-atv-plugin',
      name: 'Watch Apple TV',
      deviceIds: ['atv-plugin'],
      order: 1,
      startSequence: [],
      stopSequence: [],
    };
    const onsource = vi.fn();
    const onopenbluetooth = vi.fn();
    const onopendevice = vi.fn();
    render(KeyboardRoutingCard, {
      status: {
        ...connectedStatus,
        classic_keyboard: {
          addr: 'CC:CC:CC:CC:CC:99',
          name: 'Logitech K380',
          connected: true,
          pairing: false,
          battery: 88,
        },
      },
      bleName: 'Homatics B25',
      pinnedBle: PINNED,
      sourceAddr: 'CC:CC:CC:CC:CC:99',
      map: {},
      activities: [pluginAct],
      devices: [pluginAtv],
      onsource,
      ontarget: vi.fn(),
      onclear: vi.fn(),
      onopenbluetooth,
      onopendevice,
    });

    await userEvent.selectOptions(screen.getByLabelText('Keyboard source'), PINNED);
    expect(onsource).toHaveBeenCalledWith(PINNED);

    await userEvent.click(
      screen.getByRole('button', { name: 'Pair Apple TV 4K as Keyboard Host' }),
    );
    expect(
      screen.getByText(
        /On Apple TV: Settings → Remotes and Devices → Bluetooth → Harmony Keyboard/,
      ),
    ).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Open Bluetooth settings' }));
    expect(onopenbluetooth).toHaveBeenCalledTimes(1);

    await userEvent.click(screen.getByRole('button', { name: 'Open Device settings' }));
    expect(onopendevice).toHaveBeenCalledWith('atv-plugin');
  });

  it('warns when saved keyboard routes belong to a different keyboard address', () => {
    render(KeyboardRoutingCard, {
      status: connectedStatus,
      bleName: 'Arteck HB342',
      pinnedBle: PINNED,
      sourceAddr: PINNED,
      map: {
        keyboard: {
          source: '11:22:33:44:55:66',
          targets: { 'act-atv': 'atv' },
        },
      },
      activities,
      devices,
      ontarget: vi.fn(),
      onclear: vi.fn(),
    });
    expect(screen.getByText(/Saved routes belong to 11:22:33:44:55:66/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Off everywhere' })).toBeEnabled();
  });
});
