import { randomBytes, createHash, timingSafeEqual } from 'node:crypto';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Engine, EngineFault } from './engine.mjs';
import { MAX_ROOMS, Store } from './store.mjs';

const MODES = new Set(['freight', 'soundings', 'lanterns', 'regatta']);
const ACTIONS = new Set(['sail', 'load', 'deliver', 'survey', 'light', 'check_in', 'anchor', 'offer', 'counter', 'accept', 'decline', 'cancel']);
const CLOCKS = new Set([0, 30, 60, 120]);
const ROOT = new URL('../', import.meta.url);
const BOT_RATE = Number(process.env.HARBOR_BOT_MS ?? 530);
const LIMIT_BODY = 8192;
const MAX_JOURNAL = 4096;
const port = Number(process.env.PORT ?? 7311);
const HOST = process.env.HOST ?? '127.0.0.1';
const store = new Store(process.env.HARBOR_DATA ?? fileURLToPath(new URL('data/rooms', ROOT)));
const engine = new Engine(process.env.HARBOR_ENGINE ?? fileURLToPath(new URL('target/release/hex-harbor', ROOT)));
const MODEL = process.env.HARBOR_MODEL ? JSON.parse(await readFile(process.env.HARBOR_MODEL, 'utf8')) : null;
const locks = new Map();
const viewCache = new Map();
const botWake = new Map();
const limits = new Map();

class HttpError extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

function requireValue(condition, message, status = 400) {
  if (!condition) throw new HttpError(status, message);
}

function hash(value) {
  return createHash('sha256').update(value).digest('hex');
}

function key() {
  return randomBytes(24).toString('base64url');
}

function same(tokenHash, supplied) {
  return !!tokenHash && timingSafeEqual(Buffer.from(tokenHash, 'hex'), Buffer.from(hash(supplied), 'hex'));
}

function bearer(req) {
  const value = req.headers.authorization ?? '';
  return /^Bearer [\w-]{32}$/.test(value) ? value.slice(7) : '';
}

function cleanName(value) {
  requireValue(typeof value === 'string', 'A captain name is required.');
  const name = value.trim();
  requireValue([...name].length >= 1 && [...name].length <= 24 && !/[\p{Cc}\p{Cf}]/u.test(name), 'Enter 1 to 24 printable characters.');
  return name;
}

function nextDeadline(clock, finished) {
  return clock && !finished ? Date.now() + clock * 1000 : null;
}

function serial(code, operation) {
  const previous = locks.get(code) ?? Promise.resolve();
  const current = previous.catch(() => {}).then(operation);
  locks.set(code, current);
  current.finally(() => { if (locks.get(code) === current) locks.delete(code); }).catch(() => {});
  return current;
}

function room(code) {
  const record = store.rooms.get(code);
  requireValue(record, 'Voyage not found.', 404);
  return record;
}

function role(record, token) {
  if (token) {
    const index = record.controls.findIndex(control => control.kind === 'human' && same(control.token, token));
    if (index >= 0) return { seat: index, host: record.host === index };
    if (same(record.spectatorKey, token)) return { seat: null, host: false };
  }
  requireValue(record.visibility === 'public', 'This voyage requires an invitation.', 403);
  return { seat: null, host: false };
}

async function scoped(record, viewer) {
  const identity = viewer.seat ?? 'spectators';
  const cacheKey = record.code + ':' + identity;
  let cached = viewCache.get(cacheKey);
  if (!cached || cached.revision !== record.state.revision) {
    const value = await engine.call({ op: 'observe', state: record.state, seat: viewer.seat });
    cached = { revision: record.state.revision, value };
    viewCache.set(cacheKey, cached);
  }
  return {
    code: record.code,
    visibility: record.visibility,
    local: record.local,
    viewer,
    controls: record.controls.map(control => ({ kind: control.kind })),
    deadline: record.deadline,
    clock: record.clock,
    commitment: record.commitment,
    replayLength: record.state.winners ? record.journal.length : null,
    game: cached.value,
  };
}

