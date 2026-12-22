export function createHarborRooms(native, storage, now = Date.now) {
  const roomPrefix = 'hex-harbor-portable-room:';
  const rooms = new Map();
  const alphabet = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  const key = (length = 24) => Array.from(crypto.getRandomValues(new Uint8Array(length)), byte => alphabet[byte % alphabet.length]).join('');
  const json = (value, status = 200) => ({
    ok: status < 400, status, json: async () => value,
  });

  class LocalError extends Error {
    constructor(status, message) { super(message); this.status = status; }
  }
  function check(condition, message, status = 400) {
    if (!condition) throw new LocalError(status, message);
  }
  function invoke(op) {
    const result = native.call(op);
    if (!result.ok) throw new LocalError(422, result.error);
    return result.value;
  }

  function save(room) {
    rooms.set(room.code, room);
    if (storage) {
      try {
        // This flag describes the current session, not the persisted record.
        const { temporary, ...record } = room;
        storage.setItem(roomPrefix + room.code, JSON.stringify(record));
        room.temporary = false;
      }
      catch { room.temporary = true; }
    } else room.temporary = true;
  }
  function load(code) {
    if (rooms.has(code)) return rooms.get(code);
    let record;
    try { record = JSON.parse(storage?.getItem(roomPrefix + code) ?? 'null'); }
    catch { record = null; }
    check(record?.code === code && record.state?.rules === 1 && Array.isArray(record.journal), 'Voyage not found.', 404);
    record.temporary = false;
    rooms.set(code, record);
    return record;
  }

  function advance(room, seat, action, id, previous) {
    check(room.journal.length < 4096, 'The voyage reached the order limit.', 409);
    const next = invoke({ op: 'apply', state: room.state, seat, action });
    if (next.turn !== room.state.turn || next.winners) {
      room.deadline = room.clock && !next.winners ? now() + room.clock * 1000 : null;
    }
    room.state = next;
    room.journal.push({ seat, action });
    if (id) room.requests = [...room.requests.slice(-63), { id, seat, previous }];
    save(room);
  }

  function scoped(room, seat) {
    const view = invoke({ op: 'observe', state: room.state, seat });
    return {
      code: room.code, local: true, visibility: 'private',
      viewer: { seat, host: seat === room.host }, controls: room.controls.map(({ kind }) => ({ kind })),
      clock: room.clock, deadline: room.deadline,
      commitment: room.commitment,
      temporary: !!room.temporary,
      replayLength: room.state.winners ? room.journal.length : null,
      game: view,
    };
  }

  async function create(body) {
    check(['freight', 'soundings', 'lanterns', 'regatta'].includes(body.mode), 'Choose an available voyage.');
    check(body.local === true, 'This edition supports a local table.');
    check([0, 30, 60, 120].includes(body.clock), 'Choose a supported clock.');
    check(Array.isArray(body.captains) && body.captains.length >= 2 && body.captains.length <= 6 &&
      body.captains[0]?.kind === 'human' &&
      body.captains.every(captain => ['human', 'bot'].includes(captain?.kind)), 'Choose two to six captains with a human host.');
    const names = body.captains.map(captain => String(captain.name).trim());
    check(new Set(names.map(name => name.toLowerCase())).size === names.length, 'Captain names must be unique.');
    const credentials = [];
    const controls = body.captains.map((captain, seat) => {
      if (captain.kind === 'bot') return { kind: 'bot' };
      const token = key(32);
      credentials.push({ seat, token });
      return { kind: 'human', token };
    });
    const [seed, first, second] = crypto.getRandomValues(new Uint32Array(3));
    const state = invoke({ op: 'new', mode: body.mode, seed, fog_key: [first, second], names });
    const clock = body.clock;
    const room = {
      code: key(8), controls, host: 0, clock,
      deadline: clock ? now() + clock * 1000 : null,
      commitment: key(24), genesis: state, state, journal: [], requests: [],
    };
    save(room);
    return json({ room: scoped(room, 0), credentials });
  }

  function expireTurn(room) {
    if (room.state.winners || room.deadline === null || room.deadline > now()) return false;
    advance(room, room.state.active, { type: 'anchor' });
    return true;
  }

  function tick(room) {
    if (expireTurn(room) || room.state.winners) return;
    const state = room.state;
    for (const quote of state.offers) {
      if (room.controls[quote.to].kind !== 'bot') continue;
      const reply = invoke({ op: 'bot', state, seat: quote.to, radio: true, propose: false });
      if (reply) { advance(room, quote.to, reply); return; }
    }
    const seat = state.active;
    if (room.controls[seat].kind !== 'bot') return;
    const offer = invoke({ op: 'bot', state, seat, radio: true, propose: true });
    const action = offer ?? invoke({ op: 'bot', state, seat, radio: false, propose: false }) ?? { type: 'anchor' };
    advance(room, seat, action);
  }

  async function dispatch(path, options = {}) {
    try {
      const method = options.method ?? 'GET';
      const body = options.body ? JSON.parse(options.body) : {};
      if (path === '/api/rooms' && method === 'POST') return await create(body);
      const [route, search] = path.split('?');
      const match = /^\/api\/rooms\/([A-Z2-9]{8})(?:\/(move|manage|replay))?$/.exec(route);
      check(match, 'Unknown route.', 404);
      const [, code, task] = match;
      const room = load(code);
      const token = options.headers?.Authorization?.slice(7);
      const seat = room.controls.findIndex(control => control.kind === 'human' && control.token === token);
      check(seat >= 0, 'This browser cannot access that helm.', 403);
      if (task === undefined && method === 'GET') {
        if (now() - (room.lastTick ?? 0) >= 550) {
          room.lastTick = now();
          tick(room);
        }
        return json(scoped(room, seat));
      }
      if (task === 'move' && method === 'POST') {
        // Match the server's bounded identifier contract before any mutation.
        check(typeof body.id === 'string' && /^[\w-]{8,80}$/.test(body.id), 'Malformed order.');
        const previous = JSON.stringify([body.action, body.revision]);
        const duplicate = room.requests.find(request => request.id === body.id && request.seat === seat);
        if (duplicate) {
          check(previous === duplicate.previous, 'That order ID was already used.', 409);
          return json({ duplicate: true, room: scoped(room, seat) });
        }
        check(body.revision === room.state.revision, 'The voyage advanced. Try your order again.', 409);
        check(!expireTurn(room), 'The turn clock expired. The helm has passed.', 409);
        advance(room, seat, body.action, body.id, previous);
        return json({ duplicate: false, room: scoped(room, seat) });
      }
      if (task === 'manage' && method === 'POST') {
        if (body.type === 'leave') {
          check(room.controls.some((control, index) => index !== seat && control.kind === 'human'),
            'Keep one human helm at this table.');
          room.controls[seat] = { kind: 'bot' };
          if (room.host === seat) room.host = room.controls.findIndex(control => control.kind === 'human');
          save(room);
          return json({ left: true });
        }
        check(room.host === seat, 'Only the host can manage helms.', 403);
        check(body.type === 'seat' && body.kind === 'bot' && room.controls[body.seat] && body.seat !== seat,
          'That seat change is unavailable.');
        room.controls[body.seat] = { kind: 'bot' };
        save(room);
        return json({ room: scoped(room, seat) });
      }
      if (task === 'replay' && method === 'GET') {
        check(room.state.winners, 'Replay unlocks when the voyage ends.', 409);
        const at = Number(new URLSearchParams(search).get('at') ?? room.journal.length);
        check(Number.isInteger(at) && at >= 0 && at <= room.journal.length, 'Invalid replay frame.');
        return json(invoke({ op: 'replay', genesis: room.genesis, journal: room.journal, at }));
      }
      throw new LocalError(404, 'Unknown route.');
    } catch (error) {
      if (error instanceof LocalError) return json({ error: error.message }, error.status);
      throw error;
    }
  }
  return dispatch;
}
