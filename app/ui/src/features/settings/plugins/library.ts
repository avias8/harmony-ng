const artwork = new Map([
  ['apple-tv', 'streamer'],
  ['roku-ecp', 'stick'],
  ['ps3-bd-remote', 'remote'],
  ['lg-webos', 'television'],
  ['sony-bravia', 'television'],
  ['android-tv', 'television'],
  ['samsung-tv', 'television'],
  ['ps5-remote', 'gamepad'],
  ['ps5-wake', 'gamepad'],
  ['switch2-wake', 'gamepad'],
  ['wol', 'wake'],
]);

const clean = (s: unknown) => (typeof s === 'string' ? s.trim() : '');

const fold = (text: string) =>
  text.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().replace(/[-_]+/g, ' ');

const record = (v: unknown) => !!v && typeof v === 'object' && !Array.isArray(v);

type Details = {
  kind?: string;
  plugin_api?: number;
  remote_definition?: unknown;
  device_definition?: { display_name?: string };
  author?: string;
};
type Entry = Details & {
  id: string;
  name?: string;
  description?: string;
  version?: string;
  manifest?: Details;
};
export function pluginInfo(p: Entry) {
  const manifest = p.manifest || {};
  const declared = p.kind ?? manifest.kind;
  const device = p.device_definition ?? manifest.device_definition;
  const input = p.remote_definition ?? manifest.remote_definition;
  const contradicts =
    (p.kind != null && manifest.kind != null && p.kind !== manifest.kind) ||
    (declared != null && !['device', 'remote'].includes(declared)) ||
    [p.plugin_api, manifest.plugin_api].some((n) => n !== undefined && n !== 1);
  // Older Hubs may give only the definition. Never guess a type from the ID.
  const isDevice = declared === 'device' || record(device);
  const isRemote = declared === 'remote' || record(input);
  const kind = contradicts || !!isDevice === !!isRemote ? '' : isRemote ? 'remote' : 'device';
  const title = clean(p.name) || clean(p.id);
  const search = fold(
    [title, p.id, p.description, p.author ?? manifest.author, device?.display_name, p.version]
      .map(clean)
      .join(' '),
  );
  return { title, kind, search, art: artwork.get(p.id) || 'package' };
}

export function matchesPlugin(p: Entry, kind: string, search: string) {
  const info = pluginInfo(p);
  return (
    (!kind || info.kind === kind) &&
    fold(search)
      .trim()
      .split(/\s+/)
      .every((word) => info.search.includes(word))
  );
}
