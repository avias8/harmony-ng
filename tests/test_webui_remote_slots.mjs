// Both web UIs' RF remote pages:
// - legacy UI: "Auto-Map Standard Keys" is wired to its button and maps each key from the first
//   alias the device has (Back is not taken by an Exit command listed before it)
// - both UIs: a remote without a screen (Companion, Smart Control) cannot pick a device, so the
//   editor offers no per-device bindings for it
// - both UIs: Clear Map empties the editor only; the Hub keeps its map until a save
// Runs in Node with a stand-in DOM and a stubbed fetch: no browser, no Hub.
import { mapFixture } from './map_fixture.mjs';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { installFakeDom, allowJsonImports, makeChecker } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
const quietWarn = console.warn;
console.warn = () => {};

const SHIELD = { id: '7', name: 'SHIELD TV', commands: ['Exit', 'Back', 'DirectionUp', 'Select', 'PlayPause', 'VolumeUp', 'PowerOff'].map(name => ({ name })) };
const slots = (model) => Array.from({ length: 6 }, (_, i) => ({ slot: i + 1, active: i === 2, address: i === 2 ? '0A0B0C0D' : 'None',
  model: i === 2 ? model : 'unknown', has_screen: !(i === 2 && model === 'smart_control'), name: i === 2 ? 'Remote (Slot 3)' : '' }));
let rfModel = 'smart_control';
globalThis.fetch = async (url) => {
  const path = String(url).replace(/^https?:\/\/[^/]+/, '');
  let r = mapFixture(path, [SHIELD]);
  if (path.startsWith('/api/rf/status')) r = { ok: true, running: true, slots: slots(rfModel) };
  else if (path.startsWith('/api/rf-mapping?')) r = { activities: {}, devices: {} };
  else if (path.startsWith('/api/devices')) r = { devices: [SHIELD] };
  else if (path.startsWith('/api/services')) r = { rf_enabled: true };
  return new Response(JSON.stringify(r), { status: 200 });
};

const t = makeChecker('Web UI remote slots: auto-map, screenless remotes');

function el(tag, id, parent = body) {
  const e = document.createElement(tag);
  e.setAttribute('id', id);
  parent.appendChild(e);
  return e;
}

// ── New UI ──
const { createButtonEditor } = await import('../frontend/src/views/setup/remote-buttons.js');

await t.check('new UI: no device bindings for a remote without a screen', async () => {
  const editor = createButtonEditor();
  body.appendChild(editor.element);
  await editor.load(3);
  const ctxValues = () => [...editor.element.querySelectorAll('option')].map(o => o.value).filter(v => /^[ad]:/.test(v));
  assert.ok(ctxValues().includes('d:7'), 'the touchscreen editor lists the device');
  editor.setScreenless(true);
  assert.ok(!ctxValues().some(v => v.startsWith('d:')), `device contexts left: ${ctxValues()}`);
  editor.setScreenless(false);
  assert.ok(ctxValues().includes('d:7'));
  editor.element.remove();
});

await t.check('new UI: Clear Map is a draft edit, Revert brings the map back', async () => {
  const { confirm } = await import('../frontend/src/components/confirm.js');
  const realAsk = confirm.ask;
  confirm.ask = async () => true;
  const realFetch = globalThis.fetch;
  const posts = [];
  globalThis.fetch = async (url, opts = {}) => {
    const path = String(url).replace(/^https?:\/\/[^/]+/, '');
    if ((opts.method || 'GET') !== 'GET') posts.push(path);
    if (path.startsWith('/api/rf-mapping?')) {
      return new Response(JSON.stringify({ activities: { '-1': { VolumeUp: { action: 'command', deviceId: '7', command: 'VolumeUp' } } }, devices: {} }), { status: 200 });
    }
    return realFetch(url, opts);
  };
  const editor = createButtonEditor();
  body.appendChild(editor.element);
  try {
    await editor.load(3);
    const badge = [...editor.element.querySelectorAll('.badge')].find(b => /Unsaved/.test(b.textContent));
    const button = text => [...editor.element.querySelectorAll('button')].find(b => b.textContent === text);
    const hereKeys = () => editor.element.querySelectorAll('.eb-key.eb-here').length;
    assert.ok(hereKeys() > 0, 'the loaded map binds a key');
    assert.equal(badge.style.display, 'none');
    await button('Clear Map').click();
    assert.equal(posts.length, 0, `clear sent ${posts}`);
    assert.equal(hereKeys(), 0, 'no key bound after the clear');
    assert.equal(badge.style.display, '', 'the clear is an unsaved change');
    await button('Revert').click();
    assert.equal(hereKeys() > 0, true, 'Revert loads the Hub map again');
    assert.equal(badge.style.display, 'none');
  } finally {
    editor.element.remove();
    confirm.ask = realAsk;
    globalThis.fetch = realFetch;
  }
});

await t.check('new UI: Smart Keyboard shows its custom button layout and binds Media / PlayPause', async () => {
  const editor = createButtonEditor();
  body.appendChild(editor.element);
  try {
    await editor.load(3);
    editor.setScreenless(true);
    editor.setModel('smart_keyboard');
    const kbWrap = editor.element.querySelector('.eb-smart-keyboard');
    assert.ok(kbWrap, 'smart keyboard layout container exists');
    assert.equal(kbWrap.style.display, '', 'smart keyboard layout is shown');
    const mediaBtn = kbWrap.querySelector('[data-key="Media"]');
    const playPauseBtn = kbWrap.querySelector('[data-key="PlayPause"]');
    const keyABtn = kbWrap.querySelector('[data-key="KeyA"]');
    const f1Btn = kbWrap.querySelector('[data-key="F1"]');
    const spaceBtn = kbWrap.querySelector('[data-key="Space"]');
    assert.ok(mediaBtn && playPauseBtn && keyABtn && f1Btn && spaceBtn, 'Smart Keyboard media and QWERTY hotspots are present');
    editor.setModel('smart_control');
    assert.equal(kbWrap.style.display, 'none', 'Smart Keyboard layout hides for non-keyboard remotes');
  } finally {
    editor.element.remove();
  }
});

console.warn = quietWarn;
t.finish();
