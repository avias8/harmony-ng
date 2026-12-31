import type { MessageKey } from '../../../lib/i18n/index.svelte';
import type {
  BtRemoteMap,
  BtRemoteStatus,
  BtScanDevice,
  BtScanDeviceKind,
} from '../../../lib/services/types';
import { hasAddress } from '../bluetooth/bt-model';

/** The remote the Hub is pinned to: the status's, else the one the map file names. */
export function pinnedAddress(status: BtRemoteStatus | null, map: BtRemoteMap | null): string {
  const addr = status?.bdaddr ?? map?.remote?.bdaddr;
  return hasAddress(addr) ? addr : '';
}

export type RemoteLink = 'connected' | 'paired' | 'none';

export function remoteLink(status: BtRemoteStatus | null, pinned: string): RemoteLink {
  if (status?.remote?.connected) return 'connected';
  return pinned ? 'paired' : 'none';
}

const STATES: Readonly<Record<string, MessageKey>> = {
  ready: 'b25.state_ready',
  standby: 'b25.state_standby',
  connecting: 'b25.state_connecting',
  scanning: 'b25.state_scanning',
  idle: 'b25.state_idle',
  stopped: 'b25.state_stopped',
};

/** The words for the states `hub_btstack` writes; another one is shown as it comes. */
export function stateKey(state: string | undefined): MessageKey | undefined {
  return state ? STATES[state] : undefined;
}

export type SignalLevel = 0 | 1 | 2 | 3 | 4;

const KNOWN_KINDS = new Set<BtScanDeviceKind>(['keyboard', 'mouse', 'gamepad', 'remote', 'device']);
const KEYBOARD_NAME_RE = /\b(keyboard|arteck|hb\d{3}|kb[-_ ]?\d|keychron|k\d{3})\b/i;
const MOUSE_NAME_RE = /\b(mouse|trackpad|magic mouse)\b/i;
const GAMEPAD_NAME_RE = /\b(gamepad|controller|dualshock|dualsense|xbox|joy[- ]?con)\b/i;
const REMOTE_NAME_RE = /\b(remote|b25|homatics|fire ?tv|shield)\b/i;

/** Bluetooth SIG GAP Appearance constants for common HID peripherals. */
export const APPEARANCE_KEYBOARD = 0x03c1;
export const APPEARANCE_MOUSE = 0x03c2;
export const APPEARANCE_JOYSTICK = 0x03c3;
export const APPEARANCE_GAMEPAD = 0x03c4;

export function inferDeviceKind(device: BtScanDevice): BtScanDeviceKind {
  if (device.kind && KNOWN_KINDS.has(device.kind)) return device.kind;
  switch (device.appearance) {
    case APPEARANCE_KEYBOARD:
      return 'keyboard';
    case APPEARANCE_MOUSE:
      return 'mouse';
    case APPEARANCE_JOYSTICK:
    case APPEARANCE_GAMEPAD:
      return 'gamepad';
  }
  const name = device.name ?? '';
  if (KEYBOARD_NAME_RE.test(name)) return 'keyboard';
  if (MOUSE_NAME_RE.test(name)) return 'mouse';
  if (GAMEPAD_NAME_RE.test(name)) return 'gamepad';
  if (REMOTE_NAME_RE.test(name)) return 'remote';
  if (device.is_hid === true) return 'remote';
  return 'device';
}

export function isHidDevice(device: BtScanDevice, kind = inferDeviceKind(device)): boolean {
  if (typeof device.is_hid === 'boolean') return device.is_hid;
  return kind !== 'device';
}

/** Convert RSSI (dBm) into a 0..4 signal bar level. */
export function signalLevel(rssi: number | undefined): SignalLevel {
  if (rssi === undefined || !Number.isFinite(rssi)) return 0;
  if (rssi >= -55) return 4;
  if (rssi >= -68) return 3;
  if (rssi >= -80) return 2;
  if (rssi >= -92) return 1;
  return 0;
}

