import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { hubRam } from '../web-shared/hub_ram.mjs';

const cases = JSON.parse(readFileSync(new URL('./fixtures/hub_ram.json', import.meta.url)));
for (const { status, label } of cases) assert.equal(hubRam(status), label);
const admin = { role: 'admin', hub_id: 'unit-a', auth_enabled: true };
const old = { mem_total_kb: 30000, hub_id: 'unit-a' };
assert.equal(hubRam(admin, old), '32 MB RAM (est.)');
assert.equal(hubRam({ ...admin, mem_total_kb: 60000 }, old), '64 MB RAM (est.)');
for (const status of [null, 'bad', { ...admin, mem_total_kb: 0 }, { ...admin, role: 'user' },
  { ...admin, auth_enabled: false }, { ...admin, hub_id: 'unit-b' }]) {
  assert.equal(hubRam(status, old), 'RAM unknown');
}
console.log('Connected Hub RAM fixtures passed', cases.length);
