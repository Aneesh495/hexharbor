import { Board } from './board.js';
import { retainHiddenCaptains, type CaptainDraft } from './setup-draft.js';
import { COLORS, DOCKS, GOODS, GOODS_MARK, MODES, type Action, type Credential, type Goods, type Mode, type Offer, type Room, type Session, type Tile, type View } from './contract.js';

const byId = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const setup = byId<HTMLDialogElement>('setup-dialog');
const guide = byId<HTMLDialogElement>('guide-dialog');
const roomDialog = byId<HTMLDialogElement>('room-dialog');
const tradeDialog = byId<HTMLDialogElement>('trade-dialog');
const handoff = byId<HTMLDialogElement>('handoff-dialog');
const helm = byId('helm');
const storeKey = 'hex-harbor-v1';
const names = ['Captain', 'Mira', 'Rowan', 'Nell', 'Iona', 'Ash'];
const coolDown = 750;
let room: Room | null = null;
let session: Session | null = null;
let selected: number | null = null;
let submitting = false;
let refreshing = false;
let hiddenHold = false;
let setupMode: Mode = 'freight';
let setupCaptains: CaptainDraft[] = [];
let counterOffer: Offer | null = null;
let passingTo: Credential | null = null;
let replay: View | null = null;
let replayTicket = 0;
let zoom = 1;

