// The web UI features that posted to routes the Hub never had now work with routes it has:
// legacy Bluetooth macro script (bt-key / bt-text per step), legacy IR Lab import
// (/api/commands-batch), new UI IR Lab batch run (one send per command) and new UI Harmony DB
// search (archive read in the browser, import with /api/commands-batch).
// Runs in Node with a stand-in DOM and a stubbed fetch: no browser, no Hub, no Internet.
import assert from 'node:assert/strict';
import { installFakeDom, allowJsonImports, makeChecker, tick, buttonByText } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();

const ARCHIVE = {
  'devices/Acme/index.json': [{ m: 'TV-100', f: 'TV-100.json' }, { m: 'Radio-7', f: 'Radio-7.json' }],
  'devices/Acme/TV-100.json': { manufacturer: 'Acme', model: 'TV-100', deviceType: 1, codeset: '/codesets/acme1.json' },
  'codesets/acme1.json': { commands: [{ name: 'PowerOn', pronto: '0000 006D 0001 0000 0010 0020' }, { name: 'NoCode' }] },
};
let calls = [];
globalThis.fetch = async (url, opts = {}) => {
  const u = String(url);
  calls.push({ url: u, method: opts.method || 'GET', body: opts.body });
  const archive = Object.keys(ARCHIVE).find(k => u.endsWith(k));
  if (archive) return new Response(JSON.stringify(ARCHIVE[archive]));
  if (/^https?:\/\/(?!192\.168\.)/.test(u)) return new Response('{}', { status: 404 });
  return new Response(JSON.stringify({ ok: true }));
};
const hubCalls = () => calls.filter(c => !/^https?:\/\/(?!192\.168\.)/.test(c.url)).map(c => ({ ...c, path: c.url.replace(/^https?:\/\/[^/]+/, '') }));

const t = makeChecker('Web UI features without a Hub route');

// ── New UI: IR Lab batch run ──
const { store } = await import('../frontend/src/store.js');
store.set('devices', [{ id: '3', name: 'TV', type: 'IR', controlPort: 7 }]);
const { createView: createIrLab } = await import('../frontend/src/views/setup/ir-lab.js');

await t.check('new UI IR Lab sends each command in turn', async () => {
  const view = createIrLab();
  body.appendChild(view);
  view.querySelector('textarea').value = 'PowerOn\n\nInputHdmi1\n';
  view.querySelector('input').value = '0';
  calls = [];
  await buttonByText(view, '▶ Run Batch Send').fire('click');
  const sends = hubCalls().filter(c => c.path === '/api/ir-send').map(c => JSON.parse(c.body));
  assert.deepEqual(sends.map(s => [s.deviceId, s.command]), [['3', 'PowerOn'], ['3', 'InputHdmi1']]);
  view.remove();
});

await t.check('new UI IR Lab abort stops the run', async () => {
  const view = createIrLab();
  body.appendChild(view);
  view.querySelector('textarea').value = 'A\nB\nC';
  view.querySelector('input').value = '50';
  calls = [];
  const running = buttonByText(view, '▶ Run Batch Send').fire('click');
  await tick(10);
  await buttonByText(view, '⏹ Abort Run').fire('click');
  await running;
  assert.equal(hubCalls().filter(c => c.path === '/api/ir-send').length, 1);
  view.remove();
});

await t.check('new UI IR Lab can run again after a send fails in an odd way', async () => {
  const { api } = await import('../frontend/src/api/index.js');
  const send = api.sendCommand;
  const view = createIrLab();
  body.appendChild(view);
  view.querySelector('textarea').value = 'A';
  view.querySelector('input').value = '0';
  api.sendCommand = () => Promise.reject(undefined); // not an Error: no .message
  try {
    await buttonByText(view, '▶ Run Batch Send').fire('click').catch(() => {});
  } finally {
    api.sendCommand = send;
  }
  calls = [];
  await buttonByText(view, '▶ Run Batch Send').fire('click');
  assert.equal(hubCalls().filter(c => c.path === '/api/ir-send').length, 1, 'the next run was refused');
  view.remove();
});

// ── New UI: Harmony DB search ──
const { createView: createSearch } = await import('../frontend/src/views/setup/harmony-search.js');

await t.check('new UI Harmony DB search imports the codes into a device', async () => {
  const view = createSearch();
  body.appendChild(view);
  view.querySelector('#search-mfg-input').value = 'Acme';
  view.querySelector('#search-model-input').value = 'tv';
  calls = [];
  await buttonByText(view, '🔍 Search Harmony Database').fire('click');
  assert.ok(!hubCalls().some(c => c.path.startsWith('/api/harmony')), 'still asks the Hub to search');
  const load = buttonByText(view, 'Load Codes');
  assert.ok(load, `no result row (${view.querySelector('#search-results-mount').textContent})`);
  await load.fire('click');
  await buttonByText(view, 'Import').fire('click');
  const post = hubCalls().find(c => c.path === '/api/commands-batch');
  assert.ok(post, `no import (${hubCalls().map(c => c.path).join(', ')})`);
  const sent = JSON.parse(post.body);
  assert.equal(sent.deviceId, '3');
  assert.deepEqual(sent.commands, [{ name: 'PowerOn', raw: '0000 006D 0001 0000 0010 0020', repeats: 3 }]);
  view.remove();
});

t.finish();
