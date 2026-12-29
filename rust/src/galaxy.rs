//! The map: everything that never changes after loading.

pub const GOODS: usize = 4;
pub const FOOD: usize = 0;
pub const ORE: usize = 1;
pub const FUEL: usize = 2;
pub const LUXURY: usize = 3;

pub struct Star {
    pub danger: u32,
    pub lanes: Vec<Lane>,
    pub planets: Vec<u32>,
}

pub struct Lane {
    pub to: u32,
    pub months: u32,
}

pub struct Site {
    pub star: u32,
    pub capacity: i64,
    pub settlers: u32,
    pub rich: [i64; GOODS],
}

pub struct Galaxy {
    pub seed: u64,
    pub stars: Vec<Star>,
    pub sites: Vec<Site>,
    pub ships: u32,
    pub states: u32,
}

/// SplitMix64: every dice roll in the simulation.
#[inline]
pub fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Reads the numbers in a text, skipping everything else.
struct Numbers<'a> {
    text: &'a [u8],
    at: usize,
}

impl Numbers<'_> {
    fn next(&mut self) -> Option<u32> {
        while !self.text.get(self.at)?.is_ascii_digit() {
            self.at += 1;
        }
        let mut n = 0u32;
        while let Some(c) = self.text.get(self.at)
            && c.is_ascii_digit()
        {
            n = n.checked_mul(10)?.checked_add(u32::from(c - b'0'))?;
            self.at += 1;
        }
        Some(n)
    }
}

impl Galaxy {
    /// `None` when the text is cut short or not a version 2 galaxy.
    pub fn parse(text: &[u8]) -> Option<Galaxy> {
        let mut nums = Numbers { text, at: 0 };
        if nums.next()? != 2 {
            return None;
        }
        let seed = u64::from(nums.next()?);

        let count = nums.next()?;
        let mut stars = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let (_x, _y) = (nums.next()?, nums.next()?);
            stars.push(Star {
                danger: nums.next()?,
                lanes: Vec::new(),
                planets: Vec::new(),
            });
        }

        for _ in 0..nums.next()? {
            let (a, b, months) = (nums.next()?, nums.next()?, nums.next()?);
            stars
                .get_mut(a as usize)?
                .lanes
                .push(Lane { to: b, months });
            stars
                .get_mut(b as usize)?
                .lanes
                .push(Lane { to: a, months });
        }

        let count = nums.next()?;
        let mut sites = Vec::with_capacity(count as usize);
        for planet in 0..count {
            let star = nums.next()?;
            stars.get_mut(star as usize)?.planets.push(planet);
            let capacity = i64::from(nums.next()?);
            let settlers = nums.next()?;
            let mut rich = [0; GOODS];
            for r in &mut rich {
                *r = i64::from(nums.next()?);
            }
            sites.push(Site {
                star,
                capacity,
                settlers,
                rich,
            });
        }
        Some(Galaxy {
            seed,
            stars,
            sites,
            ships: nums.next()?,
            states: nums.next()?,
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Three stars in a row, the last one full of pirates, with four planets.
    const TINY: &str = "galaxy v2 seed 7 stars 3 0 0 0 5 9 0 9 9 1023 lanes 2 0 1 2 1 2 1 planets 4 0 100 50 20 10 10 5 1 100 50 40 5 5 9 1 90 30 9 9 9 9 2 100 40 30 10 10 10 ships 4 states 1";

    pub fn tiny() -> Galaxy {
        Galaxy::parse(TINY.as_bytes()).unwrap()
    }

    #[test]
    fn the_dice_are_splitmix64() {
        assert_eq!(mix(0), 0xE220_A839_7B1D_CDAF);
    }

    #[test]
    fn a_galaxy_file_loads() {
        let g = tiny();
        assert_eq!(
            (g.seed, g.stars.len(), g.sites.len(), g.ships, g.states),
            (7, 3, 4, 4, 1)
        );
        let middle = &g.stars[1];
        assert_eq!(
            (
                middle.lanes.len(),
                middle.lanes[1].to,
                middle.lanes[1].months
            ),
            (2, 2, 1)
        );
        assert_eq!((middle.planets.len(), g.sites[3].rich[FOOD]), (2, 30));
    }

    #[test]
    fn broken_galaxy_files_are_refused() {
        let parses = |text: &str| Galaxy::parse(text.as_bytes()).is_some();
        assert!(!parses(""));
        assert!(!parses("galaxy v1 seed 7"));
        assert!(!parses("galaxy v2 seed 7 stars 1 0 0 0 lanes 1 0 5 1"));
        assert!(!parses("galaxy v2 seed 99999999999"));
    }
}
