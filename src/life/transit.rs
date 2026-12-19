//! Four-mode transport operations. Surface lines must stay connected. All
//! modes share one daily passenger budget across the four timetable periods.
use super::{Class, Kind, Stats, Town, catalog, class};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
#[path = "metro.rs"]
mod metro;

pub(super) const TIMES: [&str; 4] = ["晨峰", "日間", "晚峰", "夜間"];
pub(super) const GRIDS: [&str; 5] = ["均衡班表", "通勤優先", "全日密集", "夜間城市", "節約營運"];
pub(super) const STOPS: [&str; 3] = ["普通", "快車", "區間"];
pub(super) const GRADES: [&str; 3] = ["自動混合", "地下優先", "高架優先"];
pub(super) const FARES: [&str; 3] = ["平價", "標準", "高票價"];
pub(super) const SERVICE: [&str; 3] = ["節約", "標準", "密集"];
const SLOTS: [[i32; 4]; 5] = [
    [125, 90, 118, 45],
    [152, 64, 140, 22],
    [105, 108, 108, 78],
    [82, 82, 108, 128],
    [100, 68, 96, 16],
];
const HOURS: [i32; 4] = [30, 28, 30, 12];
const MAX_PATH: usize = 65_536;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Mode {
    #[default]
    Bus,
    Tram,
    Rail,
    Metro,
}
use Mode::*;

impl Mode {
    pub(super) const ALL: [Mode; 4] = [Bus, Tram, Rail, Metro];
    pub(super) fn parse(id: &str) -> Option<Self> {
        match id {
            "busrt" => Some(Bus),
            "tramrt" => Some(Tram),
            "railrt" => Some(Rail),
            "metrort" => Some(Metro),
            _ => None,
        }
    }
    pub(super) fn name(self) -> &'static str {
        ["公車", "輕軌", "區域鐵路", "地鐵"][self as usize]
    }
    pub(super) fn prefix(self) -> &'static str {
        ["B", "T", "R", "M"][self as usize]
    }
    pub(super) fn price(self) -> i32 {
        [180, 320, 650, 800][self as usize]
    }
    fn max_lines(self) -> usize {
        [8, 6, 6, 12][self as usize]
    }
    fn max_stops(self) -> usize {
        if self == Bus { 12 } else { 10 }
    }
    fn depot(self) -> &'static str {
        ["busDepot", "tramDepot", "railYard", "metroDepot"][self as usize]
    }
    pub(in crate::life) fn station(self, town: &Town, i: usize) -> bool {
        if i >= town.cells.len() {
            return false;
        }
        match self {
            Metro => town.cells[i].kind != Kind::Water && town.under(i).kind != Kind::Water,
            Bus => has(town, i, "bus") && town.cells[i].kind.is_road() && !town.road_closed(i),
            Tram => has(town, i, "tramStation"),
            Rail => ["station", "grandStation", "hsrStation"]
                .iter()
                .any(|id| has(town, i, id)),
        }
    }
    fn track(self, town: &Town, i: usize) -> bool {
        match self {
            Bus => town.cells[i].kind.is_road() && !town.road_closed(i),
            Tram => has(town, i, "tram"),
            Rail => has(town, i, "rail"),
            Metro => true,
        }
    }
}

