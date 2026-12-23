import type { HubHttpClient } from '../../lib/services/http';
import { pairPlugin } from '../../lib/services/plugins';
import type {
  InstalledPlugin,
  PluginPairing,
  PluginPairItem,
  PluginPairStatus,
} from '../../lib/services/types';

/**
 * Pick lists (docs/PLUGINS.md): a setting stores ids separated by commas, optionally in named
 * groups (`left=a, b; right=c`), and the plugin's search offers what can be in it.
 */

export type PickHttp = Pick<HubHttpClient, 'get' | 'post'>;

interface Picked {
  id: string;
  group: string;
}

/** Whether a setting is filled from the plugin's own search. A code to type has no list. */
export function hasPickList(plugin: InstalledPlugin, pairing: PluginPairing): boolean {
  return (
    (pairing.type === 'listen' || pairing.type === 'confirm') &&
    (plugin.device_definition?.config_fields ?? []).some((f) => f.picker?.source === 'pairing')
  );
}

function readPicked(value: string): Picked[] {
  const picked: Picked[] = [];
  let group = '';
  for (const token of value.match(/[^,;\s=]+=?|;/g) ?? []) {
    if (token === ';') group = '';
    else if (token.endsWith('=')) group = token.slice(0, -1);
    else picked.push({ id: token, group });
  }
  return picked;
}

/** The ids a setting's value names, in its order. */
export const pickedIds = (value: string) => readPicked(value).map((p) => p.id);

/**
 * The value with exactly the chosen ids: what stays keeps its place and group, and a new id goes
 * at the end, outside any group, so a target that counts from the start names the same one.
 */
export function writePicked(value: string, chosen: ReadonlySet<string>): string {
  const before = readPicked(value);
  const kept = before.filter((p) => chosen.has(p.id));
  const added = [...chosen].filter((id) => !before.some((p) => p.id === id));
  if (!added.length && kept.length === before.length) return value;
  const runs: { group: string; ids: string[] }[] = [];
  for (const { id, group } of [...kept, ...added.map((id) => ({ id, group: '' }))]) {
    const last = runs.at(-1);
    if (last && last.group === group) last.ids.push(id);
    else runs.push({ group, ids: [id] });
  }
  return runs.map((run) => `${run.group ? `${run.group}=` : ''}${run.ids.join(', ')}`).join('; ');
}

/** The items of a status that a setting can store. */
export function pickItems(status: PluginPairStatus): PluginPairItem[] {
  const items = Array.isArray(status.items) ? status.items : [];
  return items.filter((item) => typeof item?.id === 'string' && /^[^,;\s=]+$/.test(item.id));
}

/**
 * The plugin's search, read every `pollMs` until it ends. Null when `current` turns false.
 * A failed status carries the plugin's message; so does running out of time.
 */
export async function searchPlugin(
  http: PickHttp,
  pluginId: string,
  pairing: PluginPairing,
  port: number | undefined,
  pollMs: number,
  current: () => boolean,
): Promise<PluginPairStatus | null> {
  const ended = (s: PluginPairStatus) =>
    s.ok === false || s.stage === 'error' || s.stage === 'done';
  let status = await pairPlugin(http, pluginId, {
    action: 'start',
    ...(port !== undefined ? { port } : {}),
  });
  const end = Date.now() + ((status.timeout_s ?? pairing.timeout_s ?? 30) + 2) * 1000;
  while (!ended(status)) {
    if (!current()) return null;
    if (Date.now() >= end) return { ok: false, stage: 'error' };
    await new Promise((resolve) => setTimeout(resolve, pollMs));
    status = await pairPlugin(http, pluginId, { action: 'status' });
  }
  return current() ? status : null;
}
