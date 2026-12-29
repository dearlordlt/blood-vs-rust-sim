//! Part 3 of the year: states collect taxes, settle, fight and fall apart.

use crate::galaxy::{Galaxy, mix};
use crate::people::{NOBODY, Planet};
use rayon::prelude::*;

pub struct State {
    pub id: u64,
    pub capital: u32,
    pub treasury: i64,
    pub tax: i64,
    pub fleet: i64,
    pub stance: Stance,
    /// Its planets, counted once a year. A state without any is gone, and its place is free.
    pub planets: Vec<u32>,
    colony: Option<u32>,
    target: Option<u32>,
}

pub enum Stance {
    Peace,
    Attacking { enemy: u32, years: u32 },
    Defending { enemy: u32 },
}

impl Stance {
    pub fn enemy(&self) -> u32 {
        match *self {
            Stance::Peace => NOBODY,
            Stance::Attacking { enemy, .. } | Stance::Defending { enemy } => enemy,
        }
    }
}

#[derive(Default)]
pub struct Events {
    pub settled: u64,
    pub wars: u64,
    pub conquered: u64,
    pub rebelled: u64,
}

fn value(planet: &Planet, rich: &[i64]) -> i64 {
    planet.people.len() as i64 + rich.iter().sum::<i64>() * 2
}

impl State {
    fn new(id: u64, capital: u32, fleet: i64) -> State {
        State {
            id,
            capital,
            treasury: 1000,
            tax: 10,
            fleet,
            stance: Stance::Peace,
            planets: Vec::new(),
            colony: None,
            target: None,
        }
    }

    /// Finds the best free planet and the best foreign planet next to this state's own.
    fn plan(&mut self, me: u32, galaxy: &Galaxy, planets: &[Planet], fleets: &[i64]) {
        let attacked = match self.stance {
            Stance::Attacking { enemy, .. } => enemy,
            _ => NOBODY,
        };
        let (mut free, mut foreign) = (0, 0);
        self.colony = None;
        self.target = None;
        for &mine in &self.planets {
            let home = galaxy.sites[mine as usize].star;
            let around = galaxy.stars[home as usize].lanes.iter().map(|lane| lane.to);
            for star in std::iter::once(home).chain(around) {
                for &there in &galaxy.stars[star as usize].planets {
                    let planet = &planets[there as usize];
                    if planet.owner == me {
                        continue;
                    }
                    let value = value(planet, &galaxy.sites[there as usize].rich);
                    if planet.owner == NOBODY {
                        if value > free {
                            free = value;
                            self.colony = Some(there);
                        }
                    } else if attacked == NOBODY || planet.owner == attacked {
                        let score = value * 1000 / (fleets[planet.owner as usize] + 100);
                        if score > foreign {
                            foreign = score;
                            self.target = Some(there);
                        }
                    }
                }
            }
        }
    }

    /// Pays the bills, sets the tax and builds ships.
    fn budget(&mut self) {
        let count = self.planets.len() as i64;
        self.fleet -= self.fleet / 10;
        self.treasury -= count * (200 + 4 * count);
        if self.treasury < 0 {
            self.treasury = 0;
            self.fleet -= self.fleet / 4;
            self.tax = (self.tax + 2).min(40);
        } else {
            self.tax = (self.tax - 1).max(5);
        }
        let share = if let Stance::Peace = self.stance {
            8
        } else {
            2
        };
        let spend = self.treasury / share;
        self.treasury -= spend;
        self.fleet += spend / 10;
    }
}

/// The first states: a capital each, and every free planet around the same star.
pub fn found(galaxy: &Galaxy, planets: &mut [Planet]) -> Vec<State> {
    let mut states = Vec::with_capacity(galaxy.states as usize);
    for i in 0..galaxy.states {
        let id = mix(galaxy.seed ^ mix(0x57A7E << 32 | u64::from(i)));
        let mut capital = (id % planets.len() as u64) as usize;
        while planets[capital].owner != NOBODY {
            capital = (capital + 1) % planets.len();
        }
        for &p in &galaxy.stars[galaxy.sites[capital].star as usize].planets {
            let planet = &mut planets[p as usize];
            if planet.owner == NOBODY {
                planet.owner = i;
                planet.tax = 10;
            }
        }
        states.push(State::new(id, capital as u32, 100));
    }
    states
}

/// Collects taxes and counts planets. Wars against states that are gone end.
fn census(planets: &mut [Planet], states: &mut [State]) {
    for state in &mut *states {
        state.planets.clear();
    }
    for (i, planet) in planets.iter_mut().enumerate() {
        if planet.owner != NOBODY {
            let state = &mut states[planet.owner as usize];
            state.planets.push(i as u32);
            state.treasury += planet.revenue;
        }
        planet.revenue = 0;
    }
    for i in 0..states.len() {
        let enemy = states[i].stance.enemy();
        if enemy != NOBODY
            && (states[i].planets.is_empty() || states[enemy as usize].planets.is_empty())
        {
            states[i].stance = Stance::Peace;
            states[enemy as usize].stance = Stance::Peace;
        }
        let state = &mut states[i];
        if !state.planets.is_empty() && planets[state.capital as usize].owner != i as u32 {
            let mut capital = state.planets[0];
            for &p in &state.planets {
                if planets[p as usize].people.len() > planets[capital as usize].people.len() {
                    capital = p;
                }
            }
            state.capital = capital;
        }
    }
}

