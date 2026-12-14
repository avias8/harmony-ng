import assert from 'node:assert/strict';
import { installFakeDom, allowJsonImports } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
const { HarmonyAppCore } = await import('../android-app/src/app/app_core.js');
const nodes = {};
for (const id of ['activeHubStatusDot', 'hubOfflineBanner', 'hubStatusPill']) {
  const node = document.createElement('div');
  node.setAttribute('id', id);
  body.appendChild(node);
  nodes[id] = node;
}
let reconnect = false;
const app = Object.assign(Object.create(HarmonyAppCore.prototype), {
  isNative:true, activeHub:null, loadingHub:true,
  ensureAutoReconnect() { reconnect = true; },
  stopAutoReconnect() { reconnect = false; }
});
app.setHubStatus(false);
assert.equal(nodes.hubOfflineBanner.style.display, 'none');
assert.equal(reconnect, false);
assert.equal(nodes.activeHubStatusDot.className, 'hub-status-dot');
app.activeHub = {host:'127.0.0.1',name:'Fixture'};
app.setHubStatus(false);
assert.equal(nodes.hubOfflineBanner.style.display, 'flex');
assert.equal(reconnect, true);
app.setHubStatus(true);
assert.equal(nodes.hubOfflineBanner.style.display, 'none');
assert.equal(reconnect, false);
app.isNative = false;
app.activeHub = null;
app.setHubStatus(false);
assert.equal(nodes.hubOfflineBanner.style.display, 'flex');
assert.equal(reconnect, true);
console.log('Android first launch, selected Hub outage and browser reconnect passed.');
