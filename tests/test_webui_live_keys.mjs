// Legacy web UI, RF remote page: a key pressed on the physical remote (the Hub's button event,
// docs/API.md 10.13) lights its hotspot and becomes the selected key, as on the Companion apps.
// Commands sent by clients (source "api") and keys of other slots light nothing.
// Runs in Node with a stand-in DOM: no browser, no Hub.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { installFakeDom, allowJsonImports, makeChecker, tick } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();

const t = makeChecker('Web UI live keys: physical presses on the RF remote page');
const { HarmonyAppRemotesScreen } = await import('../android-app/src/app/app_remotes_screen.js');

function hotspot(btn) {
  const b = document.createElement('button');
  b.setAttribute('class', 'remote-hotspot');
  b.setAttribute('data-btn', btn);
  body.appendChild(b);
  return b;
}
const mute = hotspot('VolumeMute');
const up = hotspot('VolumeUp');
const dialog = document.createElement('div');
dialog.setAttribute('class', 'modal-sheet-backdrop');
dialog.style.display = 'none';
body.appendChild(dialog);

const selected = [];
const app = Object.create(HarmonyAppRemotesScreen.prototype);
app.selectedRemoteSlot = 3;
app.selectRemoteButton = (id, open) => selected.push([id, open]);
const ev = (button, action, extra = {}) => ({ type: 'button', slot: 3, button, action, source: 'remote_rf', ...extra });

await t.check('the WebSocket handler passes button events to the remote page', () => {
  const src = readFileSync(new URL('../android-app/src/app/app_core.js', import.meta.url), 'utf8');
  assert.match(src, /data\.type === 'button'\) \{\s*this\.onRemoteButtonEvent\?\.\(data\)/);
});

await t.check('a client command and another slot light nothing', () => {
  app.onRemoteButtonEvent(ev('VolumeMute', 'press', { source: 'api' }));
  app.onRemoteButtonEvent(ev('VolumeMute', 'press', { slot: 2 }));
  assert.equal(mute.classList.contains('live-pressed'), false);
  assert.deepEqual(selected, []);
});

await t.check('a press lights the key (any case) and selects it without its dialog', () => {
  app.onRemoteButtonEvent(ev('volumemute', 'press'));
  assert.equal(mute.classList.contains('live-pressed'), true);
  assert.deepEqual(selected, [['VolumeMute', false]]);
});

await t.check('a newer key takes the light; the older release leaves it', async () => {
  app.onRemoteButtonEvent(ev('VolumeUp', 'press'));
  const upTimer = app._livePressTimer;
  assert.equal(mute.classList.contains('live-pressed'), false);
  assert.equal(up.classList.contains('live-pressed'), true);
  const cleared = [];
  const realClear = globalThis.clearTimeout;
  globalThis.clearTimeout = (id) => { cleared.push(id); realClear(id); };
  app.onRemoteButtonEvent(ev('VolumeMute', 'release'));
  globalThis.clearTimeout = realClear;
  assert.equal(cleared.includes(upTimer), false, "the older key's release cleared the lit key's timer");
  await tick(350);
  assert.equal(up.classList.contains('live-pressed'), true);
});

await t.check('the release darkens the key a moment later', async () => {
  app.onRemoteButtonEvent(ev('VolumeUp', 'release'));
  assert.equal(up.classList.contains('live-pressed'), true);
  await tick(350);
  assert.equal(up.classList.contains('live-pressed'), false);
});

await t.check('with a dialog open the key lights but the selection stays', () => {
  dialog.style.display = 'flex';
  selected.length = 0;
  app.onRemoteButtonEvent(ev('VolumeMute', 'press'));
  assert.equal(mute.classList.contains('live-pressed'), true);
  assert.deepEqual(selected, []);
  clearTimeout(app._livePressTimer);
});

t.finish();
