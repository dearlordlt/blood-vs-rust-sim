//! Part 1 of the year: people eat, work, have children, move and die.

use crate::galaxy::{FOOD, FUEL, GOODS, Galaxy, LUXURY, ORE, Site, mix};
use rayon::prelude::*;

pub struct Person {
    pub id: u64,
    pub wealth: i32,
    pub skill: u16,
    pub age: u8,
    pub job: u8,
    pub health: u8,
    pub mood: u8,
}

pub struct Planet {
    pub stock: [i64; GOODS],
    pub price: [i64; GOODS],
    pub people: Vec<Person>,
    leaving: Vec<(u32, Person)>,
    pub born: u64,
    pub died: u64,
    /// The state that rules here, or `NOBODY`.
    pub owner: u32,
    /// The state its owner is at war with, or `NOBODY`.
    pub enemy: u32,
    pub tax: i64,
    pub revenue: i64,
    pub unrest: i64,
}

pub const NOBODY: u32 = u32::MAX;

const BASE_PRICE: [i64; GOODS] = [100, 150, 200, 400];

fn wanted(people: usize) -> [i64; GOODS] {
    let n = people as i64;
    [n * 10 + 100, n * 2 + 100, n * 2 + 100, n * 2 + 100]
}

impl Planet {
    pub fn settle(site: &Site, index: usize, seed: u64) -> Planet {
        let people = (0..u64::from(site.settlers))
            .map(|i| {
                let id = mix(seed ^ mix((index as u64) << 32 | i));
                Person {
                    id,
                    wealth: ((id >> 32) % 200) as i32,
                    skill: (100 + (id >> 16) % 500) as u16,
                    age: (id % 70) as u8,
                    job: ((id >> 8) % 4) as u8,
                    health: 80,
                    mood: 60,
                }
            })
            .collect::<Vec<_>>();
        let mut planet = Planet {
            stock: wanted(people.len()),
            price: [0; GOODS],
            people,
            leaving: Vec::new(),
            born: 0,
            died: 0,
            owner: NOBODY,
            enemy: NOBODY,
            tax: 0,
            revenue: 0,
            unrest: 0,
        };
        planet.update_prices();
        planet
    }

    pub fn update_prices(&mut self) {
        let wanted = wanted(self.people.len());
        for g in 0..GOODS {
            let base = BASE_PRICE[g];
            let price = 4 * base * wanted[g] / (3 * self.stock[g].max(0) + wanted[g]);
            self.price[g] = price.max(base / 8);
        }
    }

    fn appeal(&self, site: &Site) -> i64 {
        let n = self.people.len() as i64;
        let food = (self.stock[FOOD] * 10 / (n + 1)).clamp(0, 200);
        let room = ((site.capacity - n) * 100 / site.capacity).clamp(-100, 100);
        let war = if self.enemy == NOBODY { 0 } else { 50 };
        food + room - war
    }

    fn best_job(&self, site: &Site) -> u8 {
        let mut best = 0;
        for g in 1..GOODS {
            if self.price[g] * site.rich[g] > self.price[best] * site.rich[best] {
                best = g;
            }
        }
        best as u8
    }

