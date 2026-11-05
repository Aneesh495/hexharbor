use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::board::Mode;
use crate::observe::Observation;
use crate::policy::{choose, negotiate, Model, FEATURES};
use crate::rules::{Action, Game, Result};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub seat: u8,
    pub action: Action,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub format: u8,
    pub mode: Mode,
    pub seed: u32,
    pub seats: usize,
    pub actions: usize,
    pub rounds: u8,
    pub winners: Vec<u8>,
    pub scores: Vec<u8>,
    pub progress: Vec<u8>,
    pub trades: usize,
    pub max_decision_us: u128,
    pub candidate: Option<u8>,
    pub objective_reached: bool,
}

pub struct Simulation {
    pub genesis: Game,
    pub state: Game,
    pub journal: Vec<Step>,
    pub outcome: Outcome,
    pub samples: Vec<(u8, [f64; FEATURES])>,
}

pub fn simulate(
    mode: Mode,
    seed: u32,
    seats: usize,
    model: Option<&Model>,
    candidate: Option<u8>,
    trades: bool,
) -> Result<Simulation> {
    let genesis = Game::new(
        mode,
        seed,
        (0..seats)
            .map(|index| format!("Captain {}", index + 1))
            .collect(),
    )?;
    let mut state = genesis.clone();
    let mut journal = Vec::new();
    let mut samples = Vec::new();
    let mut max_decision_us = 0;
    let mut radio_tick = 0;
    while state.winners.is_none() && journal.len() < 2400 {
        let started = Instant::now();
        let mut next = None;
        if trades {
            while radio_tick < state.players.len() {
                let seat = ((state.active as usize + radio_tick) % state.players.len()) as u8;
                radio_tick += 1;
                if let Some(action) = negotiate(&state.observe(Some(seat)), true) {
                    if state.apply(seat, &action).is_ok() {
                        next = Some(Step { seat, action });
                        radio_tick = 0;
                        break;
                    }
                }
            }
        }
        if next.is_none() {
            let seat = state.active;
            let decision = choose(
                &state.observe(Some(seat)),
                if candidate == Some(seat) { model } else { None },
            );
            let action = if let Some(decision) = decision {
                samples.push((seat, decision.features));
                decision.action
            } else {
                Action::Anchor
            };
            next = Some(Step { seat, action });
            radio_tick = 0;
        }
        let step = next.expect("a physical or radio action");
        max_decision_us = max_decision_us.max(started.elapsed().as_micros());
        state = state.apply(step.seat, &step.action)?;
        journal.push(step);
    }
    let winners = state
        .winners
        .clone()
        .ok_or(crate::rules::RuleError("Simulation step budget exhausted."))?;
    let (target, required) = mode.target();
    let outcome = Outcome {
        format: 1,
        mode,
        seed,
        seats,
        actions: journal.len(),
        rounds: state.round,
        winners,
        scores: state.players.iter().map(|player| player.score).collect(),
        progress: state.players.iter().map(|player| player.progress).collect(),
        trades: state
            .trade_history
            .iter()
            .filter(|entry| entry.disposition == crate::rules::TradeDisposition::Accepted)
            .count(),
        max_decision_us,
        candidate,
        objective_reached: state
            .players
            .iter()
            .any(|player| player.score >= target && player.progress >= required),
    };
    Ok(Simulation {
        genesis,
        state,
        journal,
        outcome,
        samples,
    })
}

pub fn replay(genesis: Game, journal: &[Step], at: u32) -> Result<Observation> {
    let mut state = genesis;
    for step in journal.iter().take(at as usize) {
        state = state.apply(step.seat, &step.action)?;
    }
    Ok(state.observe(None))
}
