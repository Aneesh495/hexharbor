import { COLORS, DOCKS, GOODS, type Action, type Tile, type View } from './contract.js';

const WIDTH = 820;
const HEIGHT = 541;
const RADIUS = 52;
const ORIGIN = [410, 276];
const ANGLES = Array.from({ length: 6 }, (_, index) => (index * 60 - 90) * Math.PI / 180);

function center(tile: Tile): [number, number] {
  return [ORIGIN[0] + Math.sqrt(3) * RADIUS * (tile.q + tile.r / 2), ORIGIN[1] + RADIUS * 1.5 * tile.r];
}

function hex(ctx: CanvasRenderingContext2D, x: number, y: number, radius: number) {
  ctx.beginPath();
  ANGLES.forEach((angle, index) => {
    const px = x + Math.cos(angle) * radius;
    const py = y + Math.sin(angle) * radius;
    if (index === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
  });
  ctx.closePath();
}

function path(ctx: CanvasRenderingContext2D, points: number[][], closed = false) {
  ctx.beginPath();
  points.forEach(([x, y], index) => { if (index === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y); });
  if (closed) ctx.closePath();
}

function icon(ctx: CanvasRenderingContext2D, tile: Tile, x: number, y: number) {
  ctx.save();
  ctx.translate(x, y);
  ctx.strokeStyle = '#9ac4bd77';
  ctx.lineWidth = 1.2;
  if (tile.terrain === 'island') {
    ctx.fillStyle = '#223f3b';
    path(ctx, [[-34, 9], [-27, -15], [-13, -29], [4, -23], [18, -28], [32, -13], [35, 12], [19, 34], [-8, 28], [-26, 22]], true);
    ctx.fill();
    ctx.strokeStyle = '#648076';
    ctx.stroke();
    ctx.fillStyle = '#305044';
    path(ctx, [[-22, 4], [-18, -13], [-3, -19], [16, -19], [26, -10], [17, 13], [-2, 22], [-16, 15]], true);
    ctx.fill();
    for (let index = 0; index < 3; index++) {
      ctx.strokeStyle = ['#81937a81', '#80907563', '#8b9b7a36'][index];
      path(ctx, [[-16 + index * 4, 5], [-7 + index * 2, -1 - index * 5], [3, -2 - index * 6], [8, 3 - index * 2], [16 + index * 3, 4]]);
      ctx.stroke();
    }
  } else if (tile.terrain === 'reef') {
    for (const [rx, ry, size] of [[-22, -2, 7], [-3, 8, 8], [17, -10, 6], [20, 14, 4], [-5, -17, 5], [-18, 17, 4]]) {
      ctx.fillStyle = '#9aa18c66';
      path(ctx, [[rx - size, ry + 3], [rx - size / 3, ry - size], [rx + size / 3, ry - size * .65], [rx + size, ry + 2]], true);
      ctx.fill();
    }
  } else if (tile.terrain === 'dock') {
    ctx.fillStyle = '#d4a47c';
    ctx.strokeStyle = '#d4a47c';
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.arc(0, -7, 9, 0, Math.PI * 2);
    ctx.stroke();
    path(ctx, [[-7, -8], [-2, -8], [-2, -13], [2, -13], [2, -8], [7, -8], [7, -4], [2, -4], [2, 1], [-2, 1], [-2, -4], [-7, -4]], true);
    ctx.fill();
    ctx.fillStyle = '#f4dabb';
    ctx.textAlign = 'center';
    ctx.font = '600 9px system-ui';
    ctx.fillText(DOCKS[tile.dock!].toUpperCase(), 0, 13, 80);
  } else if (tile.terrain === 'beacon' || tile.terrain === 'buoy') {
    ctx.fillStyle = tile.lit_by === null ? '#d3be83' : COLORS[tile.lit_by];
    ctx.font = 'bold 20px Georgia';
    ctx.textAlign = 'center';
    ctx.fillText(tile.terrain === 'beacon' ? '✦' : String((tile.marker ?? 0) + 1), 0, 6);
    ctx.strokeStyle = ctx.fillStyle;
    ctx.beginPath();
    ctx.arc(0, 0, 16, 0, Math.PI * 2);
    ctx.stroke();
  } else if (tile.terrain === null) {
    ctx.font = '22px Georgia';
    ctx.fillStyle = '#a6b7c6bb';
    ctx.textAlign = 'center';
    ctx.fillText('?', 0, 7);
  } else {
    for (let index = 0; index < (tile.terrain === 'current' ? 3 : 2); index++) {
      const dx = ((tile.id * 17 + index * 19) % 39) - 19;
      const dy = ((tile.id * 11 + index * 11) % 36) - 18;
      ctx.strokeStyle = tile.terrain === 'current' ? '#7cbbb75b' : '#7cbbb730';
      ctx.beginPath();
      ctx.moveTo(dx - 7, dy);
      ctx.quadraticCurveTo(dx - 2, dy - 4, dx + 2, dy);
      ctx.quadraticCurveTo(dx + 6, dy + 3, dx + 11, dy);
      ctx.stroke();
    }
  }
  ctx.restore();
}

function ship(ctx: CanvasRenderingContext2D, x: number, y: number, seat: number, active: boolean) {
  ctx.save();
  ctx.translate(x, y);
  const color = COLORS[seat];
  if (active) {
    ctx.strokeStyle = color + '5a';
    ctx.lineWidth = 1.3;
    ctx.beginPath();
    ctx.arc(0, 0, 14, 0, Math.PI * 2);
    ctx.stroke();
  }
  ctx.shadowColor = '#02141b';
  ctx.shadowBlur = 5;
  ctx.fillStyle = '#061c25';
  path(ctx, [[-12, 4], [-9, 11], [7, 11], [12, 4], [3, 3], [3, -11], [-3, -11], [-11, 3]], true);
  ctx.fill();
  ctx.shadowBlur = 0;
  ctx.fillStyle = color;
  path(ctx, [[-11, 5], [11, 5], [6, 10], [-6, 10]], true);
  ctx.fill();
  path(ctx, [[0, -11], [0, 3], [-9, 3]], true);
  ctx.fill();
  ctx.fillStyle = '#e3e9d6';
  path(ctx, [[2, -8], [9, 3], [2, 3]], true);
  ctx.fill();
  ctx.restore();
}

export class Board {
  private ctx: CanvasRenderingContext2D;
  private current: View | undefined;
  private selected: number | null = null;
  private observer: ResizeObserver;

  constructor(
    private canvas: HTMLCanvasElement,
    private targets: HTMLElement,
    private onSelect: (tile: Tile, direct: boolean) => void,
  ) {
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas is unavailable.');
    this.ctx = ctx;
    this.observer = new ResizeObserver(() => this.draw());
    this.observer.observe(canvas);
    targets.addEventListener('click', event => {
      const button = (event.target as HTMLElement).closest<HTMLButtonElement>('button[data-tile]');
      if (button && this.current) this.onSelect(this.current.tiles[Number(button.dataset.tile)], true);
    });
    targets.addEventListener('keydown', event => this.moveFocus(event));
  }

  show(view: View, selected: number | null) {
    this.current = view;
    this.selected = selected;
    const legal = this.highlights();
    if (this.targets.children.length !== view.tiles.length) {
      this.targets.replaceChildren(...view.tiles.map(tile => {
        const button = document.createElement('button');
        const [x, y] = center(tile);
        button.type = 'button';
        button.className = 'hex-target';
        button.dataset.tile = String(tile.id);
        button.style.left = x / WIDTH * 100 + '%';
        button.style.top = y / HEIGHT * 100 + '%';
        return button;
      }));
    }
    for (const tile of view.tiles) {
      const button = this.targets.children[tile.id] as HTMLButtonElement;
      const market = tile.dock === null ? null : view.markets[tile.dock];
      const title = market
        ? DOCKS[tile.dock!] + ', exports ' + GOODS[market.supply_good] + ', imports ' + GOODS[market.demand_good]
        : (tile.terrain ?? 'uncharted waters') + (tile.marker !== null ? ' ' + (tile.marker + 1) : '');
      const order = legal.get(tile.id);
      button.setAttribute('aria-label', title + (order ? ', ' + order.type + ' available' : '') + ' (' + tile.q + ', ' + tile.r + ')');
      button.setAttribute('aria-pressed', String(selected === tile.id));
      button.title = title + (order ? ' · ' + (order.type === 'survey' ? 'Survey' : 'Sail') : '');
      button.tabIndex = tile.id === (selected ?? view.players[view.seat ?? view.active].tile) ? 0 : -1;
    }
    this.draw();
  }

  private highlights() {
    const result = new Map<number, Action>();
    for (const action of this.current?.legal ?? []) {
      if (action.type === 'sail') result.set(action.to, action);
      if (action.type === 'survey') result.set(action.tile, action);
    }
    return result;
  }

  private moveFocus(event: KeyboardEvent) {
    const source = event.target as HTMLButtonElement;
    const direction = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as Record<string, number[]>)[event.key];
    const tile = this.current?.tiles[Number(source.dataset.tile)];
    if (!direction || !tile) return;
    // A focused board consumes its navigation keys at an edge too.
    // Without this, a missing neighbor scrolls the surrounding page.
    event.preventDefault();
    const [dq, dr] = direction;
    const next = this.current?.tiles.find(other => other.q === tile.q + dq && other.r === tile.r + dr);
    if (!next) return;
    this.onSelect(next, false);
    (this.targets.children[next.id] as HTMLElement).focus({ preventScroll: true });
  }

  private draw() {
    const ctx = this.ctx;
    const bounds = this.canvas.getBoundingClientRect();
    if (bounds.width < 1 || bounds.height < 1) return;
    const scale = Math.min(window.devicePixelRatio || 1, 2);
    this.canvas.width = Math.round(bounds.width * scale);
    this.canvas.height = Math.round(bounds.height * scale);
    ctx.setTransform(this.canvas.width / WIDTH, 0, 0, this.canvas.height / HEIGHT, 0, 0);
    const sea = ctx.createRadialGradient(410, 255, 50, 410, 255, 470);
    sea.addColorStop(0, '#123943');
    sea.addColorStop(1, '#081c28');
    ctx.fillStyle = sea;
    ctx.fillRect(0, 0, WIDTH, HEIGHT);
    ctx.strokeStyle = '#83b9b51d';
    ctx.lineWidth = 1;
    for (let y = 35; y < HEIGHT; y += 48) {
      for (let x = 26; x < WIDTH; x += 48) {
        path(ctx, [[x - 2, y], [x + 2, y]]);
        ctx.stroke();
        path(ctx, [[x, y - 2], [x, y + 2]]);
        ctx.stroke();
      }
    }
    const view = this.current;
    if (!view) return;
    const possible = this.highlights();
    for (const tile of view.tiles) {
      const [x, y] = center(tile);
      const canAct = possible.has(tile.id);
      const selected = this.selected === tile.id;
      const fills: Record<string, string> = {
        sea: '#143844', current: '#16404b', reef: '#263d43', island: '#19332f',
        dock: '#263b3b', beacon: '#293b3b', buoy: '#19414a', fog: '#293d4e',
      };
      hex(ctx, x, y, RADIUS - 2.4);
      ctx.fillStyle = fills[tile.terrain ?? 'fog'];
      ctx.fill();
      if (canAct || selected) {
        ctx.fillStyle = selected ? '#eea67523' : '#76d1bc18';
        ctx.fill();
      }
      ctx.strokeStyle = selected ? '#edaa80' : canAct ? '#80c6b5a0' : '#73a79f45';
      ctx.lineWidth = selected ? 2.4 : canAct ? 1.5 : 1;
      ctx.stroke();
      icon(ctx, tile, x, y);
    }
    for (const tile of view.tiles) {
      const present = view.players.map((player, seat) => ({ player, seat })).filter(({ player }) => player.tile === tile.id);
      const [x, y] = center(tile);
      present.forEach(({ seat }, index) => {
        const dx = (index % 3 - (Math.min(present.length, 3) - 1) / 2) * 18;
        ship(ctx, x + dx, y + (tile.dock !== null ? 26 : 19) - Math.floor(index / 3) * 17, seat, seat === view.active && !view.winners);
      });
    }
    this.ornaments();
  }

  private ornaments() {
    const ctx = this.ctx;
    ctx.save();
    ctx.translate(704, 55);
    ctx.strokeStyle = '#879e9a7a';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.arc(0, 0, 17, 0, 2 * Math.PI);
    ctx.stroke();
    path(ctx, [[-24, 0], [24, 0]]);
    ctx.stroke();
    path(ctx, [[0, -24], [0, 24]]);
    ctx.stroke();
    path(ctx, [[0, -25], [5, 3], [0, 0], [-5, 3]], true);
    ctx.fillStyle = '#d5a483';
    ctx.fill();
    ctx.fillStyle = '#b5c7bc';
    ctx.textAlign = 'center';
    ctx.font = '10px Georgia';
    ctx.fillText('N', 0, -31);
    ctx.restore();
  }
}
