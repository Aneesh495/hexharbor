import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { test } from 'node:test';
import { httpRequest } from './http_kit.mjs';

test('six seats negotiate, reconnect after restart, finish and replay through HTTP', async t => {
  const directory = await mkdtemp(resolve('.agent-local/rooms-'));
  process.env.HARBOR_DATA = directory;
  process.env.HARBOR_BOT_MS = '0';
  let module = await import('../server/index.mjs?first');
  let { server, tickRooms } = module;
  t.after(async () => { module.shutdownEngine(); await rm(directory, { recursive: true, force: true }); });
  const request = (method, path, options) => httpRequest(server, method, path, options);
  const paths = [];
  const check = async (status, method, path, options) => {
    const result = await request(method, path, options);
    paths.push({ method, route: path.replace(/rooms\/[A-Z2-9]{8}/, 'rooms/{code}'), expected: status, actual: result.status });
    assert.equal(result.status, status, (status === result.status ? '' : result.bytes.toString()) + ' ' + path);
    return result;
  };
  const index = await check(200, 'GET', '/');
  assert.match(index.bytes.toString(), /Harbor chart/);
  assert.match(index.headers['content-security-policy'], /default-src 'self'/);
  await check(200, 'GET', '/app.js');
  await check(404, 'GET', '/data/rooms');
  await check(400, 'POST', '/api/rooms', { body: '{' });
  await check(413, 'POST', '/api/rooms', { body: ' '.repeat(8193) });
  await check(400, 'POST', '/api/rooms', { body: { mode: 'regatta-soundings' } });
  const settings = {
    mode: 'soundings', clock: 0, local: false, visibility: 'private',
    captains: ['North', 'East', 'South', 'West', 'Mira', 'Oriel'].map((name, seat) => ({ name, kind: seat < 2 ? 'human' : 'bot' })),
  };
  const created = (await check(200, 'POST', '/api/rooms', { body: settings })).json();
  const base = '/api/rooms/' + created.room.code;
  const host = created.credentials[0].token;
  const sight = created.invites.spectator;
  await check(403, 'GET', base);
  await check(403, 'POST', base + '/claim', { body: { key: sight } });
  const claimed = (await check(200, 'POST', base + '/claim', { body: { key: created.invites.player } })).json();
  const guest = claimed.credential.token;
  assert.equal(claimed.credential.seat, 1);
  await check(409, 'POST', base + '/claim', { body: { key: created.invites.player } });
  const get = async token => (await check(200, 'GET', base, { token })).json();
  const move = async (token, revision, action, expected = 200, id = randomUUID()) =>
    (await check(expected, 'POST', base + '/move', { token, body: { revision, action, id } })).json();
  const home = created.room.game;
  assert.equal(home.players.length, 6);
  assert.equal(home.tiles.filter(tile => tile.terrain === null).length, 10);
  assert(!('seed' in home) && !('fog_key' in home));
  assert.equal((await get(sight)).game.cargo, null);
  await move(sight, 0, { type: 'load' }, 403);
  await move(guest, 0, { type: 'load' }, 422);
  const loadID = randomUUID();
  let result = await move(host, 0, { type: 'load' }, 200, loadID);
  const hostCargo = result.room.game.cargo;
  assert.equal((await move(host, 0, { type: 'load' }, 200, loadID)).duplicate, true);
  await move(host, 0, { type: 'anchor' }, 409);
  await move(host, 1, { type: 'anchor' });
  result = await move(guest, 2, { type: 'load' });
  const guestCargo = result.room.game.cargo;
  assert.notDeepEqual(hostCargo, guestCargo);
  assert.deepEqual((await get(host)).game.cargo, hostCargo);
  assert((await get(sight)).game.players.every(player => !('cargo' in player)));
  const quote = { type: 'offer', to: 0, give: guestCargo, take: hostCargo };
  await move(guest, 3, quote);
  await move(guest, 4, quote);
  await move(host, 5, { type: 'counter', id: 1, give: hostCargo, take: guestCargo });
  assert.equal((await get(sight)).game.offers.length, 0);
  const before = await get(guest);
  const commitment = before.commitment;
  module.shutdownEngine();
  module = await import('../server/index.mjs?restart');
  ({ server, tickRooms } = module);
  const rejoin = await get(guest);
  assert.equal(rejoin.commitment, commitment);
  assert.deepEqual(rejoin.game, before.game);
  assert.equal(rejoin.game.offers.find(offer => offer.id === 3).previous, 1);
  const acceptID = randomUUID();
  const double = await Promise.all([
    move(guest, 6, { type: 'accept', id: 3 }, 200, acceptID),
    move(guest, 6, { type: 'accept', id: 3 }, 200, acceptID),
  ]);
  assert.deepEqual(double.map(item => item.duplicate).sort(), [false, true]);
  assert.deepEqual((await get(host)).game.cargo, guestCargo);
  await move(host, 7, { type: 'accept', id: 2 }, 422);
  await check(409, 'GET', base + '/replay?at=0', { token: sight });
  await check(403, 'POST', base + '/manage', { token: guest, body: { type: 'seat', seat: 2, kind: 'open' } });
  await check(200, 'POST', base + '/manage', { token: host, body: { type: 'leave' } });
  assert.equal((await get(guest)).viewer.host, true);
  await check(403, 'GET', base, { token: host });
  let latest = (await get(guest)).game;
  let scripts = 0;
  for (let step = 0; step < 700 && !latest.winners; step++) {
    if (latest.active === 1) {
      const action = latest.legal.find(action => action.type === 'survey') ?? { type: 'anchor' };
      latest = (await move(guest, latest.revision, action)).room.game;
      scripts++;
    } else {
      await tickRooms();
      latest = (await get(guest)).game;
    }
  }
  assert(latest.winners?.length, 'a seeded automated room must terminate');
  assert(scripts > 0);
  assert(latest.tiles.some(tile => tile.surveyed_by !== null));
  const firstFrame = (await check(200, 'GET', base + '/replay?at=0', { token: sight })).json();
  assert.equal(firstFrame.tiles.filter(tile => tile.terrain === null).length, 10);
  const finalFrame = (await check(200, 'GET', base + '/replay', { token: sight })).json();
  assert.deepEqual(finalFrame, (await get(sight)).game);
  assert.equal(finalFrame.cargo, null);
  assert.equal(finalFrame.trade_history.length, 0);
  await check(400, 'GET', base + '/replay?at=99999', { token: sight });
  const record = JSON.parse(await readFile(resolve(directory, created.room.code + '.json'), 'utf8'));
  if (process.env.HARBOR_ROOM_EVIDENCE) {
    await writeFile(process.env.HARBOR_ROOM_EVIDENCE, JSON.stringify({
      route_checks: paths,
      result: {
        final_revision: finalFrame.revision, participants: finalFrame.players.length,
        scores: finalFrame.players.map(player => player.score), winners: finalFrame.winners,
        human_commands: scripts, earliest_fog_count: 10,
      },
      trace: { genesis: record.genesis, journal: record.journal, final_state: record.state, public: finalFrame },
    }));
  }
});

