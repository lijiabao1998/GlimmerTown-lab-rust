//! D11. The incident register and work orders survive saving. Emergency
//! vehicles use shortest open-road paths, advanced at the daily simulation step.
use super::*;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recovery {
    pub fires: BTreeMap<usize, u8>,
    pub leaks: BTreeMap<usize, u8>,
    pub ruins: BTreeSet<usize>,
    pub craters: BTreeSet<usize>,
    pub flood: BTreeSet<usize>,
    pub crime: BTreeSet<usize>,
    pub riots: BTreeSet<usize>,
    // Legacy JSON calls this "sick". These are T137 plague cases (event 6),
    // not the separate T38 individual illness/death flags.
    pub sick: BTreeSet<usize>,
    pub tornado: Option<(usize, i8, i8)>,
    pub rain: u8,
    pub claims: u32,
    pub repairs: BTreeMap<usize, Work>,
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
        | "bess" | "pumpedStorage" => S::Power,
        "utilityPortal" | "valveStation" | "boosterStation" | "serviceReservoir"
        | "reclaimedWater" => S::Water,
        "tradepost" | "warehouse" | "fuelDepot" | "port" | "containerPort" | "bulkTerminal"
        | "intermodalHub" | "containerLogistics" | "distributionCenter" => S::Logistics,
        _ if k.is_road() => S::Mobility,
        _ if k == Power => S::Power,
        _ if k == Tower => S::Water,
        _ => match k.entry().map(|e| e.class) {
            Some(Class::Power) => S::Power,
            Some(Class::Water) => S::Water,
            Some(Class::Waste) => S::Sanitation,
            Some(Class::Transit) => S::Mobility,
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
    fn requirements(self, k: Kind) -> [i32; 4] {
        let factor =
            [0, 65, 100, 165, 260][self.severity as usize] * (100 + 12 * (k.size() as i32 - 1));
        sector(k).spec().0.map(|v| (v * factor + 9999) / 10000)
    }
    fn work(self, k: Kind) -> f32 {
        let units = sector(k).spec().1
            * 55
            * (1 + i32::from(self.severity))
            * (100 + 18 * (k.size() as i32 - 1));
        ((units + 9999) / 10000) as f32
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
            physical.max(sector(k).spec().2)
        } else {
            physical
        }
    }
}