fn has(town: &Town, i: usize, key: &str) -> bool {
    matches!(town.cells[i].kind,Kind::Project(id) if catalog::get(id).id==key)
        || town.layers(i).iter().any(|&id| catalog::get(id).id == key)
}
fn nearby(i: usize, n: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % n, i / n);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < n).then_some(i + 1),
        (y > 0).then(|| i - n),
        (y + 1 < n).then_some(i + n),
    ]
    .into_iter()
    .flatten()
}
fn distance(a: usize, b: usize, n: usize) -> usize {
    (a % n).abs_diff(b % n) + (a / n).abs_diff(b / n)
}
fn ports(t: &Town, i: usize, mode: Mode) -> Vec<usize> {
    if mode.track(t, i) {
        return vec![i];
    }
    let size = if let Kind::Project(id) = t.cells[i].kind {
        catalog::get(id).size.max(1)
    } else {
        1
    };
    let mut ports = Vec::new();
    for y in i / t.n..(i / t.n + size).min(t.n) {
        for x in i % t.n..(i % t.n + size).min(t.n) {
            for q in nearby(y * t.n + x, t.n) {
                if mode.track(t, q) {
                    ports.push(q);
                }
            }
        }
    }
    ports.sort_unstable();
    ports.dedup();
    ports
}
/// Stops or stations that a line of this mode could join, at least two in a
/// group, the largest group first.
pub(in crate::life) fn linked(t: &Town, mode: Mode) -> Vec<Vec<usize>> {
    let mut part = vec![usize::MAX; t.cells.len()];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in t.occupied() {
        if t.anchor(i) != i || !mode.station(t, i) {
            continue;
        }
        let Some(&start) = ports(t, i, mode).first() else {
            continue;
        };
        if part[start] == usize::MAX {
            let mut open = vec![start];
            part[start] = groups.len();
            while let Some(j) = open.pop() {
                for q in nearby(j, t.n) {
                    if part[q] == usize::MAX && mode.track(t, q) {
                        part[q] = groups.len();
                        open.push(q);
                    }
                }
            }
            groups.push(Vec::new());
        }
        groups[part[start]].push(i);
    }
    groups.retain(|g| g.len() > 1);
    groups.iter_mut().for_each(|g| g.sort_unstable());
    groups.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(&b[0])));
    groups
}
fn shortest(t: &Town, a: usize, b: usize, mode: Mode) -> Vec<usize> {
    let targets = ports(t, b, mode);
    if targets.is_empty() {
        return vec![];
    }
    let mut prev = HashMap::new();
    let mut queue = VecDeque::new();
    for i in ports(t, a, mode) {
        prev.insert(i, i);
        queue.push_back(i);
    }
    while let Some(i) = queue.pop_front() {
        if targets.binary_search(&i).is_ok() {
            let mut seq = vec![i];
            let mut j = i;
            while prev[&j] != j {
                j = prev[&j];
                seq.push(j);
                if seq.len() > MAX_PATH {
                    return vec![];
                }
            }
            seq.reverse();
            return seq;
        }
        for k in nearby(i, t.n) {
            if mode.track(t, k)
                && let std::collections::hash_map::Entry::Vacant(e) = prev.entry(k)
            {
                e.insert(i);
                queue.push_back(k);
            }
        }
    }
    vec![]
}
pub(super) fn walk(t: &Town, a: usize, b: usize) -> Vec<usize> {
    shortest(t, a, b, Bus)
}

