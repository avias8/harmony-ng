// Same reconnect sequence as the installed Companion client.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { installFakeDom, allowJsonImports, makeChecker } from './webui_fake_dom.mjs';

installFakeDom();
await allowJsonImports();
const { HarmonyAppCore } = await import('../android-app/src/app/app_core.js');
const scenario = JSON.parse(readFileSync(
  new URL('../app/desktop/fixtures/activity-reconnect.json', import.meta.url), 'utf8'));
const test = makeChecker('Activity recovery');

function fixture(tab = 'activity-remote') {
  const app = Object.create(HarmonyAppCore.prototype);
  app.client = {};
  app.currentTab = tab;
  app.activitiesData = { activities: scenario.activities, currentId: '-1' };
  app.banners = [];
  app.remotes = [];
  app.reads = 0;
  app.updateActivityBanner = () => app.banners.push(app.activitiesData.currentId);
  app.renderActivityRemote = () => app.remotes.push(app.activitiesData.currentName);
  app.setSleepTimerState = value => { app.timer = value; };
  app.refreshActivityState = () => { app.reads++; };
  app.setupWebSocket();
  return app;
}

await test.check('a reconnect updates the remote and timer without replaying the start', () => {
  const app = fixture();
  app.client.onWsMessage(scenario.started);
  app.wsProgress = { step: 1 };
  app.client.onWsMessage(scenario.reconnected);
  assert.deepEqual(app.banners, ['1', '2']);
  assert.deepEqual(app.remotes, ['Watch TV', 'Movie night']);
  assert.equal(app.wsProgress, null);
  assert.equal(app.reads, 1);
  assert.deepEqual(app.timer, { active: false });
});

await test.check('an idle snapshot clears the active ID without taking over Control', () => {
  const app = fixture('control');
  app.client.onWsMessage(scenario.started);
  app.client.onWsMessage({ type: 'snapshot', activity_state: { activity: '-1', state: 0 } });
  assert.deepEqual(app.banners, ['1', '-1']);
  assert.deepEqual(app.remotes, []);
  assert.equal(app.activitiesData.isTransitioning, false);
});

await test.check('missing or invalid activity state leaves the current remote alone', () => {
  const app = fixture();
  app.client.onWsMessage(scenario.started);
  for (const state of [null, {}, { state: 2 }, { state: 9, activity: '2' }, { state: 2, activity: {} }]) {
    app.client.onWsMessage({ type: 'snapshot', activity_state: state, sleep_timer: { active: false } });
  }
  assert.deepEqual(app.banners, ['1']);
  assert.deepEqual(app.timer, { active: false });
});

await test.check('socket failure checks health without bypassing the retry delay', async () => {
  const app = fixture();
  app.activeHub = { host: 'localhost' };
  app.isHubOnline = true;
  let health = 0;
  let connects = 0;
  app.client.isWsConnected = () => false;
  app.client.getHealth = async () => { health++; return { status: 'ok' }; };
  app.recordSuccess = () => {};
  app.client.connectWebSocket = () => connects++;
  app.client.onWsStatus(false);
  await Promise.resolve();
  assert.equal(health, 1);
  assert.equal(connects, 0);
  await app.pollHubHealth(true);
  assert.equal(connects, 1);
});

test.finish();
