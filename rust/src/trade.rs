//! Part 2 of the year: ships look for deals and fly the star lanes.

use crate::galaxy::{GOODS, Galaxy, mix};
use crate::people::{NOBODY, Planet};
use rayon::prelude::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const RANGE: u32 = 6;
const HOLD: i64 = 200;
const MIN_LOAD: i64 = 10;

pub struct Ship {
    pub id: u64,
    pub cash: i64,
    pub good: u8,
    pub cargo: i64,
    pub lost: i64,
    /// The star it is at, or last passed.
    pub star: u32,
    pub course: Course,
}

pub enum Course {
    Docked { planet: u32, rest: u32 },
    Loading { planet: u32, voyage: Voyage },
    Flying(Voyage),
    Arrived { planet: u32 },
}

pub struct Voyage {
    pub dest: u32,
    pub months: u32,
    /// Stars still to pass, the next one last.
    pub route: Vec<u32>,
}

/// Working memory for route finding, reused between searches.
struct Search {
    dist: Vec<u32>,
    from: Vec<u32>,
    touched: Vec<u32>,
    queue: BinaryHeap<Reverse<u64>>,
}

impl Search {
    fn new(stars: usize) -> Search {
        Search {
            dist: vec![u32::MAX; stars],
            from: vec![0; stars],
            touched: Vec::new(),
            queue: BinaryHeap::new(),
        }
    }

    fn reach(&mut self, star: u32, dist: u32, from: u32) {
        let s = star as usize;
        if dist < self.dist[s] {
            if self.dist[s] == u32::MAX {
                self.touched.push(star);
            }
            self.dist[s] = dist;
            self.from[s] = from;
            self.queue
                .push(Reverse(u64::from(dist) << 32 | u64::from(star)));
        }
    }

    fn reset(&mut self) {
        for star in self.touched.drain(..) {
            self.dist[star as usize] = u32::MAX;
        }
        self.queue.clear();
    }
}

struct Deal {
    good: u8,
    load: i64,
    voyage: Voyage,
}

/// The best trade in range of `here`.
fn find_deal(
    ship: &Ship,
    here: u32,
    galaxy: &Galaxy,
    planets: &[Planet],
    search: &mut Search,
) -> Option<Deal> {
    let market = &planets[here as usize];
    let load: [i64; GOODS] = std::array::from_fn(|g| {
        HOLD.min(market.stock[g] / 2)
            .min(ship.cash * 100 / market.price[g])
    });
    if load.iter().all(|&l| l < MIN_LOAD) {
        return None;
    }

    let home = galaxy.sites[here as usize].star;
    let mut best = 0;
    let mut choice = None;
    search.reach(home, 0, home);
    while let Some(Reverse(next)) = search.queue.pop() {
        let (dist, star) = ((next >> 32) as u32, next as u32);
        if dist > search.dist[star as usize] {
            continue;
        }
        let star_info = &galaxy.stars[star as usize];
        for &there in &star_info.planets {
            if there == here {
                continue;
            }
            if planets[there as usize].owner == market.enemy && market.enemy != NOBODY {
                continue;
            }
            let taste = 768 + (mix(ship.id ^ u64::from(there)) & 511) as i64;
            let price = &planets[there as usize].price;
            for g in 0..GOODS {
                let margin = price[g] - market.price[g];
                if margin <= 0 || load[g] < MIN_LOAD {
                    continue;
                }
                let score = margin * load[g] * taste / i64::from(dist + 2);
                if score > best {
                    best = score;
                    choice = Some((there, star, g));
                }
            }
        }
        for lane in &star_info.lanes {
            if dist + lane.months <= RANGE {
                search.reach(lane.to, dist + lane.months, star);
            }
        }
    }

    let deal = choice.map(|(dest, goal, good)| {
        let mut route = Vec::new();
        let mut star = goal;
        while star != home {
            route.push(star);
            star = search.from[star as usize];
        }
        let months = route.last().map_or(1, |&first| search.dist[first as usize]);
        Deal {
            good: good as u8,
            load: load[good],
            voyage: Voyage {
                dest,
                months,
                route,
            },
        }
    });
    search.reset();
    deal
}

