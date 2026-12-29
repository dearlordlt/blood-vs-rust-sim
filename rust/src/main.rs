//! galaxy-sim GALAXY YEARS [--check]
//!
//! Prints the history to stdout and timings to stderr. `--check` prints every year with a
//! fingerprint of the whole galaxy; without it, only the last year is printed.

mod galaxy;
mod people;
mod trade;

use galaxy::{Galaxy, mix};
use people::Planet;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use trade::{Ship, State};

struct World {
    planets: Vec<Planet>,
    ships: Vec<Ship>,
}

fn fingerprint(world: &World) -> u64 {
    let mut h = 0u64;
    let mut add = |v: u64| h = mix(h ^ v);
    for planet in &world.planets {
        for g in 0..galaxy::GOODS {
            add(planet.stock[g] as u64);
            add(planet.price[g] as u64);
        }
        for p in &planet.people {
            add(p.id);
            add((p.wealth as u64) << 32
                | u64::from(p.skill) << 16
                | u64::from(p.age) << 8
                | u64::from(p.job));
            add(u64::from(p.health) << 8 | u64::from(p.mood));
        }
    }
    for ship in &world.ships {
        add(ship.id);
        add(ship.cash as u64);
        add(ship.cargo as u64);
        add(u64::from(ship.good));
        match &ship.state {
            State::Docked { planet, rest } => add(u64::from(*planet) << 32 | u64::from(*rest)),
            State::Flying(v) | State::Loading { voyage: v, .. } => {
                add(u64::from(v.dest) << 32 | u64::from(v.months));
                v.route.iter().for_each(|&star| add(u64::from(star)));
            }
            State::Arrived { planet } => add(u64::from(*planet)),
        }
    }
    h
}

#[derive(Default)]
struct Totals {
    moved: u64,
    sold: u64,
}

fn report(year: u64, world: &World, totals: &Totals) {
    let people: usize = world.planets.iter().map(|p| p.people.len()).sum();
    let born: u64 = world.planets.iter().map(|p| p.born).sum();
    let died: u64 = world.planets.iter().map(|p| p.died).sum();
    let lost: i64 = world.ships.iter().map(|s| s.lost).sum();
    println!(
        "year={year} people={people} born={born} died={died} moved={} sold={} stolen={lost} hash={:016x}",
        totals.moved,
        totals.sold,
        fingerprint(world)
    );
}

fn run(path: &str, years: u64, check: bool) -> Result<(), String> {
    let start = Instant::now();
    let text = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let galaxy = Galaxy::parse(&text).ok_or_else(|| format!("{path}: not a galaxy file"))?;
    let mut world = World {
        planets: galaxy
            .sites
            .iter()
            .enumerate()
            .map(|(i, s)| Planet::settle(s, i, galaxy.seed))
            .collect(),
        ships: (0..galaxy.ships)
            .map(|i| Ship::launch(i, &galaxy))
            .collect(),
    };
    let load = start.elapsed();

    let mut totals = Totals::default();
    let (mut live, mut arrive, mut trade) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
    for year in 1..=years {
        let year_key = mix(galaxy.seed ^ mix(year));
        let t0 = Instant::now();
        people::live(&galaxy, &mut world.planets, year_key);
        let t1 = Instant::now();
        totals.moved += people::arrive(&mut world.planets);
        let t2 = Instant::now();
        for month in 0..12 {
            let month_key = mix(year_key.wrapping_add(month));
            totals.sold += trade::month(&galaxy, &mut world.planets, &mut world.ships, month_key);
        }
        live += t1 - t0;
        arrive += t2 - t1;
        trade += t2.elapsed();
        if check || year == years {
            report(year, &world, &totals);
        }
    }
    eprintln!(
        "load_ms={} people_ms={} arrive_ms={} trade_ms={} sim_ms={}",
        load.as_millis(),
        live.as_millis(),
        arrive.as_millis(),
        trade.as_millis(),
        (live + arrive + trade).as_millis()
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (path, years) = match args.as_slice() {
        [path, years, ..] => (path, years.parse::<u64>()),
        _ => {
            eprintln!("usage: galaxy-sim GALAXY YEARS [--check]");
            return ExitCode::from(2);
        }
    };
    let Ok(years) = years else {
        eprintln!("galaxy-sim: YEARS must be a number");
        return ExitCode::from(2);
    };
    // Let the main thread work in the pool, instead of waking another thread for every step.
    if let Err(e) = rayon::ThreadPoolBuilder::new()
        .use_current_thread()
        .build_global()
    {
        eprintln!("galaxy-sim: {e}");
        return ExitCode::FAILURE;
    }
    match run(path, years, args.iter().any(|a| a == "--check")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("galaxy-sim: {message}");
            ExitCode::FAILURE
        }
    }
}
