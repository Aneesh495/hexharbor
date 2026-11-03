use serde::{Deserialize, Serialize};

use crate::board::{Mode, Terrain};
use crate::rules::{sum, Action, Event, Game, Goods, Market, Offer, Trade};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct VisibleTile {
    pub id: u8,
    pub q: i8,
    pub r: i8,
    pub terrain: Option<Terrain>,
    pub dock: Option<u8>,
    pub marker: Option<u8>,
    pub surveyed_by: Option<u8>,
    pub lit_by: Option<u8>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct VisiblePlayer {
    pub name: String,
    pub tile: u8,
    pub cargo_count: u8,
    pub score: u8,
    pub progress: u8,
    pub deliveries: u8,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Observation {
    pub rules: u8,
    pub mode: Mode,
    pub tiles: Vec<VisibleTile>,
    pub players: Vec<VisiblePlayer>,
    pub markets: Vec<Market>,
    pub turn: u16,
    pub round: u8,
    pub active: u8,
    pub points: u8,
    pub revision: u32,
    pub seat: Option<u8>,
    pub cargo: Option<Goods>,
    pub offers: Vec<Offer>,
    pub trade_history: Vec<Trade>,
    pub legal: Vec<Action>,
    pub events: Vec<Event>,
    pub winners: Option<Vec<u8>>,
}

impl Game {
    pub fn observe(&self, seat: Option<u8>) -> Observation {
        let seat = seat.filter(|&seat| self.players.get(seat as usize).is_some());
        let visible = |offer: &Offer| seat == Some(offer.from) || seat == Some(offer.to);
        Observation {
            rules: self.rules,
            mode: self.mode,
            tiles: self
                .tiles
                .iter()
                .map(|tile| VisibleTile {
                    id: tile.id,
                    q: tile.q,
                    r: tile.r,
                    terrain: (!tile.fog).then_some(tile.terrain),
                    dock: tile.dock,
                    marker: tile.marker,
                    surveyed_by: tile.surveyed_by,
                    lit_by: tile.lit_by,
                })
                .collect(),
            players: self
                .players
                .iter()
                .map(|player| VisiblePlayer {
                    name: player.name.clone(),
                    tile: player.tile,
                    cargo_count: sum(&player.cargo) as u8,
                    score: player.score,
                    progress: player.progress,
                    deliveries: player.deliveries,
                })
                .collect(),
            markets: self.markets.clone(),
            turn: self.turn,
            round: self.round,
            active: self.active,
            points: self.points,
            revision: self.revision,
            seat,
            cargo: seat.map(|seat| self.players[seat as usize].cargo),
            offers: self
                .offers
                .iter()
                .filter(|offer| visible(offer))
                .cloned()
                .collect(),
            trade_history: self
                .trade_history
                .iter()
                .filter(|record| visible(&record.offer))
                .rev()
                .take(30)
                .cloned()
                .collect(),
            legal: seat.map_or_else(Vec::new, |seat| self.legal(seat)),
            events: self.events.clone(),
            winners: self.winners.clone(),
        }
    }
}
