// Frozen frontend token owner and unreadable-token dialogs.
import assert from 'node:assert/strict';
import { installFakeDom, allowJsonImports, makeChecker, tick } from './webui_fake_dom.mjs';

const { body } = installFakeDom();
await allowJsonImports();
globalThis.WebSocket = class { constructor(url) { this.url = url; this.readyState = 0; } close() {} };
globalThis.WebSocket.OPEN = 1;
globalThis.WebSocket.CONNECTING = 0;

const t = makeChecker('Token owner and unreadable token store');
globalThis.fetch = async url => Response.json(String(url).includes('/api/auth/tokens')
  ? { ok: true, tokens: [{ id: 'tok_9', name: 'Phone', role: 'user', owner: 'alice' }] }
  : { ok: true });

await t.check('new UI token list shows the owner', async () => {
  const { createView } = await import('../frontend/src/views/setup/users.js');
  const view = createView();
  body.appendChild(view);
  await tick(50);
  const mount = view.querySelector('#tokens-list-mount');
  assert.ok(mount, 'no token list');
  assert.match(mount.textContent, /Owner: alice/);
  view.remove();
});

const textOf = root => [...root.walk()].map(n => n.textContent).join(' ');
await t.check('new UI dialog says when the token file could not be read at the switch', async () => {
  const { showSwitchCheck } = await import('../frontend/src/components/hub-decisions.js');
  const api = { deleteUser: async () => {}, deleteToken: async () => {} };
  const modal = showSwitchCheck(api, { users: [], tokens: [], tokens_unreadable: true });
  assert.ok(modal, 'no dialog for an unreadable token file');
  assert.match(textOf(body), /cannot read its access token file/);
  if (modal && typeof modal.close === 'function') modal.close();
});

t.finish();
process.exit(0);