    fn live_a_year(&mut self, here: u32, galaxy: &Galaxy, appeal: &[i64], year_key: u64) {
        let site = &galaxy.sites[here as usize];
        let best_job = self.best_job(site);
        let count = self.people.len() as i64;
        let birth_chance = (150 * (site.capacity - count) / site.capacity).clamp(10, 150) as u64;
        let luxury_cost = (2 * self.price[LUXURY] / 100) as i32;
        let mut made = [0i64; GOODS];
        let mut children = Vec::new();
        let (stock, price, leaving) = (&mut self.stock, &self.price, &mut self.leaving);
        let mut died = 0;
        let (tax, at_war) = (self.tax, self.enemy != NOBODY);
        let (mut revenue, mut moods) = (0, 0);

        self.people.retain_mut(|p| {
            let r = mix(year_key ^ p.id);
            let roll = |n: u32| (r >> (10 * n)) & 1023;
            if p.age < 250 {
                p.age += 1;
            }

            let need = if p.age < 14 { 6 } else { 10 };
            if stock[FOOD] >= need {
                stock[FOOD] -= need;
                p.health = (p.health + 10).min(100);
                p.mood = (p.mood + 2).min(100);
            } else {
                p.health = p.health.saturating_sub(30);
                p.mood = p.mood.saturating_sub(30);
            }
            if stock[FUEL] >= 1 {
                stock[FUEL] -= 1;
            } else {
                p.health = p.health.saturating_sub(5);
                p.mood = p.mood.saturating_sub(5);
            }

            if at_war {
                p.mood = p.mood.saturating_sub(2);
            }

            let mut wealth = i64::from(p.wealth);
            if (16..70).contains(&p.age) {
                let job = usize::from(p.job);
                let out =
                    site.rich[job] * (500 + i64::from(p.skill)) * i64::from(p.health) / 40_000;
                made[job] += out;
                let pay = out * price[job] / 100;
                let due = pay * tax / 100;
                wealth += pay - due;
                revenue += due;
                if roll(0) < 200 {
                    p.skill = (p.skill + 5).min(1000);
                }
                if roll(1) < 100 {
                    p.job = best_job;
                }
            }
            p.wealth = (wealth - need * price[FOOD] / 100).clamp(0, 1_000_000) as i32;

            if luxury_cost < p.wealth / 4 && stock[LUXURY] >= 2 {
                stock[LUXURY] -= 2;
                p.wealth -= luxury_cost;
                p.mood = (p.mood + 5).min(100);
            } else {
                p.mood = p.mood.saturating_sub(3);
            }

            let risk = if p.age < 60 {
                2
            } else {
                4 + (u64::from(p.age) - 60).pow(2) / 4
            };
            if p.health == 0 || roll(3) < risk {
                died += 1;
                return false;
            }

            if (20..=40).contains(&p.age) && p.health > 50 && roll(4) < birth_chance {
                children.push(Person {
                    id: mix(p.id ^ year_key ^ 0xC41D),
                    wealth: 0,
                    skill: (100 + roll(5) % 400) as u16,
                    age: 0,
                    job: best_job,
                    health: 80,
                    mood: 60,
                });
            }

            if p.age >= 16
                && ((p.mood < 30 && roll(2) < 150) || roll(2) < 3)
                && let Some(to) = find_home(here, r, galaxy, appeal)
            {
                let moved = Person {
                    wealth: p.wealth / 2,
                    mood: 50,
                    ..*p
                };
                leaving.push((to, moved));
                return false;
            }
            moods += i64::from(p.mood);
            true
        });

        self.revenue += revenue;
        if self.owner != NOBODY {
            let mood = moods / (self.people.len() as i64 + 1);
            self.unrest = (self.unrest + (45 - mood) / 5 + (tax - 10) / 5).clamp(0, 100);
        }

        self.born += children.len() as u64;
        self.died += died;
        self.people.append(&mut children);

        made[LUXURY] = made[LUXURY].min(2 * self.stock[ORE]);
        self.stock[ORE] -= made[LUXURY] / 2;
        for g in 0..GOODS {
            self.stock[g] += made[g] - self.stock[g] / 8;
        }
    }
}

/// The most appealing of three random planets nearby, if it beats this one.
fn find_home(here: u32, r: u64, galaxy: &Galaxy, appeal: &[i64]) -> Option<u32> {
    let home = galaxy.sites[here as usize].star;
    let lanes = &galaxy.stars[home as usize].lanes;
    let mut best = appeal[here as usize];
    let mut found = None;
    for k in 0..3 {
        let q = mix(r.wrapping_add(k));
        let star = match q % (lanes.len() as u64 + 1) {
            0 => home,
            lane => lanes[lane as usize - 1].to,
        };
        let planets = &galaxy.stars[star as usize].planets;
        if planets.is_empty() {
            continue;
        }
        let planet = planets[((q >> 32) % planets.len() as u64) as usize];
        if appeal[planet as usize] > best {
            best = appeal[planet as usize];
            found = Some(planet);
        }
    }
    found
}

