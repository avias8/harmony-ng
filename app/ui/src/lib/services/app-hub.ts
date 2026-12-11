import { HubHttpClient, type HubFetch } from './http';
import { getHub, type HubStore } from './hub.svelte';
import type { HubWebSocket } from './wsTypes';

let hostFetch: HubFetch = (input, init) => globalThis.fetch(input, init);

/**
 * The app's one Hub HTTP client. The future sign-in sets its token (`setToken`), the Hubs page
 * its base URL (`setBaseUrl`), and the Hub store reads both from it, so a login reaches the live
 * connection. Empty base URL: the Hub that serves the page.
 */
export const appHubHttp = new HubHttpClient({ fetch: (input, init) => hostFetch(input, init) });

/** What a host app (the Tauri shell) supplies instead of the browser's `fetch` and `WebSocket`. */
export interface AppHubHost {
  fetch?: HubFetch;
  socketFactory?: (url: string) => HubWebSocket;
}

/**
 * Configures the Hub store singleton with {@link appHubHttp}. Call once from `main.ts`, before the
 * shell mounts; the shell and the screens then use `getHub()` without options.
 */
export function configureAppHub(host: AppHubHost = {}): HubStore {
  if (host.fetch) hostFetch = host.fetch;
  return getHub({ http: appHubHttp, socketFactory: host.socketFactory });
}
