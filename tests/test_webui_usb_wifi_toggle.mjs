// The "Wi-Fi setup over USB" switch in both web UIs (USB_WIFI_SETUP in ethernet.conf).
// The save route rewrites the whole Ethernet file, so the switch must never reset the Ethernet
// settings, and it must not turn the USB setup back on when the stored value could not be read.
// Also the stored fallback Wi-Fi networks on the same page (listed, Forget asks, then sends).
// Runs in Node with a stand-in DOM and a stubbed Hub: no browser, no Hub.
import assert from 'node:assert/strict';
import { installFakeDom, makeChecker, tick, allowJsonImports } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
globalThis.location.hash = '';

let statusReply = null;          // what GET /api/network-status answers (null = 500)
const posts = [];                // bodies of the saves
let saveStatus = 200;
let postThrows = false;           // a POST that gets no reply at all (the Hub moved away)
globalThis.fetch = async (url, opts = {}) => {
  const path = new URL(String(url), 'http://192.168.1.20/').pathname;
  if ((opts.method || 'GET') === 'POST' && postThrows) throw new TypeError('Failed to fetch');
  if ((opts.method || 'GET') === 'POST') {
    posts.push({ path, body: new URLSearchParams(opts.body), raw: opts.body });
    return new Response(JSON.stringify(saveStatus === 200 ? { ok: true } : { error: 'refused' }),
      { status: saveStatus, headers: { 'Content-Type': 'application/json' } });
  }
  if (path === '/api/network-status' && statusReply) {
    return new Response(JSON.stringify(statusReply), { status: 200, headers: { 'Content-Type': 'application/json' } });
  }
  return new Response('{}', { status: path === '/api/network-status' ? 500 : 404, headers: { 'Content-Type': 'application/json' } });
};

const STORED = {
  ip: '192.168.1.20', mode: 'wifi',
  config: {
    eth_enabled: true, eth_fallback_wifi: true, eth_mode: 'static', eth_ip: '192.168.1.20',
    eth_netmask: '255.255.255.0', eth_gateway: '192.168.1.1', eth_dns: '1.1.1.1', usb_wifi_setup: true,
  },
};

const check = makeChecker('Web UI switch for Wi-Fi setup over USB');
const realError = console.error, realWarn = console.warn;
const quiet = () => { console.error = console.warn = () => {}; };
const loud = () => { console.error = realError; console.warn = realWarn; };

// ---- new web UI (frontend/)
const { createView } = await import('../frontend/src/views/setup/network.js');

async function drawNew() {
  quiet();
  const view = createView();
  body.appendChild(view);
  await tick(20);
  loud();
  const toggle = [...view.walk()].find(n => n.id === 'usb-wifi-setup-toggle');
  return { view, toggle };
}

async function flip(toggle, on) {
  toggle.checked = on;
  quiet();
  await toggle.fire('change');
  await tick(20);
  loud();
}

await check.check('new UI: switch disabled when the stored value cannot be read', async () => {
  statusReply = null;
  const { toggle } = await drawNew();
  assert.ok(toggle, 'switch drawn');
  assert.equal(toggle.disabled, true);
});

await check.check('new UI: switch shows the stored value and turning it off keeps the Ethernet settings', async () => {
  statusReply = STORED;
  posts.length = 0;
  const { toggle } = await drawNew();
  assert.equal(toggle.disabled, false);
  assert.equal(toggle.checked, true);
  await flip(toggle, false);
  assert.equal(posts.length, 1, 'one save');
  const b = posts[0].body;
  assert.equal(b.get('usb_wifi_setup'), '0');
  assert.equal(b.get('apply'), 'save');
  assert.equal(b.get('eth_mode'), 'static');
  assert.equal(b.get('eth_ip'), '192.168.1.20');
  assert.equal(b.get('eth_gateway'), '192.168.1.1');
  assert.equal(b.get('eth_dns'), '1.1.1.1');
  assert.equal(b.get('eth_enabled'), '1');
  assert.equal(b.get('eth_fallback_wifi'), '1');
});

await check.check('new UI: a refused save puts the switch back', async () => {
  statusReply = STORED;
  posts.length = 0;
  saveStatus = 400;
  const { toggle } = await drawNew();
  await flip(toggle, false);
  saveStatus = 200;
  assert.equal(posts.length, 1);
  assert.equal(toggle.checked, true, 'back on after the refusal');
  assert.equal(toggle.disabled, false);
});

