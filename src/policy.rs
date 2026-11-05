use serde::{Deserialize, Serialize};

use crate::board::{distance, random, tide_cost, Mode, Terrain};
use crate::observe::Observation;
use crate::rules::{contains, sum, Action, Goods, CAPACITY};

pub const FEATURES: usize = 15;
const UNREACHABLE: u8 = 100;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub format: u8,
    pub seed: u32,
    pub examples: u64,
    pub updates: u64,
    pub weights: [f64; FEATURES],
}

impl Model {
    pub fn new(seed: u32) -> Self {
        let mut stream = seed;
        Self {
            format: 1,
            seed,
            examples: 0,
            updates: 0,
            weights: std::array::from_fn(|_| {
                (f64::from(random(&mut stream)) / f64::from(u32::MAX) - 0.5) * 0.08
            }),
        }
    }

    pub fn valid(&self) -> bool {
        self.format == 1
            && self
                .weights
                .iter()
                .all(|weight| weight.is_finite() && weight.abs() <= 8.0)
    }

    pub fn value(&self, features: &[f64; FEATURES]) -> f64 {
        self.weights
            .iter()
            .zip(features)
            .map(|(weight, feature)| weight * feature)
            .sum()
    }

    pub fn fit(&mut self, features: &[f64; FEATURES], target: f64) {
        let residual = target - self.value(features).tanh();
        let rate = 0.015 / (1.0 + self.examples as f64 / 12_000.0).sqrt();
        for (weight, feature) in self.weights.iter_mut().zip(features) {
            *weight = (*weight + rate * (residual * feature - 0.002 * *weight)).clamp(-8.0, 8.0);
        }
        self.examples += 1;
        self.updates += u64::from(residual.abs() > f64::EPSILON);
    }
}

#[derive(Clone, Debug)]
pub struct Decision {
    pub action: Action,
    pub features: [f64; FEATURES],
}

struct Navigation {
    distances: [[u8; 37]; 37],
    adjacent: Vec<Vec<usize>>,
}

impl Navigation {
    fn new(observation: &Observation) -> Self {
        let adjacent: Vec<Vec<usize>> = observation
            .tiles
            .iter()
            .map(|origin| {
                observation
                    .tiles
                    .iter()
                    .filter(|target| distance(origin.q, origin.r, target.q, target.r) == 1)
                    .map(|target| target.id as usize)
                    .collect()
            })
            .collect();
        let mut distances = [[UNREACHABLE; 37]; 37];
        for (origin, costs) in distances.iter_mut().enumerate() {
            if !Self::navigable(observation, origin) {
                continue;
            }
            costs[origin] = 0;
            let mut visited = [false; 37];
            for _ in 0..37 {
                let next = (0..37)
                    .filter(|&id| !visited[id] && costs[id] != UNREACHABLE)
                    .min_by_key(|&id| costs[id]);
                let Some(next) = next else {
                    break;
                };
                visited[next] = true;
                for &neighbor in &adjacent[next] {
                    if let Some(terrain) = observation.tiles[neighbor]
                        .terrain
                        .filter(|terrain| *terrain != Terrain::Island)
                    {
                        costs[neighbor] = costs[neighbor]
                            .min(costs[next] + tide_cost(terrain, observation.round));
                    }
                }
            }
        }
        Self {
            distances,
            adjacent,
        }
    }

    fn navigable(view: &Observation, id: usize) -> bool {
        view.tiles[id]
            .terrain
            .is_some_and(|terrain| terrain != Terrain::Island)
    }
}

#[derive(Clone, Copy)]
enum Objective {
    Load,
    Deliver,
    Survey,
    Light,
    Buoy,
}

#[derive(Clone, Copy)]
struct Goal {
    target: usize,
    value: f64,
    objective: Objective,
}

