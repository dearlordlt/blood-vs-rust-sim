//! What the viewer shows: who rules which planet, and where a few hundred ships fly.

use crate::people::Planet;
use crate::states::Events;
use crate::trade::Ship;
use std::fmt::Write;

const SHIPS: usize = 400;

pub struct Recorder {
    out: String,
    owners: Vec<u32>,
    /// Every how many ships one is recorded, and the star each was last seen at.
    step: usize,
    stars: Vec<u32>,
    month: u32,
}

impl Recorder {
    pub fn new(planets: &[Planet], ships: &[Ship]) -> Recorder {
        let step = (ships.len() / SHIPS).max(1);
        let stars: Vec<u32> = ships.iter().step_by(step).map(|s| s.star).collect();
        let mut out = String::new();
        for (i, planet) in planets.iter().enumerate() {
            let _ = writeln!(out, "owner {i} {}", planet.owner as i32);
        }
        for (i, star) in stars.iter().enumerate() {
            let _ = writeln!(out, "ship 0 {i} {star}");
        }
        Recorder {
            out,
            owners: planets.iter().map(|p| p.owner).collect(),
            step,
            stars,
            month: 0,
        }
    }

    pub fn month(&mut self, ships: &[Ship]) {
        self.month += 1;
        for (i, ship) in ships.iter().step_by(self.step).enumerate() {
            let star = ship.star;
            if star != self.stars[i] {
                self.stars[i] = star;
                let _ = writeln!(self.out, "ship {} {i} {star}", self.month);
            }
        }
    }

    pub fn year(&mut self, year: u64, planets: &[Planet], events: &Events) {
        let people: usize = planets.iter().map(|p| p.people.len()).sum();
        let _ = writeln!(
            self.out,
            "year {year} {people} {} {} {}",
            events.wars, events.conquered, events.rebelled
        );
        for (i, planet) in planets.iter().enumerate() {
            if planet.owner != self.owners[i] {
                self.owners[i] = planet.owner;
                let _ = writeln!(self.out, "owner {i} {}", planet.owner as i32);
            }
        }
    }

    pub fn finish(self) -> String {
        self.out
    }
}
