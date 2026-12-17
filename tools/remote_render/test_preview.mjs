// Run after tools/remote_render/build.sh --wasm [DIR]. No browser or Hub needed.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const dir = resolve(process.argv[2] || 'build/tmp/remote-render/web');
const built = name => pathToFileURL(resolve(dir, name));
const { default: create } = await import(built('remote_render.js'));
const { render, hitTest } = await import(built('remote_preview.js'));
const binary = await readFile(built('remote_render.wasm'));
const renderer = await create({
  locateFile: () => 'data:application/wasm;base64,' + binary.toString('base64'),
  print: () => {},
});
renderer.FS.mkdirTree('/r/data');
renderer.FS.writeFile('/r/data/remote_rf_config.json', JSON.stringify({
  activities: [{ id: '1', name: 'Movies', devs: [0, 1, 2] }, { id: '2', name: 'Music' }],
  devices: [{ id: '1', name: 'Apple TV' }, { id: '2', name: 'AVR' }, { id: '3', name: 'Projector' }],
}));

// Delegate rendering and hit testing to the shipped preview. Only the pixel sink is a stub.
globalThis.ImageData ??= class {
  constructor(data, width, height) { this.data = data; this.width = width; this.height = height; }
};
const ctx = { putImageData(image) { assert.equal(image.data.length, 240 * 320 * 4); } };
const canvas = { getContext() { return ctx; } };
const draw = view => render(renderer, canvas, { view, active: '1', layout: 'list' });
const hit = y => hitTest(renderer, 120, y);

assert.equal(draw('activities').homePageSize, 5);
assert.deepEqual(hit(60), { activity: '1' });
assert.deepEqual(hit(115), { activity: '2' });
for (const x of [-1, 240]) assert.equal(hitTest(renderer, x, 60), null);
draw('commands');
// Three 40 px device rows end 8 px above the 14 px gesture handle.
for (let i = 0; i < 3; i++) {
  for (const y of [178 + 40 * i, 217 + 40 * i])
    assert.deepEqual(hit(y), { device: i }, 'overview row at y=' + y);
}
for (const y of [177, 298, 305, 306, 319]) assert.equal(hit(y), null, 'inactive pixel at y=' + y);

for (const view of ['menu', 'link', 'hint', 'sync', 'switching', 'power-off', 'ota', 'charging']) {
  draw('activities');
  draw(view);
  assert.equal(hit(60), null, view + ' must cover the activity beneath it');
}
draw('devices');
assert.deepEqual(hit(60), { device: 0 });
draw('activities');
assert.deepEqual(hit(60), { activity: '1' });
console.log('Preview hit tests passed for the list, activity overview, gesture handle and overlays.');
