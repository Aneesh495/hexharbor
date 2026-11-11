use serde::{Deserialize, Serialize};

pub const GOODS: [&str; 3] = ["timber", "glass", "oil"];
pub const DOCKS: [&str; 6] = [
    "Northwatch",
    "Copper Reach",
    "Lantern Quay",
    "Saltwick",
    "Windward",
    "Greyhaven",
];
const DOCK_CELLS: [(i8, i8); 6] = [(0, -3), (3, -3), (3, 0), (0, 3), (-3, 3), (-3, 0)];
const DIRECTIONS: [(i8, i8); 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Freight,
    Soundings,
    Lanterns,
    Regatta,
}

impl Mode {
    pub const ALL: [Self; 4] = [
        Self::Freight,
        Self::Soundings,
        Self::Lanterns,
        Self::Regatta,
    ];

    pub fn target(self) -> (u8, u8) {
        match self {
            Self::Freight => (12, 6),
            Self::Soundings => (12, 3),
            Self::Lanterns => (12, 2),
            Self::Regatta => (12, 4),
        }
    }

    pub fn round_limit(self) -> u8 {
        match self {
            Self::Lanterns => 18,
            _ => 15,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Terrain {
    Sea,
    Current,
    Reef,
    Island,
    Dock,
    Beacon,
    Buoy,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Tile {
    pub id: u8,
    pub q: i8,
    pub r: i8,
    pub terrain: Terrain,
    pub dock: Option<u8>,
    pub marker: Option<u8>,
    pub fog: bool,
    pub surveyed_by: Option<u8>,
    pub lit_by: Option<u8>,
}

pub fn random(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_add(0x9e37_79b9);
    let mut value = *seed;
    value = (value ^ (value >> 16)).wrapping_mul(0x21f0_aaad);
    value = (value ^ (value >> 15)).wrapping_mul(0x735a_2d97);
    value ^ (value >> 15)
}

pub fn make_board(mode: Mode, seed: u32, fog_key: [u32; 2]) -> Vec<Tile> {
    let fog_random = |id: usize| {
        let mut x = (u64::from(fog_key[0]) << 32) | u64::from(fog_key[1]);
        x = x.wrapping_add((id as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (x ^ (x >> 31)) % 6
    };
    let mut random_stream = seed;
    let reefs = match mode {
        Mode::Freight => &[(1, -1), (-1, 2), (2, 0), (-2, 1)][..],
        Mode::Soundings => &[(2, -1), (-2, 1)][..],
        Mode::Lanterns => &[(0, 1), (1, -2), (2, 0), (-2, 0)][..],
        Mode::Regatta => &[(2, -2), (-2, 0), (0, 2), (-1, -1)][..],
    };
    let fog = [
        (1, -2),
        (2, -2),
        (-1, 2),
        (-2, 2),
        (2, 0),
        (-2, 0),
        (0, 2),
        (0, -2),
        (2, -3),
        (-2, 3),
    ];
    let beacons = [(1, -3), (3, -1), (0, 2), (-2, 2), (-2, -1)];
    let buoys = [(1, -2), (2, 0), (-1, 2), (-2, 0)];
    let mut tiles = Vec::with_capacity(37);
    for r in -3_i8..=3 {
        for q in -3_i8..=3 {
            if (q + r).abs() > 3 {
                continue;
            }
            let cell = (q, r);
            let dock = DOCK_CELLS.iter().position(|&position| position == cell);
            let marker = match mode {
                Mode::Lanterns => beacons.iter().position(|&position| position == cell),
                Mode::Regatta => buoys.iter().position(|&position| position == cell),
                _ => None,
            };
            let hidden = mode == Mode::Soundings && fog.contains(&cell);
            let public_roll = random(&mut random_stream) % 6;
            let roll = if hidden {
                fog_random(tiles.len()) as u32
            } else {
                public_roll
            };
            let terrain = if dock.is_some() {
                Terrain::Dock
            } else if marker.is_some() {
                if mode == Mode::Lanterns {
                    Terrain::Beacon
                } else {
                    Terrain::Buoy
                }
            } else if [(0, 0), (1, 0), (-1, 1), (0, -1)].contains(&cell) {
                Terrain::Island
            } else if reefs.contains(&cell) || (hidden && roll < 2) {
                Terrain::Reef
            } else if roll < 4 {
                Terrain::Current
            } else {
                Terrain::Sea
            };
            tiles.push(Tile {
                id: tiles.len() as u8,
                q,
                r,
                terrain,
                dock: dock.map(|index| index as u8),
                marker: marker.map(|index| index as u8),
                fog: hidden,
                surveyed_by: None,
                lit_by: None,
            });
        }
    }
    tiles
}

pub fn distance(q: i8, r: i8, other_q: i8, other_r: i8) -> u8 {
    let dq = q - other_q;
    let dr = r - other_r;
    dq.unsigned_abs()
        .max(dr.unsigned_abs())
        .max((dq + dr).unsigned_abs())
}

pub fn neighbors<'a>(tile: &Tile, tiles: &'a [Tile]) -> impl Iterator<Item = u8> + 'a {
    let (q, r) = (tile.q, tile.r);
    DIRECTIONS.into_iter().filter_map(move |(dq, dr)| {
        tiles
            .iter()
            .find(|candidate| candidate.q == q + dq && candidate.r == r + dr)
            .map(|t| t.id)
    })
}

pub fn tide_cost(terrain: Terrain, round: u8) -> u8 {
    match terrain {
        Terrain::Reef if round % 2 == 0 => 3,
        Terrain::Reef => 2,
        _ => 1,
    }
}
