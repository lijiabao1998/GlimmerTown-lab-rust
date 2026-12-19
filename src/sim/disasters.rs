//! D11. The incident register and work orders survive saving. Emergency
//! vehicles use shortest open-road paths, advanced on the simulation clock.
use super::*;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recovery {
    pub fires: BTreeMap<usize, u8>,
    pub leaks: BTreeMap<usize, u8>,
    pub ruins: BTreeSet<usize>,
    pub craters: BTreeSet<usize>,
    pub flood: BTreeSet<usize>,
    pub urban_flood: BTreeSet<usize>,
    // Previous pollution assessment on lots outside a partial T315 refresh.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) assessed_pollution: BTreeMap<usize, u8>,
    pub crime: BTreeSet<usize>,
    pub crime_days: BTreeMap<usize, u16>,
    pub abandoned: BTreeSet<usize>,
    pub riots: BTreeSet<usize>,
    // Legacy JSON calls this "sick". These are T137 plague cases (event 6),
    // not the separate T38 individual illness/death flags.
    pub sick: BTreeSet<usize>,
    pub tornado: Option<(usize, i8, i8)>,
    pub rain: u8,
    pub claims: u32,
    pub repairs: BTreeMap<usize, Work>,
    last_repair: Option<u32>,
    #[serde(skip)]
    cars: Vec<Response>,
    #[serde(skip)]
    rescue_clock: f32,
}

// Only current emergencies are saved. The road field and active vehicles
// are transient, as in T455 (L95193–95200).
#[derive(Clone)]
struct Response {
    service: usize,
    station: usize,
    case: usize,
    special: bool,
    route: Vec<usize>,
    step: usize,
    fraction: f64,
}

const FIRE: usize = 0;
const POLICE_CAR: usize = 1;
const AMBULANCE: usize = 2;
const SERVICE_SPEED: [f64; 3] = [2.6, 2.4, 2.2];
const FLEET: [usize; 3] = [3, 2, 2];
const SERVICE_DAY: f32 = 0.9;

/// The day has 18 moments at which vehicles may leave: the last and the next.
fn moments(clock: f32) -> (f32, f32) {
    let k = (clock * 20. + 0.001).floor();
    (k / 20., (k + 1.) / 20.)
}

// Service, nominal public positions, requires an operating complex.
// L73136, L73493, L95211–14, L103231–37.
fn depot(k: Kind) -> Option<(usize, f64, bool)> {
    Some(match k.id() {
        "fire" => (FIRE, 8., false),
        "fireStation2" => (FIRE, 12., false),
        "fireHQ" => (FIRE, 20., false),
        "edwardianFireStation" => (FIRE, 14., true),
        "fireApplianceGarage014" => (FIRE, 8., true),
        "centralBrigadeHQ014" => (FIRE, 28., true),
        "police" => (POLICE_CAR, 10., false),
        "policeBox" => (POLICE_CAR, 4., false),
        "boroughPolice" => (POLICE_CAR, 12., true),
        "ambulance" => (AMBULANCE, 6., false),
        _ => return None,
    })
}

/// One emergency service: its stations and the streets they can reach.
#[derive(Default)]
pub(super) struct CrewField {
    pub online: usize,
    /// Stations without an open street.
    pub offline: Vec<usize>,
    pub reach: HashSet<usize>,
}
struct RoadStep {
    station: usize,
    previous: Option<usize>,
    distance: u32,
}

