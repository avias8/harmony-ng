// Run the actual modular browser editor on a loopback-free fixture.
import assert from 'node:assert/strict';
import { installFakeDom, allowJsonImports, buttonByText } from './webui_fake_dom.mjs';
import { mapFixture } from './map_fixture.mjs';

const {body} = installFakeDom();
await allowJsonImports();
const { createButtonEditor } = await import('../frontend/src/views/setup/remote-buttons.js');
const bridge = { id:'harmony-matter', enabled:true, running:true };
const devices = [{id:'1', name:'TV', commands:['PowerOn']}, {
  id:'42', name:'Matter buttons', plugin:bridge.id, commands:[
    { name:'Button1', id:'first', plugin:bridge.id, transport:'plugin', label:'Reading <lights>' },
    { name:'Button2', keyCode:'PLUGIN:harmony-matter:Button2', label:'Curtains' },
    { name:'Button3', keyCode:'PLUGIN:other:Button3' }, {name:'Button08'}, {name:'Button8'},
    { name:'Button4' }, {name:'Button4'}, {name:'PowerOn'}
  ]
}];
let plugins = [bridge];
const initial = {activities:{'-1':{Ha3:{deviceId:'1',command:'PowerOn'}},'5':{Ha2:{deviceId:'42',command:'Button1',commandId:'first',transport:'plugin',plugin:bridge.id}}},devices:{}};
let map = structuredClone(initial);
const writes = [];
globalThis.fetch = async (url, options = {}) => {
  const path = new URL(url,'http://fixture').pathname;
  if (options.method === 'POST') {
    assert.equal(path, '/api/rf-mapping-save');
    writes.push(JSON.parse(options.body));
    map = structuredClone(writes.at(-1));
    return Response.json({ok:true});
  }
  if (path === '/api/plugins') return Response.json({plugins});
  if (path === '/api/rf-mapping') return Response.json(map);
  if (path === '/api/devices') return Response.json({devices});
  return Response.json(mapFixture(path, devices));
};

const editor = createButtonEditor();
body.appendChild(editor.element);
await editor.load(1);
const select = [...editor.element.walk()].find(n => n.tagName === 'select' && n.options.some(o => o.value === 'matter:1'));
assert.ok(select);
assert.match(select.options.find(o => o.value === 'matter:1').textContent,/Curtains/);
select.value = 'matter:1';
await select.fire('change');
await buttonByText(editor.element,'Save to Hub').fire('click');
assert.equal(writes.length,1);
assert.ok(Object.values(map.activities['-1']).some(b => b.command === 'Button2' && b.deviceId === '42'));
assert.equal(map.activities['5'].Ha2.commandId,'first');
console.log('Modular RF Matter keys passed. One verified save, no control requests.');
