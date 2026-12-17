// Legacy web UI, device setup page, Bluetooth pairing (PR #297 review, pass 2, finding 2):
// - the pairing poll follows pairing mode (bt-status host.pairing), which lasts up to 360 s (390 s
//   with a held PIN request): a PIN host's second request still gets its box; a failed status
//   read is no end; the poll stops a few ticks after pairing mode ends
// - the PIN entry: spaces are dropped, anything else that is not 1 to 16 digits asks again with
//   the invalid-entry text, and only a dismissed entry cancels the held request
// - (#297 follow-up, iranl's note 4) the entry is a box on the page, not window.prompt: a prompt
//   blocked the page, so the poll stopped while it was open (and the Android webview froze); the
//   box leaves the poll running and goes away, without a cancel, when the request ends
// - (pass 2, smaller point) only a host that was not known when pairing started is linked to the
//   device: a host paired earlier that reconnects during pairing mode is not
// - after a refused entered code (bt-status pin.reason "wrong_pin") both UIs say so (bt_pin_wrong),
//   not "did not accept PIN 0000" (bt_pin_required), which stays for the 0000 case
// - (pass 2, smaller point) the PS3 preset group of the device editor says it needs a host paired
//   as PlayStation 3 (hub_btstack drops PS3 codes for any other host)
// setInterval is the test's own: each 2 s tick is run by hand. window.prompt only counts calls.
// Runs in Node with a stand-in DOM: no browser, no Hub.
import assert from 'node:assert/strict';
import { installFakeDom, makeChecker, tick, allowJsonImports } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
globalThis.location.hash = '';
const PS3 = '00:11:22:33:44:03';
const NONE = { state: 'none', addr: '', name: '' };
const status = (pairing, pin = NONE, hosts = []) => ({
  pid: 42, backend: 'btstack', state: 'running',
  host: { addr: '', name: '', connected: false, pairing },
  hosts, pin, remote: { addr: '00:00:00:00:00:00', connected: false },
});
let current = status(false);
let statusFails = false;
let posts = [];
globalThis.fetch = async (url, opts) => {
  const path = new URL(String(url), 'http://192.168.1.20/').pathname;
  if (opts && opts.method === 'POST') {
    posts.push(path + ' ' + opts.body);
    return new Response(JSON.stringify({ ok: true, cancelled: false }), { status: 200, headers: { 'Content-Type': 'application/json' } });
  }
  if (path === '/api/bt-status' && statusFails) throw new TypeError('Failed to fetch');
  const reply = path === '/api/bt-status' ? current
    : path === '/api/inventory' ? { devices: [{ id: '7', name: 'PlayStation', type: 'BT' }], activities: [] } : {};
  return new Response(JSON.stringify(reply), { status: 200, headers: { 'Content-Type': 'application/json' } });
};
const intervals = [];
globalThis.setInterval = (fn) => { intervals.push({ fn, on: true }); return intervals.length; };
globalThis.clearInterval = (id) => { if (intervals[id - 1]) intervals[id - 1].on = false; };
let prompts = [];
globalThis.prompt = (text) => { prompts.push(text); return null; };
globalThis.alert = () => {};

for (const [id, tag] of [['btnCurDevBtStartPair', 'button'], ['btnCurDevBtCancelPair', 'button'], ['curDevBtPairHelp', 'div'],
  ['curDevBtPairStatusMsg', 'div'], ['curDevBtPairProfile', 'select']]) {
  const e = document.createElement(tag); e.id = id; body.appendChild(e);
}
const quiet = [console.error, console.warn];
console.error = console.warn = () => {};
const startBtn = document.getElementById('btnCurDevBtStartPair');
[console.error, console.warn] = quiet;
// one 2 s tick of the poll with the given status; false once the poll has stopped
const pollTick = async (st) => {
  if (st) current = st;
  const iv = intervals[intervals.length - 1];
  if (!iv || !iv.on) return false;
  await iv.fn();
  await tick(5);
  return iv.on;
};
const pins = () => posts.filter(p => p.startsWith('/api/bt-pairing-pin'));
const links = () => posts.filter(p => p.startsWith('/api/bt-link-device'));
const held = status(true, { state: 'waiting', addr: PS3, name: '' }, [{ addr: PS3, name: 'Host ' + PS3, connected: true, paired: false }]);

const fill = (text, name) => text.replace('{name}', name);
const wrong = (reason) => ({ state: 'required', addr: PS3, name: '', reason });
// the PIN box of the device setup page
const box = () => document.getElementById('btPinDialog');
const boxOpen = () => !!box() && box().style.display !== 'none';
const typeCode = async (code, how = 'click') => {
  const input = document.getElementById('btPinDialogInput');
  input.value = code;
  if (how === 'enter') await input.fire('keydown', { key: 'Enter' });
  else await document.getElementById('btPinDialogSend').fire('click');
  await tick(5);
};

const t = makeChecker('Legacy web UI: device setup page, Bluetooth pairing poll and PIN box');

const SHIELD = { addr: '00:11:22:33:44:02', name: 'Shield', connected: false, paired: true };
const NEW = { addr: '00:11:22:33:44:05', name: 'Living TV', connected: false, paired: true };

await t.check('new UI, Bluetooth hosts view: the PIN card says which code was refused', async () => {
  const { api } = await import('../frontend/src/api/index.js');
  const enNew = (await import('../frontend/src/i18n/en.js')).default;
  const textOf = async (pin) => {
    api.getBtStatus = async () => ({ state: 'ready', hosts: [], host: { pairing: true }, pin });
    const { createView } = await import('../frontend/src/views/setup/bt-hosts.js');
    const view = createView();
    for (let i = 0; i < 10; i++) await tick(1);
    return view.textContent;
  };
  const w = await textOf(wrong('wrong_pin'));
  assert.ok(w.includes(fill(enNew.bt_pin_wrong, PS3)) && !w.includes('0000'), w.slice(0, 200));
  const d = await textOf(wrong('default_refused'));
  assert.ok(d.includes(fill(enNew.bt_pin_required, PS3)), d.slice(0, 200));
});

t.finish();
