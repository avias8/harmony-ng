import { deviceTransports } from '../../../lib/services/devices';
import type {
  Activity,
  BtHost,
  BtRemoteMap,
  BtRemoteStatus,
  Device,
} from '../../../lib/services/types';
import { canReceiveTyping, hasAddress, sameAddress } from '../bluetooth/bt-model';
import { classicKeyboardAddress, type BtScanTransport } from './b25-status';

export type KeyboardReadiness = 'ready' | 'connect' | 'needs_pairing' | 'off';

export interface KeyboardSourceOption {
  readonly addr: string;
  readonly name: string;
  readonly transport: BtScanTransport;
  readonly connected: boolean;
  readonly battery?: number;
}

export interface KeyboardRouteOption {
  readonly id: string;
  readonly name: string;
  readonly bdaddr?: string;
  readonly readiness: Exclude<KeyboardReadiness, 'off'>;
  readonly missing?: boolean;
}

export type PairingGuideKind = 'apple_tv' | 'android_tv' | 'fire_tv' | 'computer' | 'generic';

export interface ActivityKeyboardRow {
  readonly activity: Activity;
  readonly targetId: string;
  readonly options: KeyboardRouteOption[];
  readonly hasBtDevices: boolean;
  readonly readiness: KeyboardReadiness;
  readonly hostName?: string;
  /** Primary candidate to offer guided "Pair as Keyboard Host" UX for. */
  readonly pairCandidate?: Device;
  /** True when `pairCandidate` already supports BT and can trigger `/api/bt-pairing` directly. */
  readonly canPairDirectly: boolean;
  /** True when the row should surface the guided pairing CTA. */
  readonly needsGuidedPair: boolean;
  /** Device-family hint for step-by-step pairing instructions. */
  readonly guideKind: PairingGuideKind;
}

const APPLE_TV_RE = /\b(apple[-_ ]?tv|tvos)\b/i;
const ANDROID_TV_RE = /\b(android[-_ ]?tv|google[-_ ]?tv|shield|nvidia|chromecast)\b/i;
const FIRE_TV_RE = /\b(fire[-_ ]?tv|firestick|fire stick)\b/i;
const COMPUTER_RE = /\b(kodi|mac\b|macbook|mac mini|windows|linux|pc\b|computer|htpc)\b/i;
const MEDIA_CANDIDATE_RE =
  /\b(apple[-_ ]?tv|android[-_ ]?tv|google[-_ ]?tv|fire[-_ ]?tv|shield|kodi|roku|mac\b|computer|pc\b|ps[345]|playstation|xbox|switch)\b/i;

/** Pick the best pairing instructions family from a device or activity label. */
export function pairingGuideKind(label: string): PairingGuideKind {
  if (APPLE_TV_RE.test(label)) return 'apple_tv';
  if (ANDROID_TV_RE.test(label)) return 'android_tv';
  if (FIRE_TV_RE.test(label)) return 'fire_tv';
  if (COMPUTER_RE.test(label)) return 'computer';
  return 'generic';
}

/**
 * Available paired keyboard sources: Classic BT keyboard (preferred when present) and/or the
 * pinned BLE remote/keyboard address.
 */
export function availableKeyboardSources(
  status: BtRemoteStatus | null,
  bleName: string,
  pinnedBle: string,
): KeyboardSourceOption[] {
  const sources: KeyboardSourceOption[] = [];
  const classicAddr = classicKeyboardAddress(status);
  if (classicAddr && status?.classic_keyboard) {
    sources.push({
      addr: classicAddr,
      name: status.classic_keyboard.name || '',
      transport: 'classic',
      connected: status.classic_keyboard.connected === true,
      battery: status.classic_keyboard.battery,
    });
  }
  if (pinnedBle && (!classicAddr || !sameAddress(classicAddr, pinnedBle))) {
    sources.push({
      addr: pinnedBle,
      name: bleName,
      transport: 'ble',
      connected: status?.remote?.connected === true,
    });
  }
  return sources;
}

/** Preferred active keyboard source address: Classic keyboard first, then BLE pinned address. */
export function defaultKeyboardSource(
  status: BtRemoteStatus | null,
  pinnedBle: string,
  preferredAddr = '',
): string {
  const classicAddr = classicKeyboardAddress(status);
  if (preferredAddr) {
    if (classicAddr && sameAddress(preferredAddr, classicAddr)) return classicAddr;
    if (pinnedBle && sameAddress(preferredAddr, pinnedBle)) return pinnedBle;
  }
  return classicAddr || pinnedBle;
}

/** Active keyboard targets when `map.keyboard.source` matches the active source address. */
export function activeKeyboardTargets(
  map: BtRemoteMap,
  sourceAddr: string,
): Record<string, string> {
  if (!sourceAddr || !sameAddress(map.keyboard?.source, sourceAddr)) return {};
  return map.keyboard?.targets ?? {};
}

/** True when `map.keyboard` has saved routes targeting a different Bluetooth address. */
export function hasStaleKeyboardSource(map: BtRemoteMap, sourceAddr: string): boolean {
  const kbd = map.keyboard;
  if (!kbd || !hasAddress(kbd.source) || !Object.keys(kbd.targets ?? {}).length) return false;
  return !sourceAddr || !sameAddress(kbd.source, sourceAddr);
}