async function create(body) {
  requireValue(MODES.has(body.mode), 'Choose an available voyage.');
  requireValue(Array.isArray(body.captains) && body.captains.length >= 2 && body.captains.length <= 6, 'Choose two to six captains.');
  requireValue(body.visibility === 'private' || body.visibility === 'public', 'Choose a room visibility.');
  requireValue(CLOCKS.has(body.clock), 'Choose a supported turn clock.');
  requireValue(typeof body.local === 'boolean', 'Choose local or online play.');
  const captains = body.captains.map(captain => {
    requireValue(captain && (captain.kind === 'human' || captain.kind === 'bot'), 'Invalid captain role.');
    return { name: cleanName(captain.name), kind: captain.kind };
  });
  requireValue(captains[0].kind === 'human', 'The host needs the first helm.');
  requireValue(new Set(captains.map(captain => captain.name.toLowerCase())).size === captains.length, 'Captain names must be unique.');
  requireValue(store.rooms.size < MAX_ROOMS, 'This server has reached its room limit.', 429);
  const seed = randomBytes(4).readUInt32LE();
  const randomFog = randomBytes(8);
  const fog_key = [randomFog.readUInt32LE(0), randomFog.readUInt32LE(4)];
  const salt = key();
  let code;
  do {
    code = randomBytes(4).toString('hex').toUpperCase().replaceAll('0', 'Y').replaceAll('1', 'X');
  } while (store.rooms.has(code));
  const credentials = [];
  const controls = captains.map((captain, seat) => {
    if (captain.kind === 'bot') return { kind: 'bot' };
    if (seat !== 0 && !body.local) return { kind: 'open' };
    const token = key();
    credentials.push({ seat, token });
    return { kind: 'human', token: hash(token) };
  });
  const joinKey = key();
  const spectatorKey = key();
  const genesis = await engine.call({ op: 'new', mode: body.mode, seed, fog_key, names: captains.map(c => c.name) });
  const record = {
    format: 1, code, host: 0, visibility: body.visibility, local: body.local, clock: body.clock,
    deadline: nextDeadline(body.clock, false), controls, salt, commitment: hash('hex-harbor-v1:' + seed + ':' + fog_key.join(':') + ':' + salt),
    joinKey: hash(joinKey), spectatorKey: hash(spectatorKey), genesis, state: genesis,
    journal: [], requests: [],
  };
  await store.commit(record);
  return { credentials, invites: { player: joinKey, spectator: spectatorKey }, room: await scoped(record, { seat: 0, host: true }) };
}

async function claim(record, body) {
  requireValue(typeof body.key === 'string' && same(record.joinKey, body.key), 'Invalid invitation.', 403);
  requireValue(!record.state.winners, 'This voyage has already finished.', 409);
  const available = record.controls.findIndex((control, index) => control.kind === 'open' && (body.seat === undefined || body.seat === index));
  requireValue(available >= 0, 'There is no open helm for this invitation.', 409);
  const token = key();
  const controls = record.controls.slice();
  controls[available] = { kind: 'human', token: hash(token) };
  const updated = { ...record, controls, host: record.host ?? available };
  await store.commit(updated);
  return { credential: { seat: available, token }, room: await scoped(updated, { seat: available, host: updated.host === available }) };
}

async function advance(record, seat, action, request) {
  requireValue(record.journal.length < MAX_JOURNAL, 'The voyage reached its command limit.', 409);
  const state = await engine.call({ op: 'apply', state: record.state, seat, action });
  const deadline = state.turn === record.state.turn && !state.winners ? record.deadline : nextDeadline(record.clock, state.winners);
  const requests = request ? [...record.requests.slice(-191), request] : record.requests;
  const updated = { ...record, deadline, state, journal: [...record.journal, { seat, action }], requests };
  await store.commit(updated);
  if (seat === record.state.active && action.type !== 'offer') botWake.set(record.code, Date.now() + BOT_RATE);
  return updated;
}

async function move(record, viewer, body) {
  const seat = viewer.seat;
  requireValue(seat !== null, 'A spectator cannot give orders.', 403);
  requireValue(body.action && ACTIONS.has(body.action.type) && Number.isSafeInteger(body.revision) &&
    typeof body.id === 'string' && /^[\w-]{8,80}$/.test(body.id), 'Malformed order.');
  const fingerprint = hash(JSON.stringify({ action: body.action, revision: body.revision }));
  const prior = record.requests.find(request => request.id === body.id && request.seat === seat);
  if (prior) {
    requireValue(prior.fingerprint === fingerprint, 'That order ID was already used.', 409);
    return { duplicate: true, room: await scoped(record, viewer) };
  }
  requireValue(body.revision === record.state.revision, 'The voyage advanced. Review the new position and try again.', 409);
  const updated = await advance(record, seat, body.action, { id: body.id, seat, fingerprint });
  return { duplicate: false, room: await scoped(updated, viewer) };
}

