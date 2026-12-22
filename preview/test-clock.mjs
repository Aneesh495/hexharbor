import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createHarborRooms } from './local-rooms.mjs';
import { createHarborEngine } from './wasm-runtime.mjs';

const file = process.argv[2] ?? new URL('./target/engine.wasm', import.meta.url);
const wasm = await createHarborEngine(await readFile(file));
let now = 1000;
const requests = [];
const wrapped = {
  call(request) {
    if (request.op === 'apply') requests.push(request.action.type);
    return wasm.call(request);
  },
};
const local = createHarborRooms(wrapped, null, () => now);
const lobby = await local('/api/rooms', { method: 'POST', body: JSON.stringify({
  local: true, mode: 'freight', clock: 30,
  captains: [{ kind: 'human', name: 'A' }, { kind: 'human', name: 'B' }],
}) });
assert.equal(lobby.status, 200);
const { room, credentials } = await lobby.json();
const route = '/api/rooms/' + room.code;
const headers = { Authorization: 'Bearer ' + credentials[0].token };
const move = (action, revision, id) => local(route + '/move', {
  method: 'POST', headers, body: JSON.stringify({ action, revision, id }),
});

now = room.deadline - 1;
const early = await move({ type: 'load' }, 0, 'early-load');
assert.equal(early.status, 200);
assert.equal((await early.json()).room.game.revision, 1);
now = room.deadline;
const late = await move({ type: 'load' }, 1, 'late-load');
assert.equal(late.status, 409, 'an order received at the deadline is too late');
assert.deepEqual(requests, ['load', 'anchor']);
const after = await (await local(route, { headers })).json();
assert.equal(after.game.active, 1);
assert.equal(after.game.revision, 2);
console.log('Portable WASM rooms pass the helm at the deadline without executing the late order.');
