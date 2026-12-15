import assert from 'node:assert/strict';
import { installFakeDom } from './webui_fake_dom.mjs';

installFakeDom();
const { activityInputPicker, inputSettings } = await import('../android-app/src/app/input_switching.js');
const { HarmonyClientActivitiesDevices } = await import('../android-app/src/api/api_activities_devices.js');

const fields = {
  inputs: ' TV \r\nHDMI & Game\n\nHDMI 2', open: 'Source', next: 'Down', previous: 'Up',
  confirm: 'Select', menuDelayMs: '600', stepDelayMs: '150'
};
const inputs = ['TV', 'HDMI & Game', 'HDMI 2'];
const profile = inputSettings('current', fields, []);
assert.deepEqual(profile, { ...fields, inputs, mode: 'current', menuDelayMs: 600, stepDelayMs: 150 });
assert.equal(inputSettings('fixed', fields, []).previous, undefined);
assert.deepEqual(inputSettings('cycle', fields, []), { inputs, mode: 'cycle', next: 'Down', stepDelayMs: 150 });
assert.deepEqual(inputSettings('direct', fields, ['HDMI2']), { inputs: ['HDMI2'], mode: 'direct', stepDelayMs: 150 });
assert.equal(inputSettings('', fields, []), null);
for (const invalid of [{inputs: 'TV\nTV'}, {stepDelayMs: 1}, {next: ''}, {open: ''}])
  assert.throws(() => inputSettings('current', { ...fields, ...invalid }, []));

const client = Object.create(HarmonyClientActivitiesDevices.prototype);
client.request = async path => ({
  '/api/inventory': { devices: [{ id: 'tv', inputSwitching: profile }] },
  '/api/activities': { activities: [{ id: 'movie', deviceIds: ['tv'], inputTargets: { tv: inputs[1] } }] },
  '/api/status': {}
})[path];
const [device] = (await client.getInventory()).devices;
const [activity] = (await client.getActivities()).activities;
const picker = activityInputPicker(device, activity.inputTargets.tv);
assert.match(picker, /value="HDMI &amp; Game" selected/);
assert.equal(activityInputPicker({}, 'TV'), '');
assert.doesNotMatch(activityInputPicker({ inputSwitching: { inputs: ['"><b>'] } }), /<b>/);
console.log('PASS input settings, inventory, activity target and escaping');