export function kindLabelKey(kind: BtScanDeviceKind): MessageKey {
  switch (kind) {
    case 'keyboard':
      return 'b25.kind_keyboard';
    case 'mouse':
      return 'b25.kind_mouse';
    case 'gamepad':
      return 'b25.kind_gamepad';
    case 'remote':
      return 'b25.kind_remote';
    default:
      return 'b25.kind_device';
  }
}

export type BtScanTransport = 'ble' | 'classic';

export interface FoundRemote {
  readonly addr: string;
  readonly name: string;
  readonly rssi?: number;
  readonly kind: BtScanDeviceKind;
  readonly isHid: boolean;
  readonly appearance?: number;
  readonly signal: SignalLevel;
  readonly transport: BtScanTransport;
  readonly cod?: string;
}

/** Unique picker key distinguishing Classic and BLE results with the same MAC address. */
export const scanDeviceKey = (device: Pick<FoundRemote, 'transport' | 'addr'>): string =>
  `${device.transport}:${device.addr.toUpperCase()}`;

/** The paired Classic Bluetooth HID keyboard address, or '' when none is registered. */
export function classicKeyboardAddress(status: BtRemoteStatus | null): string {
  const addr = status?.classic_keyboard?.addr;
  return hasAddress(addr) ? addr : '';
}

function compareFoundRemotes(a: FoundRemote, b: FoundRemote): number {
  if (a.isHid !== b.isHid) return a.isHid ? -1 : 1;
  const aKbd = a.kind === 'keyboard';
  const bKbd = b.kind === 'keyboard';
  if (aKbd !== bKbd) return aKbd ? -1 : 1;
  return (b.rssi ?? -999) - (a.rssi ?? -999);
}

/** Merged Classic BT + BLE scan candidates: HID first, keyboards first, strongest signal first. */
export function foundRemotes(status: BtRemoteStatus | null): FoundRemote[] {
  const ble: FoundRemote[] = (status?.devices ?? [])
    .map((device) => {
      const kind = inferDeviceKind(device);
      const isHid = isHidDevice(device, kind);
      return {
        addr: device.bdaddr || device.addr || '',
        name: device.name ?? '',
        rssi: device.rssi,
        kind,
        isHid,
        appearance: device.appearance,
        signal: signalLevel(device.rssi),
        transport: 'ble' as const,
      };
    })
    .filter((device) => hasAddress(device.addr));

  const classic: FoundRemote[] = (status?.classic_devices ?? [])
    .map((device) => {
      const kind: BtScanDeviceKind =
        device.is_keyboard === true ? 'keyboard' : inferDeviceKind({ name: device.name });
      const isHid = device.is_keyboard === true || kind !== 'device';
      return {
        addr: device.addr || '',
        name: device.name ?? '',
        rssi: device.rssi,
        kind,
        isHid,
        signal: signalLevel(device.rssi),
        transport: 'classic' as const,
        cod: device.cod,
      };
    })
    .filter((device) => hasAddress(device.addr));

  return [...classic, ...ble].sort(compareFoundRemotes);
}

export interface ScanSummary {
  readonly all: FoundRemote[];
  readonly hid: FoundRemote[];
  /** True when the Hub emitted `is_hid`, `appearance`, `kind`, or Classic `is_keyboard` metadata. */
  readonly hasHidMetadata: boolean;
}

/** Partition merged Classic + BLE scan results so keyboards & remotes come first. */
export function scanSummary(status: BtRemoteStatus | null): ScanSummary {
  const all = foundRemotes(status);
  const hid = all.filter((device) => device.isHid);
  const hasHidMetadata =
    (status?.devices ?? []).some(
      (device) =>
        device.is_hid !== undefined || device.appearance !== undefined || device.kind !== undefined,
    ) || (status?.classic_devices ?? []).some((device) => device.is_keyboard !== undefined);
  return { all, hid, hasHidMetadata };
}

/** Whether a paired remote/device name reads like a Bluetooth keyboard. */
export function looksLikeKeyboardName(name: string | undefined): boolean {
  return Boolean(name && KEYBOARD_NAME_RE.test(name));
}
