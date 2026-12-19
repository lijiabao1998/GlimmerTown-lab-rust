//! Deterministic daily simulation. Only built lots and line segments participate
//! in the network passes, even on the million-tile map.
use crate::catalog::{self, Class, Entry};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

// Match toFixed for the non-negative magnitudes in ledgers and reviews. Multiplication alone
// can turn a value just below the half-cent into an apparent tie (2.675).
pub(crate) fn fixed(value: f64, scale: f64) -> f64 {
    let scaled = value * scale;
    let below_tie = scaled.fract() == 0.5 && value.mul_add(scale, -scaled) < 0.;
    if below_tie {
        scaled.floor() / scale
    } else {
        scaled.round() / scale
    }
}

pub(crate) mod city_event;
mod daily;
pub(crate) use daily::ClosingSurvey;
mod disasters;
mod grid;
mod health;
pub(crate) mod mayor;
mod night;
mod sequence;
mod traffic;
mod urban;
pub const DISASTERS: &[&str] = &[
    "地震",
    "洪水",
    "火災",
    "龍捲風",
    "隕石",
    "暴亂",
    "瘟疫",
    "乾旱",
    "暴風雪",
    "工業洩漏",
];
#[cfg(test)]
mod tests;

pub const N: usize = 20;
const AREA: usize = N * N;
impl Town {
    pub(crate) fn mobility_width(n: usize) -> usize {
        match n {
            0..=144 => 8,
            145..=216 => 10,
            217..=432 => 16,
            _ => 24,
        }
    }
    /// The tile that stands for the survey district around `i`.
    pub(crate) fn mobility_center(i: usize, n: usize) -> usize {
        let w = Self::mobility_width(n);
        (i / n / w * w + w / 2).min(n - 1) * n + (i % n / w * w + w / 2).min(n - 1)
    }
}
#[cfg(test)]
const CENTER: usize = 10 * N + 10;
const POWER: i32 = 24;
const WATER: i32 = 20;
const LOAD: [(i32, i32); 4] = [(1, 1), (2, 1), (3, 2), (2, 1)];
const RANKS: [i32; 26] = [
    0, 30, 80, 160, 280, 450, 680, 980, 1360, 1830, 2400, 3080, 3880, 4810, 5880, 7100, 8480,
    10030, 11760, 13680, 15800, 18130, 20680, 23460, 26480, 29750,
];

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
    Office,
    Dig,
    Land,
    Raise,
    Fill,
    Hill,
    Project(u16),
}
use Kind::*;

