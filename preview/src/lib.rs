use hex_harbor::board::Mode;
use hex_harbor::policy::{choose, negotiate};
use hex_harbor::rules::{Action, Game};
use hex_harbor::run::{replay, Step};
use serde_json::{json, Value};
use std::cell::RefCell;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = RefCell::new(Vec::new());
    static OUTPUT: RefCell<Vec<u8>> = RefCell::new(Vec::new());
}

#[no_mangle]
pub extern "C" fn harbor_alloc(size: usize) -> *mut u8 {
    if size > 2_000_000 {
        return std::ptr::null_mut();
    }
    INPUT.with(|input| {
        let mut input = input.borrow_mut();
        input.resize(size, 0);
        input.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn harbor_response() -> *const u8 {
    OUTPUT.with(|output| output.borrow().as_ptr())
}

fn operation(message: Value) -> Result<Value, Box<dyn std::error::Error>> {
    match message["op"].as_str().unwrap_or_default() {
        "new" => {
            let mode: Mode = serde_json::from_value(message["mode"].clone())?;
            let seed: u32 = serde_json::from_value(message["seed"].clone())?;
            let names: Vec<String> = serde_json::from_value(message["names"].clone())?;
            let key: [u32; 2] = serde_json::from_value(message["fog_key"].clone())?;
            Ok(json!(Game::with_fog_key(mode, seed, key, names)?))
        }
        "apply" | "observe" | "bot" => {
            let state: Game = serde_json::from_value(message["state"].clone())?;
            state.check_invariants()?;
            let seat: Option<u8> = serde_json::from_value(message["seat"].clone())?;
            if message["op"] == "observe" {
                return Ok(json!(state.observe(seat)));
            }
            let seat = seat.ok_or("Choose a captain.")?;
            if message["op"] == "apply" {
                let action: Action = serde_json::from_value(message["action"].clone())?;
                return Ok(json!(state.apply(seat, &action)?));
            }
            let view = state.observe(Some(seat));
            let action = if message["radio"] == true {
                negotiate(&view, message["propose"] == true)
            } else {
                choose(&view, None).map(|decision| decision.action)
            };
            Ok(json!(
                action.filter(|action| state.apply(seat, action).is_ok())
            ))
        }
        "replay" => {
            let genesis: Game = serde_json::from_value(message["genesis"].clone())?;
            genesis.check_invariants()?;
            let journal: Vec<Step> = serde_json::from_value(message["journal"].clone())?;
            let at: u32 = serde_json::from_value(message["at"].clone())?;
            if journal.len() > 4096 || at as usize > journal.len() {
                return Err("Replay is out of range.".into());
            }
            Ok(json!(replay(genesis, &journal, at)?))
        }
        _ => Err("Unknown rules request.".into()),
    }
}

#[no_mangle]
pub extern "C" fn harbor_call() -> usize {
    let result = INPUT.with(|input| {
        serde_json::from_slice(&input.borrow())
            .map_err(Into::into)
            .and_then(operation)
    });
    let payload = match result {
        Ok(value) => json!({"ok": true, "value": value}),
        Err(err) => json!({"ok": false, "error": err.to_string()}),
    };
    OUTPUT.with(|output| {
        let mut output = output.borrow_mut();
        output.clear();
        serde_json::to_writer(&mut *output, &payload).expect("in-memory output");
        output.len()
    })
}
