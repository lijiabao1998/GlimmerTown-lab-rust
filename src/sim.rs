//! Deterministic city model. A save captures only the map, funds and clock.
//! Rebuild the road graph on demand so a demolition takes effect immediately.
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const N: usize = 20;
const AREA: usize = N * N;
const CENTER: usize = 10 * N + 10;
const POWER: i32 = 24;
const WATER: i32 = 20;
const LOAD: [(i32, i32); 3] = [(1, 1), (2, 1), (3, 2)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Grass,
    Water,
    Tree,
    Road,
    Home,
    Shop,
    Factory,
    Power,
    Tower,
    Park,
    Clear,
}
use Kind::*;

impl Kind {
    pub fn cost(self) -> i32 {
        match self {
            Road => 10,
            Home => 30,
            Shop => 45,
            Factory => 60,
            Power => 180,
            Tower => 120,
            Park => 40,
            Clear => 5,
            Grass | Water | Tree => 0,
        }
    }

    fn zone(self) -> Option<usize> {
        match self {
            Home => Some(0),
            Shop => Some(1),
            Factory => Some(2),
            _ => None,
        }
    }

    fn open(self) -> bool {
        matches!(self, Grass | Tree)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub kind: Kind,
    pub level: u8,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Town {
    pub cells: Vec<Cell>,
    pub cash: i32,
    pub day: u32,
}

pub struct Stats {
    pub pop: i32,
    pub jobs: i32,
    pub happy: i32,
    pub income: i32,
    pub power: i32,
    pub water: i32,
    pub demand: [i32; 3],
    pub served: Vec<bool>,
    pub shops: i32,
}

fn adjacent(i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % N, i / N);
    [
        (y > 0).then(|| i - N),
        (x > 0).then(|| i - 1),
        (x + 1 < N).then_some(i + 1),
        (y + 1 < N).then_some(i + N),
    ]
    .into_iter()
    .flatten()
}

#[derive(Default)]
struct Network {
    power: i32,
    water: i32,
    roads: usize,
}

impl Town {
    pub fn blank() -> Self {
        let cells = (0..AREA)
            .map(|i| {
                let (x, y) = (i % N, i / N);
                let river = [2, 2, 3, 3, 3, 2, 2, 1, 1, 1, 2, 2, 3, 3, 4, 4, 4, 3, 3, 2][y];
                let h = (x * 103 + y * 67 + x * y * 19 + i * i * 7) % 31;
                let woods = if x > 15 || !(4..=16).contains(&y) || x <= river {
                    14
                } else {
                    3
                };
                let kind = if x == river || x + 1 == river {
                    Water
                } else if h < woods {
                    Tree
                } else {
                    Grass
                };
                Cell { kind, level: 0 }
            })
            .collect();
        Town {
            cells,
            cash: 2500,
            day: 1,
        }
    }

    pub fn new() -> Self {
        let mut town = Self::blank();
        for x in 6..=14 {
            town.cells[10 * N + x].kind = Road;
        }
        for y in 7..=13 {
            town.cells[y * N + 10].kind = Road;
        }
        for (x, y, kind, level) in [
            (6, 9, Tower, 0),
            (7, 9, Home, 2),
            (8, 9, Home, 1),
            (9, 8, Park, 0),
            (9, 7, Home, 1),
            (11, 8, Home, 2),
            (11, 9, Shop, 2),
            (12, 9, Shop, 1),
            (14, 9, Power, 0),
            (7, 11, Park, 0),
            (9, 11, Home, 1),
            (9, 12, Home, 2),
            (11, 12, Factory, 1),
            (13, 11, Factory, 2),
        ] {
            town.cells[y * N + x] = Cell { kind, level };
        }
        town.cash = 1600;
        town
    }

    pub fn validate(&self) -> bool {
        self.cells.len() == AREA
            && self.cash >= 0
            && self.day > 0
            && self.cells.iter().all(|c| {
                c.kind != Clear && c.level <= 3 && (c.level == 0 || c.kind.zone().is_some())
            })
    }

