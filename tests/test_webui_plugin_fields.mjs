// Plugin devices in both web UIs (docs/PLUGINS.md):
// - a config field of "type": "boolean" is a checkbox, saved as true / false: a command's irWhen
//   names such a field to turn its infrared alternative on (the inputs were text fields, saved
//   "on" or "")
// - a command made from the manifest's default_commands keeps irKeyCode and irWhen (the legacy
//   UI kept name, keyCode, raw and range only)
// - the marketplace offers an update only for a newer catalog release, never for an older one
//   than the installed plugin (both UIs)
// Runs in Node with a stand-in DOM: no browser, no Hub.
import assert from 'node:assert/strict';
import { installFakeDom, makeChecker, tick, allowJsonImports } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
const fresh = await import('../frontend/src/views/setup/plugin-fields.js');

const BOOL = { key: 'hdmi_via_ir', label: 'Send HDMI keys as infrared', type: 'boolean' };
const HOST = { key: 'host', label: 'Host', type: 'string' };
const IR = 'G:GoVideoO1 32 Bit:()(0xE0E07D82)():3';
const t = makeChecker('Web UIs: plugin boolean fields and infrared alternative of default commands');

await t.check('a stored value turns a boolean field on as the Hub reads it', () => {
  for (const ui of [fresh]) {
    for (const v of [true, 1, 2, 'true', 'TRUE', '1']) assert.equal(ui.configFlagOn(v), true, String(v));
    for (const v of [false, 0, '0', 'false', '', 'on', null, undefined]) assert.equal(ui.configFlagOn(v), false, String(v));
  }
});

await t.check('new UI: a boolean field is a checkbox and saves true / false', () => {
  const on = fresh.pluginFieldInput(BOOL, true);
  assert.equal(on.type, 'checkbox');
  assert.equal(on.checked, true);
  assert.equal(fresh.pluginInputValue(on), true);
  const off = fresh.pluginFieldInput(BOOL, 'false');
  assert.equal(off.checked, false);
  assert.equal(fresh.pluginInputValue(off), false);
  const row = fresh.pluginFieldRow(BOOL, on);
  assert.equal(row.tagName, 'label');
  assert.ok(row.textContent.includes('Send HDMI keys as infrared'));
});

await t.check('new UI: text and number fields are unchanged', () => {
  const host = fresh.pluginFieldInput(HOST, ' 10.0.0.5 ');
  assert.equal(host.type, 'text');
  assert.equal(fresh.pluginInputValue(host), '10.0.0.5');
  const port = fresh.pluginFieldInput({ key: 'port', type: 'number' }, 8060);
  assert.equal(fresh.pluginInputValue(port), 8060);
});

await t.check('new UI: a command with an infrared alternative shows an IR badge, lit while its switch is on', () => {
  const cmd = { name: 'HDMI 2', keyCode: 'PLUGIN:samsung-tv:HDMI 2', irKeyCode: IR, irWhen: 'hdmi_via_ir' };
  const on = fresh.irAltBadge(cmd, { hdmi_via_ir: true });
  assert.equal(on.textContent, 'IR');
  assert.equal(on.className, 'badge badge-success');
  assert.equal(fresh.irAltBadge(cmd, { hdmi_via_ir: false }).className, 'badge');
  assert.equal(fresh.irAltBadge(cmd, null).className, 'badge');
  assert.ok(String(on.getAttribute('title')).includes('0xE0E07D82'), 'the code is in the title');
  assert.equal(fresh.irAltBadge({ name: 'Home', keyCode: 'PLUGIN:samsung-tv:Home' }, { hdmi_via_ir: true }), null);
  assert.equal(fresh.irAltBadge({ name: 'X', irKeyCode: IR }, { hdmi_via_ir: true }), null, 'no irWhen: no badge');
});

// installed version, catalog version, whether the marketplace offers an update, and whether the
// installed plugin runs on this Hub (compatible false: built for the other platform, such as a v4
// plugin on a v4-time64 Hub: the catalog's build for this Hub is offered also at the same version)
const UPDATE_CASES = [['1.3.0', '1.2.0', false, true], ['1.2.0', '1.2.0', false, true], ['1.2.0', '1.3.0', true, true],
  ['1.10.0', '1.9.0', false, true], ['1.2.0', '1.2.0', true, false], ['1.3.0', '1.2.0', true, false]];
const catalogEntry = (version) => ({ id: 'ps5-wake', name: 'PS5', version, download_url: 'https://example.org/a.tar.gz',
  sha256: 'a'.repeat(64), compatible: true });

await t.check('new UI: the marketplace offers a newer release, or the build for this Hub of a plugin it does not start', async () => {
  const { api } = await import('../frontend/src/api/index.js');
  const { createView } = await import('../frontend/src/views/setup/plugins.js');
  for (const [inst, cat, update, compatible] of UPDATE_CASES) {
    api.getPlugins = async () => ({ plugins: [{ id: 'ps5-wake', version: inst, compatible }] });
    api.getPluginMarketplace = async () => ({ marketplace: [catalogEntry(cat)] });
    api.getPluginRepositories = async () => ({ repositories: [] });
    const view = createView();
    for (let i = 0; i < 5; i++) await tick();
    const tab = [...view.walk()].find(n => n.tagName === 'button' && /Marketplace/.test(n.textContent));
    assert.ok(tab, 'no marketplace tab');
    await tab.fire('click');
    for (let i = 0; i < 5; i++) await tick();
    const btns = [...view.walk()].filter(n => n.tagName === 'button').map(n => n.textContent);
    assert.equal(btns.some(b => /^Update/.test(b)), update, `installed ${inst} (${compatible}), catalog ${cat}: ${btns.join(' | ')}`);
  }
});

t.finish();