function legacyForm(loaded, checked) {
  for (const n of [...body.walk()]) if (n.id && /^(eth|usbWifi)/.test(n.id) && n.parentNode) n.parentNode.removeChild(n);
  const add = (tag, id, props) => { const el = document.createElement(tag); el.id = id; Object.assign(el, props); body.appendChild(el); return el; };
  add('select', 'ethModeSelect', { value: 'dhcp' });
  for (const id of ['ethIp', 'ethNetmask', 'ethGateway', 'ethDns']) add('input', id, { value: '' });
  add('span', 'ethSaveStatus', {});
  const toggle = add('input', 'usbWifiSetupToggle', { type: 'checkbox', checked });
  if (loaded) toggle.dataset.loaded = '1';
  const adapter = add('input', 'usbWifiAdapterToggle', { type: 'checkbox', checked: !checked });
  if (loaded) adapter.dataset.loaded = '1';
  return toggle;
}

// ---- the fallback networks kept after the Hub's own one (POST /api/wifi-forget)
await check.check('new UI: fallback networks listed, Forget asks and sends the SSID', async () => {
  statusReply = { ...STORED, wifi_fallbacks: ['OldNet'] };
  posts.length = 0;
  const { view } = await drawNew();
  assert.ok(view.textContent.includes('OldNet'), 'the fallback is listed');
  const btn = [...view.walk()].find(n => n.tagName === 'button' && n.textContent.trim() === 'Forget');
  assert.ok(btn, 'Forget button');
  quiet();
  const pending = btn.fire('click');
  await tick(20);
  const ok = [...body.walk()].find(n => n.tagName === 'button' && n._classes().has('btn-danger') && n.textContent.trim() === 'Forget');
  assert.ok(ok, 'asked first');
  assert.equal(posts.length, 0, 'nothing sent before the answer');
  await ok.fire('click');
  await pending;
  await tick(20);
  loud();
  const sent = posts.find(p => p.path === '/api/wifi-forget');
  assert.ok(sent, 'forget sent');
  assert.equal(JSON.parse(sent.raw).ssid, 'OldNet');
});

await check.check('new UI: no fallback, no list', async () => {
  statusReply = { ...STORED, wifi_fallbacks: [] };
  const { view } = await drawNew();
  assert.equal([...view.walk()].some(n => n.tagName === 'button' && n.textContent.trim() === 'Forget'), false);
});

// ---- a Wi-Fi switch without a reply is not a failure; a 401 (session ended) is not "no reply"
async function newUiSaveWifi() {
  statusReply = STORED;
  const { view } = await drawNew();
  [...view.walk()].find(n => n.id === 'wifi-ssid-input').value = 'Other';
  [...view.walk()].find(n => n.id === 'wifi-pass-input').value = 'secret123';
  const toasts = document.getElementById('toast-container');
  if (toasts) toasts.textContent = '';
  quiet();
  await [...view.walk()].find(n => n.tagName === 'form').fire('submit');
  await tick(20);
  loud();
  return document.getElementById('toast-container')?.textContent || '';
}

await check.check('new UI: no reply to a Wi-Fi switch says "may have joined the new network"', async () => {
  postThrows = true;
  const text = await newUiSaveWifi();
  postThrows = false;
  assert.ok(text.includes('No answer from the Hub'), text);
});

await check.check('new UI: a 401 is shown as the error, not as "no answer"', async () => {
  saveStatus = 401;
  const text = await newUiSaveWifi();
  saveStatus = 200;
  assert.ok(!text.includes('No answer from the Hub'), text);
  assert.ok(text.includes('Authentication failed'), text);
});

// ---- the USB Wi-Fi adapter switch: only for a Hub that reports it (Linux 6.18 system)
const V4 = { ...STORED, wifi_usb_adapter: true, config: { ...STORED.config, usb_wifi_adapter: true } };

await check.check('new UI: adapter card hidden for a Hub without the switch, shown with its state', async () => {
  statusReply = STORED;
  let { view } = await drawNew();
  let card = [...view.walk()].find(n => n.id === 'usb-wifi-adapter-toggle').parentNode.parentNode;
  assert.equal(card.style.display, 'none', 'no switch reported: no card');
  statusReply = V4;
  ({ view } = await drawNew());
  card = [...view.walk()].find(n => n.id === 'usb-wifi-adapter-toggle').parentNode.parentNode;
  assert.equal(card.style.display, '', 'shown');
  assert.ok(card.textContent.includes('In use'), 'the adapter in use is reported');
});

check.finish();