    pub fn place(&mut self, i: usize, k: Kind) -> Result<(), &'static str> {
        let c = self.cells.get_mut(i).ok_or("請選擇地圖內的格子")?;
        if c.kind == Water {
            return Err("河道無法施工");
        }
        let kind = if k == Clear {
            if c.kind == Grass {
                return Err("此處已是空地");
            }
            Grass
        } else {
            if matches!(k, Grass | Water | Tree) {
                return Err("請選擇建設工具");
            }
            if !c.kind.open() {
                return Err("請先拆除原有設施");
            }
            k
        };
        if self.cash < k.cost() {
            return Err("預算不足");
        }
        self.cash -= k.cost();
        *c = Cell { kind, level: 0 };
        Ok(())
    }

    // Each road component has a separate utility budget. A facility bordering
    // two networks feeds only the larger one, never doubling its capacity.
    fn networks(&self) -> (Vec<Option<usize>>, Vec<Network>) {
        let mut ids = vec![None; AREA];
        let mut nets = Vec::new();
        let mut queue = VecDeque::new();
        for start in 0..AREA {
            if self.cells[start].kind != Road || ids[start].is_some() {
                continue;
            }
            let id = nets.len();
            ids[start] = Some(id);
            queue.push_back(start);
            let mut net = Network::default();
            while let Some(i) = queue.pop_front() {
                net.roads += 1;
                for j in adjacent(i) {
                    if self.cells[j].kind == Road && ids[j].is_none() {
                        ids[j] = Some(id);
                        queue.push_back(j);
                    }
                }
            }
            nets.push(net);
        }
        for (i, cell) in self.cells.iter().enumerate() {
            if cell.kind == Road {
                continue;
            }
            let id = adjacent(i)
                .filter(|&j| self.cells[j].kind == Road)
                .filter_map(|j| ids[j])
                .max_by_key(|&n| nets[n].roads);
            ids[i] = id;
            if let Some(n) = id {
                match cell.kind {
                    Power => nets[n].power += POWER,
                    Tower => nets[n].water += WATER,
                    _ => {}
                }
            }
        }
        (ids, nets)
    }

    pub fn stats(&self) -> Stats {
        let (ids, mut nets) = self.networks();
        let mut served = vec![false; AREA];
        let (mut pop, mut jobs, mut shops, mut parks, mut outages) = (0, 0, 0, 0, 0);
        let mut upkeep = 0;
        let mut power = nets.iter().map(|net| net.power).sum::<i32>();
        let mut water = nets.iter().map(|net| net.water).sum::<i32>();
        // Reserve per parcel even before it grows. Allocate in stable map
        // order so loading a save or changing simulation speed has no effect.
        for (i, c) in self.cells.iter().enumerate() {
            let Some(z) = c.kind.zone() else {
                served[i] = ids[i].is_some();
                match c.kind {
                    Road => upkeep += 1,
                    Power => upkeep += 6,
                    Tower => upkeep += 4,
                    Park => {
                        upkeep += 2;
                        if served[i] {
                            parks += 1;
                        }
                    }
                    _ => {}
                }
                continue;
            };
            let (p, w) = LOAD[z];
            power -= p;
            water -= w;
            if let Some(n) = ids[i] {
                let net = &mut nets[n];
                if net.power >= p && net.water >= w {
                    net.power -= p;
                    net.water -= w;
                    served[i] = true;
                }
            }
            if !served[i] {
                outages += 1;
                continue;
            }
            let level = i32::from(c.level);
            match c.kind {
                Home => pop += level * 4,
                Shop if level > 0 => {
                    shops += 1;
                    jobs += level * 4;
                }
                Factory => jobs += level * 7,
                _ => {}
            }
        }
        let income = pop + pop.min(jobs) * 2 + shops * 2 - upkeep;
        let happy =
            (60 + (parks * 5).min(20) + (shops * 3).min(12) - (pop - jobs).max(0) - outages * 4)
                .clamp(0, 100);
        // Zero existing shops is a valid starting point. The first demand
        // signal comes from residents, not from previous retail utilization.
        let demand = [
            (32 + jobs * 3 - pop * 2 + parks * 2).clamp(0, 100),
            (pop * 5 - shops * 15).clamp(0, 100),
            (15 + pop * 3 - jobs * 2).clamp(0, 100),
        ];
        Stats {
            pop,
            jobs,
            happy,
            income,
            power,
            water,
            demand,
            served,
            shops,
        }
    }

