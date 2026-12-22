import assert from 'node:assert/strict';
import test from 'node:test';
import { createHarborRooms } from './local-rooms.mjs';

const engine = {
  call({ op, state, names }) {
    if (op === 'new') return { ok: true, value: { rules: 1, names, turn: 0, active: 0, revision: 0, offers: [] } };
    if (op === 'observe') return { ok: true, value: state };
    if (op === 'apply') return { ok: true, value: { ...state, revision: state.revision + 1 } };
    throw new Error('Unexpected operation: ' + op);
  },
};
const options = {
  method: 'POST',
  body: JSON.stringify({
    local: true, mode: 'freight', clock: 0,
    captains: [{ kind: 'human', name: 'First' }, { kind: 'human', name: 'Second' }],
  }),
};

test('a room stops being temporary after a successful retry and stays saved on reload', async () => {
  const records = new Map();
  let writable = false;
  const storage = {
    setItem(key, value) {
      if (!writable) throw new Error('Storage not writable');
      records.set(key, value);
    },
    getItem(key) { return records.get(key) ?? null; },
  };
  const dispatch = createHarborRooms(engine, storage, () => 0);
  const { room, credentials } = await (await dispatch('/api/rooms', options)).json();
  assert.equal(room.temporary, true);
  assert.equal(records.size, 0);

  writable = true;
  const path = '/api/rooms/' + room.code;
  const headers = { Authorization: 'Bearer ' + credentials[0].token };
  const response = await dispatch(path + '/move', {
    method: 'POST', headers,
    body: JSON.stringify({ action: { type: 'anchor' }, revision: 0, id: 'anchor-01' }),
  });
  assert.equal(response.status, 200);
  assert.equal((await response.json()).room.temporary, false);
  assert.equal(records.size, 1);

  const reload = await createHarborRooms(engine, storage, () => 0)(path, { headers });
  assert.equal(reload.status, 200);
  const restored = await reload.json();
  assert.equal(restored.temporary, false);
  assert.equal(restored.game.revision, 1);
});

test('a storage-free session remains temporary', async () => {
  const response = await createHarborRooms(engine, null)('/api/rooms', options);
  assert.equal(response.status, 200);
  assert.equal((await response.json()).room.temporary, true);
});

test('a portable move cannot act for a helm after its clock expires before polling', async () => {
  let clock = 0;
  const applied = [];
  const timedEngine = {
    call(request) {
      const result = engine.call(request);
      if (request.op === 'apply') {
        applied.push(request.action.type);
        if (request.action.type === 'anchor') {
          result.value.turn += 1;
          result.value.active = 1;
        }
      }
      return result;
    },
  };
  const dispatch = createHarborRooms(timedEngine, null, () => clock);
  const body = JSON.parse(options.body);
  body.clock = 30;
  const { room, credentials } = await (await dispatch('/api/rooms',
    { ...options, body: JSON.stringify(body) })).json();

  clock = room.deadline;
  const path = '/api/rooms/' + room.code;
  const headers = { Authorization: 'Bearer ' + credentials[0].token };
  const response = await dispatch(path + '/move', {
    method: 'POST', headers,
    body: JSON.stringify({ action: { type: 'load' }, revision: 0, id: 'late-load' }),
  });
  assert.equal(response.status, 409);
  assert.deepEqual(applied, ['anchor']);
  const after = await (await dispatch(path, { headers })).json();
  assert.equal(after.game.active, 1);
  assert.equal(after.game.revision, 1);
});

test('malformed order IDs cannot mutate a portable game, valid retries are idempotent', async () => {
  const dispatch = createHarborRooms(engine, null, () => 0);
  const { room, credentials } = await (await dispatch('/api/rooms', options)).json();
  const path = '/api/rooms/' + room.code;
  const headers = { Authorization: 'Bearer ' + credentials[0].token };
  const order = (id, action = { type: 'anchor' }) => dispatch(path + '/move', {
    method: 'POST', headers, body: JSON.stringify({ action, revision: 0, id }),
  });
  for (const id of ['', 'short', 'space id', 'x'.repeat(81), 12345678]) {
    const rejected = await order(id);
    assert.equal(rejected.status, 400, JSON.stringify(id));
    const current = await (await dispatch(path, { headers })).json();
    assert.equal(current.game.revision, 0);
  }
  const applied = await order('order-1234');
  assert.equal(applied.status, 200);
  assert.equal((await applied.json()).room.game.revision, 1);
  const retried = await order('order-1234');
  assert.equal(retried.status, 200);
  assert.equal((await retried.json()).duplicate, true);
  const conflict = await order('order-1234', { type: 'load' });
  assert.equal(conflict.status, 409);
  const current = await (await dispatch(path, { headers })).json();
  assert.equal(current.game.revision, 1);
});
