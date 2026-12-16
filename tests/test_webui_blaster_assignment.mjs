import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const frontend = readFileSync(new URL('../frontend/src/views/setup/devices-studio.js', import.meta.url), 'utf8');
assert.match(frontend, /value: 1, text: t\('ir_port_internal'/);
assert.match(frontend, /value: 2, text: t\('ir_port_blaster1'/);
assert.match(frontend, /value: 4, text: t\('ir_port_blaster2'/);
console.log('Blaster assignment masks match the hardware emitter bits.');