impl Town {
    pub(super) fn valid_recovery(&self) -> bool {
        let r = &self.recovery;
        let valid = |&i: &usize| i < self.cells.len();
        let zone = |&i: &usize| valid(&i) && matches!(self.cells[i].kind, Home | Shop | Factory);
        r.repairs.len() <= 12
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
                    && (q.paid == matches!(q.stage, Stage::Repairing | Stage::Testing))
            })
            && r.tornado.is_none_or(|(i, dx, dy)| {
                valid(&i) && (-1..=1).contains(&dx) && (-1..=1).contains(&dy) && (dx, dy) != (0, 0)
            })
            && r.ruins
                .iter()
                .all(|i| zone(i) && self.incidents.contains_key(i))
            && r.craters.iter().all(valid)
            && r.flood.iter().all(valid)
            && r.crime.iter().all(zone)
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
            || self.recovery.sick.contains(&i)
            || self.ailments.contains(&i)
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
            Some("河岸淹水".into())
        } else if r.sick.contains(&i) {
            Some("疫情，等待救護車".into())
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
        true
    }
    pub fn temporary(&mut self, i: usize) -> bool {
        let root = self.anchor(i);
        let Some(q) = self.recovery.repairs.get_mut(&root) else {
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
        self.fuel -= fuel;
        self.cash -= cost;
        q.spent = q.spent.saturating_add(cost);
        q.temporary = true;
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
        let a = (f64::from(a) - self.market.supplies).max(0.).ceil() as i32;
        let b = (b - self.steel).max(0);
        let c = (c - self.fuel).max(0);
        let units = a + b + c;
        if units == 0 {
            return true;
        }
        let cost = a * 7 + b * 11 + c * 9 + 80;
        if self.market.trade_capacity <= 0 || self.cash < cost {
            return false;
        }
        self.cash -= cost;
        self.market.reserved = self.market.reserved.saturating_add(units).min(100_000_000);
        self.market.supplies += f64::from(a);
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
        let old = self.recovery.repairs.get(&root);
        if old.is_some_and(|q| q.severity >= severity) {
            return false;
        }
        let q = Work {
            stage: Stage::Detected,
            severity,
            authorized: old.is_some_and(|q| q.authorized),
            temporary: false,
            paid: false,
            started: self.day,
            progress: 0.,
            spent: old.map_or(0, |q| q.spent),
            waiting: 0,
        };
        self.incidents.insert(root, (q.work(k) as u8 + 3).min(30));
        self.recovery.repairs.insert(root, q);
        true
    }

    // T445/T455: four-way frontage along every edge of a multi-tile lot.
    fn frontage(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        footprint(i, self.n, self.cells[i].kind.size())
            .flat_map(|a| adjacent(a, self.n))
            .filter(|&j| self.cells[j].kind.is_road() && !self.incident_closed(j))
    }
    fn travel(&self, bases: Vec<usize>) -> HashMap<usize, u32> {
        let mut distances = HashMap::new();
        let mut queue = VecDeque::from(bases);
        for &i in &queue {
            distances.insert(i, 0);
        }
        while let Some(a) = queue.pop_front() {
            let next = distances[&a] + 1;
            for j in adjacent(a, self.n) {
                if self.cells[j].kind.is_road()
                    && !self.incident_closed(j)
                    && let std::collections::hash_map::Entry::Vacant(entry) = distances.entry(j)
                {
                    entry.insert(next);
                    queue.push_back(j);
                }
            }
        }
        distances
    }

    pub(super) fn repair_step(&mut self) {
        if self.recovery.repairs.is_empty() {
            return;
        }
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
        if bases.is_empty()
            && let Some(i) = self
                .occupied()
                .find(|&i| self.cells[i].kind.is_road() && !self.incident_closed(i))
        {
            bases.push(i);
        }
        let mut crews = (half / 2).min(8);
        let modifier = (1.0 + 0.05 * (crews - 1) as f32)
            * match self.weather {
                2 => 0.72,
                1 => 0.88,
                _ => 1.0,
            };
        let mut paths = None;
        let mut order: Vec<_> = self.recovery.repairs.keys().copied().collect();
        order.sort_by_key(|&i| {
            let q = self.recovery.repairs[&i];
            (
                sector(self.cells[i].kind).priority(q.severity),
                4 - q.severity,
                q.started,
            )
        });
        for i in order {
            let mut q = self.recovery.repairs[&i];
            let k = self.cells[i].kind;
            if self.day <= q.started {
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
                        self.day - q.started,
                        q.spent
                    ));
                    continue;
                }
                _ if !q.authorized => continue,
                _ if crews == 0 => q.waiting = 1,
                _ => {
                    let paths = paths.get_or_insert_with(|| self.travel(bases.clone()));
                    let access = self
                        .frontage(i)
                        .filter_map(|j| paths.get(&j))
                        .min()
                        .map(|&d| {
                            (1.05 - d as f32 / (self.n as f32 * 1.6).max(24.)).clamp(0.42, 1.)
                        })
                        .or_else(|| {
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
                            q.progress = (q.progress + step / q.work(k)).min(1.);
                            q.stage = if q.progress >= 1. {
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
            let eta = (((1. - q.progress) * q.work(k)).ceil() as u8 + 1).min(30);
            self.incidents.insert(i, eta);
            self.recovery.repairs.insert(i, q);
        }
    }

    // One dispatch per reachable station per day, subject to the starting
    // fleet limits. Recompute paths after any closure or demolition.
    pub(super) fn dispatch(&mut self) {
        for unit in 0..3 {
            let r = &self.recovery;
            let cases: Vec<_> = match unit {
                0 => r.fires.keys().copied().collect(),
                1 => r.crime.iter().copied().collect(),
                _ => r.sick.iter().copied().collect(),
            };
            if cases.is_empty() {
                continue;
            }
            let mut bases = Vec::new();
            let mut stations = 0;
            for i in self.occupied() {
                let ty = match self.cells[i].kind.id() {
                    "fire"
                    | "fireHQ"
                    | "fireStation2"
                    | "edwardianFireStation"
                    | "fireApplianceGarage014"
                    | "centralBrigadeHQ014" => 0,
                    "police" | "policeBox" | "boroughPolice" => 1,
                    "ambulance" => 2,
                    _ => continue,
                };
                if ty == unit && self.availability(i) > 0.15 {
                    let old = bases.len();
                    bases.extend(self.frontage(i));
                    if bases.len() > old {
                        stations += 1;
                    }
                }
            }
            if bases.is_empty() {
                continue;
            }
            let paths = self.travel(bases);
            let mut reachable: Vec<_> = cases
                .into_iter()
                .filter_map(|i| {
                    self.frontage(i)
                        .filter_map(|j| paths.get(&j))
                        .min()
                        .map(|&d| (d, i))
                })
                .collect();
            reachable.sort_unstable();
            for (_, i) in reachable.into_iter().take(stations.min([3, 2, 2][unit])) {
                match unit {
                    0 => {
                        self.recovery.fires.remove(&i);
                        self.note("消防隊沿道路到場滅火");
                    }
                    1 => {
                        self.recovery.crime.remove(&i);
                        self.note("警方沿道路到場處理案件");
                    }
                    _ => {
                        self.recovery.sick.remove(&i);
                        self.note("救護車沿道路到場救治");
                    }
                }
                self.sync_incident(i);
            }
        }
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
