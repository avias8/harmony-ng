import { mount } from 'svelte';
import './lib/design/tokens.css';
import { initTheme } from './lib/design/theme.svelte';
import { initLocale } from './lib/i18n/index.svelte';
import { appHubHttp, configureAppHub } from './lib/services/app-hub';
import { isTauriShell, loadShellTransport, savedHubOrigin } from './lib/platform/shell';
import App from './App.svelte';

initTheme();

// Inside the Tauri shell the Hub is not the page's origin: the API goes through the shell's
// plugins, to the Hub chosen on the connect screen.
// Constant in each build: the Hub's build drops the shell code and the Tauri plugins entirely.
const shellBuild = import.meta.env.VITE_HNG_SHELL === '1';
const shell = shellBuild && isTauriShell() ? await loadShellTransport() : null;
const hubOrigin = shell ? (savedHubOrigin() ?? (await shell.hubOverride())) : null;
if (hubOrigin) appHubHttp.setBaseUrl(hubOrigin);

// Before the shell mounts: its getHub() must find the store built on the app's HTTP client.
if (!shell || hubOrigin) configureAppHub(shell ?? {});

try {
  await initLocale();
} catch {
  // The English catalogue is bundled, so the first paint stays in English.
}

const target = document.getElementById('app')!;
let app;
if (shell && !hubOrigin) {
  const { default: ConnectHub } = await import('./lib/platform/ConnectHub.svelte');
  app = mount(ConnectHub, { target, props: { transport: shell } });
} else {
  app = mount(App, { target });
}

export default app;
