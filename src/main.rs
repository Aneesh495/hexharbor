use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;

use hex_harbor::board::Mode;
use hex_harbor::policy::{choose, negotiate, Model};
use hex_harbor::rules::{Action, Game};
use hex_harbor::run::{replay, simulate, Step};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    New {
        mode: Mode,
        seed: u32,
        fog_key: Option<[u32; 2]>,
        names: Vec<String>,
    },
    Apply {
        state: Game,
        seat: u8,
        action: Action,
    },
    Observe {
        state: Game,
        seat: Option<u8>,
    },
    Bot {
        state: Game,
        seat: u8,
        radio: bool,
        propose: bool,
        model: Option<Model>,
    },
    Replay {
        genesis: Game,
        journal: Vec<Step>,
        at: u32,
    },
}

fn request(message: Request) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(match message {
        Request::New {
            mode,
            seed,
            fog_key,
            names,
        } => json!(match fog_key {
            Some(key) => Game::with_fog_key(mode, seed, key, names),
            None => Game::new(mode, seed, names),
        }?),
        Request::Apply {
            state,
            seat,
            action,
        } => {
            state.check_invariants()?;
            json!(state.apply(seat, &action)?)
        }
        Request::Observe { state, seat } => {
            state.check_invariants()?;
            json!(state.observe(seat))
        }
        Request::Bot {
            state,
            seat,
            radio,
            propose,
            model,
        } => {
            state.check_invariants()?;
            let view = state.observe(Some(seat));
            let suggested = if radio {
                negotiate(&view, propose)
            } else {
                choose(&view, model.as_ref()).map(|decision| decision.action)
            };
            json!(suggested.filter(|action| state.apply(seat, action).is_ok()))
        }
        Request::Replay {
            genesis,
            journal,
            at,
        } => {
            genesis.check_invariants()?;
            if journal.len() > 4096 || at as usize > journal.len() {
                return Err("Replay exceeds its declared range.".into());
            }
            json!(replay(genesis, &journal, at)?)
        }
    })
}

fn worker() -> io::Result<()> {
    let input = io::stdin().lock();
    let mut output = io::stdout().lock();
    for line in input.lines() {
        let line = line?;
        let decoded = if line.len() > 2_000_000 {
            Err("Worker message exceeds the size limit.".into())
        } else {
            serde_json::from_str(&line)
                .map_err(Into::into)
                .and_then(request)
        };
        let envelope = match decoded {
            Ok(value) => json!({ "ok": true, "value": value }),
            Err(error) => json!({ "ok": false, "error": error.to_string() }),
        };
        writeln!(output, "{envelope}")?;
        output.flush()?;
    }
    Ok(())
}

fn model_at(path: &str) -> Result<Model, Box<dyn std::error::Error>> {
    let model: Model = serde_json::from_slice(&fs::read(path)?)?;
    if !model.valid() {
        return Err("Invalid policy model.".into());
    }
    Ok(model)
}

fn count(value: &str, limit: usize) -> Result<usize, Box<dyn std::error::Error>> {
    let count: usize = value.parse()?;
    if !(1..=limit).contains(&count) {
        return Err("Count outside allowed range.".into());
    }
    Ok(count)
}

fn validate_seed_range(start: u32, games: usize) -> Result<(), &'static str> {
    // count() already guarantees a positive, bounded number of games.
    start
        .checked_add((games - 1) as u32)
        .ok_or("Seed range overflows u32.")?;
    Ok(())
}

const USAGE: &str = "Usage: hex-harbor worker | simulate GAMES START MODEL_OR_- on|off OUTPUT | train GAMES SEED OUTPUT | traces GAMES SEED OUTPUT";

fn cli(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    match args {
        [command] if command == "--help" || command == "-h" => println!("{USAGE}"),
        [command] if command == "worker" => worker()?,
        [command, games, start, policy, radio, output] if command == "simulate" => {
            let games = count(games, 20_000)?;
            let start: u32 = start.parse()?;
            validate_seed_range(start, games)?;
            let model = if policy == "-" {
                None
            } else {
                Some(model_at(policy)?)
            };
            let radio = match radio.as_str() {
                "on" => true,
                "off" => false,
                _ => return Err("Radio flag is on or off.".into()),
            };
            let mut out: Box<dyn Write> = if output == "-" {
                Box::new(io::stdout().lock())
            } else {
                Box::new(io::BufWriter::new(
                    fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(output)?,
                ))
            };
            for index in 0..games {
                let mode = Mode::ALL[index % 4];
                let seats = 2 + (index / 4) % 5;
                let candidate = model
                    .as_ref()
                    .map(|_| ((index / 20 + index % 4) % seats) as u8);
                let sample = simulate(
                    mode,
                    start + index as u32,
                    seats,
                    model.as_ref(),
                    candidate,
                    radio,
                )?;
                writeln!(out, "{}", serde_json::to_string(&sample.outcome)?)?;
            }
            out.flush()?;
        }
        [command, games, seed, output] if command == "train" => {
            let games = count(games, 2_000)?;
            let seed: u32 = seed.parse()?;
            let mut model = Model::new(seed);
            for index in 0..games {
                let mode = Mode::ALL[index % 4];
                let seats = 2 + (index / 4) % 5;
                let candidate = ((index / 20 + index % 4) % seats) as u8;
                let sample = simulate(
                    mode,
                    seed.wrapping_mul(100_003).wrapping_add(index as u32),
                    seats,
                    Some(&model),
                    Some(candidate),
                    index % 2 == 0,
                )?;
                for (seat, features) in sample.samples {
                    let target = if sample.outcome.winners.contains(&seat) {
                        1.0 / sample.outcome.winners.len() as f64
                    } else {
                        -0.5
                    };
                    model.fit(&features, target);
                }
            }
            let path = Path::new(output);
            let temp = path.with_extension("json.tmp");
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            writeln!(file, "{}", serde_json::to_string_pretty(&model)?)?;
            file.sync_all()?;
            fs::rename(temp, path)?;
        }
        [command, games, seed, output] if command == "traces" => {
            let games = count(games, 200)?;
            let seed: u32 = seed.parse()?;
            validate_seed_range(seed, games)?;
            let mut out = io::BufWriter::new(
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(output)?,
            );
            for index in 0..games {
                let sample = simulate(
                    Mode::ALL[index % 4],
                    seed + index as u32,
                    2 + (index / 4) % 5,
                    None,
                    None,
                    true,
                )?;
                let public = sample.state.observe(None);
                writeln!(
                    out,
                    "{}",
                    json!({
                        "genesis": sample.genesis, "journal": sample.journal,
                        "final_state": sample.state, "public": public, "outcome": sample.outcome,
                    })
                )?;
            }
            out.flush()?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() {
    if let Err(error) = cli(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