fn goals(
    view: &Observation,
    cargo: Goods,
    progress: u8,
    origin: usize,
    nav: &Navigation,
) -> Vec<Goal> {
    let mut goals = Vec::new();
    for (id, tile) in view.tiles.iter().enumerate() {
        if let Some(dock) = tile.dock {
            let market = &view.markets[dock as usize];
            let supply = market.supply_good as usize;
            let has_delivery = cargo[market.demand_good as usize] > 0;
            if has_delivery {
                goals.push(Goal {
                    target: id,
                    objective: Objective::Deliver,
                    value: if view.mode == Mode::Freight {
                        10.5
                    } else {
                        6.0
                    },
                });
            }
            if market.stock > 0 && sum(&cargo) < u16::from(CAPACITY) {
                let value = if view.mode == Mode::Lanterns && supply != 0 && cargo[supply] == 0 {
                    12.8
                } else if sum(&cargo) == 0 {
                    9.5
                } else if view.mode == Mode::Freight && id == origin && cargo[supply] < 3 {
                    10.0
                } else {
                    3.0
                };
                goals.push(Goal {
                    target: id,
                    value,
                    objective: Objective::Load,
                });
            }
        }
        match view.mode {
            Mode::Soundings if tile.terrain.is_none() => {
                for &neighbor in &nav.adjacent[id] {
                    if Navigation::navigable(view, neighbor) {
                        goals.push(Goal {
                            target: neighbor,
                            value: 15.0,
                            objective: Objective::Survey,
                        });
                    }
                }
            }
            Mode::Lanterns
                if tile.terrain == Some(Terrain::Beacon)
                    && tile.lit_by.is_none()
                    && contains(&cargo, &[0, 1, 1]) =>
            {
                goals.push(Goal {
                    target: id,
                    value: 18.0,
                    objective: Objective::Light,
                });
            }
            Mode::Regatta
                if tile.terrain == Some(Terrain::Buoy) && tile.marker == Some(progress) =>
            {
                goals.push(Goal {
                    target: id,
                    value: 19.0,
                    objective: Objective::Buoy,
                });
            }
            _ => {}
        };
    }
    goals.retain(|goal| nav.distances[origin][goal.target] < UNREACHABLE);
    if view.mode == Mode::Lanterns
        && !view
            .tiles
            .iter()
            .any(|tile| tile.terrain == Some(Terrain::Beacon) && tile.lit_by.is_none())
    {
        goals
            .iter_mut()
            .filter(|goal| matches!(goal.objective, Objective::Load))
            .for_each(|goal| {
                goal.value = if sum(&cargo) == 0 { 8.0 } else { 3.0 };
            });
    }
    goals
}

pub fn choose(view: &Observation, model: Option<&Model>) -> Option<Decision> {
    let seat = view.seat?;
    let cargo = view.cargo?;
    if view.winners.is_some() || seat != view.active {
        return None;
    }
    let player = &view.players[seat as usize];
    let origin = player.tile as usize;
    let nav = Navigation::new(view);
    let goals = goals(view, cargo, player.progress, origin, &nav);
    let (score_target, progress_target) = view.mode.target();
    let mut best: Option<(f64, Decision)> = None;
    for action in &view.legal {
        let immediate = |objective| {
            goals
                .iter()
                .filter(|goal| {
                    goal.target == origin
                        && matches!(
                            (goal.objective, objective),
                            (Objective::Load, Objective::Load)
                                | (Objective::Deliver, Objective::Deliver)
                                | (Objective::Survey, Objective::Survey)
                                | (Objective::Light, Objective::Light)
                                | (Objective::Buoy, Objective::Buoy),
                        )
                })
                .map(|goal| goal.value)
                .fold(0.0_f64, f64::max)
        };
        let (priority, progress, score) = match *action {
            Action::Anchor => (0.0, 0, 0),
            Action::Load => (immediate(Objective::Load), 0, 0),
            Action::Deliver if view.mode == Mode::Freight => (immediate(Objective::Deliver), 1, 2),
            Action::Deliver => (immediate(Objective::Deliver), 0, 1),
            Action::Survey { .. } => (immediate(Objective::Survey), 1, 3),
            Action::Light => (immediate(Objective::Light), 1, 4),
            Action::CheckIn => (immediate(Objective::Buoy), 1, 3),
            Action::Sail { to } => {
                let next = to as usize;
                let cost = tide_cost(view.tiles[next].terrain?, view.round);
                let value = goals
                    .iter()
                    .filter_map(|goal| {
                        let before = nav.distances[origin][goal.target];
                        let after = nav.distances[next][goal.target];
                        (before == after.saturating_add(cost))
                            .then_some(goal.value - before as f64 * 0.75 - 0.1)
                    })
                    .fold(-2.0_f64, f64::max);
                (value, 0, 0)
            }
            _ => continue,
        };
        let finishes =
            player.progress + progress >= progress_target && player.score + score >= score_target;
        let features = [
            1.0,
            priority / 20.0,
            f64::from(score) / 4.0,
            f64::from(progress),
            f64::from(player.score) / f64::from(score_target),
            f64::from(player.progress) / f64::from(progress_target),
            f64::from(sum(&cargo)) / f64::from(CAPACITY),
            f64::from(view.points) / 4.0,
            f64::from(view.round) / f64::from(view.mode.round_limit()),
            if matches!(action, Action::Load) {
                1.0
            } else {
                0.0
            },
            if matches!(action, Action::Sail { .. }) {
                1.0
            } else {
                0.0
            },
            if matches!(action, Action::Anchor) {
                1.0
            } else {
                0.0
            },
            if view.mode == Mode::Soundings {
                1.0
            } else {
                0.0
            },
            if view.mode == Mode::Lanterns {
                1.0
            } else {
                0.0
            },
            if view.mode == Mode::Regatta { 1.0 } else { 0.0 },
        ];
        if let Some(value) = model.filter(|model| model.valid()) {
            let base = if finishes { 1000.0 } else { priority };
            let score = base + 1.7 * value.value(&features).tanh();
            if best.as_ref().map_or(true, |(maximum, _)| score > *maximum) {
                best = Some((
                    score,
                    Decision {
                        action: action.clone(),
                        features,
                    },
                ));
            }
        } else {
            let score = if finishes { 1000.0 } else { priority };
            if best.as_ref().map_or(true, |(maximum, _)| score > *maximum) {
                best = Some((
                    score,
                    Decision {
                        action: action.clone(),
                        features,
                    },
                ));
            }
        }
    }
    best.map(|(_, decision)| decision)
}

