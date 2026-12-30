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
      addr: '22:22:33:44:55:66',
      name: 'Other',
      connected: false,
      paired: true,
      profile: 'keyboard',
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
      name: 'Bluetooth remote',
      pinned: '',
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

  it('displays all four readiness badges and handles target changes and Off everywhere', async () => {
    const ontarget = vi.fn();
    const onclear = vi.fn();
    render(KeyboardRoutingCard, {
      status: connectedStatus,
      name: 'Arteck HB342',
      pinned: PINNED,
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
    });

    const matrix = screen.getByRole('list', { name: 'Activity keyboard routing' });
    expect(within(matrix).getByText('Ready — Keyboard host')).toBeInTheDocument();
    expect(within(matrix).getByText('Connect host to type')).toBeInTheDocument();
    expect(within(matrix).getByText('Needs BT keyboard pairing')).toBeInTheDocument();
    expect(within(matrix).getByText('Off', { selector: '.readiness span' })).toBeInTheDocument();
    expect(screen.getByText('3 of 4 active')).toBeInTheDocument();
    expect(
      screen.getByText('Typing bypasses button mappings in routed activities.'),
    ).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByLabelText('Keyboard target for Watch Apple TV'), '');
    expect(ontarget).toHaveBeenCalledWith('act-atv', '');

    await userEvent.click(screen.getByRole('button', { name: 'Off everywhere' }));
    expect(onclear).toHaveBeenCalledTimes(1);
  });

  it('warns when saved keyboard routes belong to a different keyboard address', () => {
    render(KeyboardRoutingCard, {
      status: connectedStatus,
      name: 'Arteck HB342',
      pinned: PINNED,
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
