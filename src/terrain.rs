//! Deterministic value-noise terrain, independent of the renderer and gameplay.
//! The six ground states are packed into the existing v1 Cell representation:
//! plain/sand = Grass 0/1, flat/upland woods = Tree 0/1, Hill or Water.
use crate::sim::{
    Cell,
    Kind::{Grass, Hill, Tree, Water},
};
use std::{
    cell::{Cell as Local, RefCell},
    rc::Rc,
};

const SIDE: usize = 64;
const GRASS: Cell = Cell {
    kind: Grass,
    level: 0,
};
const WATER: Cell = Cell {
    kind: Water,
    level: 0,
};
const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Mulberry32. Arithmetic wraps in u32, but interpolation is double precision.
/// Converting a random number to f32 *before* interpolation is intentional.
pub(crate) struct Stream(pub u32);
impl Stream {
    pub(crate) fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let x = self.0;
        let y = (x ^ (x >> 15)).wrapping_mul(x | 1);
        let z = y ^ y.wrapping_add((y ^ (y >> 7)).wrapping_mul(y | 61));
        f64::from(z ^ (z >> 14)) / 4294967296.0
    }
    pub(crate) fn choice(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }
}

struct Noise([f32; SIDE * SIDE]);
impl Noise {
    fn new(seed: u32) -> Self {
        let mut r = Stream(seed);
        Self(std::array::from_fn(|_| r.unit() as f32))
    }
    fn sample(&self, x: f64, y: f64) -> f64 {
        let a = x as usize;
        let b = y as usize;
        let ease = |f: f64| f * f * (3. - 2. * f);
        let fx = ease(x.fract());
        let fy = ease(y.fract());
        let get = |i: usize, j: usize| f64::from(self.0[(i % SIDE) * SIDE + j % SIDE]);
        let row = |j| {
            let lo = get(a, j);
            lo + fx * (get(a + 1, j) - lo)
        };
        let v = row(b);
        v + fy * (row(b + 1) - v)
    }
    fn elevation(&self, x: f64, y: f64) -> f64 {
        self.sample(x, y) * 0.6
            + self.sample(2.13 * x + 7., 2.13 * y + 3.) * 0.3
            + self.sample(4.7 * x + 13., 4.7 * y + 11.) * 0.1
    }
}

fn carve(n: usize, water: &Noise, r: &mut Stream, cells: &mut [Cell]) {
    let random_entry = |r: &mut Stream, cells: &[Cell]| {
        for _ in 0..40 {
            let x = r.choice(n);
            let y = r.choice(n);
            let c = cells[y * n + x];
            if c.kind == Hill || (c.kind == Tree && c.level == 1) {
                return (x, y);
            }
        }
        let end = n - 1;
        match r.choice(4) {
            0 => (r.choice(n), 0),
            1 => (end, r.choice(n)),
            2 => (r.choice(n), end),
            _ => (0, r.choice(n)),
        }
    };
    let valid = |x: i32, y: i32| (0..n as i32).contains(&x) && (0..n as i32).contains(&y);
    let height = |x: i32, y: i32| water.elevation(f64::from(x) * 0.085, f64::from(y) * 0.085);
    for _ in 0..=r.choice(3) {
        let (a, b) = random_entry(r, cells);
        let (mut x, mut y) = (a as i32, b as i32);
        let mut last = (-1, -1);
        for _ in 0..60 {
            let w = r.choice(2) as i32 + 1;
            for v in -w..=w {
                let span = w - v.abs();
                for u in -span..=span {
                    if valid(x + u, y + v) {
                        cells[(y + v) as usize * n + (x + u) as usize] = WATER;
                    }
                }
            }
            let mut options = [(0, 0); 4];
            let mut count = 0;
            let mut best = 0;
            let mut min = f64::INFINITY;
            for (dx, dy) in DIRS {
                let next = (x + dx, y + dy);
                if valid(next.0, next.1) && next != last {
                    let z = height(next.0, next.1);
                    if z < min {
                        best = count;
                        min = z;
                    }
                    options[count] = next;
                    count += 1;
                }
            }
            if count == 0 {
                break;
            }
            if r.unit() < 0.30 {
                best = r.choice(count);
            }
            last = (x, y);
            (x, y) = options[best];
            if height(x, y) < 0.4 {
                cells[y as usize * n + x as usize] = WATER;
                break;
            }
        }
    }
}

