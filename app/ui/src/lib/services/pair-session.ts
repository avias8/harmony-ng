import type { HubHttpClient } from './http';
import type { PairSession } from './types';

/**
 * The Hub's network device pairing session (docs/API.md 3.11, `pair_session.c`): one session at a
 * time, shared by the web UIs, the apps and the remotes. Each step answers at once with the state;
 * the work goes on and each change is pushed (`pair_session`, 10.13g).
 */
export type PairSessionHttp = Pick<HubHttpClient, 'get' | 'post'>;

export type PairAction = 'discover' | 'start' | 'pin' | 'finish' | 'cancel';

/** A step can wait on the network: discovery alone takes about 4.5 s. */
const STEP_TIMEOUT_MS = 20_000;

/** The session's state now. 404: a Hub without the session. */
export function getPairSession(http: PairSessionHttp): Promise<PairSession> {
  return http.get<PairSession>('/api/pair-session');
}

/** One step, sent as the new app (`client` `app`). 409: another client's session, or a stage that does not fit. */
export function pairSessionStep(
  http: PairSessionHttp,
  action: PairAction,
  body: Record<string, unknown> = {},
): Promise<PairSession> {
  return http.post<PairSession>(
    '/api/pair-session',
    { action, client: 'app', ...body },
    { timeoutMs: STEP_TIMEOUT_MS },
  );
}
