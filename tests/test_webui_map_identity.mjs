// Exercise the two production HTTP clients with a fictional, same-name replacement Hub.
import assert from 'node:assert/strict';
import { allowJsonImports, installFakeDom } from './webui_fake_dom.mjs';
import { mapFixture } from './map_fixture.mjs';
installFakeDom();
await allowJsonImports();
const { HarmonyClient: Legacy } = await import('../android-app/src/api.js');
const { HarmonyClient: Modular } = await import('../frontend/src/api/index.js');

let cases = 0;
for (const Client of [Legacy, Modular]) {
  for (const rf of [true, false]) {
    for (const fault of ['none', 'switch', 'role', 'handset', 'map', 'plugins', 'inventory',
      'activities', 'number', 'string', 'lost', 'partial', 'after']) {
      const api = new Client();
      let saving = false;
      let writes = 0;
      let map = { activities: rf ? {} : { '-1': { 'ps3:red': { command: 'Button1' } } } };
      const calls = [];
      globalThis.fetch = async (url, options) => {
        const path = new URL(url, 'http://fixture').pathname;
        calls.push(path);
        const post = options.method === 'POST';
        const fail = reason => saving && fault === reason;
        let value = mapFixture(path);
        if (post) {
          assert.equal(path, rf ? '/api/rf-mapping-save' : '/api/remote-mapping-save');
          assert.equal(calls.at(-2), '/api/status');
          writes++;
          map = JSON.parse(options.body);
          if (fail('lost')) throw new Error('lost reply');
          if (fail('number')) value.ok = 1;
          if (fail('string')) value.ok = 'true';
        } else if (path === '/api/status') {
          if (fail('switch') || (writes && fail('after'))) value.hub_id = 'other';
          if (fail('role')) value.role = 'user';
        } else if (path === '/api/bt-status') {
          value.remote = { addr: fail('handset') ? '02:00:00:00:00:02' : '02:00:00:00:00:01' };
        } else if (path === '/api/rf/status' && fail('handset')) value.slots[0].remote_id = 'different';
        else if (path === '/api/plugins' && fail('plugins')) value.plugins.push({ id: 'player' });
        else if (path === '/api/inventory' && fail('inventory')) value.devices.push({ id: '7' });
        else if (path === '/api/activities' && fail('activities')) value.activities.push({ id: '4' });
        else if (path.endsWith('-mapping')) {
          value = fail('map') || (writes && fail('partial')) ? { activities: {}, extra: 1 } : map;
        }
        return new Response(JSON.stringify(value));
      };
      if (rf) await api.getRFMapping(1);
      else await api.getRemoteMappings();
      const edit = { activities: { '-1': { play: { command: 'Play' } } } };
      const save = () => rf ? api.saveRFMapping(edit, 1) : api.saveRemoteMappings(edit);
      saving = true;
      if (fault === 'none') {
        await save();
        assert.equal(writes, 1);
        assert.equal(calls.at(-1), '/api/status');
        if (!rf) assert.equal(map.activities['-1']['ps3:red'].command, 'Button1');
      } else {
        await assert.rejects(save);
        await assert.rejects(save);
        assert.equal(writes, ['number', 'string', 'lost', 'partial', 'after'].includes(fault) ? 1 : 0, fault);
      }
      cases++;
    }
  }
  for (const fault of ['none', 'switch', 'partial']) {
    const api = new Client();
    let saved = false, copying = false;
    const source = { activities: { '1': { Tap: 'ignore', Play: 'keep' } }, devices: { '2': {} } };
    globalThis.fetch = async (url, options) => {
      const { pathname: path, searchParams } = new URL(url, 'http://fixture');
      let value = mapFixture(path);
      if (options.method === 'POST') {
        assert.equal(path, '/api/rf-mapping-copy');
        assert.equal(saved, false);
        saved = true;
        value = { ok: true, from: 2, to: 1, copiedMappings: true, sanitizedForScreenless: true };
      } else if (path === '/api/status' && copying && fault === 'switch') {
        value.hub_id = 'second';
      } else if (path === '/api/rf-mapping') {
        value = searchParams.get('slot') === '2' ? source :
          saved && fault !== 'partial' ? { activities: { '1': { Play: 'keep' } } } : { activities: {} };
      }
      return new Response(JSON.stringify(value));
    };
    await api.getRFMapping(1);
    copying = true;
    const copy = () => api.copyRFMapping(2, 1);
    if (fault === 'none') await copy();
    else await assert.rejects(copy);
    assert.equal(saved, fault !== 'switch');
    cases++;
  }
  for (const path of ['/api/activity-save', '/api/device-save', '/ir/device', '/api/rf/remote-config?slot=2']) {
    const api = new Client();
    let reads = 0, posts = 0;
    globalThis.fetch = async (_, opt) => {
      if (opt.method === 'POST') posts++;
      return new Response(JSON.stringify({ hub_id: ++reads === 1 ? 'a' : 'b', role: 'admin' }));
    };
    await api.request('/api/status');
    await assert.rejects(api.postJson(path, {}));
    assert.equal(posts, 0);
    cases++;
  }
}
console.log(cases, 'browser write guard cases passed');