/// Visual variation is independent of buildable terrain. Generating these
/// alongside the map preserves the exact RNG stream for shoreline details.
#[derive(Clone, Copy, Default)]
pub struct Detail {
    pub texture: u8,
    pub tree: u8,
    pub feature: u8,
}
struct Region {
    cursor: u32,
    cells: Vec<Cell>,
    focus: usize,
    wet: usize,
    details: Vec<Detail>,
}
fn region(n: usize, seed: u32) -> Region {
    assert!((13..=1000).contains(&n));
    let mut r = Stream(seed);
    let water = Noise::new(seed ^ 0x9e37);
    let forest = Noise::new(seed ^ 0x51f3);
    let relief = Noise::new(seed ^ 0x27b1);
    let mut cells = vec![GRASS; n * n];
    let mut details = vec![Detail::default(); n * n];
    for (i, c) in cells.iter_mut().enumerate() {
        let (x, y) = ((i % n) as f64, (i / n) as f64);
        let wet = water.elevation(x * 0.085, y * 0.085);
        // This stream also supplies the terrain and tree variant rolls.
        details[i].texture = r.choice(4) as u8;
        if wet < 0.40 {
            *c = WATER;
        } else if wet < 0.455 {
            c.level = 1;
        } else {
            let high = relief.elevation(x * 0.06, y * 0.06) > 0.62;
            if forest.elevation(x * 0.13, y * 0.13) > 0.62 && r.unit() < 0.8 {
                details[i].tree = r.choice(13) as u8 + 1;
                *c = Cell {
                    kind: Tree,
                    level: u8::from(high),
                };
            } else {
                if high {
                    c.kind = Hill;
                }
                details[i].feature = u8::from(r.unit() < 0.015);
            }
        }
    }
    carve(n, &water, &mut r, &mut cells);
    let mut wet = 0;
    let mut deco = Stream(seed ^ 0x5b1e);
    for (i, c) in cells.iter().enumerate() {
        match c.kind {
            Water => {
                wet += 1;
                details[i] = Detail::default();
            }
            Grass if c.level == 1 => {
                let x = i % n;
                if r.unit() < 0.25
                    && ((x > 0 && cells[i - 1] == WATER)
                        || (x + 1 < n && cells[i + 1] == WATER)
                        || (i >= n && cells[i - n] == WATER)
                        || (i + n < n * n && cells[i + n] == WATER))
                {
                    details[i].feature = 2;
                }
            }
            Grass | Hill if details[i].feature == 0 => {
                if r.unit() < 0.01 {
                    details[i].feature = 3;
                } else if deco.unit() < 0.018 {
                    details[i].feature = 4 + deco.choice(6) as u8;
                }
            }
            _ => {}
        }
    }
    let mut focus = 0;
    let mut best = 0;
    for _ in 0..160 {
        let (x, y) = (6 + r.choice(n - 12), 6 + r.choice(n - 12));
        let mut score = 0;
        for row in y - 4..=y + 4 {
            score += cells[row * n + x - 4..=row * n + x + 4]
                .iter()
                .filter(|c| **c == GRASS || c.kind == Hill)
                .count();
        }
        if score > best || focus == 0 {
            best = score;
            focus = y * n + x;
        }
    }
    Region {
        cursor: r.0,
        cells,
        focus,
        wet,
        details,
    }
}

