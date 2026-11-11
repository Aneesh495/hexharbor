use std::fmt;

use serde::{Deserialize, Serialize};

use crate::board::{distance, make_board, neighbors, tide_cost, Mode, Terrain, Tile, DOCKS};

pub const RULES: u8 = 1;
pub const CAPACITY: u8 = 5;
pub const TURN_POINTS: u8 = 4;
pub const SUPPLY: u16 = 18;
const MAX_OFFERS: usize = 8;
const TRADE_LIMIT: u16 = 3;

pub type Goods = [u8; 3];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Sail { to: u8 },
    Load,
    Deliver,
    Survey { tile: u8 },
    Light,
    CheckIn,
    Anchor,
    Offer { to: u8, give: Goods, take: Goods },
    Counter { id: u32, give: Goods, take: Goods },
    Accept { id: u32 },
    Decline { id: u32 },
    Cancel { id: u32 },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Player {
    pub name: String,
    pub tile: u8,
    pub cargo: Goods,
    pub score: u8,
    pub deliveries: u8,
    pub progress: u8,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Market {
    pub supply_good: u8,
    pub demand_good: u8,
    pub stock: u8,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Offer {
    pub id: u32,
    pub from: u8,
    pub to: u8,
    pub give: Goods,
    pub take: Goods,
    pub previous: Option<u32>,
    pub turn: u16,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Trade {
    pub offer: Offer,
    pub disposition: TradeDisposition,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeDisposition {
    Accepted,
    Declined,
    Cancelled,
    Countered,
    Expired,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Event {
    pub seat: Option<u8>,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Game {
    pub rules: u8,
    pub seed: u32,
    pub fog_key: [u32; 2],
    pub mode: Mode,
    pub tiles: Vec<Tile>,
    pub players: Vec<Player>,
    pub markets: Vec<Market>,
    pub reserve: Goods,
    pub turn: u16,
    pub round: u8,
    pub active: u8,
    pub points: u8,
    pub revision: u32,
    pub next_offer: u32,
    pub offers: Vec<Offer>,
    pub trade_history: Vec<Trade>,
    pub events: Vec<Event>,
    pub winners: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RuleError(pub &'static str);

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for RuleError {}

pub type Result<T> = std::result::Result<T, RuleError>;

pub fn sum(goods: &Goods) -> u16 {
    goods.iter().map(|&quantity| u16::from(quantity)).sum()
}

pub fn contains(cargo: &Goods, give: &Goods) -> bool {
    cargo
        .iter()
        .zip(give)
        .all(|(owned, offered)| owned >= offered)
}

fn exchange(cargo: Goods, give: Goods, take: Goods) -> Option<Goods> {
    if !contains(&cargo, &give) || sum(&cargo) - sum(&give) + sum(&take) > u16::from(CAPACITY) {
        return None;
    }
    Some(std::array::from_fn(|index| {
        cargo[index] - give[index] + take[index]
    }))
}

impl Game {
    pub fn new(mode: Mode, seed: u32, names: Vec<String>) -> Result<Self> {
        let mut stream = seed ^ 0xa542_3971;
        let fog_key = [
            crate::board::random(&mut stream),
            crate::board::random(&mut stream),
        ];
        Self::with_fog_key(mode, seed, fog_key, names)
    }

    pub fn with_fog_key(
        mode: Mode,
        seed: u32,
        fog_key: [u32; 2],
        names: Vec<String>,
    ) -> Result<Self> {
        if !(2..=6).contains(&names.len()) {
            return Err(RuleError("A voyage needs two to six captains."));
        }
        if names.iter().any(|name| {
            name.trim().is_empty()
                || name.chars().count() > 24
                || name.chars().any(char::is_control)
        }) {
            return Err(RuleError(
                "Captain names must be 1 to 24 printable characters.",
            ));
        }
        let tiles = make_board(mode, seed, fog_key);
        let offset = (seed % 6) as usize;
        let players = names
            .into_iter()
            .enumerate()
            .map(|(seat, name)| {
                let dock = ((seat + offset) % 6) as u8;
                let tile = tiles
                    .iter()
                    .find(|tile| tile.dock == Some(dock))
                    .expect("six docks")
                    .id;
                Player {
                    name,
                    tile,
                    cargo: [0; 3],
                    score: 0,
                    deliveries: 0,
                    progress: 0,
                }
            })
            .collect();
        let markets = (0..6_u8)
            .map(|dock| Market {
                supply_good: dock % 3,
                demand_good: (dock + 1 + (seed % 2) as u8) % 3,
                stock: 3,
            })
            .collect();
        let mut game = Self {
            rules: RULES,
            seed,
            fog_key,
            mode,
            tiles,
            players,
            markets,
            reserve: [SUPPLY as u8 - 6; 3],
            turn: 1,
            round: 1,
            active: 0,
            points: TURN_POINTS,
            revision: 0,
            next_offer: 1,
            offers: Vec::new(),
            trade_history: Vec::new(),
            events: Vec::new(),
            winners: None,
        };
        game.log(None, "start", "The tide is in. The voyage begins.".into());
        game.check_invariants()?;
        Ok(game)
    }

    pub fn apply(&self, seat: u8, action: &Action) -> Result<Self> {
        if self.players.get(seat as usize).is_none() {
            return Err(RuleError("Unknown captain."));
        }
        if self.winners.is_some() {
            return Err(RuleError("This voyage has finished."));
        }
        let mut next = self.clone();
        match *action {
            Action::Offer { to, give, take } => next.open_offer(seat, to, give, take, None)?,
            Action::Counter { id, give, take } => {
                let original = next.lookup_offer(id)?;
                if seat != original.to {
                    return Err(RuleError("Only the invited captain can counter."));
                }
                next.open_offer(seat, original.from, give, take, Some(id))?;
            }
            Action::Accept { id } => next.accept(seat, id)?,
            Action::Decline { id } | Action::Cancel { id } => {
                let offer = next.lookup_offer(id)?;
                let disposition = if matches!(action, Action::Decline { .. }) && seat == offer.to {
                    TradeDisposition::Declined
                } else if matches!(action, Action::Cancel { .. }) && seat == offer.from {
                    TradeDisposition::Cancelled
                } else {
                    return Err(RuleError("You cannot close this offer."));
                };
                next.close(id, disposition)?;
            }
            _ => {
                if seat != self.active {
                    return Err(RuleError("It is another captain's turn."));
                }
                next.take_turn_action(seat, action)?;
            }
        }
        next.revision += 1;
        next.check_invariants()?;
        Ok(next)
    }

    fn take_turn_action(&mut self, seat: u8, action: &Action) -> Result<()> {
        let index = seat as usize;
        let current = self.players[index].tile as usize;
        let dock = self.tiles[current].dock.map(usize::from);
        let name = self.players[index].name.clone();
        let (cost, code, message) = match *action {
            Action::Anchor => {
                self.end_turn()?;
                return Ok(());
            }
            Action::Sail { to } => {
                let tile = self
                    .tiles
                    .get(to as usize)
                    .ok_or(RuleError("Unknown hex."))?;
                if !neighbors(&self.tiles[current], &self.tiles).any(|neighbor| neighbor == to)
                    || tile.terrain == Terrain::Island
                    || tile.fog
                {
                    return Err(RuleError("Choose a reachable neighboring water hex."));
                }
                self.players[index].tile = to;
                let message = match tile.dock {
                    Some(dock) => format!("{name} reached {}.", DOCKS[dock as usize]),
                    None => format!("{name} sailed into open water."),
                };
                (tide_cost(tile.terrain, self.round), "sail", message)
            }
            Action::Load => {
                let dock = dock.ok_or(RuleError("Moor at a dock to load cargo."))?;
                let market = &mut self.markets[dock];
                if market.stock == 0 || sum(&self.players[index].cargo) >= u16::from(CAPACITY) {
                    return Err(RuleError("There is no space or stock to load."));
                }
                self.players[index].cargo[market.supply_good as usize] += 1;
                market.stock -= 1;
                (
                    1,
                    "load",
                    format!("{name} loaded one crate at {}.", DOCKS[dock]),
                )
            }
            Action::Deliver => {
                let dock = dock.ok_or(RuleError("Moor at a dock to deliver cargo."))?;
                let good = self.markets[dock].demand_good as usize;
                let player = &mut self.players[index];
                if player.cargo[good] == 0 {
                    return Err(RuleError(
                        "This dock is waiting for a different kind of cargo.",
                    ));
                }
                player.cargo[good] -= 1;
                self.reserve[good] += 1;
                player.deliveries += 1;
                if self.mode == Mode::Freight {
                    player.progress += 1;
                    player.score += 2;
                } else {
                    player.score += 1;
                }
                (
                    1,
                    "deliver",
                    format!("{name} made a delivery at {}.", DOCKS[dock]),
                )
            }
            Action::Survey { tile } => {
                let origin = &self.tiles[current];
                let target = self
                    .tiles
                    .get(tile as usize)
                    .ok_or(RuleError("Unknown hex."))?;
                if self.mode != Mode::Soundings
                    || !target.fog
                    || distance(origin.q, origin.r, target.q, target.r) != 1
                {
                    return Err(RuleError("Only adjacent, uncharted waters can be sounded."));
                }
                let target = &mut self.tiles[tile as usize];
                target.fog = false;
                target.surveyed_by = Some(seat);
                let player = &mut self.players[index];
                player.score += 3;
                player.progress += 1;
                (2, "survey", format!("{name} charted a stretch of water."))
            }
            Action::Light => {
                let target = &mut self.tiles[current];
                if self.mode != Mode::Lanterns
                    || target.terrain != Terrain::Beacon
                    || target.lit_by.is_some()
                {
                    return Err(RuleError("Moor at an unlit beacon first."));
                }
                let player = &mut self.players[index];
                player.cargo = exchange(player.cargo, [0, 1, 1], [0; 3])
                    .ok_or(RuleError("Lighting a beacon costs one glass and one oil."))?;
                target.lit_by = Some(seat);
                self.reserve[1] += 1;
                self.reserve[2] += 1;
                player.score += 4;
                player.progress += 1;
                (
                    2,
                    "light",
                    format!(
                        "{name} lit beacon {}.",
                        target.marker.unwrap_or_default() + 1
                    ),
                )
            }
            Action::CheckIn => {
                let player = &mut self.players[index];
                let target = &self.tiles[current];
                if self.mode != Mode::Regatta
                    || target.terrain != Terrain::Buoy
                    || target.marker != Some(player.progress)
                {
                    return Err(RuleError("Visit the next numbered buoy in order."));
                }
                player.score += 3;
                player.progress += 1;
                (
                    1,
                    "check_in",
                    format!("{name} reached buoy {}.", player.progress),
                )
            }
            _ => return Err(RuleError("Unknown turn action.")),
        };
        self.points = self
            .points
            .checked_sub(cost)
            .ok_or(RuleError("You are out of action points."))?;
        self.log(Some(seat), code, message);
        let (score, progress) = self.mode.target();
        let player = &self.players[index];
        if player.score >= score && player.progress >= progress {
            self.finish(vec![seat])?;
        }
        Ok(())
    }

    fn end_turn(&mut self) -> Result<()> {
        self.expire_offers()?;
        self.turn += 1;
        self.active = (self.active + 1) % self.players.len() as u8;
        self.points = TURN_POINTS;
        if self.active == 0 {
            if self.round == self.mode.round_limit() {
                let best = self
                    .players
                    .iter()
                    .map(|player| (player.progress, player.score))
                    .max();
                let winners = self
                    .players
                    .iter()
                    .enumerate()
                    .filter_map(|(seat, player)| {
                        (Some((player.progress, player.score)) == best).then_some(seat as u8)
                    })
                    .collect();
                self.finish(winners)?;
                return Ok(());
            }
            self.round += 1;
            for dock in &mut self.markets {
                let reserve = &mut self.reserve[dock.supply_good as usize];
                if *reserve > 0 && dock.stock < 3 {
                    *reserve -= 1;
                    dock.stock += 1;
                }
            }
        }
        let name = &self.players[self.active as usize].name;
        self.log(Some(self.active), "turn", format!("{name} takes the helm."));
        Ok(())
    }

    fn finish(&mut self, winners: Vec<u8>) -> Result<()> {
        self.expire_offers()?;
        let names = winners
            .iter()
            .map(|&seat| self.players[seat as usize].name.as_str())
            .collect::<Vec<_>>();
        let verb = if names.len() == 1 { "wins" } else { "share" };
        self.log(
            None,
            "finish",
            format!("{} {verb} the voyage.", names.join(" and ")),
        );
        self.winners = Some(winners);
        Ok(())
    }

    fn expire_offers(&mut self) -> Result<()> {
        while let Some(offer) = self.offers.first() {
            self.close(offer.id, TradeDisposition::Expired)?;
        }
        Ok(())
    }

    fn lookup_offer(&self, id: u32) -> Result<Offer> {
        self.offers
            .iter()
            .find(|offer| offer.id == id)
            .cloned()
            .ok_or(RuleError("That offer is no longer open."))
    }

    fn close(&mut self, id: u32, disposition: TradeDisposition) -> Result<()> {
        let index = self
            .offers
            .iter()
            .position(|offer| offer.id == id)
            .ok_or(RuleError("That offer is no longer open."))?;
        let offer = self.offers.remove(index);
        self.trade_history.push(Trade { offer, disposition });
        Ok(())
    }

    fn open_offer(
        &mut self,
        from: u8,
        to: u8,
        give: Goods,
        take: Goods,
        previous: Option<u32>,
    ) -> Result<()> {
        if from == to
            || self.players.get(to as usize).is_none()
            || (from != self.active && to != self.active)
        {
            return Err(RuleError(
                "Offers must include the captain at the helm and another captain.",
            ));
        }
        if sum(&give) == 0
            || sum(&take) == 0
            || sum(&give) > TRADE_LIMIT
            || sum(&take) > TRADE_LIMIT
            || give.iter().zip(take).any(|(&g, t)| g > 0 && t > 0)
        {
            return Err(RuleError(
                "Offer and request one to three crates of different types.",
            ));
        }
        if exchange(self.players[from as usize].cargo, give, take).is_none() {
            return Err(RuleError("Your cargo hold cannot support this offer."));
        }
        if self.offers.len() >= MAX_OFFERS && previous.is_none() {
            return Err(RuleError("The negotiation board is full."));
        }
        let offers_this_turn = self
            .trade_history
            .iter()
            .rev()
            .take_while(|record| record.offer.turn == self.turn)
            .count()
            + self.offers.len();
        if offers_this_turn >= 16 {
            return Err(RuleError("The radio budget for this turn is exhausted."));
        }
        if let Some(id) = previous {
            self.close(id, TradeDisposition::Countered)?;
        }
        self.offers.push(Offer {
            id: self.next_offer,
            from,
            to,
            give,
            take,
            previous,
            turn: self.turn,
        });
        self.next_offer += 1;
        Ok(())
    }

    fn accept(&mut self, seat: u8, id: u32) -> Result<()> {
        let offer = self.lookup_offer(id)?;
        if seat != offer.to || self.turn != offer.turn {
            return Err(RuleError(
                "Only the listed recipient can accept the current offer.",
            ));
        }
        let from = offer.from as usize;
        let to = offer.to as usize;
        let sender = exchange(self.players[from].cargo, offer.give, offer.take)
            .ok_or(RuleError("The sender's hold has changed."))?;
        let recipient = exchange(self.players[to].cargo, offer.take, offer.give)
            .ok_or(RuleError("Your hold cannot complete this trade."))?;
        self.players[from].cargo = sender;
        self.players[to].cargo = recipient;
        self.close(id, TradeDisposition::Accepted)?;
        self.log(
            Some(seat),
            "trade",
            format!(
                "{} and {} exchanged cargo.",
                self.players[from].name, self.players[to].name,
            ),
        );
        Ok(())
    }

    pub fn legal(&self, seat: u8) -> Vec<Action> {
        if self.active != seat || self.winners.is_some() {
            return Vec::new();
        }
        let tile = &self.tiles[self.players[seat as usize].tile as usize];
        let candidates = neighbors(tile, &self.tiles)
            .flat_map(|id| [Action::Sail { to: id }, Action::Survey { tile: id }])
            .chain([
                Action::Load,
                Action::Deliver,
                Action::Light,
                Action::CheckIn,
                Action::Anchor,
            ]);
        candidates
            .filter(|action| self.apply(seat, action).is_ok())
            .collect()
    }

    fn log(&mut self, seat: Option<u8>, code: &str, message: String) {
        if self.events.len() == 36 {
            self.events.remove(0);
        }
        self.events.push(Event {
            seat,
            code: code.into(),
            message,
        });
    }

    pub fn check_invariants(&self) -> Result<()> {
        if self.rules != RULES
            || self.tiles.len() != 37
            || self.markets.len() != 6
            || !(2..=6).contains(&self.players.len())
            || self.active as usize >= self.players.len()
            || self.points > TURN_POINTS
            || self.round == 0
            || self.round > self.mode.round_limit()
            || self.offers.len() > MAX_OFFERS
        {
            return Err(RuleError("Invalid game shape."));
        }
        if self.players.iter().any(|player| {
            sum(&player.cargo) > u16::from(CAPACITY)
                || self
                    .tiles
                    .get(player.tile as usize)
                    .map_or(true, |tile| tile.fog || tile.terrain == Terrain::Island)
        }) {
            return Err(RuleError(
                "A ship is outside the navigable board or overloaded.",
            ));
        }
        for good in 0..3 {
            let stock: u16 = self
                .markets
                .iter()
                .filter(|dock| dock.supply_good as usize == good)
                .map(|dock| u16::from(dock.stock))
                .sum();
            let carried: u16 = self
                .players
                .iter()
                .map(|player| u16::from(player.cargo[good]))
                .sum();
            if stock + carried + u16::from(self.reserve[good]) != SUPPLY {
                return Err(RuleError("Cargo conservation failed."));
            }
        }
        Ok(())
    }
}
