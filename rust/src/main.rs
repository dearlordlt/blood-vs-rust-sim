//! galaxy-sim GALAXY YEARS [--check] [--pace] [--record FILE]
//!
//! Prints the history to stdout and timings to stderr. `--check` prints every year with a
//! fingerprint of the whole galaxy; without it, only the last year is printed. `--pace` adds
//! the time each year took, and `--record` writes what the viewer shows.

mod galaxy;
mod people;
mod record;
mod states;
mod trade;

use galaxy::{Galaxy, mix};
use people::Planet;
use record::Recorder;
use states::{Events, Stance, State};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use trade::{Course, Ship};

struct World {
    planets: Vec<Planet>,
    ships: Vec<Ship>,
    states: Vec<State>,
}

fn fingerprint(world: &World) -> u64 {
    let mut h = 0u64;
    let mut add = |v: u64| h = mix(h ^ v);
    for planet in &world.planets {
        for g in 0..galaxy::GOODS {
            add(planet.stock[g] as u64);
            add(planet.price[g] as u64);
        }
        add(u64::from(planet.owner) << 32 | u64::from(planet.enemy));
        add((planet.tax as u64) << 32 | planet.unrest as u64);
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
        match &ship.course {
            Course::Docked { planet, rest } => add(u64::from(*planet) << 32 | u64::from(*rest)),
            Course::Flying(v) | Course::Loading { voyage: v, .. } => {
                add(u64::from(v.dest) << 32 | u64::from(v.months));
                v.route.iter().for_each(|&star| add(u64::from(star)));
            }
            Course::Arrived { planet } => add(u64::from(*planet)),
        }
    }
    for state in &world.states {
        add(state.id);
        add(u64::from(state.capital));
        add(state.treasury as u64);
        add(state.fleet as u64);
        add(state.tax as u64);
        match state.stance {
            Stance::Peace => add(0),
            Stance::Attacking { enemy, years } => {
                add(1 << 40 | u64::from(enemy) << 8 | u64::from(years))
            }
            Stance::Defending { enemy } => add(2 << 40 | u64::from(enemy) << 8),
        }
    }
    h
}

#[derive(Default)]
struct Totals {
    moved: u64,
    sold: u64,
    events: Events,
}

fn report(year: u64, world: &World, totals: &Totals) {
    let people: usize = world.planets.iter().map(|p| p.people.len()).sum();
    let born: u64 = world.planets.iter().map(|p| p.born).sum();
    let died: u64 = world.planets.iter().map(|p| p.died).sum();
    let lost: i64 = world.ships.iter().map(|s| s.lost).sum();
    let ruled = world
        .planets
        .iter()
        .filter(|p| p.owner != people::NOBODY)
        .count();
    let states = world
        .states
        .iter()
        .filter(|s| !s.planets.is_empty())
        .count();
    println!(
        "year={year} people={people} born={born} died={died} moved={} sold={} stolen={lost} states={states} \
         ruled={ruled} settled={} wars={} conquered={} rebelled={} hash={:016x}",
        totals.moved,
        totals.sold,
        totals.events.settled,
        totals.events.wars,
        totals.events.conquered,
        totals.events.rebelled,
        fingerprint(world)
    );
}

struct Options {
    galaxy: String,
    years: u64,
    check: bool,
    pace: bool,
    record: Option<String>,
}

