// Hub-served browser only. No hardware, network, or real credentials.
import assert from 'node:assert/strict';
import { installFakeDom, allowJsonImports, makeChecker } from './webui_fake_dom.mjs';

installFakeDom();
await allowJsonImports();
const { HarmonyClient } = await import('../android-app/src/api.js');
const test = makeChecker('Browser session');
location.host = '127.0.0.1:8089';
globalThis.CustomEvent ??= class extends Event {};
let prompts = 0;
window.addEventListener('harmony:unauthorized', () => prompts++);
globalThis.WebSocket = class {
  static OPEN = 1;
  readyState = 1;
  sent = [];
  close() { this.readyState = 3; }
  send(data) { this.sent.push(JSON.parse(data)); }
  fail(error) {
    const msgId = this.sent.at(-1).msgId;
    this.onmessage({ data: JSON.stringify({ msgId, ok: false, error }) });
  }
};

const key = 'harmony_auth_token';
const json = (body, status = 200) => new Response(JSON.stringify(body), { status });
function session() {
  prompts = 0;
  localStorage.clear();
  localStorage.setItem(key, 'fixture-old');
  localStorage.setItem('harmony_auth_user', 'viewer');
  localStorage.setItem('harmony_auth_role', 'user');
  globalThis.fetch = async () => { throw new TypeError('offline'); };
  return new HarmonyClient();
}

await test.check('401 ends one session once and stops even forced socket retries', async () => {
  const client = session();
  const socket = client.ws;
  client.scheduleWsReconnect();
  globalThis.fetch = async () => json({}, 401);
  const rejected = await Promise.allSettled([client.getAuthMe(), client.request('/api/status')]);
  assert.deepEqual(rejected.map(r => r.reason.status), [401, 401]);
  client.connectWebSocket(true);
  client.scheduleWsReconnect();
  client.updateHub({});
  assert.equal(client.wsReconnectTimer, null);
  assert.equal(socket.readyState, 3);
  assert.equal(client.isWsConnected(), false);
  assert.equal(client.authHeader, null);
  assert.equal(prompts, 1);
  for (const name of ['token', 'user', 'role']) {
    assert.equal(localStorage.getItem('harmony_auth_' + name), null);
  }
  let writes = 0;
  globalThis.fetch = async () => { writes++; return json({ ok: true }); };
  await assert.rejects(client.startActivity('1'), { status: 401 });
  assert.equal(writes, 0);
});

await test.check('auth/me distinguishes rejection, legacy responses and open Hubs', async () => {
  const client = session();
  const me = async body => {
    globalThis.fetch = async () => json(body);
    await client.getAuthMe();
  };
  await me({ auth_enabled: true });
  await me({ auth_enabled: true, authenticated: true });
  await me({ auth_enabled: false, authenticated: false });
  assert.equal(prompts, 0);
  await me({ auth_enabled: true, authenticated: false });
  assert.equal(client.loginRequired, true);
  assert.equal(client.token, null);
  assert.equal(prompts, 1);
  await me({ auth_enabled: false, authenticated: false });
  assert.equal(client.isWsConnected(), true);
});

await test.check('offline, 503 and permissions do not discard a valid session', async () => {
  const client = session();
  await assert.rejects(client.getAuthMe(), TypeError);
  for (const status of [503, 403]) {
    globalThis.fetch = async () => json({}, status);
    await assert.rejects(client.getAuthMe(), { status });
  }
  assert.equal(prompts, 0);
  assert.equal(localStorage.getItem(key), client.token);
  assert.equal(client.authHeader, 'Bearer fixture-old');
});

await test.check('late rejection cannot sign out a new session or wipe a second tab', async () => {
  const client = session();
  let done;
  globalThis.fetch = () => new Promise(resolve => { done = resolve; });
  const pending = client.request('/api/status');
  globalThis.fetch = async () => json({ ok: true, access_token: 'fixture-new' });
  await client.login('viewer', 'fixture');
  done(json({}, 401));
  await assert.rejects(pending, { status: 401 });
  assert.equal(prompts, 0);
  assert.equal(client.token, 'fixture-new');
  assert.equal(localStorage.getItem('harmony_auth_role'), 'user');
  localStorage.setItem(key, 'other-tab');
  client.requireLogin();
  assert.equal(localStorage.getItem(key), 'other-tab');
});

await test.check('cancelled selection or malformed success cannot restore access', async () => {
  const client = session();
  client.requireLogin();
  const attempt = new AbortController();
  globalThis.fetch = async () => {
    attempt.abort();
    return json({ ok: true, access_token: 'ignore' });
  };
  await assert.rejects(client.login('viewer', 'fixture', attempt.signal));
  globalThis.fetch = async () => json({ ok: true });
  await assert.rejects(client.login('viewer', 'fixture'));
  assert.equal(client.loginRequired, true);
  assert.equal(localStorage.getItem(key), null);
});

await test.check('offline logout clears local state without claiming revocation', async () => {
  const client = session();
  assert.deepEqual(await client.logout(), { revoked: false });
  assert.equal(client.token, null);
  assert.equal(localStorage.getItem(key), null);
  assert.equal(client.loginRequired, true);
});

await test.check('dropped replies and permission errors never repeat a command over HTTP', async () => {
  for (const action of [
    c => c.startActivity('1'), c => c.stopActivity(),
    c => c.cancelActivity(), c => c.sendCommand('1', 'Up'),
  ]) {
    const client = session();
    let writes = 0;
    globalThis.fetch = async () => { writes++; return json({ ok: true }); };
    const socket = client.ws;
    const denied = action(client);
    socket.fail('Permission denied');
    await assert.rejects(denied);
    const dropped = action(client);
    client.disconnectWebSocket();
    await assert.rejects(dropped);
    assert.equal(socket.sent.length, 2);
    assert.equal(client.wsPendingReqs.size, 0);
    assert.equal(writes, 0);
  }
});

await test.check('older Hub explicitly rejecting an unknown action falls back once', async () => {
  const client = session();
  let writes = 0;
  globalThis.fetch = async () => { writes++; return json({ ok: true }); };
  const pending = client.startActivity('1');
  client.ws.fail('Unknown action');
  await pending;
  assert.equal(writes, 1);
});

await test.check('closed socket checks the session before reconnecting', async () => {
  for (const status of ['accepted', 'offline', 'revoked']) {
    const client = session();
    const socket = client.ws;
    let probes = 0;
    globalThis.fetch = async path => {
      assert.equal(path, '/api/auth/me');
      probes++;
      if (status === 'offline') throw new TypeError('offline');
      return json({ auth_enabled: true, authenticated: status === 'accepted' });
    };
    const original = globalThis.setTimeout;
    let retry;
    try {
      globalThis.setTimeout = callback => { retry = callback; return 1; };
      socket.close();
      socket.onclose();
    } finally {
      globalThis.setTimeout = original;
    }
    assert.equal(probes, 0);
    await retry();
    assert.equal(probes, 1);
    assert.equal(client.isWsConnected(), status !== 'revoked');
    assert.equal(client.loginRequired, status === 'revoked');
    assert.equal(prompts, status === 'revoked' ? 1 : 0);
    client.disconnectWebSocket();
  }
});

test.finish();