test('host rotates private invitations and the optional clock advances one turn', async t => {
  const directory = await mkdtemp(resolve('.agent-local/clock-'));
  process.env.HARBOR_DATA = directory;
  let now = 30_000;
  t.mock.method(Date, 'now', () => now);
  const { server, tickRooms, shutdownEngine } = await import('../server/index.mjs?clock');
  t.after(async () => { shutdownEngine(); await rm(directory, { recursive: true, force: true }); });
  const request = (method, path, options) => httpRequest(server, method, path, options);
  const created = (await request('POST', '/api/rooms', {
    body: { mode: 'regatta', clock: 30, local: false, visibility: 'private',
      captains: [{ name: 'Old Tide', kind: 'human' }, { name: 'New Tide', kind: 'human' }] },
  })).json();
  const room = '/api/rooms/' + created.room.code;
  const token = created.credentials[0].token;
  assert.equal(created.room.deadline, 60_000);
  const keys = (await request('POST', room + '/manage', { token, body: { type: 'rekey' } })).json().invites;
  assert.equal((await request('GET', room, { token: created.invites.spectator })).status, 403);
  assert.equal((await request('POST', room + '/claim', { body: { key: created.invites.player } })).status, 403);
  now = 60_000;
  await tickRooms();
  await tickRooms();
  const current = (await request('GET', room, { token: keys.spectator })).json();
  assert.equal(current.game.revision, 1);
  assert.equal(current.game.active, 1);
  assert.equal(current.deadline, 90_000);
  assert.equal(current.controls[1].kind, 'open');
  assert.equal(current.game.cargo, null);
  assert.equal((await request('POST', room + '/claim', { body: { key: keys.player } })).json().credential.seat, 1);
});
