// node tests/test_webui_plugin_library.mjs — both clients, no Hub or network.
import assert from 'node:assert/strict';
import { installFakeDom, makeChecker, allowJsonImports, tick } from './webui_fake_dom.mjs';
import {
  capacity, checkMemory, libraryFilter, matchesPlugin, memoryOf, pluginFacts, pluginInfo,
  presentCard, sameConnection, showBytes, summary,
} from '../web-shared/plugin_library.mjs';

const { body } = installFakeDom();
await allowJsonImports();
const t = makeChecker('Hub plugin library');
const tr = key => ({ plg_lib_free: '{size} free', plg_storage_used: '{pct}% used', unknown: 'Unknown' }[key] || key);
const device = { id: 'dusk', name: 'Cinéma', running: true, enabled: true, size_bytes: 2048,
  device_definition: { display_name: 'Screen', default_commands: [{ name: 'Play' }] } };
const remote = { id: 'keypad', name: 'Studio pad', manifest: {
  kind: 'remote', remote_definition: { buttons: { A: 'Play', B: 'Pause' },
    mapper: { version: 1, labels: { Play: 'Cue', Pause: 'Hold' } } } } };
const status = { role: 'admin', auth_enabled: true, hub_id: 'fixture-a', hub_name: 'Office' };
const readout = { mem_total_kb: 30720, mem_available_kb: 5120 };
const make = (cls, type = 'div') => {
  const node = document.createElement(type);
  node.className = cls;
  return node;
};

await t.check('roles come from declarations or definitions, never the ID or artwork', () => {
  assert.equal(pluginInfo(device).kind, 'device');
  assert.equal(pluginInfo(remote).kind, 'remote');
  assert.equal(pluginInfo({ id: 'ps3-bd-remote' }).kind, '');
  for (const entry of [{ ...device, kind: 'remote' }, { ...remote, kind: 'device' },
    { ...device, kind: 'bridge' }, { ...device, plugin_api: 2 }, { ...device, remote_definition: {} },
    { ...device, manifest: { plugin_api: 99 }, plugin_api: 1 }, { device_definition: [] }]) {
    assert.equal(pluginInfo(entry).kind, '');
  }
  assert(matchesPlugin(pluginInfo(device), 'device', ' SCREEN cinema '));
  assert(!matchesPlugin(pluginInfo(device), 'remote', 'cinéma'));
  assert(matchesPlugin(pluginInfo({ id: 'a_b-c' }), '', 'A-B C'));
});

await t.check('numeric readings reject malformed, unavailable and contradictory values', () => {
  for (const n of [undefined, NaN, -1, false, '12', null, 0.1, 2 ** 55]) {
    assert.equal(capacity(1024, n), null);
    assert.equal(showBytes(n), '');
    assert.equal(memoryOf({ mem_total_kb: 30720, mem_available_kb: n }), null);
  }
  assert.equal(capacity(0, 0), null);
  assert.equal(capacity(1, 2), null);
  assert.equal(capacity(5, 0).used, 5);
  assert.equal(memoryOf({ ...readout, ok: false }), null);
  assert.equal(memoryOf({ ...readout, mem_total_kb: 2 ** 48 }), null);
  assert.equal(showBytes(0), '0 B');
  assert.equal(showBytes(2048), '2 KiB');
  assert.equal(showBytes(1048576), '1 MiB');
});

await t.check('details distinguish size, command count, remote buttons and process RSS', () => {
  const facts = p => Object.fromEntries(pluginFacts(p, true));
  assert.deepEqual(facts(device), { installed_size: '2 KiB', commands: 1, rss: '' });
  assert.equal(facts({ ...device, pid: 73, rss_kb: 4096 }).rss, '4 MiB');
  assert.equal(facts({ ...device, rss_kb: 4096 }).rss, '');
  assert.equal(facts({ ...device, pid: 73, running: false, rss_kb: 3 }).rss, undefined);
  assert.deepEqual(facts({ ...remote, running: true, rss_kb: 4096, pid: 73 }), { buttons: 2, installed_size: '' });
  // A Hub can replace a catalog digest without updating the associated size.
  assert.deepEqual(pluginFacts({ id: 'x', version: '1.1', sha256: 'f'.repeat(64), download_bytes: 1 }, false), []);
});

