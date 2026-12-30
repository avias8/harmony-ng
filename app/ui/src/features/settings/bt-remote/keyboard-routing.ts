import { deviceTransports } from '../../../lib/services/devices';
import type {
  Activity,
  BtHost,
  BtRemoteMap,
  BtRemoteStatus,
  Device,
} from '../../../lib/services/types';
import { canReceiveTyping, hasAddress, sameAddress } from '../bluetooth/bt-model';

export type KeyboardReadiness = 'ready' | 'connect' | 'needs_pairing' | 'off';

export interface KeyboardRouteOption {
  readonly id: string;
  readonly name: string;
  readonly bdaddr?: string;
  readonly readiness: Exclude<KeyboardReadiness, 'off'>;
  readonly missing?: boolean;
}

export interface ActivityKeyboardRow {
  readonly activity: Activity;
  readonly targetId: string;
  readonly options: KeyboardRouteOption[];
  readonly hasBtDevices: boolean;
  readonly readiness: KeyboardReadiness;
  readonly hostName?: string;
}

/** Active keyboard targets when `map.keyboard.source` matches the currently pinned device. */
export function activeKeyboardTargets(map: BtRemoteMap, pinned: string): Record<string, string> {
  if (!pinned || !sameAddress(map.keyboard?.source, pinned)) return {};
  return map.keyboard?.targets ?? {};
}

/** True when `map.keyboard` has saved routes targeting a different Bluetooth address. */
export function hasStaleKeyboardSource(map: BtRemoteMap, pinned: string): boolean {
  const kbd = map.keyboard;
  if (!kbd || !hasAddress(kbd.source) || !Object.keys(kbd.targets ?? {}).length) return false;
  return !pinned || !sameAddress(kbd.source, pinned);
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

/** Readiness of a single target device for receiving live BLE keyboard typing. */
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

/**
 * Build one routing matrix row per activity. Every Bluetooth device inside the activity is
 * offered in the dropdown (not only already-paired keyboard hosts), so users can clearly see
 * whether a target is ready, needs connecting, or needs Bluetooth keyboard pairing.
 */
export function buildKeyboardRows(
  activities: readonly Activity[],
  devices: readonly Device[],
  status: BtRemoteStatus | null,
  map: BtRemoteMap,
  pinned: string,
): ActivityKeyboardRow[] {
  const targets = activeKeyboardTargets(map, pinned);

  return activities.map((activity) => {
    const ids = activity.deviceIds ?? [];
    const btDevices = devices.filter(
      (device) => ids.includes(device.id) && deviceTransports(device).includes('bluetooth'),
    );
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
      return {
        activity,
        targetId: '',
        options,
        hasBtDevices: btDevices.length > 0,
        readiness: 'off',
      };
    }

    const device = devices.find((each) => each.id === targetId);
    const { readiness, host } = keyboardDeviceReadiness(device, status);
    return {
      activity,
      targetId,
      options,
      hasBtDevices: btDevices.length > 0,
      readiness,
      hostName: host?.name || device?.name,
    };
  });
}

/** Return a new map with one activity's keyboard target set or cleared. */
export function withKeyboardTarget(
  map: BtRemoteMap,
  pinned: string,
  activityId: string,
  deviceId: string,
): BtRemoteMap {
  if (!pinned) return map;
  const targets = { ...activeKeyboardTargets(map, pinned) };
  if (deviceId) targets[activityId] = deviceId;
  else delete targets[activityId];
  const next: BtRemoteMap = { ...map };
  if (Object.keys(targets).length) next.keyboard = { source: pinned, targets };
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