fn run(options: &Options) -> Result<(), String> {
    let start = Instant::now();
    let path = &options.galaxy;
    let text = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let galaxy = Galaxy::parse(&text).ok_or_else(|| format!("{path}: not a galaxy file"))?;
    let mut planets: Vec<Planet> = galaxy
        .sites
        .iter()
        .enumerate()
        .map(|(i, s)| Planet::settle(s, i, galaxy.seed))
        .collect();
    let ships = (0..galaxy.ships)
        .map(|i| Ship::launch(i, &galaxy))
        .collect();
    let states = states::found(&galaxy, &mut planets);
    let mut world = World {
        planets,
        ships,
        states,
    };
    let load = start.elapsed();
    let mut recorder = options
        .record
        .is_some()
        .then(|| Recorder::new(&world.planets, &world.ships));

    let mut totals = Totals::default();
    let [mut live, mut arrive, mut trade, mut govern] = [Duration::ZERO; 4];
    let mut pace = Vec::new();
    for year in 1..=options.years {
        let year_key = mix(galaxy.seed ^ mix(year));
        let t0 = Instant::now();
        people::live(&galaxy, &mut world.planets, year_key);
        let t1 = Instant::now();
        totals.moved += people::arrive(&mut world.planets);
        let t2 = Instant::now();
        for month in 0..12 {
            let month_key = mix(year_key.wrapping_add(month));
            totals.sold += trade::month(&galaxy, &mut world.planets, &mut world.ships, month_key);
            if let Some(recorder) = &mut recorder {
                recorder.month(&world.ships);
            }
        }
        let t3 = Instant::now();
        states::govern(
            &galaxy,
            &mut world.planets,
            &mut world.states,
            year_key,
            &mut totals.events,
        );
        let t4 = Instant::now();
        live += t1 - t0;
        arrive += t2 - t1;
        trade += t3 - t2;
        govern += t4 - t3;
        pace.push((t4 - t0).as_micros().to_string());
        if let Some(recorder) = &mut recorder {
            recorder.year(year, &world.planets, &totals.events);
        }
        if options.check || year == options.years {
            report(year, &world, &totals);
        }
    }
    if let (Some(path), Some(recorder)) = (&options.record, recorder) {
        std::fs::write(path, recorder.finish()).map_err(|e| format!("{path}: {e}"))?;
    }
    let sim: Duration = live + arrive + trade + govern;
    eprintln!(
        "load_ms={} people_ms={} arrive_ms={} trade_ms={} states_ms={} sim_ms={}",
        load.as_millis(),
        live.as_millis(),
        arrive.as_millis(),
        trade.as_millis(),
        govern.as_millis(),
        sim.as_millis()
    );
    if options.pace {
        eprintln!("pace_us={}", pace.join(","));
    }
    Ok(())
}

fn options() -> Result<Options, &'static str> {
    const USAGE: &str = "usage: galaxy-sim GALAXY YEARS [--check] [--pace] [--record FILE]";
    let mut args = std::env::args().skip(1);
    let (Some(galaxy), Some(years)) = (args.next(), args.next()) else {
        return Err(USAGE);
    };
    let years = years
        .parse()
        .map_err(|_| "galaxy-sim: YEARS must be a number")?;
    let mut options = Options {
        galaxy,
        years,
        check: false,
        pace: false,
        record: None,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => options.check = true,
            "--pace" => options.pace = true,
            "--record" => options.record = Some(args.next().ok_or(USAGE)?),
            _ => return Err(USAGE),
        }
    }
    Ok(options)
}

fn main() -> ExitCode {
    let options = match options() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    // Let the main thread work in the pool, instead of waking another thread for every step.
    if let Err(e) = rayon::ThreadPoolBuilder::new()
        .use_current_thread()
        .build_global()
    {
        eprintln!("galaxy-sim: {e}");
        return ExitCode::FAILURE;
    }
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("galaxy-sim: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Blood version has the same test with the same number.
    #[test]
    fn fifty_years_of_history_never_change() {
        let g = galaxy::tests::tiny();
        let mut planets = people::tests::tiny_planets(&g);
        let states = states::found(&g, &mut planets);
        let mut world = World {
            planets,
            ships: (0..g.ships).map(|i| Ship::launch(i, &g)).collect(),
            states,
        };
        let mut events = Events::default();
        for year in 1..=50 {
            let year_key = mix(g.seed ^ mix(year));
            people::live(&g, &mut world.planets, year_key);
            people::arrive(&mut world.planets);
            for month in 0..12 {
                trade::month(
                    &g,
                    &mut world.planets,
                    &mut world.ships,
                    mix(year_key.wrapping_add(month)),
                );
            }
            states::govern(
                &g,
                &mut world.planets,
                &mut world.states,
                year_key,
                &mut events,
            );
        }
        assert_eq!(fingerprint(&world), 1_592_989_345_378_097_070);
    }
}