enum Journey {
    Driving,
    Arrived,
    Cancelled,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum Stage {
    Detected,
    Isolating,
    Stable,
    Repairing,
    Testing,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Work {
    stage: Stage,
    severity: u8,
    authorized: bool,
    temporary: bool,
    paid: bool,
    started: u32,
    progress: f32,
    spent: i32,
    waiting: u8,
    #[serde(default)]
    priority: Option<u8>,
    #[serde(default)]
    sequence: u32,
    #[serde(default)]
    temporary_supply: Option<f32>,
    #[serde(default)]
    work_done: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sector {
    Power,
    Water,
    Sewer,
    Drain,
    Sanitation,
    Logistics,
    Mobility,
    Services,
}

fn sector(k: Kind) -> Sector {
    use Sector as S;
    match k.id() {
        "sewage" | "advancedSewage" | "sewerLift" => S::Sewer,
        "pumpStation" | "detentionBasin" | "constructedWetland" => S::Drain,
        "substation" | "distSubstation" | "switchingStation" | "hvSubstation" | "gridControl"
        | "bess" | "pumpedStorage" | "wasteIncinerator" => S::Power,
        "utilityPortal" | "valveStation" | "boosterStation" | "serviceReservoir"
        | "reclaimedWater" => S::Water,
        "tradepost" | "warehouse" | "fuelDepot" | "port" | "containerPort" | "bulkTerminal"
        | "intermodalHub" | "containerLogistics" | "distributionCenter" | "coldStorage"
        | "grainSilo" | "steelYard" | "gasDepot" | "marina" | "freight" => S::Logistics,
        "station" | "grandStation" | "airport" | "megaport" | "tramStation" | "hsrStation" => {
            S::Mobility
        }
        _ if k.is_road() => S::Mobility,
        _ if k == Power => S::Power,
        _ if k == Tower => S::Water,
        _ => match k.entry().map(|e| e.class) {
            Some(Class::Power) => S::Power,
            Some(Class::Water) => S::Water,
            Some(Class::Waste) => S::Sanitation,
            _ => S::Services,
        },
    }
}

// T493: cost in supplies, steel, fuel and cash, followed by base work and
// the fraction of normal service that a temporary installation can supply.
impl Sector {
    fn spec(self) -> ([i32; 4], i32, f32) {
        match self {
            Self::Power => ([8, 6, 2, 210], 6, 0.34),
            Self::Water => ([7, 5, 1, 190], 6, 0.28),
            Self::Sewer => ([7, 5, 1, 190], 7, 0.18),
            Self::Drain => ([6, 3, 2, 160], 5, 0.22),
            Self::Sanitation => ([6, 3, 2, 160], 5, 0.25),
            Self::Logistics => ([8, 5, 4, 220], 7, 0.30),
            Self::Mobility => ([6, 7, 4, 240], 8, 0.30),
            Self::Services => ([5, 2, 1, 140], 5, 0.38),
        }
    }
    fn priority(self, severity: u8) -> u8 {
        match self {
            Self::Services => 0,
            Self::Power | Self::Water | Self::Sewer | Self::Drain => u8::from(severity < 3),
            Self::Sanitation => 2,
            _ => 3,
        }
    }
}
impl Work {
    fn order_priority(self, k: Kind) -> u8 {
        self.priority
            .unwrap_or_else(|| sector(k).priority(self.severity))
    }
    // T493 L103620, L103634. Round each item after applying both factors.
    fn requirements(self, k: Kind) -> [i32; 4] {
        let scale = [0., 0.65, 1., 1.65, 2.6][self.severity as usize];
        let size = 1. + 0.12 * (k.size() - 1) as f64;
        sector(k)
            .spec()
            .0
            .map(|v| (f64::from(v) * scale * size).ceil() as i32)
    }
    fn work(self, k: Kind) -> f64 {
        let severity = 0.55 + f64::from(self.severity) * 0.55;
        let size = 1. + 0.18 * (k.size() - 1) as f64;
        (f64::from(sector(k).spec().1) * severity * size).ceil()
    }
    fn availability(self, k: Kind) -> f32 {
        let base = [1.0f32, 0.82, 0.52, 0.12, 0.0][self.severity as usize];
        let physical = match self.stage {
            Stage::Testing => 0.92,
            Stage::Repairing => base + self.progress * (0.82 - base),
            Stage::Stable => base + 0.06,
            _ => base,
        };
        if self.temporary {
            physical.max(self.temporary_supply.unwrap_or_else(|| sector(k).spec().2))
        } else {
            physical
        }
    }
}

// L103641-43: a connected road network gates access; the work penalty
// depends on endpoint separation, unlike emergency vehicles' route lengths.
struct CrewRoads {
    component: HashMap<usize, usize>,
    sources: HashMap<usize, Vec<usize>>,
}
impl CrewRoads {
    fn access(&self, town: &Town, i: usize) -> Option<f64> {
        let n = town.n;
        town.frontage(i)
            .filter_map(|road| {
                let bases = self.sources.get(self.component.get(&road)?)?;
                bases
                    .iter()
                    .map(|&base| (base % n).abs_diff(road % n) + (base / n).abs_diff(road / n))
                    .min()
            })
            .min()
            .map(|d| (1.05 - d as f64 / (n as f64 * 1.6).max(24.)).clamp(0.42, 1.))
    }
}

impl Town {
    pub(super) fn valid_recovery(&self) -> bool {
        let r = &self.recovery;
        let valid = |&i: &usize| i < self.cells.len();
        let zone = |&i: &usize| valid(&i) && matches!(self.cells[i].kind, Home | Shop | Factory);
        r.last_repair.is_none_or(|day| day <= self.day)
            && r.assessed_pollution.keys().all(valid)
            && r.repairs.len() <= 12
            && r.repairs.iter().all(|(&i, q)| {
                valid(&i)
                    && !self.cells[i].kind.terrain()
                    && self.anchor(i) == i
                    && self.incidents.contains_key(&i)
                    && (1..=4).contains(&q.severity)
                    && q.started <= self.day
                    && (0.0..=1.0).contains(&q.progress)
                    && q.spent >= 0
                    && q.waiting <= 4
                    && q.priority.is_none_or(|p| p <= 3)
                    && q.temporary_supply
                        .is_none_or(|v| q.temporary && (0.0..=0.72).contains(&v))
                    && q.work_done
                        .is_none_or(|v| (0.0..=q.work(self.cells[i].kind)).contains(&v))
                    && (q.paid || !matches!(q.stage, Stage::Repairing | Stage::Testing))
            })
            && r.tornado.is_none_or(|(i, dx, dy)| {
                valid(&i) && (-1..=1).contains(&dx) && (-1..=1).contains(&dy) && (dx, dy) != (0, 0)
            })
            && r.ruins
                .iter()
                .all(|i| zone(i) && self.incidents.contains_key(i))
            && r.craters.iter().all(valid)
            && r.flood.iter().all(valid)
            && r.urban_flood.is_subset(&r.flood)
            && r.crime.iter().all(zone)
            && r.crime_days
                .iter()
                .all(|(i, &d)| d > 0 && r.crime.contains(i))
            && r.abandoned.iter().all(zone)
            && r.riots.len() <= 10
            && r.sick.len() <= 10
            && r.riots
                .iter()
                .chain(&r.sick)
                .all(|&i| valid(&i) && self.cells[i].kind == Home)
            && r.fires.iter().all(|(i, d)| zone(i) && (1..=4).contains(d))
            && r.leaks.iter().all(|(i, d)| valid(i) && (1..=6).contains(d))
    }
    pub fn damaged(&self, i: usize) -> bool {
        self.recovery.repairs.contains_key(&self.anchor(i))
    }
    // L76387, L76448, L92863, L93605: an incident can suspend
    // business and tax collection without disconnecting a dwelling.
    pub(super) fn tax_suspended(&self, i: usize) -> bool {
        self.recovery.fires.contains_key(&i)
            || self.recovery.riots.contains(&i)
            || self.recovery.abandoned.contains(&i)
            || self.recovery.sick.contains(&i)
            || self.ailments.contains(&i)
            || self.deaths.contains_key(&i)
    }
    pub(super) fn lost_generation_today(&self) -> bool {
        self.recovery.repairs.iter().any(|(&i, q)| {
            q.started == self.day && matches!(sector(self.cells[i].kind), Sector::Power)
        })
    }
    pub fn availability(&self, i: usize) -> f32 {
        let root = self.anchor(i);
        if let Some(q) = self.recovery.repairs.get(&root) {
            return q.availability(self.cells[root].kind);
        }
        // Keep explicit closures from pre-T493 saves. Water on the street
        // has no independent electrical effect without a damaged asset.
        if self.recovery.ruins.contains(&root)
            || (self.incidents.contains_key(&root)
                && !self.tax_suspended(root)
                && !self.recovery.flood.contains(&root))
        {
            0.0
        } else {
            1.0
        }
    }
    // L95216–34 and L103630. Emergency crews test physical road damage.
    fn incident_closed(&self, i: usize) -> bool {
        self.recovery
            .repairs
            .get(&i)
            .is_some_and(|q| q.availability(self.cells[i].kind) < 0.20)
    }
    pub fn road_closed(&self, i: usize) -> bool {
        self.incident_closed(i)
            || (!self.recovery.riots.is_empty()
                && around(i, self.n, 1, 1).any(|j| self.recovery.riots.contains(&j)))
    }
    pub(super) fn check_debris(&self, i: usize, k: Kind) -> Result<(), &'static str> {
        if k != Clear {
            for j in footprint(i, self.n, k.size()) {
                if self.recovery.craters.contains(&j) {
                    return Err("隕石坑需先剷除");
                }
                if self.recovery.ruins.contains(&j) {
                    return Err("焦土需先清理");
                }
                if self.recovery.repairs.contains_key(&j) {
                    return Err("此處正在搶修");
                }
            }
        }
        Ok(())
    }
    pub(super) fn cleanup_cost(&self, i: usize) -> Option<i32> {
        self.recovery
            .craters
            .contains(&i)
            .then_some(if self.sandbox { 0 } else { 120 })
    }
    pub(super) fn clear_crater(&mut self, i: usize) -> bool {
        self.recovery.craters.remove(&i)
    }
    pub(super) fn forget_damage(&mut self, i: usize) {
        let r = &mut self.recovery;
        r.fires.remove(&i);
        r.ruins.remove(&i);
        r.crime.remove(&i);
        r.crime_days.remove(&i);
        r.abandoned.remove(&i);
        r.riots.remove(&i);
        r.sick.remove(&i);
        r.repairs.remove(&i);
        self.incidents.remove(&i);
    }
    pub fn repair_status(&self, i: usize) -> Option<String> {
        if self.recovery.craters.contains(&i) {
            return Some("隕石坑，請用拆除工具剷平".into());
        }
        let i = self.anchor(i);
        let r = &self.recovery;
        if let Some(q) = r.repairs.get(&i) {
            let state = match q.stage {
                Stage::Detected => "已偵測",
                Stage::Isolating => "隔離中",
                Stage::Testing => "測試復運",
                _ if !q.authorized => "待批准",
                _ => match q.waiting {
                    1 => "待派工",
                    2 => "道路中斷",
                    3 => "缺材料",
                    4 => "預算不足",
                    _ => "搶修中",
                },
            };
            let [a, b, c, m] = q.requirements(self.cells[i].kind);
            let parts = if q.paid {
                format!("已支出 ${}", q.spent)
            } else {
                format!("料{a} 鋼{b} 油{c} ${m}")
            };
            return Some(format!("{state} {:.0}%｜{parts}", 100.0 * q.progress));
        }
        if r.ruins.contains(&i) {
            Some("焦土，清理後可重建".into())
        } else if r.fires.contains_key(&i) {
            Some("火災，等待消防車".into())
        } else if r.flood.contains(&i) {
            Some(
                if r.urban_flood.contains(&i) {
                    "都市積水"
                } else {
                    "河岸淹水"
                }
                .into(),
            )
        } else if r.sick.contains(&i) {
            Some("疫情，持續醫療照護".into())
        } else if let Some(days) = self.deaths.get(&i) {
            Some(format!("住宅喪事，剩餘 {} 天", 10 - days))
        } else if self.ailments.contains(&i) {
            Some("居民患病，等待救護車".into())
        } else if r.riots.contains(&i) {
            Some("暴亂，封鎖鄰近道路".into())
        } else if r.crime.contains(&i) {
            Some("案件待警方處理".into())
        } else if r.leaks.contains_key(&i) {
            Some("工業污染物洩漏".into())
        } else {
            None
        }
    }
    pub fn repair(&mut self, i: usize) -> bool {
        let root = self.anchor(i);
        let Some(q) = self.recovery.repairs.get_mut(&root) else {
            return false;
        };
        q.authorized = true;
        q.waiting = 0;
        true
    }
    pub fn repair_priority(&self, i: usize) -> Option<u8> {
        let root = self.anchor(i);
        self.recovery
            .repairs
            .get(&root)
            .map(|q| q.order_priority(self.cells[root].kind))
    }
    // T493 L103648-49: expediting a work order does not approve spending.
    pub fn prioritize_repair(&mut self, i: usize) -> bool {
        let root = self.anchor(i);
        let Some(q) = self.recovery.repairs.get_mut(&root) else {
            return false;
        };
        q.priority = Some(0);
        true
    }
    // Snapshot available backup units at activation, not on every grid read.
    fn backup_supply(&self, sector: Sector) -> f32 {
        let mut value = sector.spec().2;
        if sector == Sector::Power {
            let units = self
                .occupied()
                .filter(|&i| {
                    matches!(self.cells[i].kind.id(), "bess" | "microgrid")
                        && self.availability(i) > 0.2
                })
                .take(4)
                .count();
            value += (units as f32 * 0.08).min(0.28);
        } else if sector == Sector::Mobility {
            // L76574–77, L103216: all eight route slots are counted, even drafts.
            value += 8.0 * 0.025;
        }
        value
    }
    pub fn temporary(&mut self, i: usize) -> bool {
        let root = self.anchor(i);
        let Some(q) = self.recovery.repairs.get(&root) else {
            return false;
        };
        if q.temporary {
            return true;
        }
        let cost = i32::from(q.severity) * 40;
        let fuel = (i32::from(q.severity) * 3 + 3) / 4;
        if self.fuel < fuel || self.cash < cost {
            return false;
        }
        let supply = self.backup_supply(sector(self.cells[root].kind));
        let q = self.recovery.repairs.get_mut(&root).unwrap();
        self.fuel -= fuel;
        self.cash -= cost;
        q.spent = q.spent.saturating_add(cost);
        q.temporary = true;
        q.stage = Stage::Stable;
        q.temporary_supply = Some(supply);
        true
    }
    pub fn import_parts(&mut self, i: usize) -> bool {
        let root = self.anchor(i);
        let Some(q) = self.recovery.repairs.get_mut(&root) else {
            return false;
        };
        if q.paid {
            return true;
        }
        let [a, b, c, _] = q.requirements(self.cells[root].kind);
        let a = (f64::from(a) - self.market.supplies).max(0.);
        let b = (b - self.steel).max(0);
        let c = (c - self.fuel).max(0);
        if a == 0. && b == 0 && c == 0 {
            return true;
        }
        let cost = (a * 7. + f64::from(b * 11 + c * 9 + 80)).ceil() as i32;
        if self.market.trade_capacity <= 0 || self.cash < cost {
            return false;
        }
        self.cash -= cost;
        self.market.supplies += a;
        self.steel += b;
        self.fuel += c;
        q.spent = q.spent.saturating_add(cost);
        true
    }
    pub(super) fn damage(&mut self, i: usize, severity: u8) -> bool {
        let root = self.anchor(i);
        let k = self.cells[root].kind;
        if k.terrain()
            || k.zone().is_some()
            || k == Park
            || (!self.damaged(root) && self.recovery.repairs.len() >= 12)
        {
            return false;
        }
        let severity = severity.clamp(1, 4);
        let old = self.recovery.repairs.get(&root);
        let sequence = old.map(|q| q.sequence).unwrap_or_else(|| {
            self.recovery
                .repairs
                .values()
                .map(|q| q.sequence)
                .max()
                .unwrap_or(0)
                .saturating_add(1)
        });
        if old.is_some_and(|q| q.severity >= severity) {
            return false;
        }
        let q = Work {
            stage: Stage::Detected,
            severity,
            authorized: old.is_some_and(|q| q.authorized),
            // T493 L103633: a second hit restarts isolation, preserving the
            // original authorisation, priority, work performed and parts bill.
            priority: Some(
                old.map_or_else(|| sector(k).priority(severity), |q| q.order_priority(k)),
            ),
            sequence,
            temporary: old.is_some_and(|q| q.temporary),
            temporary_supply: old.filter(|q| q.temporary).map(|_| 0.),
            paid: old.is_some_and(|q| q.paid),
            started: old.map_or(self.day, |q| q.started),
            work_done: Some(old.map_or(0., |q| {
                q.work_done
                    .unwrap_or_else(|| f64::from(q.progress) * q.work(k))
            })),
            progress: 0.,
            spent: old.map_or(0, |q| q.spent),
            waiting: 0,
        };
        self.incidents.insert(root, (q.work(k) as u8 + 3).min(30));
        self.recovery.repairs.insert(root, q);
        true
    }

    // T445/T455: four-way frontage along every edge of a multi-tile lot.
    pub(super) fn frontage(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        footprint(i, self.n, self.cells[i].kind.size())
            .flat_map(|a| adjacent(a, self.n))
            .filter(|&j| self.cells[j].kind.is_road() && !self.incident_closed(j))
    }
    fn crew_roads(&self, bases: &[usize]) -> CrewRoads {
        let mut component = HashMap::new();
        let mut sources: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut largest = None;
        let mut count = 0;
        let mut queue = VecDeque::new();
        for start in self
            .occupied()
            .filter(|&j| self.cells[j].kind.is_road() && !self.incident_closed(j))
        {
            if component.contains_key(&start) {
                continue;
            }
            let before = component.len();
            component.insert(start, start);
            queue.push_back(start);
            while let Some(cur) = queue.pop_front() {
                for j in adjacent(cur, self.n) {
                    if self.cells[j].kind.is_road()
                        && !self.incident_closed(j)
                        && let std::collections::hash_map::Entry::Vacant(entry) = component.entry(j)
                    {
                        entry.insert(start);
                        queue.push_back(j);
                    }
                }
            }
            // L103100-101. Scanning in map order breaks component size ties.
            let size = component.len() - before;
            if size > count {
                count = size;
                largest = Some(start);
            }
        }
        for &base in bases {
            if let Some(&id) = component.get(&base) {
                sources.entry(id).or_default().push(base);
            }
        }
        if sources.is_empty()
            && let Some(first) = largest
        {
            sources.insert(first, vec![first]);
        }
        CrewRoads { component, sources }
    }

    #[cfg(test)]
    pub(super) fn repair_step(&mut self) {
        self.repair_for_day(self.day);
    }
    pub(super) fn repair_for_day(&mut self, day: u32) {
        if self.recovery.repairs.is_empty() || self.recovery.last_repair == Some(day) {
            return;
        }
        self.recovery.last_repair = Some(day);
        let mut half = 2usize;
        let mut portals = Vec::new();
        let mut bases = Vec::new();
        for i in self.occupied() {
            let extra = match self.cells[i].kind.id() {
                "disasterCenter" => 4,
                "gridControl" | "valveStation" | "utilityPortal" => 2,
                "civichall" | "civiccenter" => 1,
                _ => continue,
            };
            if self.availability(i) >= 0.2 {
                half += extra;
                if self.cells[i].kind.id() == "utilityPortal" {
                    portals.push(i);
                }
                bases.extend(self.frontage(i));
            }
        }
        let mut crews = (half / 2).min(8);
        let modifier = (1.0 + 0.05 * (crews - 1) as f64)
            * match self.weather_code() {
                2 => 0.72,
                1 => 0.88,
                _ => 1.0,
            };
        let mut paths = None;
        for i in self.repair_order() {
            let mut q = self.recovery.repairs[&i];
            let k = self.cells[i].kind;
            if day <= q.started {
                continue;
            }
            match q.stage {
                Stage::Detected => q.stage = Stage::Isolating,
                Stage::Isolating => q.stage = Stage::Stable,
                Stage::Testing => {
                    self.recovery.repairs.remove(&i);
                    self.incidents.remove(&i);
                    self.note(&format!(
                        "設施恢復服務，耗時 {} 天，支出 ${}",
                        day - q.started,
                        q.spent
                    ));
                    continue;
                }
                _ if !q.authorized => continue,
                _ if crews == 0 => q.waiting = 1,
                _ => {
                    let routes = paths.get_or_insert_with(|| self.crew_roads(&bases));
                    let access = routes.access(self, i).or_else(|| {
                        let utility =
                            matches!(sector(k), Sector::Power | Sector::Water | Sector::Sewer);
                        (utility
                            && portals.iter().any(|&j| {
                                (i % self.n).abs_diff(j % self.n)
                                    + (i / self.n).abs_diff(j / self.n)
                                    <= 10
                            }))
                        .then_some(0.34)
                    });
                    let [a, b, c, cost] = q.requirements(k);
                    if let Some(access) = access {
                        if !q.paid
                            && (self.steel < b
                                || self.fuel < c
                                || self.market.supplies < f64::from(a))
                        {
                            q.waiting = 3;
                        } else if !q.paid && self.cash < cost {
                            q.waiting = 4;
                        } else {
                            if !q.paid {
                                self.market.supplies -= f64::from(a);
                                self.steel -= b;
                                self.fuel -= c;
                                self.cash -= cost;
                                q.spent = q.spent.saturating_add(cost);
                                q.paid = true;
                            }
                            crews -= 1;
                            q.waiting = 0;

                            let step = access * modifier * if q.temporary { 0.90 } else { 1.0 };
                            let total = q.work(k);
                            let previous =
                                q.work_done.unwrap_or_else(|| f64::from(q.progress) * total);
                            let done = (previous + step).min(total);
                            q.work_done = Some(done);
                            q.progress = (done / total) as f32;
                            q.stage = if done >= total {
                                Stage::Testing
                            } else {
                                Stage::Repairing
                            };
                        }
                    } else {
                        q.waiting = 2;
                    }
                }
            }
            let eta = (((1. - f64::from(q.progress)) * q.work(k)).ceil() as u8 + 1).min(30);
            self.incidents.insert(i, eta);
            self.recovery.repairs.insert(i, q);
        }
    }

    /// Work orders, the most urgent first.
    fn repair_order(&self) -> Vec<usize> {
        let mut order: Vec<_> = self.recovery.repairs.keys().copied().collect();
        order.sort_by_key(|&i| {
            let q = self.recovery.repairs[&i];
            (
                q.order_priority(self.cells[i].kind),
                4 - q.severity,
                q.started,
                q.sequence,
            )
        });
        order
    }
    /// T493 (L103633–57). A mayor at work keeps what the town cannot do without
    /// going on backup supply. One with full authority also orders the repair
    /// and buys the parts that are missing. Returns what was ordered.
    pub(super) fn order_repairs(&mut self, alone: bool) -> Vec<Kind> {
        let mut ordered = Vec::new();
        for i in self.repair_order() {
            let (q, k) = (self.recovery.repairs[&i], self.cells[i].kind);
            let safe = q.stage == Stage::Stable;
            if safe && !q.temporary && q.order_priority(k) <= 1 {
                self.temporary(i);
            }
            if !alone {
                continue;
            }
            if !q.authorized && self.repair(i) {
                ordered.push(k);
            }
            // Nobody can bring parts to a place without a street.
            if safe && q.waiting != 2 {
                self.import_parts(i);
            }
        }
        ordered
    }

    /// Fire, police and ambulance stations as the mayor reads them (T455).
    pub(super) fn crews(&self) -> [CrewField; 3] {
        [
            &["fire", "fireStation2", "fireHQ"][..],
            &["police", "policeBox"][..],
            &["ambulance"][..],
        ]
        .map(|ids| {
            let mut field = CrewField::default();
            let mut sources = Vec::new();
            for i in self.occupied() {
                if !ids.contains(&self.cells[i].kind.id()) || self.availability(i) <= 0.15 {
                    continue;
                }
                let mut front: Vec<_> = self.frontage(i).collect();
                if front.is_empty() {
                    field.offline.push(i);
                    continue;
                }
                front.sort_unstable();
                front.dedup();
                field.online += 1;
                sources.extend(front.into_iter().map(|j| (i, j)));
            }
            field.reach = self.emergency_roads(&sources).into_keys().collect();
            field
        })
    }

    // Multi-source breadth-first search, L95229–51. Queue order is station
    // index, then frontage index, then N/E/S/W for equal-length alternatives.
    fn emergency_roads(&self, sources: &[(usize, usize)]) -> HashMap<usize, RoadStep> {
        let mut field = HashMap::new();
        let mut queue = VecDeque::new();
        for &(station, i) in sources {
            if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(i) {
                entry.insert(RoadStep {
                    station,
                    previous: None,
                    distance: 0,
                });
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            let station = field[&i].station;
            let distance = field[&i].distance + 1;
            let x = i % self.n;
            for j in [
                i.checked_sub(self.n),
                (x + 1 < self.n).then_some(i + 1),
                (i + self.n < self.cells.len()).then_some(i + self.n),
                (x > 0).then(|| i - 1),
            ]
            .into_iter()
            .flatten()
            {
                if self.open_street(j)
                    && let std::collections::hash_map::Entry::Vacant(e) = field.entry(j)
                {
                    e.insert(RoadStep {
                        station,
                        previous: Some(i),
                        distance,
                    });
                    queue.push_back(j);
                }
            }
        }
        field
    }

    fn open_street(&self, i: usize) -> bool {
        self.cells.get(i).is_some_and(|c| c.kind.is_road()) && !self.incident_closed(i)
    }

    fn arrival_road(&self, case: usize, field: &HashMap<usize, RoadStep>) -> Option<(u32, usize)> {
        self.frontage(case)
            .filter_map(|i| field.get(&i).map(|e| (e.distance, i)))
            .min()
    }

    fn response_path(field: &HashMap<usize, RoadStep>, end: usize) -> Vec<usize> {
        let mut path: Vec<_> = std::iter::successors(Some(end), |i| field[i].previous).collect();
        path.reverse();
        path
    }

    // L103387, L103408–15. T495 uses individual staffing. The Rust market
    // exposes a city-wide public fill rate, applied here to eligible positions.
    fn service_staff(&self, i: usize, s: Option<&Stats>) -> Option<(usize, f64, bool)> {
        let (service, positions, special) = depot(self.cells.get(i)?.kind)?;
        let avail = f64::from(self.availability(i));
        if avail <= 0.15 {
            return None;
        }
        let powered = s.is_none_or(|s| s.powered.contains(&i));
        let served = s.is_none_or(|s| s.served.get(i) == Some(&true));
        if special && (!powered || !served || self.tax_suspended(i)) {
            return None;
        }
        let fill = s
            .and_then(|s| s.market.public_staff_fill)
            .unwrap_or(1.)
            .clamp(0., 1.);
        let power = if powered { 1. } else { 0.30 };
        let water = if service == AMBULANCE && !served {
            0.55
        } else {
            1.
        };
        let workers = positions * avail * power * water * fill;
        let crew = if service == FIRE { 4. } else { 3. };
        if special && workers < crew {
            return None;
        }
        Some((service, workers / crew, special))
    }

    fn eligible_case(&self, service: usize, i: usize) -> bool {
        if i >= self.cells.len() || self.towers.contains_key(&i) || self.anchor(i) != i {
            return false;
        }
        let k = self.cells[i].kind;
        match service {
            FIRE => matches!(k, Home | Shop | Factory) && self.recovery.fires.contains_key(&i),
            POLICE_CAR => matches!(k, Home | Shop | Factory) && self.recovery.crime.contains(&i),
            _ => k == Home && self.ailments.contains(&i),
        }
    }

    fn launch_responses(&self, service: usize, s: Option<&Stats>, active: &mut Vec<Response>) {
        let busy = active.iter().filter(|q| q.service == service).count();
        let count = match service {
            FIRE => self.recovery.fires.len(),
            POLICE_CAR => self.recovery.crime.len(),
            _ => self.ailments.len(),
        };
        if busy >= count.min(FLEET[service]) {
            return;
        }
        let mut sources = Vec::new();
        let (mut online, mut crews) = (0usize, 0.);
        let mut legacy_gap = 0.;
        for i in self.occupied() {
            // L92875 and L103231–33: ordinary fire and police stations
            // count towards nominal payroll, but add no legacy positions.
            // Ambulance and upgraded fire stations add only 5/6 and 8/12.
            legacy_gap += match self.cells[i].kind.id() {
                "fire" => 8.,
                "police" => 10.,
                "policeBox" | "fireStation2" => 4.,
                "ambulance" => 1.,
                _ => 0.,
            };
            if let Some((ty, staff, _)) = self.service_staff(i, s)
                && ty == service
            {
                let mut front: Vec<_> = self.frontage(i).collect();
                if !front.is_empty() {
                    front.sort_unstable();
                    online += 1;
                    crews += staff;
                    sources.extend(front.into_iter().map(|j| (i, j)));
                }
            }
        }
        let mut cap = online.min(FLEET[service]);
        if let Some(stats) = s.filter(|q| q.market.public_staff_fill.is_some()) {
            // L103393. Estimate mapped public employment from the closing
            // job totals. The classic 20x20 rules have no public job census.
            if self.n != N && legacy_gap > 0. {
                let private = stats.market.active_positions.values().sum::<f64>();
                let public = (f64::from(stats.jobs) - private).max(0.);
                crews *= public / (public + legacy_gap);
            }
            cap = cap.min(((crews * 100.).round() / 100.) as usize);
        }
        if busy >= cap {
            return;
        }
        let cases: Vec<usize> = match service {
            FIRE => self.recovery.fires.keys().copied().collect(),
            POLICE_CAR => self.recovery.crime.iter().copied().collect(),
            _ => self.ailments.iter().copied().collect(),
        };
        let field = self.emergency_roads(&sources);
        let mut nearest: Vec<_> = cases
            .into_iter()
            .filter(|&i| {
                self.eligible_case(service, i)
                    && !active.iter().any(|q| q.service == service && q.case == i)
            })
            .filter_map(|i| self.arrival_road(i, &field).map(|(d, j)| (d, i, j)))
            .collect();
        nearest.sort_unstable();
        for (_, case, end) in nearest.into_iter().take(cap - busy) {
            let station = field[&end].station;
            active.push(Response {
                service,
                station,
                case,
                special: depot(self.cells[station].kind).is_some_and(|(_, _, special)| special),
                route: Self::response_path(&field, end),
                step: 0,
                fraction: 0.,
            });
        }
    }

    fn travel_response(&self, q: &mut Response, mut seconds: f64, s: Option<&Stats>) -> Journey {
        // A closure ahead triggers replanning from the car, never a jump
        // back to the station. Time spent on a closed segment is discarded.
        while q.step + 1 < q.route.len() {
            let here = q.route[q.step];
            if !self.open_street(here) {
                return Journey::Cancelled;
            }
            if !self.open_street(q.route[q.step + 1]) {
                let field = self.emergency_roads(&[(q.station, here)]);
                let Some((_, end)) = self.arrival_road(q.case, &field) else {
                    return Journey::Cancelled;
                };
                q.route = Self::response_path(&field, end);
                q.step = 0;
                q.fraction = 0.;
                continue;
            }
            let load = self.road_load.get(&here).copied().unwrap_or(0.);
            let factor = (2. - self.road_pressure(here, load)).clamp(0.3, 1.);
            let junction = s.map_or(1., |stats| {
                self.policy.junction_factor(self, stats, here, 2)
            });
            let speed = SERVICE_SPEED[q.service] * factor * junction;
            let duration = (1. - q.fraction) / speed;
            if seconds + 1e-9 < duration {
                q.fraction += seconds * speed;
                return Journey::Driving;
            }
            seconds = (seconds - duration).max(0.);
            q.step += 1;
            q.fraction = 0.;
        }
        Journey::Arrived
    }

    fn close_case(&mut self, service: usize, i: usize) {
        match service {
            FIRE => {
                self.recovery.fires.remove(&i);
                self.note("消防隊沿道路到場滅火");
            }
            POLICE_CAR => {
                self.recovery.crime.remove(&i);
                self.recovery.crime_days.remove(&i);
                self.note("警方沿道路到場處理案件");
            }
            _ => {
                self.clear_illness(i);
                self.note("救護車沿道路到場救治");
                return;
            }
        }
        self.sync_incident(i);
    }

    fn advance_responses(&mut self, seconds: f64, s: Option<&Stats>) {
        // L95273–83: the dispatcher still assigns vehicles while stopped.
        // A route with positive length cannot advance until time passes.
        let mut cars = std::mem::take(&mut self.recovery.cars);
        cars.retain(|q| {
            self.eligible_case(q.service, q.case)
                && (!q.special
                    || self
                        .service_staff(q.station, s)
                        .is_some_and(|(ty, _, special)| ty == q.service && special))
        });
        // While time passes they leave at fixed moments only, so that a few
        // long frames and many short ones end the day alike.
        let clock = self.recovery.rescue_clock;
        if seconds == 0. || clock <= moments(clock).0 {
            for service in [AMBULANCE, FIRE, POLICE_CAR] {
                self.launch_responses(service, s, &mut cars);
            }
            for q in &mut cars {
                q.fraction = (q.fraction * 1e9).round() / 1e9;
            }
        }
        cars.retain_mut(|q| match self.travel_response(q, seconds, s) {
            Journey::Driving => true,
            Journey::Cancelled => false,
            Journey::Arrived => {
                self.close_case(q.service, q.case);
                false
            }
        });
        self.recovery.cars = cars;
    }

    // L106223–29. The game passes a speed-adjusted position in the day.
    // Closing a day consumes only its remainder, including in headless runs.
    pub(crate) fn rescue_until(&mut self, elapsed: f32, s: &Stats) {
        let end = elapsed.clamp(0., SERVICE_DAY);
        while end >= self.recovery.rescue_clock {
            let from = self.recovery.rescue_clock;
            let to = moments(from).1.min(end);
            self.advance_responses(f64::from(to) - f64::from(from), Some(s));
            self.recovery.rescue_clock = to;
            if to == end {
                break;
            }
        }
    }
    pub(super) fn dispatch_with(&mut self, s: &Stats) {
        self.rescue_until(SERVICE_DAY, s);
        self.recovery.rescue_clock = 0.;
    }
    #[cfg(test)]
    pub(super) fn dispatch(&mut self) {
        self.advance_responses(f64::from(SERVICE_DAY - self.recovery.rescue_clock), None);
        self.recovery.rescue_clock = 0.;
    }

    pub(crate) fn rescue_vehicles(&self) -> impl Iterator<Item = (usize, usize, usize, f32)> + '_ {
        self.recovery.cars.iter().filter_map(|q| {
            let from = q.route[q.step];
            let to = *q.route.get(q.step + 1)?;
            (self.open_street(from)
                && self.open_street(to)
                && self.eligible_case(q.service, q.case))
            .then_some((q.service, from, to, q.fraction as f32))
        })
    }
    pub(super) fn sync_incident(&mut self, i: usize) {
        let r = &self.recovery;
        if r.repairs.contains_key(&i) {
            return;
        }
        if self.cells[i].kind.terrain() {
            self.incidents.remove(&i);
            return;
        }
        let d = if r.ruins.contains(&i) || r.flood.contains(&i) {
            1
        } else if let Some(&fire) = r.fires.get(&i) {
            5 - fire
        } else if r.riots.contains(&i) {
            self.hazard_days[5].max(1)
        } else if r.sick.contains(&i) {
            self.hazard_days[6].max(1)
        } else {
            0
        };
        if d > 0 {
            self.incidents.insert(i, d);
        } else {
            self.incidents.remove(&i);
        }
    }
}

#[cfg(test)]
mod response_tests {
    use super::*;

    fn town() -> Town {
        let mut t = Town::blank();
        t.cells.fill(Cell::flat(Grass));
        t.cash = 10000;
        t.fuel = 50;
        t.steel = 50;
        t.market.supplies = 50.;
        t.weather = 0;
        t
    }
    fn place(t: &mut Town, i: usize, id: &str) {
        let k = Project(catalog::find(id).unwrap());
        for (offset, j) in footprint(i, t.n, k.size()).enumerate() {
            t.cells[j] = Cell {
                kind: k,
                level: offset as u8,
            };
        }
    }
    fn next(t: &mut Town) {
        t.day += 1;
        t.repair_step();
    }

    #[test]
    fn ambulance_prioritizes_reachable_individual_illness_and_leaves_plague() {
        let mut t = town();
        let station = N * 5 + 5;
        place(&mut t, station, "ambulance");
        let front = station + N;
        for x in 0..=6 {
            t.cells[front + x] = Cell::flat(Road);
        }
        let near = station + 2;
        let far = station + 6;
        for i in [near, far] {
            t.cells[i] = Cell {
                kind: Home,
                level: 1,
            };
            t.ailments.insert(i);
        }
        t.recovery.sick.insert(near);
        t.sync_incident(near);
        t.dispatch();
        assert!(t.ailments.contains(&near));
        t.dispatch();
        assert!(!t.ailments.contains(&near));
        assert!(t.recovery.sick.contains(&near) && t.incidents.contains_key(&near));
        assert!(t.ailments.contains(&far));
        assert!(t.damage(front + 3, 4));
        t.dispatch();
        assert!(t.ailments.contains(&far));
        assert!(t.temporary(front + 3));
        assert_eq!(t.availability(front + 3), 0.5);
        for _ in 0..4 {
            t.dispatch();
        }
        assert!(t.ailments.is_empty());
    }

    #[test]
    fn crew_access_uses_largest_component_then_manhattan_distance() {
        let mut t = town();
        let a = 5 * N + 3;
        let b = a + 4;
        for j in [
            1,
            a,
            a + N,
            a + 2 * N,
            a + 2 * N + 1,
            a + 2 * N + 2,
            a + 2 * N + 3,
            a + 2 * N + 4,
            b + N,
            b,
        ] {
            t.cells[j] = Cell::flat(Road);
        }
        t.cells[b - N] = Cell::flat(Power);
        t.cells[1 + N] = Cell::flat(Tower);
        let roads = t.crew_roads(&[]);
        assert_eq!(roads.access(&t, 1 + N), None);
        assert_eq!(t.emergency_roads(&[(a, a)])[&b].distance, 8);
        let access = roads.access(&t, b - N).unwrap();
        assert!((access - (1.05 - 4. / (N as f64 * 1.6))).abs() < 1e-8);
        let from_island = t.crew_roads(&[1]);
        assert_eq!(from_island.access(&t, b - N), None);
        assert_eq!(from_island.access(&t, 1 + N), Some(1.));
    }

    #[test]
    fn manual_priority_persists_without_authorizing_or_charging_twice() {
        let mut t = town();
        let a = 5 * N + 3;
        let b = a + 3;
        t.cells[a + N..=b + N].fill(Cell::flat(Road));
        for i in [a, b] {
            t.cells[i] = Cell::flat(Power);
        }
        assert!(t.damage(a, 2) && t.damage(b, 1));
        assert!(t.repair(a));
        assert!(t.prioritize_repair(b));
        assert_eq!(t.repair_priority(b), Some(0));
        assert!(!t.recovery.repairs[&b].authorized);
        assert!(t.repair(b));
        next(&mut t);
        next(&mut t);
        t.recovery = serde_json::from_str(&serde_json::to_string(&t.recovery).unwrap()).unwrap();
        next(&mut t);
        assert_eq!(t.recovery.repairs[&a].waiting, 1);
        assert_eq!(t.cash, 10000 - 137);
        let before = t.recovery.repairs[&b].progress;
        assert!(before > 0.);
        t.repair_step();
        assert_eq!(t.recovery.repairs[&b].progress, before);
        assert!(t.damage(b, 4));
        assert!(t.valid_recovery());
        let spent = t.recovery.repairs[&b].spent;
        for _ in 0..3 {
            next(&mut t);
        }
        assert_eq!(t.recovery.repairs[&b].spent, spent);
        assert!(t.recovery.repairs[&b].progress > 0.);
    }

    #[test]
    fn a_mayor_orders_repairs_and_keeps_what_matters_running() {
        let mut t = town();
        let [plant, track] = [5 * N + 3, 5 * N + 6];
        t.cells[plant + N..=track + N].fill(Cell::flat(Road));
        t.cells[plant] = Cell::flat(Power);
        place(&mut t, track, "rail");
        t.cells[track] = Cell::flat(Road);
        assert!(t.damage(plant, 2) && t.damage(track, 2));
        let mut shared = t.clone();
        for _ in 0..3 {
            next(&mut shared);
            assert!(shared.order_repairs(false).is_empty());
        }
        // Only the plant is worth a backup. Nobody works without an order.
        let q = &shared.recovery.repairs;
        assert!(q[&plant].temporary && !q[&track].temporary);
        assert!(q.values().all(|q| !q.authorized && !q.paid));
        // With full authority the work is ordered at once, and once only.
        assert_eq!(t.order_repairs(true).len(), 2);
        assert!(t.order_repairs(true).is_empty());
        (t.steel, t.fuel, t.market.supplies) = (0, 5, 0.);
        t.market.trade_capacity = 1;
        for _ in 0..3 {
            next(&mut t);
            t.order_repairs(true);
        }
        let q = t.recovery.repairs[&plant];
        assert!(q.temporary && q.paid && q.progress > 0.);
        for _ in 0..40 {
            next(&mut t);
            t.order_repairs(true);
        }
        assert!(t.recovery.repairs.is_empty() && t.valid_recovery());
    }

    #[test]
    fn emergency_import_bills_fractional_shortfalls_and_backup_is_a_snapshot() {
        let mut t = town();
        let a = 3 * N + 5;
        t.cells[a] = Cell::flat(Power);
        place(&mut t, 8 * N + 5, "bess");
        t.market.trade_capacity = 1;
        t.market.supplies = 7.75;
        assert!(t.damage(a, 2));
        assert!(t.import_parts(a));
        assert_eq!((t.market.supplies, t.cash), (8., 9918));
        assert!(t.damage(a, 4));
        assert!(t.temporary(a));
        assert!((t.availability(a) - 0.42).abs() < 1e-5);
        assert!(t.damage(8 * N + 5, 4));
        assert!((t.availability(a) - 0.42).abs() < 1e-5);
    }

    #[test]
    fn utility_portal_allows_power_repairs_at_ten_tiles_only() {
        let mut t = town();
        let portal = 3 * N + 3;
        place(&mut t, portal, "utilityPortal");
        for i in [portal + 10, portal + 11] {
            t.cells[i] = Cell::flat(Power);
            assert!(t.damage(i, 2) && t.repair(i));
        }
        for _ in 0..3 {
            next(&mut t);
        }
        assert_eq!(t.recovery.repairs[&(portal + 11)].waiting, 2);
        assert!((t.recovery.repairs[&(portal + 10)].progress - 0.34 * 1.05 / 10.).abs() < 1e-5);
    }

    fn row_response(id: &str) -> (Town, usize, usize, usize) {
        let mut t = town();
        let station = 5 * N + 5;
        place(&mut t, station, id);
        let from = station + N;
        t.cells[from..=from + 7].fill(Cell::flat(Road));
        let case = station + 7;
        t.cells[case] = Cell {
            kind: Home,
            level: 1,
        };
        (t, station, from, case)
    }

    #[test]
    fn t455_response_moves_with_game_time_only_and_closes_on_arrival() {
        let (mut t, station, from, case) = row_response("fire");
        let mut s = t.stats();
        s.market.public_staff_fill = Some(1.);
        s.powered.insert(station);
        t.recovery.fires.insert(case, 1);
        t.sync_incident(case);
        t.rescue_until(0., &s);
        assert_eq!(t.rescue_vehicles().next(), Some((FIRE, from, from + 1, 0.)));
        t.rescue_until(0.25, &s);
        let car = t.rescue_vehicles().next().unwrap();
        assert_eq!((car.0, car.1, car.2), (FIRE, from, from + 1));
        assert!((car.3 - 0.65).abs() < 1e-5);
        t.rescue_until(0.25, &s);
        assert_eq!(t.rescue_vehicles().next(), Some(car));
        t.dispatch_with(&s);
        assert_eq!(t.rescue_vehicles().next().unwrap().1, from + 2);
        t.dispatch_with(&s);
        t.rescue_until(0.89, &s);
        assert!(t.recovery.fires.contains_key(&case));
        t.dispatch_with(&s);
        assert!(t.rescue_vehicles().next().is_none());
        assert!(!t.recovery.fires.contains_key(&case));
        assert!(!t.incidents.contains_key(&case));
    }

    #[test]
    fn t455_blocked_segment_replans_from_current_road_or_withdraws() {
        let (mut t, _, from, case) = row_response("police");
        t.recovery.crime.insert(case);
        t.advance_responses(0.5, None);
        let here = from + 1;
        assert_eq!(t.rescue_vehicles().next().unwrap().1, here);
        t.cells[here + 1] = Cell::flat(Grass);
        t.cells[here + N..=here + N + 2].fill(Cell::flat(Road));
        t.advance_responses(0.1, None);
        let q = t.rescue_vehicles().next().unwrap();
        assert_eq!((q.1, q.2), (here, here + N));
        assert!((q.3 - 0.24).abs() < 1e-5);
        t.cells[here + N] = Cell::flat(Grass);
        t.dispatch();
        assert_eq!(t.rescue_vehicles().count(), 0);
        assert!(t.recovery.crime.contains(&case));
    }

    #[test]
    fn t495_crew_threshold_jam_floor_and_cleared_cases() {
        let (mut t, station, from, case) = row_response("ambulance");
        t.ailments.insert(case);
        let mut s = t.stats();
        s.powered.insert(station);
        s.served[station] = true;
        s.market.public_staff_fill = Some(0.49);
        t.rescue_until(0.1, &s);
        assert_eq!(t.rescue_vehicles().count(), 0);
        s.market.public_staff_fill = Some(0.5);
        t.road_load.insert(from, 1_000.);
        t.rescue_until(0.6, &s);
        let q = t.rescue_vehicles().next().unwrap();
        assert_eq!((q.0, q.1, q.2), (AMBULANCE, from, from + 1));
        assert!((q.3 - 0.33).abs() < 1e-5);
        t.clear_illness(case);
        t.dispatch_with(&s);
        assert!(t.recovery.cars.is_empty());
    }

    #[test]
    fn t455_ties_prefer_lower_case_then_lower_frontage_and_skip_non_rcis() {
        let (mut t, station, from, case) = row_response("police");
        let lower = station + 3;
        let upper = from + N + 3;
        for i in [upper, lower] {
            t.cells[i] = Cell {
                kind: Shop,
                level: 2,
            };
        }
        t.recovery.crime.extend([station, upper, lower, case]);
        t.advance_responses(0.1, None);
        assert_eq!(t.recovery.cars.len(), 1);
        assert_eq!(t.recovery.cars[0].case, lower);
        assert_eq!(
            t.recovery.cars[0].route,
            vec![from, from + 1, from + 2, from + 3]
        );
        t.cells[lower - 1] = Cell::flat(Road);
        let field = t.emergency_roads(&[(station, lower - 1), (station, from + 3)]);
        assert_eq!(t.arrival_road(lower, &field), Some((0, lower - 1)));
    }

    #[test]
    fn t455_shared_frontage_arrives_without_teleporting_across_an_island() {
        let (mut t, _, from, case) = row_response("fire");
        let neighbor = from + N;
        t.cells[neighbor] = Cell {
            kind: Factory,
            level: 1,
        };
        t.cells[from + 3] = Cell::flat(Grass);
        t.recovery.fires.extend([(neighbor, 1), (case, 1)]);
        t.advance_responses(0.01, None);
        assert!(!t.recovery.fires.contains_key(&neighbor));
        assert!(t.recovery.cars.is_empty());
        t.dispatch();
        assert!(t.recovery.fires.contains_key(&case));
        assert!(t.recovery.cars.is_empty());
        t.cells[from + 3] = Cell::flat(Road);
        t.dispatch();
        assert_eq!(t.recovery.cars.len(), 1);
        // The case is durable. Runtime paths are regenerated on demand.
        let saved = serde_json::to_string(&t.recovery).unwrap();
        let restored: Recovery = serde_json::from_str(&saved).unwrap();
        assert!(restored.fires.contains_key(&case));
        assert!(restored.cars.is_empty());
    }

    #[test]
    fn t014_complex_dispatch_needs_power_water_and_a_full_crew() {
        let mut t = town();
        let station = 5 * N + 5;
        place(&mut t, station, "fireApplianceGarage014");
        let start = station + N * 2;
        for x in 0..=6 {
            t.cells[start + x] = Cell::flat(Road);
        }
        let target = start + 6 - N;
        t.cells[target] = Cell {
            kind: Home,
            level: 1,
        };
        t.recovery.fires.insert(target, 1);
        let mut s = t.stats();
        s.market.public_staff_fill = Some(1.);
        s.powered.insert(station);
        s.served[station] = false;
        t.rescue_until(0.1, &s);
        assert!(t.recovery.cars.is_empty());
        s.served[station] = true;
        s.market.public_staff_fill = Some(0.49);
        t.rescue_until(0.2, &s);
        assert!(t.recovery.cars.is_empty());
        s.market.public_staff_fill = Some(0.5);
        t.rescue_until(0.3, &s);
        assert_eq!(t.recovery.cars.len(), 1);
        assert_eq!(t.recovery.cars[0].route[0], start + 1);
        s.powered.remove(&station);
        t.rescue_until(0.4, &s);
        assert!(t.recovery.cars.is_empty());
        assert!(t.recovery.fires.contains_key(&target));
    }

    // Measured by qa/rescue-probe.mjs on T793 using the native GV.advanceN
    // and GV.svcTrucks hooks. Positions are in hundredths of a road tile.
    #[test]
    fn t455_reference_fleet_pause_speed_change_and_arrivals() {
        for (service, id, case, quarter, half, day, arrival) in [
            (FIRE, "fire", 2765, 65, 130, 234, 31),
            (POLICE_CAR, "police", 2765, 60, 120, 216, 34),
            (AMBULANCE, "ambulance", 2624, 55, 0, 0, 10),
        ] {
            let mut t = Town::generate(72, 777, 3);
            t.cells.fill(Cell::flat(Grass));
            let from = 37 * 72 + 33;
            let station = from - 72;
            t.cells[from - 9..=from + 14].fill(Cell::flat(Road));
            place(&mut t, station, id);
            t.cells[case] = Cell {
                kind: Home,
                level: 1,
            };
            t.rebuild_sites();
            let mut s = t.stats();
            s.market.public_staff_fill = Some(1.);
            s.powered.insert(station);
            s.served[station] = true;
            match service {
                FIRE => {
                    t.recovery.fires.insert(case, 1);
                }
                POLICE_CAR => {
                    t.recovery.crime.insert(case);
                }
                _ => {
                    t.ailments.insert(case);
                }
            }
            if service != AMBULANCE {
                s.jobs = 0;
                t.rescue_until(0., &s);
                assert!(t.recovery.cars.is_empty());
            }
            // The three schools contribute 24 eligible posts.
            s.jobs = if service == AMBULANCE { 29 } else { 24 };
            let position = |t: &Town| {
                t.rescue_vehicles().next().map(|(ty, a, b, f)| {
                    assert_eq!(ty, service);
                    assert_eq!(b + 1, a);
                    (from - a) * 100 + (f * 100.).round() as usize
                })
            };
            t.rescue_until(0., &s);
            assert_eq!(position(&t), Some(0));
            for frame in 1..=5 {
                t.rescue_until(frame as f32 * 0.05, &s);
            }
            assert_eq!(position(&t), Some(quarter));
            for _ in 0..9 {
                t.rescue_until(0.25, &s);
                assert_eq!(position(&t), Some(quarter));
            }
            // One 50 ms frame at 5x advances by a quarter of a game second.
            t.rescue_until(0.50, &s);
            if arrival > 10 {
                assert_eq!(position(&t), Some(half));
                for frame in 11..=arrival {
                    assert!(t.eligible_case(service, case));
                    if frame == 18 {
                        t.dispatch_with(&s);
                        assert_eq!(position(&t), Some(day));
                    } else {
                        t.rescue_until((frame % 18) as f32 * 0.05, &s);
                    }
                }
            }
            assert!(position(&t).is_none());
            assert!(!t.eligible_case(service, case));
        }
    }
}