fn metro_path(a: usize, b: usize, n: usize, horizontal: bool) -> Vec<usize> {
    let (mut x, mut y) = (a % n, a / n);
    let (tx, ty) = (b % n, b / n);
    let mut path = vec![a];
    while x != tx || y != ty {
        if y == ty || (horizontal && x != tx) {
            if x < tx {
                x += 1;
            } else {
                x -= 1;
            }
        } else if y < ty {
            y += 1;
        } else {
            y -= 1;
        }
        path.push(y * n + x);
    }
    path
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Line {
    pub mode: Mode,
    pub slot: usize,
    pub stops: Vec<usize>,
    pub(crate) path: Vec<usize>,
    #[serde(default)]
    pub stations: Vec<usize>,
    #[serde(default)]
    bends: Vec<bool>,
    #[serde(default)]
    pub under: usize,
    #[serde(default)]
    halls: BTreeMap<usize, u8>,
    #[serde(default)]
    pub worst: Option<usize>,
    pub built: bool,
    pub grade: usize,
    pub schedule: usize,
    pub pattern: usize,
    pub fleet: i32,
    pub policy: usize,
    pub fare: usize,
    pub upgrade: u8,
    pub paused: bool,
    pub costs: i32,
    pub riders: [i32; 4],
    pub demand: [i32; 4],
    pub cap: [i32; 4],
    pub interval: i32,
    pub net: i32,
    pub punctuality: i32,
    pub depot: i32,
    pub requested: i32,
}
impl Line {
    fn new(mode: Mode, slot: usize) -> Self {
        let fleet = match mode {
            Bus if slot > 3 => 0,
            Bus | Metro => 2,
            Rail | Tram => 1,
        };
        Self {
            mode,
            slot,
            stops: vec![],
            path: vec![],
            stations: vec![],
            bends: vec![],
            under: 0,
            halls: BTreeMap::new(),
            worst: None,
            built: mode != Metro,
            grade: 0,
            schedule: [0, 2, 1, 0][mode as usize],
            pattern: 0,
            fleet,
            policy: 1,
            fare: 1,
            upgrade: 0,
            paused: false,
            costs: 0,
            riders: [0; 4],
            demand: [0; 4],
            cap: [0; 4],
            interval: 0,
            net: 0,
            punctuality: 0,
            depot: 0,
            requested: 0,
        }
    }
    fn valid(&self, size: usize) -> bool {
        (1..=self.mode.max_lines()).contains(&self.slot)
            && self.stops.len() <= self.mode.max_stops()
            && self
                .stops
                .iter()
                .enumerate()
                .all(|(q, &i)| i < size && !self.stops[..q].contains(&i))
            && self.path.len() <= MAX_PATH
            && self.path.iter().all(|&i| i < size)
            && self.stations.len() <= MAX_PATH
            && self.stations.iter().all(|&i| i < size)
            && self.halls.len() <= self.stations.len()
            && self.halls.iter().all(|(&i, &u)| i < size && u <= 2)
            && self.worst.is_none_or(|i| i < size)
            && self.bends.len() < self.mode.max_stops()
            && self.under <= MAX_PATH
            && (0..=30).contains(&self.interval)
            && (0..=100).contains(&self.punctuality)
            && (0..=384).contains(&self.requested)
            && (0..=10_000_004).contains(&self.depot)
            && self.grade < 3
            && self.schedule < 5
            && self.pattern < 3
            && (0..=12).contains(&self.fleet)
            && self.policy < 3
            && self.fare < 3
            && self.upgrade <= 2
            && (0..=2_000_000).contains(&self.costs)
            && self
                .riders
                .iter()
                .chain(&self.demand)
                .chain(&self.cap)
                .all(|x| (0..=1_000_000).contains(x))
            && (-1_000_000..=5_000_000).contains(&self.net)
            && self.riders.iter().zip(self.cap).all(|(n, k)| *n <= k)
    }
    pub fn label(&self) -> String {
        format!("{}{}", self.mode.prefix(), self.slot)
    }
    pub fn status(&self) -> &'static str {
        if self.stops.len() < 2 || !self.built {
            "草稿"
        } else if self.path.is_empty() {
            "中斷"
        } else if self.paused || self.fleet == 0 {
            "停駛"
        } else if self.demand.iter().zip(self.cap).any(|(&n, c)| n > c) {
            "超載"
        } else if self
            .demand
            .iter()
            .zip(self.cap)
            .any(|(&n, c)| n * 10 > c * 8)
        {
            "擁擠"
        } else {
            "正常"
        }
    }
    pub(in crate::life) fn serves(&self, j: usize) -> bool {
        match self.pattern {
            1 => j.is_multiple_of(2) || j + 1 == self.stations.len(),
            2 => j != 0 && j + 1 < self.stations.len(),
            _ => true,
        }
    }
    pub(in crate::life) fn ready(&self) -> bool {
        self.stops.len() >= 2
            && self.built
            && !self.path.is_empty()
            && !self.paused
            && self.fleet > 0
    }
    fn pathfind(&mut self, town: &Town) {
        self.path.clear();
        self.costs = 0;
        if self.mode != Metro || !self.built {
            self.stations.clone_from(&self.stops);
            self.bends.clear();
            self.under = 0;
            self.worst = None;
        }
        if self.pattern > 0 && self.stations.len() < 3 + self.pattern {
            self.pattern = 0;
        }
        if self.stops.len() < 2 || self.stops.iter().any(|&i| !self.mode.station(town, i)) {
            return;
        }
        if self.mode == Metro {
            self.subway(town);
            return;
        }
        for pair in self.stops.windows(2) {
            let segment = shortest(town, pair[0], pair[1], self.mode);
            if segment.is_empty() || self.path.len() + segment.len() > MAX_PATH {
                self.path.clear();
                return;
            }
            let skip = usize::from(self.path.last() == segment.first());
            self.path.extend_from_slice(&segment[skip..]);
        }
    }
    // Allocate a finite pool of commuters across the available lines.
    fn catchment(&mut self, t: &Town, s: &Stats) -> i32 {
        if !self.ready() {
            return 0;
        }
        let mut covered = std::collections::BTreeSet::new();
        let rad = [3usize, 4, 6, 4][self.mode as usize];
        let (mut homes, mut jobs) = (0, 0);
        let mut worst = (0, 1);
        for (j, &i) in self.stations.iter().enumerate() {
            let prior = homes + jobs;
            if !self.serves(j) {
                continue;
            }
            let (x, y) = (i % t.n, i / t.n);
            for v in y.saturating_sub(rad)..=(y + rad).min(t.n - 1) {
                for u in x.saturating_sub(rad)..=(x + rad).min(t.n - 1) {
                    let p = v * t.n + u;
                    if distance(i, p, t.n) > rad
                        || !super::active_site(t, s, p)
                        || !covered.insert(p)
                    {
                        continue;
                    }
                    let cell = t.cells[p];
                    let units = if matches!(cell.kind, Kind::Project(_)) {
                        1
                    } else {
                        i32::from(cell.level)
                    };
                    match class(cell.kind) {
                        Some(Class::Housing) => homes += 4 * units,
                        Some(Class::Commerce | Class::Industry | Class::Office) => {
                            jobs += 5 * units
                        }
                        _ => {}
                    }
                }
            }
            if self.mode == Metro {
                let demand = homes + jobs - prior + 1;
                let room = [260, 650, 1200][self.halls.get(&i).copied().unwrap_or(0) as usize];
                if demand * worst.1 > worst.0 * room {
                    worst = (demand, room);
                    self.worst = Some(i);
                }
            }
        }
        ((homes + jobs + homes.min(jobs)) * [112, 100, 82][self.fare] / 100).max(0)
    }
    fn run(&mut self, riders: i32, t: &Town) {
        self.riders = [0; 4];
        self.demand = [0; 4];
        self.cap = [0; 4];
        self.interval = 0;
        self.net = 0;
        self.punctuality = 0;
        if !self.ready() {
            return;
        }
        let m = self.mode as usize;
        let fleet = (i64::from(self.fleet) * 100 * i64::from(self.depot)
            / i64::from(self.requested.max(self.depot).max(1)))
        .max(1) as i32;
        let strength = [78, 100, 118][self.policy];
        let speed = [82, 92, 125, 162][m];
        let time = self.path.len() as i64 * 10_000_000
            / (i64::from(speed) * i64::from(fleet) * i64::from(strength) * 13);
        self.interval = (time as i32).clamp(2, 30);
        let station = if self.mode == Metro {
            [260, 650, 1200][self.hall_level() as usize]
        } else {
            [90, 180, 300, 0][m] * (i32::from(self.upgrade) + 1)
        };
        let seats = [60, 90, 260, 300][m];
        let mut late = 0;
        let mut elapsed = 0;
        let mut assigned = 0;
        for (period, weight) in HOURS.into_iter().enumerate() {
            let factor = SLOTS[self.schedule][period];
            elapsed += weight;
            let cumulative = (riders * elapsed + 50) / 100;
            self.demand[period] = cumulative - assigned;
            assigned = cumulative;
            let available =
                i64::from(seats * strength) * i64::from(fleet * factor) * i64::from(weight)
                    / 100_000_000;
            self.cap[period] = ((available as f32 * t.policy.transit).round() as i32)
                .max(1)
                .min(station);
            self.riders[period] = self.cap[period].min(self.demand[period]);
            late += (self.demand[period] - self.cap[period]).max(0);
        }
        let board = self.riders.iter().sum::<i32>();
        let price = [20, 24, 34, 20 + (self.path.len() as i32 + 15) / 30 * 10][m]
            * [75, 100, 135][self.fare]
            / 100;
        let cost = (self.fleet
            * [55, 80, 160, 200][m]
            * [100, 103, 112, 116, 78][self.schedule]
            * [82, 100, 128][self.policy]
            + 999999)
            / 1_000_000;
        self.net = ((board * price) as f32 * t.policy.fare / 10.).round() as i32
            - cost
            - if self.mode == Metro {
                (self.path.len() as i32 * 16 + self.under as i32 * 12 + 50) / 100
            } else {
                0
            };
        self.punctuality = (100
            - late * 55 / riders.max(1)
            - (self.requested - self.depot).max(0) * 30 / self.requested.max(1))
        .clamp(0, 100);
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Network {
    #[serde(skip)]
    pub(super) traffic: super::motion::Traffic,
    #[serde(skip)]
    pub district_scores: BTreeMap<usize, [u8; 5]>,
    /// Places in the schools, and in the other services, of a district.
    #[serde(skip)]
    pub district_places: BTreeMap<usize, [f64; 2]>,
    #[serde(skip)]
    pub fare_trips: f64,
    pub lines: Vec<Line>,
    pub focus: usize,
    // Job opportunity percentages from the last completed mobility pass.
    // Store one score per occupied block instead of an N² raster.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub opportunities: BTreeMap<usize, u8>,
    // The mobility ledger closes before the economy. Keep the price index
    // used by today's trips as well as the one for the following day.
    #[serde(default)]
    pub buying_power: [f64; 2],
    // L103338 assigns destinations using the previous parking ledger,
    // then prices the chosen modes and job access with today's ledger.
    #[serde(default)]
    pub parking_costs: [BTreeMap<usize, f32>; 2],
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub combined: BTreeMap<usize, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub raw_access: BTreeMap<usize, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub referrals: BTreeMap<usize, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub connected: BTreeMap<usize, f64>,
}
impl Network {
    pub fn validate(&self, size: usize) -> bool {
        self.parking_costs
            .iter()
            .flatten()
            .all(|(&i, &v)| i < size && (0.0..=16.25).contains(&v))
            && self.combined.iter().all(|(&i, &v)| i < size && v <= 100)
            && self
                .raw_access
                .iter()
                .chain(self.referrals.iter())
                .all(|(&i, &v)| i < size && (0.0..=1.18).contains(&v))
            && self
                .connected
                .iter()
                .all(|(&i, &v)| i < size && (0.0..=1.0).contains(&v))
            && self.buying_power.iter().all(|v| (0.0..=10.).contains(v))
            && self
                .opportunities
                .iter()
                .all(|(&center, &score)| center < size && score <= 100)
            && self.lines.len() <= 32
            && self.focus < self.lines.len().max(1)
            && self.lines.iter().enumerate().all(|(i, l)| {
                l.valid(size)
                    && !self.lines[..i]
                        .iter()
                        .any(|r| r.slot == l.slot && r.mode == l.mode)
            })
    }
    // L93672–73, L106333–39. Fares round once for all surface routes.
    // Retain fractions on vehicle costs through the city's cash settlement.
    pub fn settlement(&self, town: &Town) -> f64 {
        if town.n == 20 {
            return f64::from(self.net());
        }
        let multiplier = if town.policy.fare == 0. {
            0.
        } else if town.policy.fare < 1. {
            0.92
        } else {
            1.
        };
        let mut value = (self.fare_trips * 0.03 * multiplier).round();
        for line in self.lines.iter().filter(|l| l.ready()) {
            if line.mode == Metro {
                value += f64::from(line.net);
                continue;
            }
            let ratio = f64::from(line.depot) / f64::from(line.requested.max(1));
            let fleet = (f64::from(line.fleet) * ratio.min(1.) * 100.).round() / 100.;
            let cost = match line.mode {
                Bus => 0.55 * [0.72, 1., 1.45][line.policy],
                Tram => 0.8,
                Rail => 1.6,
                Metro => unreachable!(),
            };
            value -= fleet * cost * [1., 1.03, 1.12, 1.16, 0.78][line.schedule];
        }
        value
    }
    pub fn net(&self) -> i32 {
        self.lines.iter().filter(|l| l.ready()).map(|l| l.net).sum()
    }
    #[cfg(test)]
    pub fn paths(&self) -> Vec<Vec<usize>> {
        self.lines
            .iter()
            .filter(|l| l.ready())
            .map(|l| l.path.clone())
            .collect()
    }
    pub fn new_line(&mut self, mode: Mode) -> Result<usize, String> {
        let slot = (1..=mode.max_lines())
            .find(|&slot| !self.lines.iter().any(|r| r.mode == mode && r.slot == slot))
            .ok_or("已達該運具的路線上限")?;
        self.focus = self.lines.len();
        self.lines.push(Line::new(mode, slot));
        Ok(self.focus)
    }
    pub fn add_stop(&mut self, mode: Mode, i: usize, t: &Town) -> Result<String, String> {
        if i >= t.cells.len() {
            return Err("站點在地圖之外".into());
        }
        let root = match mode {
            Rail | Tram => t.anchor(i),
            _ => i,
        };
        if !mode.station(t, root) {
            return Err(match mode {
                Bus => "請先在道路加設公車站，再依序點站",
                Tram => "請點已建的輕軌站",
                Rail => "請點火車站、中央站或高鐵站",
                Metro => "地鐵控制點需位於陸地",
            }
            .into());
        }
        let usable = |l: &Line| l.mode == mode && (mode != Metro || !l.built);
        let index = if self.lines.get(self.focus).is_some_and(usable) {
            self.focus
        } else if let Some(j) = self.lines.iter().position(usable) {
            j
        } else {
            self.new_line(mode)?
        };
        self.focus = index;
        let l = &mut self.lines[index];
        if let Some(j) = l.stops.iter().position(|&q| q == root) {
            if mode == Metro && j + 1 != l.stops.len() {
                return Err("地鐵只能回退最後的控制點".into());
            }
            l.stops.remove(j);
        } else {
            if l.stops.len() >= mode.max_stops() {
                return Err(format!("單線上限 {} 站", mode.max_stops()));
            }
            if mode == Metro && l.stops.last().is_some_and(|&p| distance(root, p, t.n) < 4) {
                return Err("控制點至少相隔四格".into());
            }
            l.stops.push(root);
        }
        l.pathfind(t);
        let note = if mode == Metro && l.stops.len() >= 2 {
            format!("請至交通面板確認施工 ${}", l.costs)
        } else if l.stops.len() < 2 {
            "請繼續選站".into()
        } else {
            l.status().into()
        };
        let message = format!("{} {} 站 · {note}", l.label(), l.stops.len());
        self.update(t, &t.stats());
        Ok(message)
    }
    pub fn update(&mut self, t: &Town, s: &Stats) {
        if self.lines.is_empty() {
            return;
        }
        let mut supply = [4, 2, 2, 2];
        let mut requested = [0; 4];
        for line in &mut self.lines {
            line.pathfind(t);
            if line.ready() {
                requested[line.mode as usize] += line.fleet;
            }
        }
        for i in t.occupied() {
            if !s.served[i] || !matches!(t.cells[i].kind, Kind::Project(_)) {
                continue;
            }
            for mode in Mode::ALL {
                if !has(t, i, mode.depot()) || ports(t, i, Bus).is_empty() {
                    continue;
                }
                let online = if mode == Metro {
                    self.lines.iter().any(|l| {
                        l.mode == Metro
                            && l.built
                            && l.path.iter().any(|&q| distance(q, i, t.n) <= 6)
                    })
                } else {
                    !ports(t, i, mode).is_empty()
                };
                if online {
                    supply[mode as usize] += [8, 6, 8, 10][mode as usize];
                }
            }
        }
        let weights: Vec<_> = self.lines.iter_mut().map(|l| l.catchment(t, s)).collect();
        let total = weights.iter().sum::<i32>().max(1);
        let budget =
            (s.pop.min(s.jobs).max(0).saturating_mul(2) + s.pop.max(0) / 3 + s.tourists.max(0) / 2)
                .min(total);
        for (l, w) in self.lines.iter_mut().zip(weights) {
            l.requested = requested[l.mode as usize];
            l.depot = supply[l.mode as usize];
            l.run(
                (i64::from(budget) * i64::from(w) / i64::from(total)) as i32,
                t,
            );
        }
    }
}

pub(crate) struct RouteImport {
    pub mode: u8,
    pub slot: usize,
    pub stops: Vec<usize>,
    pub built: bool,
    pub grade: usize,
    pub schedule: usize,
    pub pattern: usize,
    pub fleet: i32,
    pub policy: usize,
    pub fare: usize,
    pub upgrade: u8,
    pub paused: bool,
    pub bends: Vec<bool>,
    pub grades: Vec<u8>,
    pub halls: std::collections::BTreeMap<usize, u8>,
}
impl super::Life {
    pub(crate) fn restore_routes(
        &mut self,
        t: &Town,
        routes: Vec<RouteImport>,
    ) -> Result<(), String> {
        let mut net = Network::default();
        if routes.len() > 32 {
            return Err("路線數量超限".into());
        }
        for data in routes {
            let mode = *Mode::ALL.get(data.mode as usize).ok_or("未知交通模式")?;
            let mut l = Line::new(mode, data.slot);
            l.stops = data.stops;
            l.built = data.built;
            l.grade = data.grade;
            l.schedule = data.schedule;
            l.pattern = data.pattern;
            l.fleet = data.fleet;
            l.policy = data.policy;
            l.fare = data.fare;
            l.upgrade = data.upgrade;
            l.paused = data.paused;
            if !l.valid(t.cells.len()) {
                return Err("無效的站點或營運欄位".into());
            }
            if mode == Metro && l.built && data.bends.len() + 1 == l.stops.len() {
                l.bends = data.bends;
            }
            l.pathfind(t);
            if l.stations.len() >= 3 + data.pattern {
                l.pattern = data.pattern;
            }
            if mode == Metro && !l.path.is_empty() {
                if data.grades.len() == l.path.len()
                    && data.grades.iter().all(|c| matches!(c, b'u' | b'e'))
                {
                    l.under = data.grades.iter().filter(|&&c| c == b'u').count();
                }
                l.halls = data
                    .halls
                    .into_iter()
                    .filter(|(i, level)| *level <= 2 && l.stations.contains(i))
                    .collect();
            }
            net.lines.push(l);
        }
        if !net.validate(t.cells.len()) {
            return Err("路線編號重複或超限".into());
        }
        net.update(t, &t.stats());
        self.network = net;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intermediate_stations_and_bends_survive_save_and_growth() {
        let mut t = Town::new();
        let a = 2 * t.n + 2;
        let b = 12 * t.n + 15;
        let mut line = Line::new(Metro, 1);
        line.stops = vec![a, b];
        line.grade = 1;
        t.cells[a].kind = Kind::Grass;
        t.cells[b].kind = Kind::Grass;
        line.pathfind(&t);
        assert!(line.stations.len() > line.stops.len());
        assert_eq!(line.under, line.path.len());
        assert_eq!(
            line.costs as usize,
            80 * line.stations.len() + 12 * line.path.len()
        );
        line.built = true;
        line.worst = Some(a);
        line.improve();
        assert_eq!(line.hall_level(), 1);
        assert_eq!(line.hall_price(), 700);
        let data = serde_json::to_vec(&line).unwrap();
        let mut reloaded: Line = serde_json::from_slice(&data).unwrap();
        t.cells[a + 1].kind = Kind::Factory;
        reloaded.pathfind(&t);
        assert_eq!(line.path, reloaded.path);
        assert_eq!(line.stations, reloaded.stations);
        assert_eq!(line.halls, reloaded.halls);
        reloaded.reverse();
        reloaded.pathfind(&t);
        assert!(line.path.iter().eq(reloaded.path.iter().rev()));
    }
    #[test]
    fn actual_bus_stops_and_broken_road_recover_without_redrawing_the_line() {
        let mut t = Town::new();
        let a = 10 * t.n + 6;
        let mut service = Network::default();
        assert!(service.add_stop(Bus, a, &t).is_err());
        let station = Kind::Project(catalog::find("bus").unwrap());
        for i in [a, a + 8] {
            t.place(i, station).unwrap();
            service.add_stop(Bus, i, &t).unwrap();
        }
        assert_eq!(service.paths().len(), 1);
        let normal = service.net();
        t.policy.fare = 0.;
        service.update(&t, &t.stats());
        assert!(normal > service.net());
        t.place(a + 4, Kind::Clear).unwrap();
        service.update(&t, &t.stats());
        assert!(service.paths().is_empty());
        assert_eq!(service.net(), 0);
        t.place(a + 4, Kind::Road).unwrap();
        service.update(&t, &t.stats());
        assert_eq!(service.paths()[0].len(), 9);
    }
    #[test]
    fn road_cut_and_repair_change_the_shortest_path() {
        let mut t = Town::new();
        let a = t.n * 10 + 6;
        let b = t.n * 10 + 14;
        assert_eq!(shortest(&t, a, b, Bus).len(), 9);
        t.place(a + 4, Kind::Clear).unwrap();
        assert!(shortest(&t, a, b, Bus).is_empty());
        t.place(a + 4, Kind::Road).unwrap();
        assert_eq!(shortest(&t, a, b, Bus).len(), 9);
    }
    #[test]
    fn draft_paused_and_broken_services_produce_no_revenue() {
        let mut t = Town::new();
        let a = t.n * 10 + 6;
        let b = a + 8;
        let mut ops = Network::default();
        assert!(ops.add_stop(Metro, t.cells.len(), &t).is_err());
        ops.add_stop(Metro, a, &t).unwrap();
        assert!(ops.add_stop(Metro, a + 2, &t).is_err());
        ops.add_stop(Metro, b, &t).unwrap();
        assert!(ops.paths().is_empty());
        assert_eq!(ops.net(), 0);
        ops.lines[0].built = true;
        ops.update(&t, &t.stats());
        assert!(!ops.paths().is_empty());
        assert!(ops.lines[0].riders.iter().sum::<i32>() > 0);
        ops.lines[0].paused = true;
        ops.update(&t, &t.stats());
        assert!(ops.paths().is_empty());
        assert_eq!(ops.net(), 0);
        ops.lines[0].paused = false;
        t.cells[a].kind = Kind::Water;
        ops.update(&t, &t.stats());
        assert_eq!(ops.lines[0].status(), "中斷");
        assert!(ops.paths().is_empty());
        t.cells[a].kind = Kind::Road;
        ops.update(&t, &t.stats());
        assert_eq!(ops.lines[0].status(), "正常");
    }
}