async function manage(record, viewer, body) {
  if (body.type === 'leave') {
    requireValue(viewer.seat !== null, 'Only captains can leave a helm.', 403);
    const controls = record.controls.slice();
    controls[viewer.seat] = { kind: 'bot' };
    let host = record.host;
    if (viewer.host) {
      host = controls.findIndex(control => control.kind === 'human');
      if (host < 0) host = null;
    }
    await store.commit({ ...record, host, controls });
    return { left: true };
  }
  requireValue(viewer.host, 'Only the host can manage helms.', 403);
  if (body.type === 'rekey') {
    const player = key();
    const spectator = key();
    await store.commit({ ...record, joinKey: hash(player), spectatorKey: hash(spectator) });
    return { invites: { player, spectator } };
  }
  requireValue(body.type === 'seat' && Number.isInteger(body.seat) && body.seat >= 0 &&
    body.seat < record.controls.length && body.seat !== record.host &&
    ['open', 'bot'].includes(body.kind), 'Unsupported helm update.');
  const controls = record.controls.slice();
  controls[body.seat] = { kind: body.kind };
  const updated = { ...record, controls };
  await store.commit(updated);
  return { room: await scoped(updated, viewer) };
}

async function tick(code) {
  const record = room(code);
  const state = record.state;
  if (state.winners || record.journal.length >= MAX_JOURNAL) return;
  const current = state.active;
  if (record.deadline !== null && record.deadline <= Date.now()) {
    await advance(record, current, { type: 'anchor' });
    return;
  }
  for (const offer of state.offers) {
    if (record.controls[offer.to].kind !== 'bot') continue;
    const action = await engine.call({ op: 'bot', state, seat: offer.to, radio: true, propose: false, model: MODEL });
    if (action) {
      await advance(record, offer.to, action);
      return;
    }
  }
  if (record.controls[current].kind !== 'bot' || (botWake.get(code) ?? 0) > Date.now()) return;
  const offer = await engine.call({ op: 'bot', state, seat: current, radio: true, propose: true, model: MODEL });
  if (offer) {
    await advance(record, current, offer);
    botWake.set(code, Date.now() + BOT_RATE * 3);
    return;
  }
  const action = await engine.call({ op: 'bot', state, seat: current, radio: false, propose: false, model: MODEL });
  await advance(record, current, action ?? { type: 'anchor' });
}

async function readBody(req) {
  requireValue(req.headers['content-type']?.split(';')[0] === 'application/json', 'Use an application/json body.', 415);
  requireValue(Number(req.headers['content-length'] ?? '0') <= LIMIT_BODY, 'Order is too large.', 413);
  let length = 0;
  const chunks = [];
  for await (const chunk of req) {
    length += chunk.length;
    if (length > LIMIT_BODY) throw new HttpError(413, 'Order is too large.');
    chunks.push(chunk);
  }
  let body;
  try { body = JSON.parse(Buffer.concat(chunks).toString('utf8')); } catch {
    throw new HttpError(400, 'Invalid JSON order.');
  }
  requireValue(body && typeof body === 'object' && !Array.isArray(body), 'Use a JSON object.');
  return body;
}

const staticPaths = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/app.js', ['app.js', 'text/javascript; charset=utf-8']],
  ['/board.js', ['board.js', 'text/javascript; charset=utf-8']],
  ['/contract.js', ['contract.js', 'text/javascript; charset=utf-8']],
  ['/setup-draft.js', ['setup-draft.js', 'text/javascript; charset=utf-8']],
  ['/style.css', ['style.css', 'text/css; charset=utf-8']],
  ['/mark.svg', ['mark.svg', 'image/svg+xml']],
]);
const files = new Map();
for (const [path, [name, type]] of staticPaths) {
  files.set(path, { bytes: await readFile(new URL('dist/' + name, ROOT)), type });
}

