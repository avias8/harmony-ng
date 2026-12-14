// Exercise the Android editor with its actual HTML and localized strings, without a Hub.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { installFakeDom, allowJsonImports, makeChecker } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
const { HarmonyAppRemotesScreen } = await import('../android-app/src/app/app_remotes_screen.js');
const { setLanguage, SUPPORTED_LANGUAGES } = await import('../android-app/src/i18n.js');
const checks = makeChecker('Android Companion smart-home keys');
const html = readFileSync(new URL('../android-app/index.html', import.meta.url), 'utf8');
const buttons = {};
for (const [, attrs] of html.matchAll(/<button\b([^>]*\bcomp-ha-row\b[^>]*)>/g)) {
  const b = document.createElement('button');
  for (const [, k, v] of attrs.matchAll(/([\w-]+)="([^"]*)"/g)) b.setAttribute(k, v);
  body.appendChild(b);
  buttons[b.getAttribute('data-btn')] = b;
}
function el(tag, id) {
  const node = document.createElement(tag);
  node.setAttribute('id', id);
  body.appendChild(node);
  return node;
}
const label = el('span', 'remoteSelectedBtnLabel');
const modal = el('div', 'remoteBtnModal');
const app = Object.create(HarmonyAppRemotesScreen.prototype);
const slot = { slot: 2, active: true, model: 'companion', name: 'My Smart den', has_screen: false, address: '01234567' };
app.client = {
  getRfStatus: async () => ({ slots: [slot] }),
  getServices: async () => ({ rf_enabled: true }),
  request: async () => ({}),
};
app.selectedRemoteSlot = slot.slot;
app.remoteContextMode = 'activity';
app.remoteSelectedActivityId = '5';
app.activitiesData = { activities: [{ id: '5', name: 'My movie' }] };
app.inventory = { devices: [] };
const saved = { activities: { '-1': {}, '5': {} }, devices: {}, layers: {} };
const raw = ['Ha1', 'Ha2', 'Ha3', 'Ha4'];
raw.forEach((id, i) => {
  saved.activities['-1'][id] = { type: 'command', action: 'device_cmd', command: 'Button' + (i + 1), label: 'My name ' + i };
});
app.loadRemoteMap = async () => { app.remoteMapData = structuredClone(saved); };
await app.loadRemoteView();

await checks.check('both columns and the centred dimmer, even with a custom name', () => {
  const positions = { Ha1:[14,9.6], Ha2:[14,13.2], Ha3:[64,9.6], Ha4:[64,13.2], RockerUp:[41,9.6], RockerDown:[41,13.2] };
  assert.equal(Object.keys(buttons).length, 6);
  for (const [id, [left, top]] of Object.entries(positions)) {
    const b = buttons[id];
    assert.equal(b.style.display, 'flex', id);
    const style = b.getAttribute('style');
    assert.equal(parseFloat(style.split('left:')[1]), left);
    assert.equal(parseFloat(style.split('top:')[1]), top);
  }
  assert.equal(slot.name, 'My Smart den');
});
const words = {
  nb: ['Lys', 'Stikkontakt'], nn: ['Lys', 'Stikkontakt'],
  en: ['Light', 'Plug'], fr: ['Lumière', 'Prise'], es: ['Luz', 'Enchufe'],
  de: ['Licht', 'Steckdose'], it: ['Luce', 'Presa'], nl: ['Licht', 'Stopcontact'],
};
for (const { code } of SUPPORTED_LANGUAGES) {
  await checks.check(code + ' labels and raw bindings on all four presses', async () => {
    await setLanguage(code);
    for (const [i, id] of raw.entries()) {
      const b = buttons[id];
      app.selectRemoteButton(b.getAttribute('data-btn'), true);
      const expected = words[code][i >> 1] + ' ' + (i % 2 + 1) + ' · ' + id.toUpperCase();
      assert.equal(label.textContent, expected);
      assert.equal(b.getAttribute('title'), expected);
      assert.equal(b.getAttribute('aria-label'), expected);
      assert.equal(app.remoteSelectedBtn, id);
      assert.equal(b.classList.contains('selected'), true);
      assert.equal(app.resolveActivityBinding('5', id).mapping.command, 'Button' + (i+1));
      assert.deepEqual(app.remoteMapData, saved);
    }
  });
}
await checks.check('changing only HA2 leaves HA3, defaults and custom names intact', () => {
  const type = el('select', 'remoteActionType');
  app.selectRemoteButton('Ha2', true);
  type.value = 'help';
  app.applyRemoteMapping();
  const expected = structuredClone(saved);
  expected.activities['5'].Ha2 = { type: 'help', action: 'help' };
  assert.deepEqual(app.remoteMapData, expected);
  assert.equal(modal.style.display, 'none');
});
await checks.check('Smart Control hides the pad and touchscreen IDs stay unchanged', async () => {
  slot.model = 'smart_control';
  await app.loadRemoteView();
  assert.equal(buttons.Ha2.style.display, 'none');
  slot.model = 'elite';
  slot.has_screen = true;
  await app.loadRemoteView();
  app.selectRemoteButton('Ha2');
  await setLanguage('en');
  assert.equal(label.textContent, 'Ha2');
  assert.match(html.split('id="companionRemoteShell"')[0], /data-btn="Ha2"\s+title="Socket 1 .*?data-i18n-title="btn_socket_1"/);
});
checks.finish();