await t.check('roles and Hub identity gate the optional memory check', async () => {
  let systemReads = 0;
  const client = { getSystemInfo: async () => { systemReads++; return readout; } };
  for (const overrides of [{ role: 'user' }, { auth_enabled: false }, { hub_id: 'unknown' }, { hub_id: '' }, { ok: false }]) {
    client.getStatus = async () => ({ ...status, ...overrides });
    assert.equal(await checkMemory(client, () => true), null);
  }
  assert.equal(systemReads, 0);
  client.getStatus = async () => ({ ...status, ...readout });
  assert.equal((await checkMemory(client, () => true)).ram, '32 MB RAM');
  assert.equal(systemReads, 0);
  client.getStatus = async () => status;
  const info = await checkMemory(client, () => true);
  assert.equal(info.memory.available, 5120 * 1024);
  assert.equal(systemReads, 1);
  for (const conflict of [{ hub_id: 'fixture-b' }, { hub_name: 'Garden' }, { ok: false }]) {
    client.getSystemInfo = async () => ({ ...readout, ...conflict });
    assert.equal(await checkMemory(client, () => true), null);
  }
  client.getStatus = async () => ({ ...status, mem_total_kb: 61440 });
  client.getSystemInfo = async () => readout;
  assert.equal(await checkMemory(client, () => true), null);
});

await t.check('late responses do not cross a changed Hub, URL or session', async () => {
  for (const swap of [{ hub: {} }, { sessionVersion: 2 }, { baseUrl: 'fixture-b' }]) {
    const client = { getStatus: async () => status,
      getSystemInfo: async () => { Object.assign(client, swap); return readout; } };
    assert.equal(await checkMemory(client, sameConnection(client)), null);
  }
  let reads = 0;
  const client = { getStatus: async () => { client.hub = {}; return status; },
    getSystemInfo: async () => { reads++; return readout; } };
  assert.equal(await checkMemory(client, sameConnection(client)), null);
  assert.equal(reads, 0);
});

await t.check('capacity appears on demand, unknown is distinct from zero and low space is visible', async () => {
  const banner = make('pl-capacity');
  body.appendChild(banner);
  let reads = 0;
  const client = { getStatus: async () => { reads++; return status; },
    getSystemInfo: async () => ({ ...readout, mem_total_kb: 61440 }) };
  summary(banner, { storage: { total_bytes: 4096, free_bytes: 0 } }, 'Office', tr, client, () => true);
  assert.match(banner.querySelector('.pl-low').textContent, /100% used.*0 B free/);
  assert.equal(reads, 0);
  await banner.querySelector('button').click();
  assert.equal(reads, 1);
  assert.match(banner.textContent, /64 MB RAM/);
  assert.equal(banner.querySelectorAll('progress').length, 2);
  assert.match(banner.querySelector('.pl-ram progress').getAttribute('aria-valuetext'), /5 MiB free/);
  summary(banner, null, '', tr);
  assert.equal(banner.querySelector('progress'), null);
  assert.match(banner.textContent, /Unknown/);
  banner.remove();
});

await t.check('art is fixed locally and the disclosure keeps the original actions', async () => {
  const card = make('pl-card');
  const btn = make('pl-primary', 'button'), extra = make('pl-extra');
  card.append(btn, extra);
  const text = '<b>Studio</b>';
  presentCard(card, { ...remote, id: '../images/widget', name: text, description: text }, true, tr);
  assert(card.querySelector('.pl-package'));
  assert.equal(card.querySelector('h3').textContent, text);
  assert.equal(card.querySelector('b'), null);
  assert.equal(card.querySelector('img'), null);
  assert.equal(card.querySelector('.pl-actions .pl-primary'), btn);
  assert.equal(card.querySelector('.pl-facts .pl-extra'), extra);
  const toggle = card.querySelector('.pl-more');
  assert.equal(toggle.getAttribute('aria-expanded'), 'false');
  await toggle.click();
  assert.equal(toggle.getAttribute('aria-expanded'), 'true');
  assert.equal(card.querySelector('.pl-facts').hidden, false);
  assert.equal(card.querySelectorAll('.pl-chips li').length, 2);
  assert.equal(card.querySelector('.pl-chips li').textContent, 'Cue');
  assert.equal(card.querySelector('.pl-chips li').title, 'Play');
  await toggle.click();
  assert.equal(card.querySelector('.pl-facts').hidden, true);
});