    pub fn tick(&mut self) {
        let s = self.stats();
        self.cash = self.cash.saturating_add(s.income).max(0);
        self.day = self.day.saturating_add(1);
        for (i, c) in self.cells.iter_mut().enumerate() {
            let Some(z) = c.kind.zone() else {
                continue;
            };
            if s.served[i]
                && c.level < 3
                && s.demand[z] > 0
                && (self.day % 3 + (i % 3) as u32).is_multiple_of(3)
            {
                c.level += 1;
            }
        }
    }

    /// Build at most one parcel, preferring the largest road network.
    /// Keep an open end for street extensions, and avoid spending into debt.
    pub fn mayor(&mut self) -> Option<usize> {
        let (ids, nets) = self.networks();
        let distance = |i: usize| (i % N).abs_diff(CENTER % N) + (i / N).abs_diff(CENTER / N);
        let main = (0..nets.len()).max_by_key(|&n| nets[n].roads);
        let mut lots: Vec<_> = (0..AREA)
            .filter(|&i| self.cells[i].kind.open() && ids[i] == main)
            .collect();
        lots.sort_by_key(|&i| distance(i));
        let mut site = *lots.first()?;
        let tool = if let Some(n) = main {
            let s = self.stats();
            let mut p = nets[n].power;
            let mut w = nets[n].water;
            let mut zones = [0; 3];
            let mut parks = 0;
            for (i, c) in self.cells.iter().enumerate() {
                if ids[i] != main {
                    continue;
                }
                if let Some(z) = c.kind.zone() {
                    zones[z] += 1;
                    p -= LOAD[z].0;
                    w -= LOAD[z].1;
                } else if c.kind == Park {
                    parks += 1;
                }
            }
            if lots.len() <= 3 {
                site = lots.iter().copied().max_by_key(|&i| {
                    adjacent(i)
                        .filter(|&j| self.cells[j].kind.open() && ids[j].is_none())
                        .count()
                })?;
                Road
            } else if p < 3 {
                Power
            } else if w < 2 {
                Tower
            } else if zones[0] == 0 {
                Home
            } else if zones[1] == 0 && s.pop > 0 {
                Shop
            } else if zones[2] == 0 {
                Factory
            } else if zones.iter().sum::<i32>() > (parks + 1) * 6 {
                Park
            } else {
                let z = (0..3).max_by_key(|&z| s.demand[z] - zones[z] * 2)?;
                [Home, Shop, Factory][z]
            }
        } else {
            Road
        };
        self.place(site, tool).ok()?;
        Some(site)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starter() -> Town {
        let mut t = Town::blank();
        for x in 7..=13 {
            t.place(10 * N + x, Road).unwrap();
        }
        t.place(9 * N + 7, Power).unwrap();
        t.place(11 * N + 7, Tower).unwrap();
        t.place(9 * N + 12, Home).unwrap();
        t.place(9 * N + 13, Shop).unwrap();
        t
    }

    #[test]
    fn first_shop_needs_residents_but_no_previous_shop() {
        let mut t = starter();
        assert_eq!(t.stats().shops, 0);
        for _ in 0..9 {
            t.tick();
        }
        let s = t.stats();
        assert!(s.pop > 0 && s.jobs > 0);
        assert_eq!(s.shops, 1);
        assert_eq!(s.power, POWER - 3);
        assert_eq!(s.water, WATER - 2);
    }

    #[test]
    fn split_roads_cut_service_and_reconnecting_restores_it() {
        let mut t = starter();
        for _ in 0..9 {
            t.tick();
        }
        let pop = t.stats().pop;
        t.place(CENTER, Clear).unwrap();
        assert_eq!(t.stats().pop, 0);
        assert!(!t.stats().served[9 * N + 12]);
        t.place(CENTER, Road).unwrap();
        assert_eq!(t.stats().pop, pop);
        assert!(pop > 0);
    }

    #[test]
    fn either_utility_missing_stops_growth() {
        for i in [9 * N + 7, 11 * N + 7] {
            let mut t = starter();
            t.place(i, Clear).unwrap();
            for _ in 0..9 {
                t.tick();
            }
            assert_eq!(t.stats().pop, 0);
            assert_eq!(t.cells[9 * N + 12].level, 0);
        }
    }

    #[test]
    fn capacity_is_limited_and_independent_of_building_level() {
        let mut t = Town::blank();
        for x in 6..=18 {
            t.place(10 * N + x, Road).unwrap();
            t.place(9 * N + x, Factory).unwrap();
        }
        t.place(11 * N + 6, Power).unwrap();
        t.place(11 * N + 7, Tower).unwrap();
        let count = |t: &Town| {
            t.stats().served[9 * N + 6..=9 * N + 18]
                .iter()
                .filter(|&&yes| yes)
                .count()
        };
        assert_eq!(count(&t), 8);
        t.place(11 * N + 8, Power).unwrap();
        assert_eq!(count(&t), 10);
        t.place(11 * N + 9, Tower).unwrap();
        for _ in 0..8 {
            t.tick();
        }
        assert_eq!(count(&t), 13);
    }

    #[test]
    fn invalid_placements_are_atomic() {
        let mut t = Town::new();
        let before = t.cells.clone();
        let cash = t.cash;
        assert!(t.place(CENTER, Shop).is_err());
        assert!(t.place(2, Road).is_err());
        assert!(t.place(AREA, Clear).is_err());
        assert_eq!(cash, t.cash);
        t.cash = Road.cost() - 1;
        assert!(t.place(6 * N + 6, Road).is_err());
        assert_eq!(t.cash, Road.cost() - 1);
        assert_eq!(t.cells, before);
    }

    #[test]
    fn mayor_can_start_a_town_and_balance_the_books() {
        let mut t = Town::blank();
        for _ in 0..30 {
            t.mayor();
            t.tick();
        }
        let s = t.stats();
        assert!(s.pop > 0 && s.shops > 0 && s.income > 0 && t.cash > 0);
        assert!(t.validate());
    }

    #[test]
    fn save_round_trip_and_reject_bad_cells() {
        let mut t = Town::new();
        assert!(t.validate());
        assert!(t.stats().income > 0);
        let json = serde_json::to_string(&t).unwrap();
        let mut loaded: Town = serde_json::from_str(&json).unwrap();
        assert!(loaded.validate());
        for _ in 0..5 {
            t.tick();
            loaded.tick();
        }
        assert_eq!(t.cells, loaded.cells);
        assert_eq!((t.day, t.cash), (loaded.day, loaded.cash));
        loaded.cells[0].level = 4;
        assert!(!loaded.validate());
        loaded.cells[0] = Cell {
            kind: Clear,
            level: 0,
        };
        assert!(!loaded.validate());
        loaded.cells.pop();
        assert!(!loaded.validate());
    }

    #[test]
    fn starter_has_a_profitable_route_to_the_goal_without_the_mayor() {
        let mut t = Town::new();
        for (x, k) in [(6, Home), (8, Home), (11, Home), (12, Shop), (14, Shop)] {
            t.place(11 * N + x, k).unwrap();
        }
        assert_eq!(t.cash, 1420);
        for _ in 0..9 {
            t.tick();
        }
        let s = t.stats();
        assert!(s.pop >= 100 && s.shops >= 4 && s.income > 0);
        assert_eq!((s.power, s.water), (1, 3));
    }
}
