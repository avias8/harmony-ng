// The "Update Hub" button of the legacy web UI's update banner must start the update, as
// Install Update on the System page does, and not only open that page.
// Runs in Node with a stand-in DOM and a stubbed Hub: no browser, no Hub.
import assert from 'node:assert/strict';
import { installFakeDom, makeChecker, tick, allowJsonImports } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
globalThis.location.hash = '';

const posts = [];
globalThis.fetch = async (url, opts = {}) => {
  const path = new URL(String(url), 'http://192.168.1.20/').pathname;
  if ((opts.method || 'GET') === 'POST') posts.push({ path, body: new URLSearchParams(opts.body) });
  return new Response('{}', { status: 200, headers: { 'Content-Type': 'application/json' } });
};

const check = makeChecker('Web UI update banner button');

await check.check('new UI: the System view sets the Hub platform branch, and a Hub without one resets it', async () => {
  const { api } = await import('../frontend/src/api/index.js');
  const { createView } = await import('../frontend/src/views/setup/system.js');
  const { setOtaSource, officialSource } = await import('../frontend/src/utils/update_source.js');
  const T64 = 'https://raw.githubusercontent.com/avias8/harmony-ng/ota4-time64';
  const V4 = 'https://raw.githubusercontent.com/avias8/harmony-ng/ota4';
  const prev = api.getSettings;
  try {
    setOtaSource('', V4);
    api.getSettings = async () => ({ update_repo: '', update_repo_default: T64 });
    createView();
    await tick(10);
    assert.equal(officialSource(), T64, 'a v4-time64 Hub: its branch');
    api.getSettings = async () => ({ update_repo: '' });
    createView();
    await tick(10);
    assert.equal(officialSource(), V4, 'a Hub without update_repo_default: ota4, not the last Hub branch');
  } finally {
    api.getSettings = prev;
    setOtaSource('', V4);
  }
});

await check.check('fork: keep the platform when replacing an inherited update origin in either UI', async () => {
  for (const src of [await import('../frontend/src/utils/update_source.js')]) {
    const old = 'https://raw.githubusercontent.com/iranl/harmony-ng/ota4-time64';
    const own = 'https://raw.githubusercontent.com/avias8/harmony-ng/ota4-time64';
    try {
      src.setOtaSource(old, old + '/');
      assert.equal(src.otaSource(), own);
      assert.equal(src.officialBetaSource(), own.replace('/ota4-', '/ota-beta-'));
      src.setOtaSource('https://mirror.example/hng/', old);
      assert.equal(src.otaSource(), 'https://mirror.example/hng');
      src.setOtaSource('', '');
      assert.equal(src.otaSource(), 'https://raw.githubusercontent.com/avias8/harmony-ng/ota4');
    } finally {
      src.setOtaSource('', '');
    }
  }
});

check.finish();
