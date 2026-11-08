export const GOODS = ['Timber', 'Glass', 'Oil'] as const;
export const GOODS_MARK = ['▤', '◇', '◉'] as const;
export const DOCKS = ['Northwatch', 'Copper Reach', 'Lantern Quay', 'Saltwick', 'Windward', 'Greyhaven'];
export const COLORS = ['#f0a577', '#65c9c1', '#e1c574', '#ad9fe3', '#f3899e', '#91c282'];

export const MODES = {
  freight: { label: 'Freight Run', mark: '▤', objective: 'Deliver six crates', short: 'Deliveries', target: 6, season: 15,
    description: 'Load cargo at the docks, follow demand, and deliver six crates before your rivals.',
    tip: 'Load at your home dock, then find a dock importing that good. Click a highlighted hex to sail.' },
  soundings: { label: 'Soundings', mark: '⟡', objective: 'Chart at least three fog banks and earn 12 points', short: 'Charts', target: 3, season: 15,
    description: 'Sound uncharted waters, reveal hazards, and use the routes you open.',
    tip: 'Sail beside a fog bank and select it to survey. A sounding costs two action points and earns three points.' },
  lanterns: { label: 'Beacon Relay', mark: '✧', objective: 'Light two beacons and earn 12 points', short: 'Beacons', target: 2, season: 18,
    description: 'Carry glass and oil to unlit beacons, then supply the docks to reach the finish.',
    tip: 'Collect one glass and one oil, then moor at a beacon. Lighting costs two action points and earns four points.' },
  regatta: { label: 'Tidal Regatta', mark: '⚑', objective: 'Visit all four buoys in order', short: 'Buoys', target: 4, season: 15,
    description: 'Race around the harbor, check in at numbered buoys, and time reef crossings.',
    tip: 'Sail to buoy 1 and check in. Follow the remaining buoys in order. Each check-in costs one action point.' },
} as const;

export type Mode = keyof typeof MODES;
export type Goods = [number, number, number];
export type Terrain = 'sea' | 'current' | 'reef' | 'island' | 'dock' | 'beacon' | 'buoy';

export interface Tile {
  id: number;
  q: number;
  r: number;
  terrain: Terrain | null;
  dock: number | null;
  marker: number | null;
  surveyed_by: number | null;
  lit_by: number | null;
}

export type Action =
  | { type: 'sail'; to: number }
  | { type: 'survey'; tile: number }
  | { type: 'load' | 'deliver' | 'light' | 'check_in' | 'anchor' }
  | { type: 'offer'; to: number; give: Goods; take: Goods }
  | { type: 'counter'; id: number; give: Goods; take: Goods }
  | { type: 'accept' | 'decline' | 'cancel'; id: number };

export interface Offer {
  id: number;
  from: number;
  to: number;
  give: Goods;
  take: Goods;
  previous: number | null;
  turn: number;
}

export interface View {
  mode: Mode;
  tiles: Tile[];
  players: { name: string; tile: number; cargo_count: number; score: number; progress: number; deliveries: number }[];
  markets: { supply_good: number; demand_good: number; stock: number }[];
  turn: number;
  round: number;
  active: number;
  points: number;
  revision: number;
  seat: number | null;
  cargo: Goods | null;
  offers: Offer[];
  trade_history: { offer: Offer; disposition: string }[];
  legal: Action[];
  events: { seat: number | null; code: string; message: string }[];
  winners: number[] | null;
}

export interface Room {
  code: string;
  visibility: 'private' | 'public';
  local: boolean;
  viewer: { seat: number | null; host: boolean };
  controls: { kind: 'bot' | 'human' | 'open' }[];
  deadline: number | null;
  clock: number;
  commitment: string;
  replayLength: number | null;
  game: View;
}

export interface Credential { seat: number; token: string }
export interface Session { code: string; token: string; credentials?: Credential[]; invites?: { player: string; spectator: string } }