/// Nothing worth buying: fly on empty to a random planet one lane away.
fn wander(here: u32, r: u64, galaxy: &Galaxy) -> Course {
    let lanes = &galaxy.stars[galaxy.sites[here as usize].star as usize].lanes;
    let lane = &lanes[(r % lanes.len() as u64) as usize];
    let planets = &galaxy.stars[lane.to as usize].planets;
    if planets.is_empty() {
        return Course::Docked {
            planet: here,
            rest: 3,
        };
    }
    let dest = planets[((r >> 32) % planets.len() as u64) as usize];
    Course::Flying(Voyage {
        dest,
        months: lane.months,
        route: vec![lane.to],
    })
}

impl Ship {
    pub fn launch(index: u32, galaxy: &Galaxy) -> Ship {
        let id = mix(!galaxy.seed ^ mix(u64::from(index)));
        let planet = (id % galaxy.sites.len() as u64) as u32;
        Ship {
            id,
            cash: 5000,
            good: 0,
            cargo: 0,
            lost: 0,
            star: galaxy.sites[planet as usize].star,
            course: Course::Docked { planet, rest: 0 },
        }
    }

    fn act(&mut self, galaxy: &Galaxy, planets: &[Planet], month_key: u64, search: &mut Search) {
        match &mut self.course {
            Course::Docked { rest, .. } if *rest > 0 => *rest -= 1,
            &mut Course::Docked { planet, .. } => {
                self.course = match find_deal(self, planet, galaxy, planets, search) {
                    Some(deal) => {
                        self.good = deal.good;
                        self.cargo = deal.load;
                        Course::Loading {
                            planet,
                            voyage: deal.voyage,
                        }
                    }
                    None => wander(planet, mix(month_key ^ self.id), galaxy),
                }
            }
            Course::Flying(voyage) => {
                voyage.months -= 1;
                if voyage.months > 0 {
                    return;
                }
                if let Some(star) = voyage.route.pop() {
                    self.star = star;
                    let star = &galaxy.stars[star as usize];
                    if mix(month_key ^ self.id) & 1023 < u64::from(star.danger) {
                        let stolen = (self.cargo + 1) / 2;
                        self.cargo -= stolen;
                        self.lost += stolen;
                    }
                    if let Some(&next) = voyage.route.last() {
                        voyage.months = star
                            .lanes
                            .iter()
                            .find(|l| l.to == next)
                            .map_or(1, |l| l.months);
                        return;
                    }
                }
                self.course = Course::Arrived {
                    planet: voyage.dest,
                };
            }
            Course::Loading { .. } | Course::Arrived { .. } => {}
        }
    }

    /// Buys or sells. Returns whether the ship sold a cargo.
    fn deal(&mut self, planets: &mut [Planet]) -> bool {
        let good = usize::from(self.good);
        let mut sold = false;
        self.course =
            match std::mem::replace(&mut self.course, Course::Docked { planet: 0, rest: 0 }) {
                Course::Loading { planet, voyage } => {
                    let market = &mut planets[planet as usize];
                    self.cargo = self.cargo.min(market.stock[good] / 2);
                    if self.cargo < MIN_LOAD {
                        self.cargo = 0;
                        Course::Docked { planet, rest: 1 }
                    } else {
                        market.stock[good] -= self.cargo;
                        self.cash -= self.cargo * market.price[good] / 100;
                        Course::Flying(voyage)
                    }
                }
                Course::Arrived { planet } => {
                    let market = &mut planets[planet as usize];
                    market.stock[good] += self.cargo;
                    let pay = self.cargo * market.price[good] / 100;
                    let duty = if market.owner == NOBODY { 0 } else { pay / 20 };
                    market.revenue += duty;
                    self.cash += pay - duty;
                    sold = self.cargo > 0;
                    self.cargo = 0;
                    Course::Docked { planet, rest: 0 }
                }
                other => other,
            };
        self.cash = (self.cash - 5).max(500);
        sold
    }
}

/// One month of trade. Returns how many cargoes were sold.
pub fn month(galaxy: &Galaxy, planets: &mut [Planet], ships: &mut [Ship], month_key: u64) -> u64 {
    let markets = &*planets;
    ships.par_chunks_mut(128).for_each(|ships| {
        let mut search = Search::new(galaxy.stars.len());
        for ship in ships {
            ship.act(galaxy, markets, month_key, &mut search);
        }
    });
    let mut sold = 0;
    for ship in ships {
        sold += u64::from(ship.deal(planets));
    }
    planets
        .par_chunks_mut(256)
        .for_each(|planets| planets.iter_mut().for_each(Planet::update_prices));
    sold
}
