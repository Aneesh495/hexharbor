//! Offline command-line entrypoint to the standalone mathematical study.
#[allow(dead_code)]
#[path = "../src/hex_independence.rs"]
mod study;

use std::io::{Read, Write};
use study::{full_study_mask, OrbitCertificate, RowProfileCertificate};

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command, radius, allowed] if command == "orbit" => {
            let radius = radius.parse::<u8>().map_err(|_| "invalid radius")?;
            let allowed = if allowed == "full" {
                full_study_mask(radius).map_err(|e| format!("{e:?}"))?
            } else {
                allowed.parse::<u64>().map_err(|_| "invalid cell mask")?
            };
            let cert = OrbitCertificate::build(radius, allowed).map_err(|e| format!("{e:?}"))?;
            cert.verify().map_err(|e| format!("{e:?}"))?;
            std::io::stdout()
                .write_all(cert.encode().as_bytes())
                .map_err(|e| e.to_string())?;
        }
        [command, radius, allowed] if command == "rows" => {
            let radius = radius.parse::<u8>().map_err(|_| "invalid radius")?;
            let allowed = if allowed == "full" {
                full_study_mask(radius).map_err(|e| format!("{e:?}"))?
            } else {
                allowed.parse::<u64>().map_err(|_| "invalid cell mask")?
            };
            let cert = RowProfileCertificate::build(radius, allowed).map_err(|e| format!("{e:?}"))?;
            cert.verify().map_err(|e| format!("{e:?}"))?;
            std::io::stdout()
                .write_all(cert.encode().as_bytes())
                .map_err(|e| e.to_string())?;
        }
        [command] if command == "verify-rows" => {
            let mut input = String::new();
            std::io::stdin()
                .take(1_000_001)
                .read_to_string(&mut input)
                .map_err(|e| e.to_string())?;
            let cert = RowProfileCertificate::decode(&input).map_err(|e| format!("{e:?}"))?;
            cert.verify().map_err(|e| format!("{e:?}"))?;
            println!(
                "verified radius={} states={} selection-count={}",
                cert.radius,
                cert.states.len(),
                cert.polynomial.iter().sum::<u64>()
            );
        }
        [command] if command == "verify" => {
            let mut input = String::new();
            std::io::stdin()
                .take(32_769)
                .read_to_string(&mut input)
                .map_err(|e| e.to_string())?;
            let cert = OrbitCertificate::decode(&input).map_err(|e| format!("{e:?}"))?;
            cert.verify().map_err(|e| format!("{e:?}"))?;
            println!(
                "verified radius={} orbit-count={}",
                cert.radius,
                cert.report.orbits.iter().sum::<u64>()
            );
        }
        _ => {
            return Err(
                "usage: hex-orbits orbit RADIUS full|MASK | hex-orbits verify < certificate | hex-orbits rows RADIUS full|MASK | hex-orbits verify-rows < certificate".into(),
            )
        }
    }
    Ok(())
}

fn main() {
    if let Err(message) = run() {
        eprintln!("study: {message}");
        std::process::exit(2);
    }
}
