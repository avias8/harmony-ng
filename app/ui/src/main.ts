import { mount } from 'svelte';
import './lib/design/tokens.css';
import { initTheme } from './lib/design/theme.svelte';
import { initLocale } from './lib/i18n/index.svelte';
import { appHubHttp, appSession, configureAppHub } from './lib/services/app-hub';
import { appTokenName } from './lib/services/auth';
import { takeSsoReturn } from './lib/services/session.svelte';
import { configureAuth } from './lib/services/auth.svelte';
import { isTauriShell, loadShellTransport, savedHubOrigin } from './lib/platform/shell';
import App from './App.svelte';

initTheme();

// Inside the Tauri shell the Hub is not the page's origin: the API goes through the shell's
// plugins, to the Hub chosen on the connect screen.
// Constant in each build: the Hub's build drops the shell code and the Tauri plugins entirely.
const shellBuild = import.meta.env.VITE_HNG_SHELL === '1';
const shell = shellBuild && isTauriShell() ? await loadShellTransport() : null;
let hubOrigin = shell ? (savedHubOrigin() ?? (await shell.hubOverride())) : null;
if (shell?.windows && hubOrigin) {
  try {
    hubOrigin = (await shell.windows.select(hubOrigin)).origin;
  } catch {
    shell.windows.notice =
      'Check the selected Hub and local network. You can choose another Hub or forget saved access offline.';
    hubOrigin = null;
  }
}
if (hubOrigin) appHubHttp.setBaseUrl(hubOrigin);

// The kept login goes on the HTTP client before the Hub store opens its first connection. The
// apps keep a personal access token per Hub in the keychain; the Hub's own page keeps its session.
if (shell && hubOrigin) {
  const device = await shell.deviceName().catch(() => '');
  await configureAuth({
    http: appHubHttp,
    store: shell.credentials,
    windows: shell.windows,
    pickPassword: shell.pickPassword,
    hubKey: hubOrigin,
    kind: 'token',
    tokenName: () => appTokenName(device),
  }).restore();
}

// Before the shell mounts: its getHub() must find the store built on the app's HTTP client.
if (!shell || hubOrigin) configureAppHub(shell ?? {});
// A single sign-on that came back to the Hub's own page: its fragment leaves the address before the
// router reads it, and its session is kept before start() reads the account.
const ssoReturn = shell ? null : takeSsoReturn();
if (ssoReturn) await appSession().finishSso(ssoReturn);
// Native sessions read the selected Hub's role without loading browser credentials.
if (!shell || hubOrigin) void appSession().start();

const target = document.getElementById('app')!;

/**
 * No language could be loaded, so this text is not in the language files. Reloading also helps a
 * page from before an update, which asks for files the Hub no longer has.
 */
function showLoadError(error: unknown): void {
  console.error(error);
  const message = document.createElement('p');
  message.role = 'alert';
  message.style.padding = 'var(--space-5)';
  message.textContent = 'The app could not be loaded. Reload the page.';
  target.replaceChildren(message);
}

/** The app, or the shell's connect screen while no Hub is chosen. */
async function start(): Promise<void> {
  if (shell && !hubOrigin) {
    const { default: ConnectHub } = await import('./lib/platform/ConnectHub.svelte');
    mount(ConnectHub, { target, props: { transport: shell } });
  } else {
    mount(App, { target });
  }
}

// Asked for once more on a failure: a single request may be lost on weak Wi-Fi. Firefox and older
// Chrome keep a failed import until the page is reloaded (whatwg/html#6768): they show the
// message at once.
await initLocale().catch(initLocale).then(start, showLoadError);