fn settle(
    me: u32,
    galaxy: &Galaxy,
    planets: &mut [Planet],
    states: &mut [State],
    events: &mut Events,
) {
    let state = &mut states[me as usize];
    let Some(colony) = state.colony else { return };
    for &p in &galaxy.stars[galaxy.sites[colony as usize].star as usize].planets {
        let planet = &mut planets[p as usize];
        if planet.owner == NOBODY && state.treasury >= 500 {
            state.treasury -= 500;
            planet.owner = me;
            planet.unrest = 20;
            events.settled += 1;
        }
    }
}

fn wage_war(
    me: u32,
    r: u64,
    galaxy: &Galaxy,
    planets: &mut [Planet],
    states: &mut [State],
    events: &mut Events,
) {
    let i = me as usize;
    let target = states[i].target;
    match states[i].stance {
        Stance::Peace => {
            let Some(target) = target else { return };
            let enemy = planets[target as usize].owner;
            if enemy == NOBODY || enemy == me {
                return;
            }
            let e = enemy as usize;
            if r & 1023 < 250
                && states[i].fleet * 2 > states[e].fleet * 3
                && states[e].stance.enemy() == NOBODY
            {
                states[i].stance = Stance::Attacking { enemy, years: 0 };
                states[e].stance = Stance::Defending { enemy: me };
                events.wars += 1;
            }
        }
        Stance::Attacking { enemy, years } => {
            let e = enemy as usize;
            let luck = |shift: u32| 768 + ((r >> shift) & 511) as i64;
            let mine = states[i].fleet * luck(10) / 1024;
            let theirs = states[e].fleet * luck(20) / 1024;
            if mine > theirs {
                states[i].fleet -= states[i].fleet / 8;
                states[e].fleet -= states[e].fleet / 4;
                if let Some(target) = target {
                    let star = galaxy.sites[target as usize].star;
                    for &p in &galaxy.stars[star as usize].planets {
                        let planet = &mut planets[p as usize];
                        if planet.owner == enemy {
                            planet.owner = me;
                            planet.unrest = 60;
                            planet.stock.iter_mut().for_each(|s| *s /= 2);
                            events.conquered += 1;
                        }
                    }
                }
            } else {
                states[i].fleet -= states[i].fleet / 4;
                states[e].fleet -= states[e].fleet / 8;
            }
            if target.is_none() || years >= 4 + ((r >> 30) % 8) as u32 || mine * 2 < theirs {
                states[i].stance = Stance::Peace;
                states[e].stance = Stance::Peace;
            } else {
                states[i].stance = Stance::Attacking {
                    enemy,
                    years: years + 1,
                };
            }
        }
        Stance::Defending { .. } => {}
    }
}

/// Planets with full unrest break away. Some found a new state with their angry neighbours.
fn rebel(
    year_key: u64,
    galaxy: &Galaxy,
    planets: &mut [Planet],
    states: &mut Vec<State>,
    events: &mut Events,
) {
    let mut gone = (0..states.len())
        .filter(|&i| states[i].planets.is_empty())
        .collect::<Vec<_>>()
        .into_iter();
    for p in 0..planets.len() {
        let old = planets[p].owner;
        if old == NOBODY || planets[p].unrest < 100 || states[old as usize].capital == p as u32 {
            continue;
        }
        events.rebelled += 1;
        planets[p].unrest = 0;
        planets[p].owner = NOBODY;
        let id = mix(year_key ^ mix(p as u64));
        if id & 7 != 0 {
            continue;
        }
        let state = State::new(id, p as u32, 100 + states[old as usize].fleet / 4);
        let new = match gone.next() {
            Some(slot) => {
                states[slot] = state;
                slot as u32
            }
            None => {
                states.push(state);
                states.len() as u32 - 1
            }
        };
        planets[p].owner = new;
        let home = galaxy.sites[p].star;
        let around = galaxy.stars[home as usize].lanes.iter().map(|lane| lane.to);
        for star in std::iter::once(home).chain(around) {
            for &q in &galaxy.stars[star as usize].planets {
                let planet = &mut planets[q as usize];
                if planet.owner == old && planet.unrest >= 30 && states[old as usize].capital != q {
                    planet.owner = new;
                    planet.unrest = 0;
                    events.rebelled += 1;
                }
            }
        }
    }
}

