import type { PairSessionEvent } from '../../lib/services/types';

/** docs/API.md 10.13g: a session waiting for the code shown on an Apple TV. */
export const pairSessionEventFixture = {
  type: 'pair_session',
  seq: 92,
  ts: 1797005942,
  ok: true,
  stage: 'pin_required',
  plugin: 'apple-tv',
  plugin_name: 'Apple TV (network)',
  host: '192.168.1.50',
  port: 49153,
  pin_length: 4,
  message: 'Enter the 4-digit code shown on the Apple TV',
  started_by: 'web',
} satisfies PairSessionEvent;