pub fn live(galaxy: &Galaxy, planets: &mut [Planet], year_key: u64) {
    let appeal: Vec<i64> = planets
        .iter()
        .zip(&galaxy.sites)
        .map(|(p, site)| p.appeal(site))
        .collect();
    planets
        .par_chunks_mut(16)
        .enumerate()
        .for_each(|(chunk, planets)| {
            for (i, planet) in planets.iter_mut().enumerate() {
                planet.live_a_year((chunk * 16 + i) as u32, galaxy, &appeal, year_key);
            }
        });
}

/// Movers join their new planets. Returns how many moved.
pub fn arrive(planets: &mut [Planet]) -> u64 {
    let mut moved = 0;
    for from in 0..planets.len() {
        let mut leaving = std::mem::take(&mut planets[from].leaving);
        moved += leaving.len() as u64;
        for (to, person) in leaving.drain(..) {
            planets[to as usize].people.push(person);
        }
        planets[from].leaving = leaving; // keep its memory for next year
    }
    moved
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::galaxy::tests::tiny;

    pub fn tiny_planets(g: &Galaxy) -> Vec<Planet> {
        g.sites
            .iter()
            .enumerate()
            .map(|(i, s)| Planet::settle(s, i, g.seed))
            .collect()
    }

    /// The first planet with one farmer, aged 30, whose dice bring no accidents.
    fn one_farmer(g: &Galaxy) -> Planet {
        let mut planet = Planet::settle(&g.sites[0], 0, g.seed);
        planet.people = vec![Person {
            id: 5,
            wealth: 1000,
            skill: 500,
            age: 30,
            job: 0,
            health: 80,
            mood: 60,
        }];
        planet
    }

    #[test]
    fn scarce_goods_cost_more_down_to_a_lowest_price() {
        let mut p = Planet::settle(&tiny().sites[0], 0, 7);
        assert_eq!(p.price[FOOD], 100);
        p.stock[FOOD] = 0;
        p.update_prices();
        assert_eq!(p.price[FOOD], 400);
        p.stock[FOOD] = 1_000_000;
        p.update_prices();
        assert_eq!(p.price[FOOD], 12);
    }

    #[test]
    fn a_fed_person_grows_older_and_healthier() {
        let g = tiny();
        let mut p = one_farmer(&g);
        p.live_a_year(0, &g, &[0; 4], 1);
        assert_eq!((p.people[0].age, p.people[0].health), (31, 90));
    }

    #[test]
    fn a_weak_person_starves_without_food() {
        let g = tiny();
        let mut p = one_farmer(&g);
        p.people[0].health = 30;
        p.stock[FOOD] = 0;
        p.live_a_year(0, &g, &[0; 4], 1);
        assert_eq!(p.died, 1);
    }

    #[test]
    fn taxes_move_money_from_people_to_the_state() {
        let g = tiny();
        let (mut free, mut taxed) = (one_farmer(&g), one_farmer(&g));
        taxed.tax = 40;
        free.live_a_year(0, &g, &[0; 4], 1);
        taxed.live_a_year(0, &g, &[0; 4], 1);
        assert!(free.revenue == 0 && taxed.revenue > 0);
        assert_eq!(
            i64::from(free.people[0].wealth),
            i64::from(taxed.people[0].wealth) + taxed.revenue
        );
    }

    #[test]
    fn movers_arrive_and_nobody_is_lost() {
        let g = tiny();
        let mut planets = tiny_planets(&g);
        let id = planets[0].people[0].id;
        let person = Person {
            ..planets[0].people[0]
        };
        planets[0].leaving.push((3, person));
        assert_eq!(arrive(&mut planets), 1);
        assert_eq!(
            (planets[3].people.len(), planets[3].people[40].id),
            (41, id)
        );
        assert!(planets[0].leaving.is_empty());
    }

    #[test]
    fn war_makes_a_planet_less_appealing() {
        let g = tiny();
        let mut p = one_farmer(&g);
        let peace = p.appeal(&g.sites[0]);
        p.enemy = 1;
        assert_eq!(p.appeal(&g.sites[0]), peace - 50);
    }
}
