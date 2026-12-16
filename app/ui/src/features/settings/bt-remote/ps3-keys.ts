import type { BdRemote } from '../../../lib/services/types';
import type { B25Key } from './b25-keys';

/**
 * The keys of the PlayStation 3's BD Remote that the Homatics B25 does not have, named as the Hub
 * sends them (docs/API.md 6.2b) and labelled as printed on the remote (app/remotes design.rs).
 * The keys both remotes have (arrows, select, back, home, digits, colours) keep the B25's names, so
 * the B25's picture maps them for both.
 */
const KEYS: readonly [id: string, printed: string][] = [
  ['eject', '⏏'],
  ['clear', 'CLEAR'],
  ['time', 'TIME'],
  ['triangle', '△'],
  ['square', '□'],
  ['cross', '✕'],
  ['l1', 'L1'],
  ['l2', 'L2'],
  ['l3', 'L3'],
  ['r1', 'R1'],
  ['r2', 'R2'],
  ['r3', 'R3'],
  ['selectbutton', 'SELECT'],
  ['start', 'START'],
  ['topmenu', 'TOP MENU'],
  ['popupmenu', 'POP UP'],
  ['return', 'RETURN'],
  ['display', 'DISPLAY'],
  ['subtitle', 'SUBTITLE'],
  ['audio', 'AUDIO'],
  ['angle', 'ANGLE'],
  ['previoustrack', '|◀◀'],
  ['play', '▶'],
  ['nexttrack', '▶▶|'],
  ['rewind', '◀◀'],
  ['pause', 'II'],
  ['fastforward', '▶▶'],
  ['stepback', '◀|'],
  ['stop', '■'],
  ['stepforward', '|▶'],
];

/** The prefix of a key mapped for the PS3 remote alone, which the Hub reads before the shared key. */
export const PS3_SCOPE = 'ps3:';

/** As the B25's keys, so that its key sheet edits them; they have no place on its picture. */
export const PS3_KEYS: readonly B25Key[] = KEYS.map(([id, text]) => ({
  id,
  text,
  shape: 'rect',
  box: [0, 0, 0, 0],
}));

/**
 * The keys as the map names them: under `ps3:` on a Hub that maps the remote apart, as the desktop
 * mapper does, since such a Hub reads a `ps3:` binding first and an edit of the shared key would not
 * change what the remote does.
 */
export function ps3Keys(scoped: boolean): readonly B25Key[] {
  return scoped ? PS3_KEYS.map((key) => ({ ...key, id: PS3_SCOPE + key.id })) : PS3_KEYS;
}

/** The registered remote's address, '' when none is. */
export function bdAddress(remote: BdRemote | undefined): string {
  const addr = remote?.addr ?? '';
  return /^[0-9a-f]{2}(:[0-9a-f]{2}){5}$/i.test(addr) && !/^(00:){5}00$/.test(addr) ? addr : '';
}

/** How long a pairing waits: the Hub searches about 10 s, then registers what it found. */
export const SEARCH_MS = 11_000;
export const PAIR_LIMIT_MS = 20_000;