impl Kind {
    pub fn cost(self) -> i32 {
        match self {
            Road => 15,
            Home | Shop | Factory => 8,
            Office => 12,
            Power => 550,
            Tower => 400,
            Park => 60,
            Clear => 2,
            Tree => 5,
            Dig => 40,
            Land => 60,
            Raise => 50,
            Fill => 20,
            Grass | Water | Hill => 0,
            Project(_) => self.entry().map_or(0, |e| e.cost),
        }
    }
    fn entry(self) -> Option<&'static Entry> {
        if let Project(id) = self {
            catalog::ITEMS.get(id as usize)
        } else {
            None
        }
    }
    fn id(self) -> &'static str {
        self.entry().map_or("", |e| e.id)
    }
    fn size(self) -> usize {
        self.entry().map_or(1, |e| e.size.max(1))
    }
    fn zone(self) -> Option<usize> {
        match self {
            Home => Some(0),
            Shop => Some(1),
            Factory => Some(2),
            Office => Some(3),
            _ => None,
        }
    }
    fn open(self) -> bool {
        matches!(self, Grass | Tree | Hill)
    }
    fn terrain(self) -> bool {
        self.open() || self == Water
    }
    pub fn is_road(self) -> bool {
        self == Road || self.entry().is_some_and(|e| e.class == Class::Road)
    }
    fn road_cap(self) -> i32 {
        if self == Road {
            2
        } else {
            self.entry().map_or(0, |e| e.value)
        }
    }
    fn layer(self) -> bool {
        matches!(
            self.id(),
            "rdec"
                | "bus"
                | "light"
                | "oneway"
                | "busLane"
                | "bikeLane"
                | "flyover"
                | "interchange"
                | "rail"
                | "tram"
                | "wpipe"
                | "waterMain"
                | "sewerMain"
                | "lvline"
                | "udline"
                | "hvline"
                | "ugcable"
                | "levee"
                | "dock"
        )
    }
    fn route(self) -> bool {
        matches!(self.id(), "busrt" | "tramrt" | "railrt" | "metrort")
    }
    /// The one-tile services of T793 L88598.
    fn basic_service(self) -> bool {
        matches!(self, Park | Power | Tower)
            || matches!(
                self.id(),
                "fire"
                    | "police"
                    | "policeBox"
                    | "hospital"
                    | "clinic"
                    | "school"
                    | "library"
                    | "post"
                    | "bookshop"
                    | "tearoom"
                    | "chippy"
                    | "cemetery"
                    | "dump"
            )
    }
    /// Sprites drawn from the shared stream when the tool is used.
    fn variants(self) -> Option<u8> {
        Some(match self {
            Park => 9,
            Tower => 5,
            Land | Fill => 4,
            _ => match self.id() {
                "fire" | "police" | "hospital" | "clinic" | "school" | "library" | "post"
                | "cemetery" | "station" | "port" | "tramStation" | "ambulance" | "recycling" => 5,
                "dump" | "wind" | "landmark" | "sewage" | "fireStation2" => 3,
                "stad" => 15,
                _ => return None,
            },
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub kind: Kind,
    /// Zone stage, terrain variant, or row-major offset in a project footprint.
    pub level: u8,
}
impl Cell {
    fn flat(kind: Kind) -> Self {
        Self { kind, level: 0 }
    }
    fn ground(self) -> Self {
        if self.kind == Tree {
            Self::flat(if self.level == 1 { Hill } else { Grass })
        } else {
            self
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Town {
    pub cells: Vec<Cell>,
    pub cash: i32,
    pub day: u32,
    pub n: usize,
    pub seed: u32,
    pub difficulty: u8,
    pub sandbox: bool,
    pub tax: i32,
    pub debt: i32,
    pub food: i32,
    pub goods: i32,
    pub waste: i32,
    pub steel: i32,
    pub fuel: i32,
    pub towers: BTreeMap<usize, usize>,
    pub styles: BTreeMap<usize, u8>,
    pub(crate) sequence: sequence::Sequence,
    pub(crate) ailments: BTreeSet<usize>,
    #[serde(default)]
    pub(crate) sick_days: BTreeMap<usize, u8>,
    #[serde(default)]
    pub(crate) deaths: BTreeMap<usize, u8>,
    pub(crate) access_jobs: BTreeMap<usize, f64>,
    pub(crate) mobility_grace: u8,
    pub(crate) commute: BTreeMap<usize, f64>,
    #[serde(default)]
    pub(crate) opportunity_scores: BTreeMap<usize, u8>,
    #[serde(default)]
    commute_paths: BTreeMap<usize, u32>,
    #[serde(default)]
    road_load: BTreeMap<usize, f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    mobility_load: BTreeMap<usize, f32>,
    immigration: u8,
    pub market: daily::MarketState,
    close: Option<daily::CensusClose>,
    #[serde(default)]
    pub(crate) event: city_event::CityEvent,
    pub recovery: disasters::Recovery,
    pub hazard_days: [u8; 10],
    #[serde(skip)]
    pub policy: crate::council::Effects,
    pub events: Vec<String>,
    pub achievements: Vec<String>,
    pub weather: u8,
    pub disasters: bool,
    pub resources: Vec<u8>,
    established: BTreeMap<usize, u32>,
    pub incidents: BTreeMap<usize, u8>,
    sites: BTreeSet<usize>,
    ground: BTreeMap<usize, Cell>,
    overlays: BTreeMap<usize, Vec<u16>>,
    high_rank: i32,
    installment: i32,
    relief: u32,
    /// Charge of each battery at the start of the day (T471).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) batteries: BTreeMap<usize, f64>,
    /// The automatic mayor's office. It only acts on a mapped town.
    #[serde(default)]
    pub mayor: mayor::Mayor,
}

impl Default for Town {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            cash: 0,
            day: 1,
            n: N,
            seed: 0,
            difficulty: 1,
            sandbox: false,
            tax: 100,
            debt: 0,
            food: 0,
            goods: 0,
            waste: 0,
            steel: 0,
            fuel: 0,
            towers: BTreeMap::new(),
            styles: BTreeMap::new(),
            sequence: Default::default(),
            ailments: Default::default(),
            sick_days: Default::default(),
            deaths: Default::default(),
            access_jobs: Default::default(),
            mobility_grace: 14,
            commute: Default::default(),
            opportunity_scores: Default::default(),
            commute_paths: Default::default(),
            road_load: Default::default(),
            mobility_load: Default::default(),
            immigration: 0,
            market: Default::default(),
            close: None,
            event: Default::default(),
            recovery: Default::default(),
            hazard_days: [0; 10],
            policy: Default::default(),
            events: Vec::new(),
            achievements: Vec::new(),
            weather: 0,
            disasters: true,
            resources: Vec::new(),
            established: BTreeMap::new(),
            incidents: BTreeMap::new(),
            sites: BTreeSet::new(),
            ground: BTreeMap::new(),
            overlays: BTreeMap::new(),
            high_rank: 1,
            installment: 0,
            relief: 0,
            batteries: BTreeMap::new(),
            mayor: mayor::Mayor::default(),
        }
    }
}

pub struct Stats {
    pub market: daily::MarketReport,
    pub pop: i32,
    pub jobs: i32,
    pub happy: i32,
    pub income: i32,
    pub power: i32,
    pub water: i32,
    pub demand: [i32; 3],
    pub served: Vec<bool>,
    pub shops: i32,
    pub rank: i32,
    pub pollution: i32,
    pub health: i32,
    pub education: i32,
    pub safety: i32,
    pub traffic: i32,
    pub tourists: i32,
    pub export: i32,
    pub food_sales: i32,
    pub steel_used: i32,
    /// Coverage masks in police, fire, school, health, park bit order. The
    /// bits above those tell one building of a kind from another.
    pub coverage: HashMap<usize, u32>,
    pub fumes: HashMap<usize, u8>,
    pub powered: HashSet<usize>,
    pub sewer: HashSet<usize>,
}

fn adjacent(i: usize, n: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % n, i / n);
    [
        (y > 0).then(|| i - n),
        (x > 0).then(|| i - 1),
        (x + 1 < n).then_some(i + 1),
        (y + 1 < n).then_some(i + n),
    ]
    .into_iter()
    .flatten()
}
fn footprint(i: usize, n: usize, size: usize) -> impl Iterator<Item = usize> {
    (0..size).flat_map(move |y| (0..size).map(move |x| i + y * n + x))
}

fn around(i: usize, n: usize, size: usize, r: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % n, i / n);
    (y.saturating_sub(r)..(y + size + r).min(n))
        .flat_map(move |yy| (x.saturating_sub(r)..(x + size + r).min(n)).map(move |xx| yy * n + xx))
}

impl Town {
    pub(crate) fn junction_load(&self, i: usize) -> f64 {
        f64::from(self.road_load.get(&i).copied().unwrap_or(0.))
    }
    pub fn generate(n: usize, seed: u32, difficulty: u8) -> Self {
        let n = n.clamp(N, 1000);
        let difficulty = difficulty.min(3);
        let (cells, seed, stream) = crate::terrain::generate_with_seed(n, seed);
        let resources = crate::terrain::resources(n, seed, &cells);
        Self {
            n,
            seed,
            sequence: sequence::Sequence::new(stream),
            difficulty,
            sandbox: difficulty == 3,
            cells,
            resources,
            cash: [5000, 3000, 1500, 3000][difficulty as usize],
            ..Self::default()
        }
    }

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
            ..Self::default()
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

    /// Restore elapsed construction time after converting a save's zoned lots.
    pub fn restore_zone_age(&mut self, i: usize, age: u32) {
        if self
            .cells
            .get(i)
            .is_some_and(|c| c.kind.zone().is_some() && c.level > 0)
        {
            self.established.insert(i, self.day.saturating_sub(age));
        }
    }

    pub fn restore_rank(&mut self, rank: i32) {
        self.high_rank = rank.clamp(1, 26);
    }

    pub fn restore_loan(&mut self, days: i32, installment: i32) {
        // The bank's loan, or a smaller one for at most a month (L75342,
        // L94001, L95304).
        let limit = match installment {
            150 => 40,
            40..=120 => 30,
            _ => 0,
        };
        self.installment = if days > 0 && limit > 0 {
            installment
        } else {
            0
        };
        self.debt = days.clamp(0, limit) * self.installment;
    }

    pub fn anchor(&self, i: usize) -> usize {
        if let Some(root) = self.tower_root(i) {
            return root;
        }
        let Some(&Cell {
            kind: Project(id),
            level,
        }) = self.cells.get(i)
        else {
            return i;
        };
        let size = Project(id).size();
        let off = level as usize;
        i.saturating_sub(off / size * self.n + off % size)
    }
    pub fn occupied(&self) -> impl Iterator<Item = usize> + '_ {
        // Original 20×20 saves contain no site index.
        (0..if self.n == N { self.cells.len() } else { 0 })
            .filter(|&i| !self.cells[i].kind.terrain() && self.anchor(i) == i)
            .chain(self.sites.iter().copied().filter(|_| self.n != N))
    }
    pub fn layered_sites(&self) -> impl Iterator<Item = usize> + '_ {
        self.overlays.keys().copied()
    }

    pub fn layers(&self, i: usize) -> &[u16] {
        self.overlays.get(&i).map_or(&[], Vec::as_slice)
    }
    fn has(&self, i: usize, id: &str) -> bool {
        self.layers(i).iter().any(|&v| Project(v).id() == id)
    }
    pub fn validate(&self) -> bool {
        if !(N..=1000).contains(&self.n)
            || self.cells.len() != self.n * self.n
            || (self.n == N && self.cash < 0)
            || self.day == 0
            || (!self.resources.is_empty()
                && (self.resources.len() != self.cells.len()
                    || self.resources.iter().any(|&r| r > 2)))
            || self.established.iter().any(|(&i, &d)| {
                i >= self.cells.len() || d > self.day || self.cells[i].kind.zone().is_none()
            })
            || self.difficulty > 3
            || self.weather > 4
            || !(50..=200).contains(&self.tax)
            || !(1..=26).contains(&self.high_rank)
            || !(0..=6000).contains(&self.debt)
            || (self.debt > 0 && !matches!(self.installment, 40..=120 | 150))
            || (self.debt == 0 && self.installment != 0)
            || (self.installment > 0 && self.debt % self.installment != 0)
            || !self.valid_towers()
            || self.hazard_days.iter().any(|&d| d > 100)
            || self
                .styles
                .iter()
                .any(|(&i, &v)| i >= self.cells.len() || v >= 12)
            || self
                .close
                .as_ref()
                .is_some_and(|q| !q.valid(self.day, self.cells.len()))
            || self
                .opportunity_scores
                .iter()
                .any(|(&i, &v)| i >= self.cells.len() || v > 100)
            || self.mobility_grace > 14
            || self.immigration > 6
            || self
                .commute_paths
                .iter()
                .any(|(&i, &v)| i >= self.cells.len() || v > self.cells.len() as u32)
            || self
                .mobility_load
                .iter()
                .any(|(&i, &v)| i >= self.cells.len() || !(0.0..=2.).contains(&v))
            || self.road_load.iter().any(|(&i, &v)| {
                i >= self.cells.len() || !(0.0..=self.cells.len() as f32).contains(&v)
            })
            || self
                .commute
                .iter()
                .any(|(&i, &v)| i >= self.cells.len() || !(0.0..=0.19).contains(&v))
            || self
                .access_jobs
                .iter()
                .any(|(&i, &v)| i >= self.cells.len() || !(0.0..=1.).contains(&v))
            || !self.sequence.valid()
            || self
                .ailments
                .iter()
                .chain(self.market.plots.keys())
                .any(|&i| i >= self.cells.len())
            || self
                .sick_days
                .iter()
                .any(|(i, &v)| v == 0 || !self.ailments.contains(i))
            || self
                .deaths
                .iter()
                .any(|(&i, &v)| i >= self.cells.len() || v >= 10 || self.cells[i].kind != Home)
            || !self.market.valid()
            || !self.mayor.valid(self.day, self.cells.len())
            || !self.event.valid()
            || !self.valid_recovery()
            || [self.food, self.goods, self.waste, self.steel, self.fuel]
                .iter()
                .any(|v| !(0..=100_000_000).contains(v))
            || self.events.len() > 24
            || self.achievements.len() > 32
            || self
                .events
                .iter()
                .chain(&self.achievements)
                .any(|s| s.len() > 512)
            || self.incidents.iter().any(|(&i, &d)| {
                i >= self.cells.len() || d == 0 || d > 30 || self.cells[i].kind.terrain()
            })
            || self.ground.iter().any(|(&i, c)| {
                i >= self.cells.len()
                    || !c.kind.terrain()
                    || c.level > 1
                    || self.cells[i].kind.terrain()
            })
            || self.overlays.iter().any(|(&i, ids)| {
                i >= self.cells.len()
                    || ids.len() > 24
                    || ids
                        .iter()
                        .enumerate()
                        .any(|(j, &id)| !Project(id).layer() || ids[..j].contains(&id))
            })
            || self.sites.iter().any(|&i| {
                i >= self.cells.len() || self.cells[i].kind.terrain() || self.anchor(i) != i
            })
            || self
                .batteries
                .iter()
                .any(|(&i, v)| i >= self.cells.len() || !(0.0..=440.).contains(v))
        {
            return false;
        }
        for (i, &Cell { kind: k, level }) in self.cells.iter().enumerate() {
            match k {
                Clear | Dig | Raise | Land | Fill => return false,
                Grass | Tree if level <= 1 => continue,
                Project(_) => {
                    let size = k.size();
                    if k.entry().is_none()
                        || k.route()
                        || k.layer()
                        || size > 16
                        || level as usize >= size * size
                    {
                        return false;
                    }
                    let root = self.anchor(i);
                    if self.cells[root] != Cell::flat(k)
                        || root % self.n + size > self.n
                        || root / self.n + size > self.n
                        || root + (level as usize / size) * self.n + level as usize % size != i
                    {
                        return false;
                    }
                    if i != root {
                        continue;
                    }
                    if !footprint(i, self.n, size).enumerate().all(|(j, a)| {
                        self.cells[a]
                            == (Cell {
                                kind: k,
                                level: j as u8,
                            })
                    }) {
                        return false;
                    }
                }
                _ if k.zone().is_some() => {
                    if level > 3 {
                        return false;
                    }
                }
                _ if level != 0 => return false,
                _ => {}
            }
            if self.n != N && !k.terrain() && !self.sites.contains(&i) && self.anchor(i) == i {
                return false;
            }
        }
        true
    }

    pub fn cost_at(&self, i: usize, k: Kind) -> i32 {
        if k == Clear
            && !self.sandbox
            && let Some(cost) = self.cleanup_cost(i)
        {
            return cost;
        }
        let tree_fee = if !self.sandbox
            && self.n != N
            && self.cells.get(i).is_some_and(|c| c.kind == Tree)
            && !matches!(k, Clear | Dig | Land | Raise)
            && k.id() != "stad"
        {
            Clear.cost()
        } else {
            0
        };
        ((self.base_cost(i, k) + tree_fee) as f32 * self.policy.build).round() as i32
    }
    fn base_cost(&self, i: usize, k: Kind) -> i32 {
        if self.sandbox {
            return 0;
        }
        if self.n == N {
            return match k {
                Road => 10,
                Home => 30,
                Shop => 45,
                Factory => 60,
                Power => 180,
                Tower => 120,
                Park => 40,
                Clear => 5,
                _ => k.cost(),
            };
        }
        let Some(c) = self.cells.get(i) else {
            return k.cost();
        };
        if k.is_road() {
            return if c.kind.is_road() {
                (k.cost() - c.kind.cost()).max(0)
            } else {
                k.cost() + if c.kind == Water { 60 } else { 0 }
            };
        }
        if k.zone().is_some() && c.kind.zone().is_some() && c.level == 0 {
            return 0;
        }
        k.cost()
            + if c.kind == Water || (self.n != N && self.under(i).kind == Water) {
                match k.id() {
                    "rail" => 120,
                    "hvline" => 130,
                    _ => 0,
                }
            } else {
                0
            }
    }
    fn check_layer(&self, i: usize, id: u16) -> Result<(), &'static str> {
        let k = self.cells[i].kind;
        let water = k == Water || self.ground.get(&i).is_some_and(|c| c.kind == Water);
        let code = Project(id).id();
        if self.layers(i).contains(&id) {
            return Err("此處已有該設施");
        }
        match code {
            "rail" | "tram" | "hvline" | "wpipe" | "waterMain" | "sewerMain" | "lvline"
            | "udline" | "ugcable" => {
                if water && !matches!(code, "rail" | "tram" | "hvline") {
                    return Err("請沿陸地鋪設");
                }
                if !k.terrain() && !k.is_road() && code != "wpipe" && !self.unbuilt(i) {
                    return Err("建築阻擋管線或軌道");
                }
                if self.n != N
                    && matches!(code, "hvline" | "lvline")
                    && (self.has(i, "rail") || self.has(i, "tram"))
                {
                    return Err("軌道阻擋架空線");
                }
            }
            "dock" => {
                if k != Water {
                    return Err("碼頭必須放在水上");
                }
            }
            "levee" => {
                if !k.open() || !adjacent(i, self.n).any(|j| self.cells[j].kind == Water) {
                    return Err("堤防需設於河岸");
                }
            }
            _ => {
                if !k.is_road() || water {
                    return Err("請先鋪設陸上道路");
                }
                if matches!(code, "light" | "interchange")
                    && adjacent(i, self.n)
                        .filter(|&j| self.cells[j].kind.is_road())
                        .count()
                        < 3
                {
                    return Err("需三向以上道路交會");
                }
            }
        }
        Ok(())
    }

    fn check_lot(&self, i: usize, k: Kind) -> Result<(), &'static str> {
        let n = self.n;
        let size = k.size();
        let (x, y) = (i % n, i / n);
        if x + size > n || y + size > n || size > 16 {
            return Err("用地超出地圖");
        }
        let sea = k.id() == "offshoreWind";
        let farm = matches!(
            k.id(),
            "farm" | "ranch" | "bigFarm" | "solar" | "solarFarm" | "greenhouse"
        );
        let resource = self.resources.get(i).copied().unwrap_or(0);
        if matches!(k.id(), "gaswell" | "oilwell") && resource != 1 {
            return Err("需建於油田");
        }
        if k.id() == "mine" && resource != 2 {
            return Err("需建於礦脈");
        }
        if k.id() == "intermodalHub"
            && around(i, n, 1, 6).filter(|&j| self.has(j, "rail")).count() < 2
        {
            return Err("聯運中心需要鄰近鐵路");
        }
        if k.id() == "pumpedStorage"
            && !around(i, n, 1, 3).any(|j| self.under(j).ground().kind == Hill)
        {
            return Err("抽蓄電站需建於高地");
        }
        let classic = n == N;
        // T793 L88598–602. The sixteen basic services only need an empty lot;
        // a distribution line or track may keep running across it.
        let simple = !classic && k.basic_service();
        for j in footprint(i, n, size) {
            let soil = self.soil(j);
            if sea {
                if self.cells[j].kind != Water {
                    return Err("整片場址都必須是水域");
                }
            } else if !self.unbuilt(j) || (farm && soil.kind == Grass && soil.level == 1) {
                return Err("需完整且無遮擋的陸地");
            }
            if k.id() == "solar" && soil.kind == Hill && (classic || j == i) {
                return Err("太陽能板需平地");
            }
            if self.layers(j).iter().any(|&p| match Project(p).id() {
                "rail" | "tram" => !simple,
                "hvline" | "lvline" | "ugcable" => classic || (!simple && k.id() != "wind"),
                "dock" | "levee" => classic,
                _ => false,
            }) {
                return Err("交通線或設施阻擋建築");
            }
        }
        if !sea && k.entry().is_some_and(|e| e.coast) {
            let need = match k.id() {
                "port" | "sewage" | "hydro" | "riverIntake" | "shipyard" | "desalination"
                | "pumpedStorage" | "marina" => 2,
                "containerPort" => 5,
                "bulkTerminal" => 4,
                _ => 1,
            };
            let radius = match k.id() {
                "hydro" | "shipyard" | "desalination" | "riverIntake" => 2,
                "pumpedStorage" => 3,
                _ => 1,
            };
            // T793 L88553, L88709–18: water below a bridge is still water. The
            // larger works measure from their first cell, and the terminals
            // only along their four sides.
            let wet = |&j: &usize| match classic {
                true => self.cells[j].kind == Water,
                false => self.under(j).kind == Water,
            };
            let coast = match k.id() {
                "bulkTerminal" | "containerPort" if !classic => footprint(i, n, size)
                    .flat_map(|j| adjacent(j, n))
                    .filter(wet)
                    .count(),
                _ if radius > 1 && !classic => around(i, n, 1, radius).filter(wet).count(),
                _ => around(i, n, size, radius).filter(wet).count(),
            };
            if coast < need {
                return Err("此設施需要更多相鄰水域");
            }
        }
        if k.id() == "wind"
            && (y.saturating_sub(2)..(y + 3).min(n)).any(|yy| {
                (x.saturating_sub(2)..(x + 3).min(n))
                    .any(|xx| self.cells[yy * n + xx].kind.id() == "wind")
            })
        {
            return Err("風機間需保留兩格空間");
        }
        Ok(())
    }

    /// T793 L88573: a zoned lot without a building is still free land.
    fn unbuilt(&self, i: usize) -> bool {
        let c = self.cells[i];
        c.kind.open() || (self.n != N && c.kind.zone().is_some() && c.level == 0)
    }
    /// Terrain below trees, zones, streets and buildings.
    fn soil(&self, i: usize) -> Cell {
        let c = self.cells[i];
        if c.kind.terrain() {
            c.ground()
        } else {
            self.ground
                .get(&i)
                .copied()
                .unwrap_or_else(|| Cell::flat(Grass))
        }
    }

    pub fn under(&self, i: usize) -> Cell {
        self.ground
            .get(&i)
            .or_else(|| self.cells.get(i))
            .copied()
            .unwrap_or_else(|| Cell::flat(Grass))
    }

    pub fn can_place(&self, i: usize, k: Kind) -> Result<(), &'static str> {
        self.check_site(i, k, true)
    }

    /// The city level only locks the player's menu. T793 L91672 lets the
    /// mayor build essential services before their level is reached.
    fn check_site(&self, i: usize, k: Kind, ranked: bool) -> Result<(), &'static str> {
        let c = *self.cells.get(i).ok_or("請選擇地圖內的格子")?;
        if k == Clear && self.cleanup_cost(i).is_some() {
            return if self.sandbox || self.cash >= self.cost_at(i, k) {
                Ok(())
            } else {
                Err("預算不足")
            };
        }
        self.check_debris(i, k)?;
        if let Project(_) = k {
            let e = k.entry().ok_or("找不到這項建設")?;
            if ranked && !self.sandbox && self.high_rank < e.rank {
                return Err("城市等級尚未解鎖");
            }
            if k.route() {
                return Err("請在路線面板串連站點");
            }
        }
        let cost = self.cost_at(i, k);
        if cost > 0 && self.cash < cost {
            return Err("預算不足");
        }
        let vacant = c.kind.open();
        let lab = self.n != N;
        match k {
            Clear if c.kind.terrain() && c.kind != Tree && self.layers(i).is_empty() => {
                Err("此處沒有可拆除的設施")
            }
            Clear => Ok(()),
            Dig | Land | Raise | Fill | Tree if !self.layers(i).is_empty() => {
                Err("請先移除附屬設施")
            }
            Dig | Raise if vacant && !(c.kind == Grass && c.level == 1) => Ok(()),
            Land if c.kind == Water => Ok(()),
            Fill if c.kind == Grass && c.level == 1 => Ok(()),
            Tree if c.kind == Hill || c == Cell::flat(Grass) => Ok(()),
            Fill => Err("只能在沙灘填地"),
            Land => Err("只能填平水域"),
            Dig | Raise | Tree => Err("只能在空草地或高地施工"),
            Grass | Hill | Water => Err("請選擇建設工具"),
            Project(id) if k.layer() => self.check_layer(i, id),
            _ if k.is_road() && c.kind.is_road() => {
                if k.road_cap() > c.kind.road_cap() {
                    Ok(())
                } else {
                    Err("已有同級或更高級道路")
                }
            }
            _ if k.zone().is_some() && c.kind.zone().is_some() && c.level == 0 => {
                if k != c.kind {
                    Ok(())
                } else {
                    Err("已是相同分區")
                }
            }
            _ if lab && k.zone().is_some() => {
                if self.unbuilt(i) {
                    Ok(())
                } else {
                    Err("只能劃在無建築的陸地上")
                }
            }
            _ if k.is_road() => {
                if vacant || (lab && (c.kind == Water || self.unbuilt(i))) {
                    Ok(())
                } else {
                    Err("道路施工受阻")
                }
            }
            _ => self.check_lot(i, k),
        }
    }

    pub fn place(&mut self, i: usize, k: Kind) -> Result<(), &'static str> {
        self.place_ranked(i, k, true)
    }

    fn place_ranked(&mut self, i: usize, k: Kind, ranked: bool) -> Result<(), &'static str> {
        self.check_site(i, k, ranked)?;
        self.recovery.assessed_pollution.clear();
        if k.is_road() || self.cells[i].kind.is_road() {
            self.mobility_load.clear();
        }
        self.close = None;
        let c = self.cells[i];
        let cost = self.cost_at(i, k);
        if k == Clear && self.clear_crater(i) {
            self.cash = self.cash.saturating_sub(cost);
            return Ok(());
        }
        match k {
            Clear => {
                if let Some(ids) = self.overlays.get_mut(&i).filter(|_| {
                    c.kind.terrain()
                        || c.kind.is_road()
                        || (self.n != N && c.kind.zone().is_some() && c.level == 0)
                }) {
                    ids.pop();
                    if ids.is_empty() {
                        self.overlays.remove(&i);
                    }
                } else if c.kind == Tree {
                    self.cells[i] = c.ground();
                } else {
                    let root = self.anchor(i);
                    self.sites.remove(&root);
                    self.incidents.remove(&root);
                    self.forget_damage(root);
                    self.styles.remove(&root);
                    self.established.remove(&root);
                    self.market.plots.remove(&root);
                    self.batteries.remove(&root);
                    self.clear_illness(root);
                    self.deaths.remove(&root);
                    self.access_jobs.remove(&root);
                    let size = self.towers.remove(&root).unwrap_or_else(|| c.kind.size());
                    for j in footprint(root, self.n, size) {
                        self.cells[j] = self.ground.remove(&j).unwrap_or_else(|| Cell::flat(Grass));
                    }
                }
            }
            Dig => self.cells[i] = Cell::flat(Water),
            Land | Fill => self.cells[i] = Cell::flat(Grass),
            Raise => self.cells[i] = Cell::flat(if c.ground().kind == Hill { Grass } else { Hill }),
            Tree => {
                self.cells[i] = Cell {
                    kind: Tree,
                    level: u8::from(c.kind == Hill),
                }
            }
            Project(id) if k.layer() => {
                if self.n != N {
                    self.make_way(i, k.id());
                }
                self.overlays.entry(i).or_default().push(id);
            }
            _ => {
                for (j, a) in footprint(i, self.n, k.size()).enumerate() {
                    let base = self.cells[a].ground();
                    if base.kind.terrain() && base != Cell::flat(Grass) {
                        self.ground.insert(a, base);
                    }
                    if self.n != N && self.cells[a].kind.zone().is_some() {
                        self.forget_zone(a);
                    }
                    self.cells[a] = Cell {
                        kind: k,
                        level: j as u8,
                    };
                }
                if self.n != N {
                    self.sites.insert(i);
                }
                if k.zone().is_some() {
                    self.established.remove(&i);
                    self.market.plots.remove(&i);
                    self.styles.remove(&i);
                }
            }
        }
        // T793 L88979. One draw selects the sprite, or the turf of filled
        // land. Every other tool leaves the shared stream alone.
        if self.n != N
            && let Some(choices) = k.variants()
        {
            let style = (self.sequence.unit() * f64::from(choices)) as u8;
            if k == Tower {
                self.styles.insert(i, style);
            }
        }
        self.cash = self.cash.saturating_sub(cost);
        Ok(())
    }

    fn forget_zone(&mut self, i: usize) {
        self.sites.remove(&i);
        self.established.remove(&i);
        self.market.plots.remove(&i);
        self.styles.remove(&i);
        self.access_jobs.remove(&i);
    }

    // T793 L88979. Overhead lines, mains and tracks fell the tree, tracks
    // also cancel the zone, and some pairs replace one another.
    fn make_way(&mut self, i: usize, code: &str) {
        let rival = match code {
            "lvline" => "udline",
            "udline" => "lvline",
            "hvline" => "ugcable",
            "ugcable" => "hvline",
            "flyover" => "interchange",
            "interchange" => "flyover",
            _ => "",
        };
        if !rival.is_empty()
            && let Some(ids) = self.overlays.get_mut(&i)
        {
            ids.retain(|&v| Project(v).id() != rival);
        }
        let track = matches!(code, "rail" | "tram");
        let c = self.cells[i];
        if c.kind == Tree
            && (track || matches!(code, "hvline" | "lvline" | "waterMain" | "sewerMain"))
        {
            self.cells[i] = c.ground();
        }
        if track && c.kind.zone().is_some() {
            self.forget_zone(i);
            self.cells[i] = self.ground.remove(&i).unwrap_or_else(|| Cell::flat(Grass));
        }
    }
}
