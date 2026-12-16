// The Test buttons of both web UIs send a Pronto code as a tap of the saved command sends it: the
// device's pressMinRepeats as the press's N in POST /api/ir-send (API.md 5.1), 0 included, and
// nothing when the device has none (the Hub then uses 3). The legacy buttons send on the device's
// controlPort, as the new UI's do (none: all ports).
// - new UI: sendDirectPronto()
// - legacy UI (also the Android app): sendDirectPronto(), the IR database's "Test pasted
//   Pronto" and the command editor's Test
// Runs in Node with a stand-in DOM and a stubbed fetch: no browser, no Hub.
import assert from 'node:assert/strict';
import { installFakeDom, allowJsonImports, makeChecker } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
const quietWarn = console.warn;
console.warn = () => {};

const calls = [];
globalThis.fetch = async (url, opts = {}) => {
  const path = String(url).replace(/^https?:\/\/[^/]+/, '');
  calls.push({ path, body: opts.body });
  return new Response(JSON.stringify({ ok: true }), { status: 200 });
};
globalThis.alert = () => {};

const PRONTO = '0000 006D 0000 0001 0010 0010';
const sent = () => {
  const req = calls.filter(c => c.path.startsWith('/api/ir-send')).pop();
  assert.ok(req, JSON.stringify(calls.map(c => c.path)));
  return JSON.parse(req.body);
};

const t = makeChecker('Web UI Test Blast: the device\'s pressMinRepeats');

const { api } = await import('../frontend/src/api/index.js');
for (const [given, want] of [[0, 0], [1, 1], [3, 3], [undefined, undefined], [null, undefined], ['', undefined]]) {
  await t.check(`new UI: pressMinRepeats ${JSON.stringify(given)} sends repeats ${want}`, async () => {
    calls.length = 0;
    await api.sendDirectPronto(PRONTO, 4, given);
    const b = sent();
    assert.equal(b.repeats, want, JSON.stringify(b));
    assert.equal(b.port, 4);
  });
}

function input(id, value) {
  const el = document.createElement('input');
  el.setAttribute('id', id);
  el.value = value;
  body.appendChild(el);
  return el;
}

const INVENTORY = { devices: [{ id: '5', name: 'Sky', type: 'IR', pressMinRepeats: 0, controlPort: 2, commands: [] },
                              { id: '6', name: 'TV', type: 'IR', commands: [] }] };

console.warn = quietWarn;
t.finish();