/** True when `map.keyboard` holds any source/targets worth clearing via "Off everywhere". */
export function hasAnyKeyboardRouting(map: BtRemoteMap): boolean {
  return Boolean(map.keyboard && Object.keys(map.keyboard.targets ?? {}).length > 0);
}

function findHostForDevice(
  device: Device | undefined,
  status: BtRemoteStatus | null,
): BtHost | undefined {
  if (!device || !hasAddress(device.bdaddr)) return undefined;
  return status?.hosts?.find((each) => sameAddress(device.bdaddr, each.addr));
}

/** Readiness of a single target device for receiving live Bluetooth keyboard typing. */
export function keyboardDeviceReadiness(
  device: Device | undefined,
  status: BtRemoteStatus | null,
): { readiness: Exclude<KeyboardReadiness, 'off'>; host?: BtHost } {
  const host = findHostForDevice(device, status);
  if (!host || !canReceiveTyping(host)) {
    return { readiness: 'needs_pairing', host };
  }
  return { readiness: host.connected ? 'ready' : 'connect', host };
}

function pickPairCandidate(activity: Activity, members: readonly Device[]): Device | undefined {
  return (
    members.find(
      (d) =>
        MEDIA_CANDIDATE_RE.test(d.name) ||
        MEDIA_CANDIDATE_RE.test(d.plugin ?? '') ||
        MEDIA_CANDIDATE_RE.test(d.type ?? ''),
    ) ??
    members.find((d) => deviceTransports(d).includes('plugin')) ??
    (MEDIA_CANDIDATE_RE.test(activity.name) ? members[0] : undefined)
  );
}

/**
 * Build one routing matrix row per activity. Every Bluetooth device inside the activity is
 * offered in the dropdown, and rows that need pairing (or have only non-BT media devices)
 * expose guided "Pair as Keyboard Host" metadata.
 */
export function buildKeyboardRows(
  activities: readonly Activity[],
  devices: readonly Device[],
  status: BtRemoteStatus | null,
  map: BtRemoteMap,
  sourceAddr: string,
): ActivityKeyboardRow[] {
  const targets = activeKeyboardTargets(map, sourceAddr);

  return activities.map((activity) => {
    const ids = activity.deviceIds ?? [];
    const members = devices.filter((device) => ids.includes(device.id));
    const btDevices = members.filter((device) => deviceTransports(device).includes('bluetooth'));
    const targetId = targets[activity.id] ?? '';

    const options: KeyboardRouteOption[] = btDevices.map((device) => {
      const { readiness } = keyboardDeviceReadiness(device, status);
      return {
        id: device.id,
        name: device.name,
        bdaddr: hasAddress(device.bdaddr) ? device.bdaddr : undefined,
        readiness,
      };
    });

    // Keep an existing saved target visible even if its transport/membership changed.
    if (targetId && !options.some((opt) => opt.id === targetId)) {
      const device = devices.find((each) => each.id === targetId);
      const { readiness } = keyboardDeviceReadiness(device, status);
      options.push({
        id: targetId,
        name: device?.name ?? targetId,
        bdaddr: hasAddress(device?.bdaddr) ? device?.bdaddr : undefined,
        readiness,
        missing: !device,
      });
    }

    if (!targetId) {
      const candidate = btDevices.length === 0 ? pickPairCandidate(activity, members) : undefined;
      return {
        activity,
        targetId: '',
        options,
        hasBtDevices: btDevices.length > 0,
        readiness: 'off',
        pairCandidate: candidate,
        canPairDirectly: false,
        needsGuidedPair: Boolean(candidate),
        guideKind: pairingGuideKind(
          `${candidate?.name ?? ''} ${candidate?.plugin ?? ''} ${activity.name}`,
        ),
      };
    }

    const device = devices.find((each) => each.id === targetId);
    const { readiness, host } = keyboardDeviceReadiness(device, status);
    const canPairDirectly = Boolean(device && deviceTransports(device).includes('bluetooth'));
    return {
      activity,
      targetId,
      options,
      hasBtDevices: btDevices.length > 0,
      readiness,
      hostName: host?.name || device?.name,
      pairCandidate: readiness === 'needs_pairing' ? device : undefined,
      canPairDirectly,
      needsGuidedPair: readiness === 'needs_pairing',
      guideKind: pairingGuideKind(`${device?.name ?? ''} ${device?.plugin ?? ''} ${activity.name}`),
    };
  });
}

/** Return a new map with one activity's keyboard target set or cleared. */
export function withKeyboardTarget(
  map: BtRemoteMap,
  sourceAddr: string,
  activityId: string,
  deviceId: string,
): BtRemoteMap {
  if (!sourceAddr) return map;
  const targets = { ...activeKeyboardTargets(map, sourceAddr) };
  if (deviceId) targets[activityId] = deviceId;
  else delete targets[activityId];
  const next: BtRemoteMap = { ...map };
  if (Object.keys(targets).length) next.keyboard = { source: sourceAddr, targets };
  else delete next.keyboard;
  return next;
}

/** Clear all keyboard routing so normal remote button mapping resumes everywhere. */
export function withoutKeyboardRouting(map: BtRemoteMap): BtRemoteMap {
  if (!map.keyboard) return map;
  const next: BtRemoteMap = { ...map };
  delete next.keyboard;
  return next;
}

export function countActiveRoutes(rows: readonly ActivityKeyboardRow[]): number {
  return rows.filter((row) => row.targetId !== '').length;
}