fn crate_value(view: &Observation, seat: u8, good: usize, own: Goods) -> f64 {
    let origin = &view.tiles[view.players[seat as usize].tile as usize];
    let dock_distance = view
        .tiles
        .iter()
        .filter(|tile| {
            tile.dock
                .is_some_and(|dock| view.markets[dock as usize].demand_good as usize == good)
        })
        .map(|tile| distance(origin.q, origin.r, tile.q, tile.r))
        .min()
        .unwrap_or(7);
    let beacon = view.mode == Mode::Lanterns
        && good > 0
        && own[good] == 0
        && view
            .tiles
            .iter()
            .any(|tile| tile.terrain == Some(Terrain::Beacon) && tile.lit_by.is_none());
    let freight = 2.4 / (1.0 + f64::from(dock_distance));
    freight + if beacon { 2.5 } else { 0.0 } - 0.25 * f64::from(own[good].saturating_sub(1))
}

pub fn negotiate(view: &Observation, allow_proposal: bool) -> Option<Action> {
    let seat = view.seat?;
    let own = view.cargo?;
    if view.winners.is_some() {
        return None;
    }
    let utility: [f64; 3] = std::array::from_fn(|good| crate_value(view, seat, good, own));
    let value = |hold: Goods| -> f64 {
        hold.iter()
            .zip(utility)
            .map(|(&n, v)| f64::from(n) * v)
            .sum()
    };
    for offer in view.offers.iter().filter(|offer| offer.to == seat) {
        let leader =
            view.players[offer.from as usize].progress > view.players[seat as usize].progress;
        let exchange = contains(&own, &offer.take)
            && sum(&own) - sum(&offer.take) + sum(&offer.give) <= u16::from(CAPACITY);
        let premium = if leader { 0.65 } else { 0.15 };
        return Some(
            if exchange && value(offer.give) - value(offer.take) > premium {
                Action::Accept { id: offer.id }
            } else {
                let wanted = (0..3)
                    .filter(|&good| offer.give[good] > 0)
                    .max_by(|&a, &b| utility[a].total_cmp(&utility[b]));
                let spare = (0..3)
                    .filter(|&good| own[good] > 1)
                    .min_by(|&a, &b| utility[a].total_cmp(&utility[b]));
                match (wanted, spare) {
                    (Some(wanted), Some(spare))
                        if offer.previous.is_none()
                            && spare != wanted
                            && utility[wanted] - utility[spare] > premium =>
                    {
                        let mut give = [0; 3];
                        let mut take = [0; 3];
                        give[spare] = 1;
                        take[wanted] = 1;
                        Action::Counter {
                            id: offer.id,
                            give,
                            take,
                        }
                    }
                    _ => Action::Decline { id: offer.id },
                }
            },
        );
    }
    if !allow_proposal
        || seat != view.active
        || view.offers.iter().any(|offer| offer.from == seat)
        || view
            .trade_history
            .iter()
            .any(|record| record.offer.from == seat && record.offer.turn == view.turn)
    {
        return None;
    }
    let spare = (0..3)
        .filter(|&good| own[good] > 1)
        .min_by(|&a, &b| utility[a].total_cmp(&utility[b]))?;
    let wanted = (0..3)
        .filter(|&good| own[good] == 0)
        .max_by(|&a, &b| utility[a].total_cmp(&utility[b]))?;
    if utility[wanted] - utility[spare] <= 0.25 {
        return None;
    }
    let (to, _) = view
        .players
        .iter()
        .enumerate()
        .filter(|(index, player)| *index != seat as usize && player.cargo_count > 0)
        .max_by_key(|(_, player)| (player.cargo_count, std::cmp::Reverse(player.progress)))?;
    let mut give = [0; 3];
    let mut take = [0; 3];
    give[spare] = 1;
    take[wanted] = 1;
    Some(Action::Offer {
        to: to as u8,
        give,
        take,
    })
}