function escape(value: string) {
  return value.replace(/[&<>"']/g, character => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[character]!);
}

class RequestError extends Error {
  constructor(message: string, public readonly status: number) { super(message); }
}

async function call<T>(path: string, { body, token = session?.token, method }: { body?: unknown; token?: string; method?: string } = {}): Promise<T> {
  const headers: Record<string, string> = {};
  if (token) headers.Authorization = 'Bearer ' + token;
  if (body !== undefined) headers['Content-Type'] = 'application/json';
  const response = await fetch(path, {
    method: method ?? (body === undefined ? 'GET' : 'POST'),
    body: body === undefined ? undefined : JSON.stringify(body),
    headers,
    signal: AbortSignal.timeout(6000),
  });
  const value = await response.json();
  if (!response.ok) throw new RequestError(value.error ?? 'The harbor is unavailable.', response.status);
  return value as T;
}

function report(message: string) { byId('message').textContent = message; }
function errorText(error: unknown) { return error instanceof Error ? error.message : 'The harbor is unavailable.'; }

function save(value: Session | null) {
  session = value;
  try {
    if (value) localStorage.setItem(storeKey, JSON.stringify(value));
    else localStorage.removeItem(storeKey);
  } catch {
    if (value) report('This browser cannot save your helm for later.');
  }
}

function snapshot(roomValue: Room, nextSession?: Session) {
  if (nextSession) {
    save(nextSession);
    if (roomValue.code !== room?.code) {
      selected = null;
      replay = null;
    }
  }
  room = roomValue;
  render();
}

function currentTile(game: View) {
  return game.tiles[game.players[game.seat ?? game.active].tile];
}

function annotation(tile: Tile, game: View) {
  if (tile.dock !== null) {
    const dock = game.markets[tile.dock];
    return DOCKS[tile.dock] + ' · Exports ' + GOODS[dock.supply_good] + ' (' + dock.stock + ') · Imports ' + GOODS[dock.demand_good];
  }
  if (tile.terrain === 'reef') return 'Reef · costs ' + (game.round % 2 === 0 ? 3 : 2) + ' action points to enter';
  if (tile.terrain === 'beacon') return 'Beacon ' + ((tile.marker ?? 0) + 1) + (tile.lit_by === null ? ' · unlit' : ' · lit');
  if (tile.terrain === 'buoy') return 'Race buoy ' + ((tile.marker ?? 0) + 1);
  if (tile.terrain === 'island') return 'Island · impassable';
  if (tile.terrain === null) return 'Uncharted water · survey from a neighboring hex';
  return tile.terrain === 'current' ? 'Current · costs 1 action point' : 'Open water · costs 1 action point';
}

const board = new Board(byId<HTMLCanvasElement>('chart'), byId('hex-targets'), (tile, direct) => {
  const game = replay ?? room?.game;
  if (!game) return;
  selected = tile.id;
  renderChart(game);
  const order = game.legal.find(action => (action.type === 'sail' && action.to === tile.id)
    || (action.type === 'survey' && action.tile === tile.id));
  if (direct && order && !hiddenHold) void send(order);
});

function renderChart(game: View) {
  const position = game.tiles[selected ?? currentTile(game).id];
  board.show(game, position.id);
  byId('hex-info').textContent = annotation(position, game);
}

function updateClock() {
  const clock = document.getElementById('turn-clock');
  if (clock && room?.deadline) clock.textContent = Math.max(0, Math.ceil((room.deadline - Date.now()) / 1000)) + 's';
}

function renderHelm(game: View, activeRoom: Room) {
  const focused = document.activeElement as HTMLElement | null;
  const oldFocus = focused?.dataset.order;
  if (replay) {
    helm.innerHTML = '<div class="helm-tag">Public view</div><h2 id="helm-heading">Voyage replay</h2><p>Frame ' + game.revision +
      ' of ' + activeRoom.replayLength + '</p><label for="replay-range">Replay frame</label><input type="range" id="replay-range" min="0" max="' +
      activeRoom.replayLength + '" value="' + game.revision + '"><div class="orders"><button class="button" data-order="prev" ' +
      (game.revision === 0 ? 'disabled' : '') + '>‹ Previous</button><button class="button" data-order="next" ' +
      (game.revision === activeRoom.replayLength ? 'disabled' : '') + '>Next ›</button><button class="button end" data-order="exit-replay">Exit replay</button></div>';
    const slider = byId<HTMLInputElement>('replay-range');
    slider.addEventListener('change', () => void openReplay(Number(slider.value)));
    if (focused?.id === 'replay-range' || oldFocus === 'replay') {
      slider.focus({ preventScroll: true });
    } else if (oldFocus === 'prev' || oldFocus === 'next') {
      const nextFocus = helm.querySelector<HTMLButtonElement>('[data-order="' + oldFocus + '"]:not(:disabled)');
      (nextFocus ?? slider).focus({ preventScroll: true });
    }
    return;
  }
  if (game.winners) {
    const winner = game.winners.map(seat => escape(game.players[seat].name)).join(' &amp; ');
    helm.innerHTML = '<div class="helm-tag">Voyage complete</div><h2 id="helm-heading">' + winner + '</h2><p>' +
      (game.winners.length > 1 ? 'Shared first place' : 'First place') + '</p><div class="orders"><button class="button" data-order="replay">Watch replay</button>' +
      '<button class="button primary" data-order="rematch">Rematch</button></div>';
    return;
  }
  const own = game.active === game.seat && !hiddenHold;
  const state = activeRoom.controls[game.active].kind;
  const activeName = escape(game.players[game.active].name);
  const heading = own ? 'Your turn' : activeName + ' at the helm';
  const context = own ? 'Sail to a highlighted hex or work at your current location.' :
    state === 'open' ? 'This helm is waiting for a captain.' : state === 'bot' ? 'The bot is plotting a course.' : 'Waiting for the active captain.';
  const hand = game.cargo && !hiddenHold ? '<div class="cargo" aria-label="Your cargo">' + GOODS.map((name, index) =>
    '<div class="crate"><span>' + GOODS_MARK[index] + ' ' + name + '</span><strong>' + game.cargo![index] + '</strong></div>').join('') + '</div>' : '';
  const nearby = currentTile(game);
  const actions: { id: string; mark: string; label: string }[] = [
    { id: 'load', mark: '↓', label: 'Load cargo' }, { id: 'deliver', mark: '↑', label: 'Deliver cargo' },
  ];
  if (game.mode === 'lanterns') actions.push({ id: 'light', mark: '✧', label: 'Light beacon' });
  if (game.mode === 'regatta') actions.push({ id: 'check_in', mark: '⚑', label: 'Check in' });
  const canDo = (id: string) => own && !submitting && game.legal.some(action => action.type === id);
  const pass = session?.credentials?.find(credential => credential.seat === game.active && credential.seat !== game.seat);
  helm.innerHTML = '<div class="helm-tag"><span style="color:' + COLORS[game.active] + '">●</span>' +
    (game.seat === null ? 'Spectator' : 'Captain’s helm') + '</div><h2 id="helm-heading">' + heading + '</h2><p>' + context + '</p>' +
    '<div class="pips"><div aria-hidden="true">' + Array.from({ length: 4 }, (_, index) => '<i class="' +
    (index < game.points ? 'filled' : '') + '"></i>').join('') + '</div><span>' + game.points + ' / 4 action points' +
    (activeRoom.deadline ? ' · <span id="turn-clock"></span>' : '') + '</span></div>' + hand +
    '<div class="orders">' + actions.map(item => '<button type="button" class="button" data-order="' + item.id + '" ' +
      (canDo(item.id) ? '' : 'disabled') + '><span aria-hidden="true">' + item.mark + '</span> ' + item.label + '</button>').join('') +
    (own ? '<button type="button" class="button primary end" data-order="anchor" ' + (submitting ? 'disabled' : '') +
      '>End turn <span aria-hidden="true">›</span></button>' : '') +
    (pass ? '<button type="button" class="button primary full" data-order="pass">Pass to ' + escape(game.players[pass.seat].name) + '</button>' : '') +
    '</div>' + (game.seat !== null && nearby.dock !== null ?
      '<p class="small" style="margin-top:10px">Moored at ' + DOCKS[nearby.dock] + '</p>' : '');
  if (oldFocus) helm.querySelector<HTMLElement>('[data-order="' + oldFocus + '"]:not(:disabled)')?.focus({ preventScroll: true });
}

function goodsText(goods: Goods) {
  return goods.map((quantity, index) => quantity ? quantity + ' ' + GOODS[index].toLowerCase() : '').filter(Boolean).join(' + ');
}

function renderTrades(game: View) {
  const activeRoom = room!;
  const button = byId<HTMLButtonElement>('trade-open');
  button.disabled = !game.cargo || hiddenHold || !!game.winners || !game.cargo.some(Boolean) || submitting || !!replay;
  const cards = hiddenHold ? [] : game.offers.map(offer => {
    const toMe = offer.to === game.seat;
    const who = game.players[toMe ? offer.from : offer.to].name;
    const quote = toMe ? 'Offers ' + goodsText(offer.give) + ' for ' + goodsText(offer.take) :
      'You offer ' + goodsText(offer.give) + ' for ' + goodsText(offer.take);
    return '<div class="trade-card"><strong>' + (toMe ? 'From ' : 'To ') + escape(who) + '</strong><p>' + escape(quote) +
      '</p><div class="trade-buttons">' + (toMe ? ['accept', 'counter', 'decline'] : ['cancel']).map(kind =>
        '<button type="button" class="button small-button' + (kind === 'accept' ? ' primary' : '') + '" data-trade="' + kind +
        '" data-id="' + offer.id + '">' + kind[0].toUpperCase() + kind.slice(1) + '</button>').join('') + '</div></div>';
  });
  const history = !hiddenHold && game.trade_history.length ? '<details class="trade-history"><summary>Offer history (' +
    game.trade_history.length + ')</summary><ul>' + game.trade_history.map(({ offer, disposition }) =>
      '<li>' + escape(activeRoom.game.players[offer.from].name) + ' → ' + escape(activeRoom.game.players[offer.to].name) +
        ' · ' + escape(disposition) + ' · ' + goodsText(offer.give) + ' for ' + goodsText(offer.take) + '</li>').join('') + '</ul></details>' : '';
  const list = byId('trades');
  const wasOpen = list.querySelector('details')?.open ?? false;
  list.innerHTML = (cards.length ? cards.join('') : '<p>' + (game.seat === null || hiddenHold ?
    'Offers are visible to the captains involved.' : 'No open offers. Quotes expire when the current turn ends.') + '</p>') + history;
  const details = list.querySelector('details');
  if (details && wasOpen) details.open = true;
}

function render() {
  if (!room) return;
  const game = replay ?? room.game;
  const mode = MODES[game.mode];
  byId('room-open').hidden = false;
  byId('voyage-meta').textContent = replay ? 'Voyage replay' : room.local ? 'Local voyage' : 'Room ' + room.code + ' · ' +
    (room.visibility === 'public' ? 'Public viewing' : 'Invite only');
  byId('voyage-title').textContent = mode.label;
  byId('voyage-goal').textContent = mode.objective + '.';
  byId('tide').innerHTML = '<span class="wave" aria-hidden="true">≋</span><span><strong>' +
    (game.round % 2 === 0 ? 'Low tide' : 'High tide') + '</strong> · Round ' + game.round + ' / ' + mode.season + '</span>';
  renderChart(game);
  renderHelm(game, room);
  byId('captain-count').textContent = game.players.length + ' helms';
  byId('captains').innerHTML = game.players.map((player, seat) => {
    const kind = room!.controls[seat].kind;
    const suffix = seat === game.seat && !hiddenHold ? 'You' : kind === 'bot' ? 'Bot' : kind === 'open' ? 'Open' : 'Player';
    return '<li class="' + (seat === game.active && !game.winners ? 'active-seat' : '') + '"><span class="seat-dot" style="background:' +
      COLORS[seat] + '"></span><span class="seat-name" title="' + escape(player.name) + '">' + escape(player.name) + '<span>' +
      suffix + '</span></span><strong>' + player.score + '<small>pts</small></strong></li>';
  }).join('');
  byId('log').innerHTML = [...game.events].reverse().map(event =>
    '<li><span class="seat-dot" aria-hidden="true" style="background:' + (event.seat === null ? '#91a9a8' : COLORS[event.seat]) +
    '"></span>' + escape(event.message) + '</li>').join('');
  renderTrades(game);
  updateClock();
}

async function refresh() {
  if (!session || !room || refreshing || submitting || replay || document.hidden) return;
  const before = session;
  refreshing = true;
  try {
    const value = await call<Room>('/api/rooms/' + before.code, { token: before.token });
    if (before === session && room && value.game.revision >= room.game.revision &&
      (value.game.revision !== room.game.revision || JSON.stringify(value.controls) !== JSON.stringify(room.controls) ||
        value.viewer.host !== room.viewer.host || value.viewer.seat !== room.viewer.seat)) snapshot(value);
  } catch (error) {
    if (session === before) report(errorText(error));
  } finally { refreshing = false; }
}

async function send(action: Action, showError = true) {
  if (submitting || !room || !session || replay || hiddenHold) return false;
  const before = session;
  const path = '/api/rooms/' + before.code + '/move';
  const body = { action, id: [...crypto.getRandomValues(new Uint8Array(16))].map(value => value.toString(16).padStart(2, '0')).join(''), revision: room.game.revision };
  submitting = true;
  if (showError) report('');
  try {
    let result: { room: Room };
    try {
      result = await call(path, { body, token: before.token });
    } catch (error) {
      if (error instanceof RequestError) throw error;
      result = await call(path, { body, token: before.token });
    }
    if (session === before) {
      if (action.type === 'sail') selected = action.to;
      if (action.type === 'anchor') {
        const pass = before.credentials?.find(credential => credential.seat === result.room.game.active && credential.seat !== result.room.game.seat);
        if (pass && !result.room.game.winners) passHelm(pass, result.room);
      }
      snapshot(result.room);
    }
    return true;
  } catch (error) {
    if (session === before) {
      if (showError) report(errorText(error)); else byId('trade-error').textContent = errorText(error);
      if (error instanceof RequestError && error.status === 409) {
        submitting = false;
        await refresh();
      }
    }
    return false;
  } finally {
    submitting = false;
    render();
  }
}

function passHelm(credential: Credential, activeRoom = room!) {
  passingTo = credential;
  hiddenHold = true;
  byId('handoff-message').textContent = 'Give the screen to ' + activeRoom.game.players[credential.seat].name +
    '. Their cargo will appear after they confirm.';
  if (!handoff.open) handoff.showModal();
  render();
}

byId('handoff-confirm').addEventListener('click', async () => {
  if (!session || !passingTo || !room) return;
  const token = passingTo.token;
  try {
    const newRoom = await call<Room>('/api/rooms/' + session.code, { token });
    passingTo = null;
    hiddenHold = false;
    selected = null;
    snapshot(newRoom, { ...session, token });
    handoff.close();
  } catch (error) { byId('handoff-message').textContent = errorText(error); }
});

handoff.addEventListener('close', () => {
  passingTo = null;
  hiddenHold = false;
  render();
});

async function openReplay(at: number) {
  if (!room || !session) return;
  const before = session;
  const ticket = ++replayTicket;
  const current = () => session === before && ticket === replayTicket;
  try {
    const view = await call<View>('/api/rooms/' + before.code + '/replay?at=' + at, { token: before.token });
    if (!current()) return;
    replay = view;
    selected = null;
    render();
  } catch (error) {
    if (current()) report(errorText(error));
  }
}

helm.addEventListener('click', event => {
  const order = (event.target as HTMLElement).closest<HTMLButtonElement>('button[data-order]')?.dataset.order;
  if (!order || !room) return;
  if (order === 'replay') void openReplay(0);
  else if (order === 'prev' || order === 'next') void openReplay((replay?.revision ?? 0) + (order === 'prev' ? -1 : 1));
  else if (order === 'exit-replay') {
    replayTicket++;
    replay = null;
    render();
  } else if (order === 'rematch') openSetup(true);
  else if (order === 'pass') {
    const credential = session?.credentials?.find(credential => credential.seat === room!.game.active);
    if (credential) passHelm(credential);
  } else if (order === 'load' || order === 'deliver' || order === 'light' || order === 'check_in' || order === 'anchor') {
    void send({ type: order });
  }
});

function openOffer(offer: Offer | null) {
  if (!room || room.game.seat === null) return;
  counterOffer = offer;
  byId('trade-title').textContent = offer ? 'Counteroffer' : 'New offer';
  const player = room.game.seat;
  const recipient = byId<HTMLSelectElement>('trade-recipient');
  recipient.innerHTML = room.game.players.map((candidate, seat) =>
    seat !== player && room!.controls[seat].kind !== 'open' && (room!.game.active === player || room!.game.active === seat) ?
      '<option value="' + seat + '">' + escape(candidate.name) + '</option>' : '').join('');
  if (offer) recipient.value = String(offer.from);
  recipient.disabled = !!offer;
  byId('trade-quantities').innerHTML = ['give', 'take'].map(kind =>
    '<fieldset><legend>' + (kind === 'give' ? 'You give' : 'You request') + '</legend>' +
    GOODS.map((good, index) => '<label>' + good + '<input id="trade-' + kind + '-' + index +
      '" type="number" min="0" max="3" value="0" inputmode="numeric" required></label>').join('') + '</fieldset>').join('');
  byId('trade-error').textContent = '';
  tradeDialog.showModal();
}

byId('trade-open').addEventListener('click', () => openOffer(null));
byId('trades').addEventListener('click', event => {
  const button = (event.target as HTMLElement).closest<HTMLButtonElement>('button[data-trade]');
  if (!button || !room || submitting) return;
  const kind = button.dataset.trade;
  const id = Number(button.dataset.id);
  if (kind === 'counter') {
    const offer = room.game.offers.find(offer => offer.id === id);
    if (offer) openOffer(offer);
  } else if (kind === 'accept' || kind === 'cancel' || kind === 'decline') void send({ type: kind, id });
});

byId('trade-form').addEventListener('submit', async event => {
  event.preventDefault();
  const read = (kind: string) => GOODS.map((_, index) => Number(byId<HTMLInputElement>('trade-' + kind + '-' + index).value)) as Goods;
  const give = read('give');
  const take = read('take');
  const action: Action = counterOffer ? { type: 'counter', id: counterOffer.id, give, take }
    : { type: 'offer', to: Number(byId<HTMLSelectElement>('trade-recipient').value), give, take };
  byId('trade-error').textContent = '';
  if (await send(action, false)) tradeDialog.close();
});

function renderModeCards() {
  byId('mode-grid').innerHTML = (Object.entries(MODES) as [Mode, typeof MODES[Mode]][]).map(([id, info]) =>
    '<button type="button" class="mode-card" data-mode="' + id + '" aria-pressed="' + (setupMode === id) +
    '"><strong><b aria-hidden="true">' + info.mark + '</b>' + info.label + '</strong><small>' + info.description + '</small></button>').join('');
}

function renderSetupSeats(prefill = false) {
  const count = Number(byId<HTMLSelectElement>('setup-count').value);
  const sections = byId('setup-captains');
  const current = [...sections.querySelectorAll<HTMLInputElement>('input')];
  const kinds = [...sections.querySelectorAll<HTMLSelectElement>('select')];
  if (prefill) setupCaptains = [];
  else setupCaptains = retainHiddenCaptains(setupCaptains, current.map((input, index) => ({
    name: input.value, kind: kinds[index].value,
  })));
  sections.innerHTML = Array.from({ length: count }, (_, index) => {
    const name = prefill ? room?.game.players[index]?.name : setupCaptains[index]?.name;
    const human = prefill ? room?.controls[index]?.kind !== 'bot' : setupCaptains[index]?.kind === 'human';
    return '<div class="seat-input"><label>Captain ' + (index + 1) + '<input maxlength="24" required name="captain-' + index +
      '" value="' + escape(name || names[index]) + '"></label><label>Control<select aria-label="Control for captain ' +
      (index + 1) + '" name="kind-' + index + '" ' + (index === 0 ? 'disabled' : '') + '><option value="human" ' +
      (human || index === 0 ? 'selected' : '') + '>Human</option><option value="bot" ' +
      (!human && index !== 0 ? 'selected' : '') + '>Bot</option></select></label></div>';
  }).join('');
}

function openSetup(prefill = false) {
  setupMode = room?.game.mode ?? 'freight';
  if (prefill && room) {
    byId<HTMLSelectElement>('setup-count').value = String(room.game.players.length);
    byId<HTMLSelectElement>('setup-play').value = room.local ? 'local' : 'online';
    byId<HTMLSelectElement>('setup-clock').value = String(room.clock);
    byId<HTMLSelectElement>('setup-visibility').value = room.visibility;
  }
  renderModeCards();
  renderSetupSeats(prefill);
  byId('setup-error').textContent = '';
  setup.showModal();
}

type CreateBody = { mode: Mode; clock: number; local: boolean; visibility: string; captains: { name: string; kind: string }[] };

async function createRoom(settings: CreateBody) {
  const value = await call<{ room: Room; credentials: Credential[]; invites: Session['invites'] }>('/api/rooms', { body: settings, token: '' });
  selected = null;
  report('');
  snapshot(value.room, { code: value.room.code, token: value.credentials[0].token, credentials: value.credentials, invites: value.invites });
}

byId('new-open').addEventListener('click', () => openSetup());
byId('setup-count').addEventListener('change', () => renderSetupSeats());
byId('mode-grid').addEventListener('click', event => {
  const target = (event.target as HTMLElement).closest<HTMLButtonElement>('button[data-mode]');
  if (target) {
    setupMode = target.dataset.mode as Mode;
    renderModeCards();
    byId('mode-grid').querySelector<HTMLElement>('[data-mode="' + setupMode + '"]')?.focus();
  }
});
byId('setup-form').addEventListener('submit', async event => {
  event.preventDefault();
  const button = (event.target as HTMLFormElement).querySelector<HTMLButtonElement>('button[type="submit"]')!;
  const choices = [...byId('setup-captains').querySelectorAll<HTMLSelectElement>('select')];
  const captains = [...byId('setup-captains').querySelectorAll<HTMLInputElement>('input')].map((input, index) =>
    ({ name: input.value, kind: choices[index].value }));
  const value = (name: string) => byId<HTMLSelectElement>('setup-' + name).value;
  button.disabled = true;
  try {
    await createRoom({ mode: setupMode, local: value('play') === 'local', visibility: value('visibility'), clock: Number(value('clock')), captains });
    setup.close();
  } catch (error) { byId('setup-error').textContent = errorText(error); }
  finally { button.disabled = false; }
});

function showGuide() {
  const mode = MODES[room?.game.mode ?? 'freight'];
  byId('guide-body').innerHTML = '<div class="guide-callout"><h3>' + mode.label + '</h3><p>' + mode.tip + '</p></div>' +
    '<ol><li>Take four action points at the start of your turn. Ordinary sailing, loading and delivery cost one each.</li>' +
    '<li>Inspect ports for the crate they export and the crate they import. Your hold fits five crates.</li>' +
    '<li>Reefs cost two points at high tide and three at low tide. Tides change each round.</li>' +
    '<li>Use the radio to offer or counter a swap with the active captain. The recipient must accept before the turn ends.</li>' +
    '<li>At the round limit, objective progress breaks the standings first, followed by points. Exact ties share first place.</li></ol>' +
    '<p>On the chart, use the arrow keys to inspect neighboring hexes. Press Enter to sail or survey a highlighted hex.</p>';
  guide.showModal();
}

function invitation(scope: 'player' | 'spectator', key: string) {
  return location.origin + '/#' + new URLSearchParams({ room: room!.code, role: scope, key }).toString();
}

function renderRoomDialog() {
  if (!room || !session) return;
  const host = room.viewer.host;
  const invites = host && session.invites;
  const links = invites ? '<label>Captain invitation<input readonly value="' + escape(invitation('player', invites.player)) +
    '" data-invite="player"></label><label>Spectator invitation<input readonly value="' + escape(invitation('spectator', invites.spectator)) +
    '" data-invite="spectator"></label><div class="room-row"><button class="button" data-room="copy-player">Copy captain link</button>' +
    '<button class="button" data-room="copy-spectator">Copy spectator link</button></div>' : '';
  const management = host ? '<h3>Manage helms</h3>' + room.controls.map((control, index) => index === room!.viewer.seat ? '' :
    '<div class="room-row"><strong>' + escape(room!.game.players[index].name) + '</strong><span class="small">' + control.kind +
    '</span><button class="button small-button" data-room="bot" data-seat="' + index + '">Assign bot</button>' +
    '<button class="button small-button" data-room="open" data-seat="' + index + '">Open seat</button></div>').join('') +
    '<div class="room-row"><button class="button" data-room="rekey">Rotate invitations</button></div>' : '';
  const switches = session.credentials?.filter(credential => credential.seat !== room!.game.seat) ?? [];
  byId('room-body').innerHTML = '<p>Room <strong>' + room.code + '</strong> · ' + (room.visibility === 'private' ? 'Invite only' : 'Public viewing') +
    '</p>' + links + management + (switches.length ? '<h3>Local helms</h3><div class="room-row">' + switches.map(credential =>
      '<button class="button" data-room="switch" data-seat="' + credential.seat + '">' + escape(room!.game.players[credential.seat].name) +
      '</button>').join('') + '</div>' : '') + (room.viewer.seat !== null ?
      '<div class="room-row"><button class="button" data-room="leave">Leave and assign a bot</button></div>' : '') +
    '<p id="room-result" role="status"></p>';
}

byId('room-body').addEventListener('click', async event => {
  const button = (event.target as HTMLElement).closest<HTMLButtonElement>('button[data-room]');
  if (!button || !room || !session) return;
  const type = button.dataset.room!;
  const seat = Number(button.dataset.seat);
  if (type.startsWith('copy-')) {
    const input = roomDialog.querySelector<HTMLInputElement>('[data-invite="' + type.slice(5) + '"]');
    if (!input) return;
    input.select();
    try {
      await navigator.clipboard.writeText(input.value);
      byId('room-result').textContent = 'Invitation copied.';
    } catch { byId('room-result').textContent = 'Select and copy the invitation link.'; }
    return;
  }
  if (type === 'switch') {
    const credential = session.credentials?.find(credential => credential.seat === seat);
    if (credential) {
      roomDialog.close();
      passHelm(credential);
    }
    return;
  }
  if (type === 'leave' && button.dataset.confirm !== 'yes') {
    button.dataset.confirm = 'yes';
    button.textContent = 'Confirm leaving';
    return;
  }
  try {
    const body = type === 'bot' || type === 'open' ? { type: 'seat', seat, kind: type } : { type };
    const result = await call<{ invites?: Session['invites']; room?: Room; left?: boolean }>('/api/rooms/' + session.code + '/manage', { body });
    if (result.invites) save({ ...session, invites: result.invites });
    if (result.room) snapshot(result.room);
    if (result.left) {
      save(null);
      roomDialog.close();
      location.replace('/');
    } else renderRoomDialog();
  } catch (error) { byId('room-result').textContent = errorText(error); }
});

byId('guide-open').addEventListener('click', showGuide);
byId('room-open').addEventListener('click', () => { renderRoomDialog(); roomDialog.showModal(); });
for (const button of document.querySelectorAll<HTMLButtonElement>('.close-dialog')) {
  button.addEventListener('click', () => button.closest('dialog')?.close());
}
byId('zoom-out').addEventListener('click', () => setZoom(zoom - .2));
byId('zoom-in').addEventListener('click', () => setZoom(zoom + .2));

function setZoom(ratio: number) {
  zoom = Math.max(1, Math.min(1.8, Math.round(ratio * 10) / 10));
  byId('map').style.width = zoom * 100 + '%';
  byId<HTMLButtonElement>('zoom-out').disabled = zoom === 1;
  byId<HTMLButtonElement>('zoom-in').disabled = zoom === 1.8;
}

async function boot() {
  setZoom(1);
  const link = new URLSearchParams(location.hash.slice(1));
  const fromLink = link.get('room');
  try {
    if (fromLink && /^[A-Z2-9]{8}$/.test(fromLink)) {
      const token = link.get('key') ?? '';
      const existing = localStorage.getItem(storeKey);
      const saved = existing ? JSON.parse(existing) as Session : null;
      if (saved?.code === fromLink && saved.token && link.get('role') === 'player') {
        const value = await call<Room>('/api/rooms/' + fromLink, { token: saved.token });
        if (value.viewer.seat !== null) {
          snapshot(value, saved);
          history.replaceState(null, '', location.pathname);
          return;
        }
      }
      if (link.get('role') === 'player') {
        const value = await call<{ room: Room; credential: Credential }>('/api/rooms/' + fromLink + '/claim', { body: { key: token }, token: '' });
        snapshot(value.room, { code: fromLink, token: value.credential.token });
      } else {
        const value = await call<Room>('/api/rooms/' + fromLink, { token });
        snapshot(value, { code: fromLink, token });
      }
      history.replaceState(null, '', location.pathname);
      return;
    }
    const stored = localStorage.getItem(storeKey);
    if (stored) {
      const saved = JSON.parse(stored) as Session;
      try {
        const value = await call<Room>('/api/rooms/' + saved.code, { token: saved.token });
        snapshot(value, saved);
        return;
      } catch (error) {
        if (!(error instanceof RequestError) || ![403, 404].includes(error.status)) throw error;
        save(null);
      }
    }
    await createRoom({ mode: 'freight', clock: 0, local: true, visibility: 'private',
      captains: [{ name: 'Captain', kind: 'human' }, { name: 'Mira', kind: 'bot' }, { name: 'Rowan', kind: 'bot' }] });
  } catch (error) {
    report(errorText(error));
    helm.innerHTML = '<h2 id="helm-heading">The harbor is unavailable</h2><p>Open a new voyage to try again.</p>';
  }
}

setInterval(() => { void refresh(); updateClock(); }, coolDown);
void boot();