// Reuse the starting viewpoint without serializing a device-dependent camera.
type DetailMap = (usize, u32, Rc<[Detail]>);
thread_local! {
    static FOCUS:Local<Option<(usize,u32,usize)>>=const{Local::new(None)};
    static DECOR:RefCell<Option<DetailMap>>=const{RefCell::new(None)};
}
fn remember(n: usize, seed: u32, focus: usize, details: Vec<Detail>) {
    FOCUS.set(Some((n, seed, focus)));
    DECOR.replace(Some((n, seed, details.into())));
}
pub fn details(n: usize, seed: u32) -> Rc<[Detail]> {
    if n < 72 {
        return Rc::from([]);
    }
    DECOR.with_borrow_mut(|entry| {
        if let Some((size, key, data)) = entry
            && *size == n
            && *key == seed
        {
            return data.clone();
        }
        let map = region(n, seed);
        let data: Rc<[Detail]> = map.details.into();
        *entry = Some((n, seed, data.clone()));
        data
    })
}
pub fn spawn(cells: &[Cell], n: usize, seed: u32) -> usize {
    if n < 13 || cells.len() != n * n {
        return cells.len() / 2;
    }
    if let Some((size, key, i)) = FOCUS.get()
        && size == n
        && key == seed
    {
        return i;
    }
    let map = region(n, seed);
    remember(n, seed, map.focus, map.details);
    map.focus
}

pub(crate) fn generate_with_seed(n: usize, mut seed: u32) -> (Vec<Cell>, u32, Stream) {
    for attempt in 0..40 {
        let map = region(n, seed);
        if attempt == 39 || (map.wet * 100 > 6 * n * n && map.wet * 100 < 42 * n * n) {
            remember(n, seed, map.focus, map.details);
            return (map.cells, seed, Stream(map.cursor));
        }
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    }
    unreachable!()
}

pub fn resources(n: usize, seed: u32, cells: &[Cell]) -> Vec<u8> {
    let oil = Noise::new(seed ^ 0x007c_2f19);
    let ore = Noise::new(seed ^ 0x001a_4d63);
    cells
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if c.kind == Water {
                return 0;
            }
            let (x, y) = ((i % n) as f64, (i / n) as f64);
            if oil.elevation(x * 0.045, y * 0.045) > 0.74 {
                1
            } else if ore.elevation(x * 0.05 + 50., y * 0.05 + 50.) > 0.74 {
                2
            } else {
                0
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t793_seeded_ground_and_camera() {
        // Generated with T793 genWorld and the newWorld spawn search. FNV-1a
        // is over the row-major sequence of six ground codes, before buildings.
        let fixtures = [
            (72, 5162026, 2200026140u32, 3693),
            (72, 777, 530236844, 2923),
            (72, 22, 795020967, 1704),
            (108, 42, 3901504665, 3802),
            (144, 7, 3842013723, 5927),
            (216, 7, 1341655380, 28168),
            (432, 7, 2389202468, 76549),
            (648, 7, 2195079023, 158063),
            (1000, 7, 4137948498, 284032),
        ];
        for (n, seed, expected, start) in fixtures {
            let (cells, actual_seed, _) = generate_with_seed(n, seed);
            assert_eq!(seed, actual_seed);
            let mut counts = [0; 6];
            let mut hash = 2166136261u32;
            for c in &cells {
                let state = match (c.kind, c.level) {
                    (Water, 0) => 0,
                    (Grass, 1) => 1,
                    (Grass, 0) => 2,
                    (Tree, 0) => 3,
                    (Hill, 0) => 4,
                    (Tree, 1) => 5,
                    _ => panic!("invalid terrain"),
                };
                counts[state] += 1;
                hash = (hash ^ state as u32).wrapping_mul(16777619);
            }
            assert_eq!(cells.len(), n * n);
            if seed == 777 {
                assert_eq!(counts, [1333, 499, 2014, 541, 642, 155]);
            }
            assert_eq!(hash, expected, "terrain {n} seed {seed}");
            assert_eq!(spawn(&cells, n, seed), start, "camera {n} seed {seed}");
        }
    }
    #[test]
    fn resources_are_deterministic_and_skip_water() {
        let (cells, seed, _) = generate_with_seed(108, 42);
        let deposits = resources(108, seed, &cells);
        assert_eq!(deposits, resources(108, seed, &cells));
        assert!(deposits.contains(&1) && deposits.contains(&2));
        assert!(
            cells
                .iter()
                .zip(deposits)
                .all(|(c, r)| c.kind != Water || r == 0)
        );
    }
}