pub fn govern(
    galaxy: &Galaxy,
    planets: &mut [Planet],
    states: &mut Vec<State>,
    year_key: u64,
    events: &mut Events,
) {
    census(planets, states);
    let fleets: Vec<i64> = states.iter().map(|s| s.fleet).collect();
    let seen = &*planets;
    states
        .par_chunks_mut(4)
        .enumerate()
        .for_each(|(chunk, states)| {
            for (i, state) in states.iter_mut().enumerate() {
                state.plan((chunk * 4 + i) as u32, galaxy, seen, &fleets);
            }
        });
    for i in 0..states.len() {
        if states[i].planets.is_empty() {
            continue;
        }
        let r = mix(year_key ^ states[i].id);
        states[i].budget();
        settle(i as u32, galaxy, planets, states, events);
        wage_war(i as u32, r, galaxy, planets, states, events);
    }
    rebel(year_key, galaxy, planets, states, events);
    let states = &*states;
    planets.par_chunks_mut(256).for_each(|planets| {
        for planet in planets {
            (planet.tax, planet.enemy) = match states.get(planet.owner as usize) {
                Some(state) => (state.tax, state.stance.enemy()),
                None => (0, NOBODY),
            };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::FOOD;
    use crate::galaxy::tests::tiny;
    use crate::people::tests::tiny_planets;

    /// State 0 rules planet 0. State 1 rules planets 1 and 2, around the next star.
    fn two_states(g: &Galaxy, planets: &mut [Planet]) -> Vec<State> {
        let mut states = found(g, planets);
        for (planet, owner) in planets.iter_mut().zip([0, 1, 1, NOBODY]) {
            planet.owner = owner;
        }
        states[0].capital = 0;
        states.push(State::new(99, 1, 100));
        census(planets, &mut states);
        states
    }

    fn at_war(states: &mut [State], years: u32) {
        states[0].stance = Stance::Attacking { enemy: 1, years };
        states[1].stance = Stance::Defending { enemy: 0 };
    }

    #[test]
    fn the_first_state_rules_its_whole_star() {
        let g = tiny();
        let mut planets = tiny_planets(&g);
        let states = found(&g, &mut planets);
        let home = g.sites[states[0].capital as usize].star;
        for (planet, site) in planets.iter().zip(&g.sites) {
            assert_eq!(planet.owner == 0, site.star == home);
        }
    }

    #[test]
    fn a_broke_state_raises_taxes_and_loses_ships() {
        let g = tiny();
        let mut states = two_states(&g, &mut tiny_planets(&g));
        states[1].treasury = 100;
        states[1].budget();
        assert_eq!(
            (states[1].treasury, states[1].tax, states[1].fleet),
            (0, 12, 68)
        );
    }

    #[test]
    fn a_state_settles_what_it_can_pay_for() {
        let g = tiny();
        let mut planets = tiny_planets(&g);
        let mut states = two_states(&g, &mut planets);
        states[1].treasury = 700;
        states[1].plan(1, &g, &planets, &[100, 100]);
        assert_eq!(states[1].colony, Some(3));
        let mut events = Events::default();
        settle(1, &g, &mut planets, &mut states, &mut events);
        assert_eq!(
            (planets[3].owner, states[1].treasury, events.settled),
            (1, 200, 1)
        );
    }

    #[test]
    fn a_strong_attacker_takes_the_whole_star() {
        let g = tiny();
        let mut planets = tiny_planets(&g);
        let mut states = two_states(&g, &mut planets);
        let food = planets[1].stock[FOOD];
        states[0].fleet = 1000;
        at_war(&mut states, 0);
        states[0].plan(0, &g, &planets, &[1000, 100]);
        let mut events = Events::default();
        wage_war(0, 0, &g, &mut planets, &mut states, &mut events);
        assert_eq!(
            (planets[1].owner, planets[2].owner, events.conquered),
            (0, 0, 2)
        );
        assert_eq!((planets[1].unrest, planets[1].stock[FOOD]), (60, food / 2));
        assert_eq!((states[0].fleet, states[1].fleet), (875, 75));
    }

    #[test]
    fn a_weak_attacker_gives_up() {
        let g = tiny();
        let mut planets = tiny_planets(&g);
        let mut states = two_states(&g, &mut planets);
        states[1].fleet = 1000;
        at_war(&mut states, 0);
        states[0].plan(0, &g, &planets, &[100, 1000]);
        let mut events = Events::default();
        wage_war(0, 0, &g, &mut planets, &mut states, &mut events);
        assert_eq!((planets[1].owner, events.conquered), (1, 0));
        assert!(states.iter().all(|s| matches!(s.stance, Stance::Peace)));
    }

    #[test]
    fn angry_planets_leave_but_not_the_capital() {
        let g = tiny();
        let mut planets = tiny_planets(&g);
        let mut states = two_states(&g, &mut planets);
        planets[1].unrest = 100;
        planets[2].unrest = 100;
        let mut events = Events::default();
        rebel(1, &g, &mut planets, &mut states, &mut events);
        assert!(planets[1].owner == 1 && planets[2].owner != 1 && events.rebelled == 1);
    }

    #[test]
    fn a_war_ends_when_a_state_is_gone() {
        let g = tiny();
        let mut planets = tiny_planets(&g);
        let mut states = two_states(&g, &mut planets);
        at_war(&mut states, 2);
        planets[1].owner = 0;
        planets[2].owner = 0;
        census(&mut planets, &mut states);
        assert!(matches!(states[0].stance, Stance::Peace));
        assert_eq!(states[0].planets.len(), 3);
    }
}