function rate(req) {
  const identity = req.socket.remoteAddress ?? '?';
  const now = Date.now();
  if (limits.size > 1024) {
    for (const [address, record] of limits) if (now - record.start >= 60_000) limits.delete(address);
    requireValue(limits.size <= 1024, 'Request rate limit reached.', 429);
  }
  let record = limits.get(identity);
  if (!record || now - record.start >= 60_000) {
    record = { start: now, count: 0 };
    limits.set(identity, record);
  }
  record.count += 1;
  requireValue(record.count <= 900, 'Request rate limit reached.', 429);
}

async function dispatch(req, res) {
  const url = new URL(req.url, 'http://localhost');
  if (req.method === 'GET' && files.has(url.pathname)) {
    const { bytes, type } = files.get(url.pathname);
    res.writeHead(200, { 'Content-Type': type });
    res.end(bytes);
    return undefined;
  }
  rate(req);
  if (req.method === 'GET' && url.pathname === '/api/health') return { ok: true, rules: 1 };
  if (req.method === 'POST' && url.pathname === '/api/rooms') return serial('create', async () => create(await readBody(req)));
  const match = /^\/api\/rooms\/([A-Z2-9]{8})(?:\/(move|claim|manage|replay))?$/.exec(url.pathname);
  requireValue(match, 'No route at this address.', 404);
  const [, code, path] = match;
  const token = bearer(req);
  if (req.method === 'GET' && path === undefined) {
    const record = room(code);
    return scoped(record, role(record, token));
  }
  if (req.method === 'GET' && path === 'replay') {
    const record = room(code);
    role(record, token);
    requireValue(record.state.winners, 'Replay unlocks when the voyage ends.', 409);
    const at = Number(url.searchParams.get('at') ?? record.journal.length);
    requireValue(Number.isInteger(at) && at >= 0 && at <= record.journal.length, 'Invalid replay frame.');
    return engine.call({ op: 'replay', genesis: record.genesis, journal: record.journal, at });
  }
  requireValue(req.method === 'POST' && path && path !== 'replay', 'Method is not available.', 405);
  const body = await readBody(req);
  return serial(code, async () => {
    const record = room(code);
    if (path === 'claim') return claim(record, body);
    const viewer = role(record, token);
    if (path === 'move') return move(record, viewer, body);
    return manage(record, viewer, body);
  });
}

await store.load();
export const server = createServer(async (req, res) => {
  res.setHeader('Cache-Control', 'no-store');
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.setHeader('Referrer-Policy', 'no-referrer');
  res.setHeader('Content-Security-Policy', "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; frame-ancestors 'none'; base-uri 'none'");
  try {
    const value = await dispatch(req, res);
    if (value !== undefined) {
      res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
      res.end(JSON.stringify(value));
    }
  } catch (error) {
    if (res.destroyed) return;
    const status = error instanceof HttpError ? error.status : error instanceof EngineFault ? 503
      : error instanceof Error && /^\/api\/rooms\/[A-Z2-9]{8}\/move$/.test(req.url) && !('code' in error) ? 422 : 500;
    if (status === 500) console.error(error);
    res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8' });
    res.end(JSON.stringify({ error: status === 500 ? 'The voyage service encountered a problem.' : error.message }));
  }
});
server.requestTimeout = 7000;
server.headersTimeout = 5000;
server.maxHeadersCount = 32;
server.maxConnections = 128;

export async function tickRooms() {
  const work = [];
  for (const [code, record] of store.rooms) {
    if (!record.state.winners && !locks.has(code)) {
      if (!record.state.offers.length && record.controls[record.state.active].kind !== 'bot' &&
        (record.deadline === null || record.deadline > Date.now())) continue;
      work.push(serial(code, () => tick(code)));
    }
  }
  await Promise.all(work);
}

export function shutdownEngine() {
  engine.close();
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const timer = setInterval(() => {
    tickRooms().catch(error => console.error('Background voyage tick:', error.message));
  }, 225);
  timer.unref();
  server.on('error', error => {
    console.error('Could not listen on ' + HOST + ':' + port + ' (' + error.code + ').');
    clearInterval(timer);
    shutdownEngine();
    process.exitCode = 1;
  });
  server.listen(port, HOST, () => console.log('Hex Harbor listening at http://' + HOST + ':' + server.address().port));
  function stop() {
    clearInterval(timer);
    server.close(shutdownEngine);
    server.closeIdleConnections();
  }
  process.on('SIGINT', stop);
  process.on('SIGTERM', stop);
}
