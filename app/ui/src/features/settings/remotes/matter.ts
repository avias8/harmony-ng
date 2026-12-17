import { t } from '../../../lib/i18n/index.svelte';
import type {
  Device,
  DeviceCommand,
  InstalledPlugin,
  RemoteBindingAction,
} from '../../../lib/services/types';

/**
 * Matter overrides: an RF key of an activity sends one of the Matter bridge's buttons
 * (Button1 to Button7), whose automation the home app sets. Mirrors app/matter_targets.rs and
 * web-shared/map_guard.mjs, the Companion apps' and the old page's rules: a device is the bridge's
 * by its plugin, never by its name, and its buttons are offered only while the bridge runs.
 */
export const MATTER_BRIDGE = 'harmony-matter';

/** The bridge's own device keeps this name; any other Matter device is named in each label. */
const DEFAULT_NAME = 'Matter buttons';

export const isMatter = (device: Pick<Device, 'plugin' | 'type'> | null | undefined): boolean =>
  device?.plugin === MATTER_BRIDGE ||
  (device?.plugin == null && device?.type === `plugin:${MATTER_BRIDGE}`);

export interface MatterButton {
  /** Picks the button in a select: its device and command. */
  key: string;
  label: string;
  action: RemoteBindingAction;
}

/** The Matter devices of the inventory and the buttons a key may send. */
export interface MatterOffer {
  ids: readonly string[];
  buttons: readonly MatterButton[];
}

export const matterKey = (deviceId: string, command: string) => `${deviceId}\n${command}`;

const BUTTON = /^Button([1-7])$/;
const encoder = new TextEncoder();
const valid = (text: unknown, limit: number): text is string =>
  typeof text === 'string' &&
  text.trim() !== '' &&
  // eslint-disable-next-line no-control-regex -- a label with control characters is refused
  !/[\x00-\x1f\x7f]/.test(text) &&
  encoder.encode(text).length < limit;

const commandsOf = (device: Device): DeviceCommand[] =>
  (Array.isArray(device.commands) ? device.commands : []).map((c) =>
    typeof c === 'string' ? { name: c } : c,
  );

/** "Button 1 · Movie lights", with the device's name first unless it is the bridge's own. */
export function matterTitle(device: Device, command: string): string {
  const number = BUTTON.exec(command)?.[1];
  const found = commandsOf(device).find((c) => c.name === command);
  let text = number ? t('remote_map.matter_button', { number }) : command;
  if (valid(found?.label, 65)) text += ` · ${found.label.trim()}`;
  return device.name !== DEFAULT_NAME && valid(device.name, 129)
    ? `${device.name} · ${text}`
    : text;
}

/** Whether exactly one bridge is installed, and it is enabled, running and compatible. */
function bridgeReady(plugins: readonly Partial<InstalledPlugin>[]): boolean {
  const bridges = plugins.filter((p) => p.id === MATTER_BRIDGE);
  return (
    bridges.length === 1 &&
    bridges[0]!.enabled === true &&
    bridges[0]!.running === true &&
    bridges[0]!.compatible !== false
  );
}

export function matterOffer(
  devices: readonly Device[],
  plugins: readonly Partial<InstalledPlugin>[],
): MatterOffer {
  const ids = devices.filter(isMatter).map((d) => String(d.id));
  const buttons: MatterButton[] = [];
  if (!bridgeReady(plugins)) return { ids, buttons };
  for (const deviceId of ids) {
    const matches = devices.filter((d) => String(d.id) === deviceId);
    if (matches.length !== 1 || !valid(deviceId, 64)) continue;
    const device = matches[0]!;
    const commands = commandsOf(device);
    for (const c of commands) {
      if (
        typeof c?.name !== 'string' ||
        !BUTTON.test(c.name) ||
        (c.plugin && c.plugin !== MATTER_BRIDGE) ||
        (c.keyCode && c.keyCode !== `PLUGIN:${MATTER_BRIDGE}:${c.name}`) ||
        (c.transport && !valid(c.transport, 16)) ||
        commands.filter((v) => v?.name?.toLowerCase() === c.name.toLowerCase()).length !== 1
      ) {
        continue;
      }
      const action: RemoteBindingAction = {
        type: 'command',
        action: 'device_cmd',
        deviceId,
        command: c.name,
      };
      if (c.id != null && c.id !== '') {
        if (!valid(String(c.id), 32)) continue;
        action.commandId = String(c.id);
      }
      if (c.transport) action.transport = c.transport;
      if (c.plugin) action.plugin = MATTER_BRIDGE;
      buttons.push({
        key: matterKey(deviceId, c.name),
        label: matterTitle(device, c.name),
        action,
      });
    }
  }
  return { ids, buttons };
}