await t.check('filter and layout changes preserve controls and clear on Hub switch', async () => {
  const scope = make('pl-library'), controls = make(''), grid = make('pl-grid');
  scope.append(controls, grid);
  const rows = [device, remote, { id: 'watch', kind: 'future' }];
  const cards = rows.map(p => {
    const card = make('pl-card');
    grid.appendChild(card);
    presentCard(card, p, true, tr);
    return card;
  });
  const load = libraryFilter(controls, tr);
  load(grid, rows);
  const search = controls.querySelector('input');
  assert(search.getAttribute('aria-label'));
  await controls.querySelectorAll('.pl-filter')[2].click();
  assert.deepEqual(cards.map(c => c.hidden), [true, false, true]);
  search.value = 'zzz';
  await search.fire('input');
  assert.equal(controls.querySelector('.pl-none').hidden, false);
  await controls.querySelector('.pl-none button').click();
  assert(cards.every(c => !c.hidden));
  await controls.querySelector('.pl-list-icon').click();
  assert(scope.classList.contains('pl-compact'));
  search.value = 'dusk';
  await search.fire('input');
  load(null);
  load(grid, rows);
  assert.equal(search.value, 'dusk');
  assert.deepEqual(cards.map(c => c.hidden), [false, true, true]);
  await search.fire('keydown', { key: 'Escape' });
  assert.equal(search.value, '');
  search.value = 'screen';
  load(null, [], true);
  assert.equal(search.value, '');
  assert(controls.hidden);
});

await t.check('legacy marketplace clears stale offers and stops when inventory fails', async () => {
  const { HarmonyAppPlugins } = await import('../android-app/src/app/app_plugins.js');
  const market = make(''), installed = make('');
  market.id = 'marketplaceCatalogList';
  installed.id = 'installedPluginsList';
  body.append(market, installed);
  const view = Object.create(HarmonyAppPlugins.prototype);
  const client = { getPlugins: async () => ({ ok: false }) };
  let fetched = false;
  Object.assign(view, { client, activePluginTab: 'marketplace', refreshMarketplace() { fetched = true; } });
  market.append(make('pl-card'));
  await view.reloadPluginTab();
  assert(!fetched);
  assert.equal(market.querySelector('.pl-card'), null);
  assert.match(market.innerHTML, /role="alert"/);
  client.getPlugins = async () => { client.hub = {}; return { plugins: [device] }; };
  await view.reloadPluginTab();
  assert(!fetched);
  market.remove();
  installed.remove();
});

await t.check('modular UI drops old inventory after a later response or a Hub switch', async () => {
  const { api } = await import('../frontend/src/api/index.js');
  const { createView } = await import('../frontend/src/views/setup/plugins.js');
  let resolve;
  api.getPlugins = () => new Promise(done => { resolve = done; });
  const view = createView();
  await tick();
  api.hub = {};
  resolve({ plugins: [device] });
  await tick();
  assert.equal(view.querySelector('.pl-card'), null);
  api.getPlugins = async () => ({ plugins: [remote] });
  await view.querySelector('.pl-heading button').click();
  await tick();
  assert.equal(view.querySelector('.pl-name h3').textContent, remote.name);
  api.getPlugins = async () => ({ ok: false });
  await view.querySelector('.pl-heading button').click();
  await tick();
  assert.equal(view.querySelector('.pl-card'), null);
});

await t.check('opening a profile preserves the plugin controls without firing an action', async () => {
  const card = make('pl-card'), extra = make('pl-extra');
  const restart = make('btn-plugin-restart', 'button');
  const remove = make('btn-plugin-uninstall', 'button');
  const developer = make('btn-plugin-pull-dev', 'button');
  let actions = 0;
  for (const control of [restart, remove, developer]) {
    control.addEventListener('click', () => { actions++; });
    extra.appendChild(control);
  }
  card.appendChild(extra);
  presentCard(card, device, true, tr);
  const toggle = card.querySelector('.pl-more');
  for (let i = 0; i < 3; i++) {
    await toggle.click();
    assert.equal(card.querySelector('.pl-advanced .btn-plugin-uninstall'), remove);
    assert.equal(card.querySelector('.pl-advanced .btn-plugin-pull-dev'), developer);
    assert.equal(card.querySelector('.pl-manage .btn-plugin-restart'), restart);
    assert.equal(card.querySelectorAll('.pl-advanced').length, 1);
    await card.fire('keydown', { key: 'Escape' });
    assert(card.querySelector('.pl-facts').hidden);
  }
  assert.equal(actions, 0);
});

t.finish();
