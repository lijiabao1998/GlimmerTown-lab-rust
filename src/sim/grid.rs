//! Separate distribution graphs. Each generator feeds one component, so a
//! generator sitting between two disconnected roads cannot duplicate power.
use super::*;

#[derive(Default)]
struct Grid {
    lines: HashSet<usize>,
    group: HashMap<usize, usize>,
    available: Vec<i64>,
    live: HashSet<usize>,
    feeds: VecDeque<(usize, u8)>,
    relays: HashSet<usize>,
}
impl Grid {
    fn connect(&mut self, n: usize, source: usize, amount: i32) -> usize {
        let group = *self.group.entry(source).or_insert(self.available.len());
        if group == self.available.len() {
            self.available.push(0);
            let mut open = VecDeque::from([source]);
            while let Some(i) = open.pop_front() {
                for j in adjacent(i, n) {
                    if self.lines.contains(&j) && !self.group.contains_key(&j) {
                        self.group.insert(j, group);
                        open.push_back(j);
                    }
                }
            }
        }
        self.available[group] += i64::from(amount);
        if self.live.insert(source) {
            self.feeds.push_back((source, 0));
        }
        group
    }

    fn propagate(&mut self, n: usize) {
        // A relay extends an energized district. With no upstream supply
        // it must never become an independent source.
        let mut distance = HashMap::new();
        while let Some((i, hops)) = self.feeds.pop_front() {
            let d = if self.relays.contains(&i) { 0 } else { hops };
            let old = distance.entry(i).or_insert(91);
            if *old <= d {
                continue;
            }
            *old = d;
            self.live.insert(i);
            if d == 90 {
                continue;
            }
            for j in adjacent(i, n) {
                if self.lines.contains(&j) && distance.get(&j).is_none_or(|&a| a > d + 1) {
                    self.feeds.push_back((j, d + 1));
                }
            }
        }
    }

    fn candidate(
        &self,
        i: usize,
        n: usize,
        size: usize,
        j: usize,
        need: i32,
    ) -> Option<(usize, usize)> {
        let g = self.capacity(j, need)?;
        let distance = |u: usize, v: usize| u.abs_diff(u.clamp(v, v + size - 1));
        Some((distance(j % n, i % n).max(distance(j / n, i / n)), g))
    }
    fn capacity(&self, i: usize, need: i32) -> Option<usize> {
        if !self.live.contains(&i) {
            return None;
        }
        let group = self.group[&i];
        (self.available[group] >= i64::from(need)).then_some(group)
    }
}

/// The evening dispatch as the mayor reads it (T450, T471), in plant units.
#[derive(Default)]
pub(super) struct Feeders {
    group: HashMap<usize, usize>,
    live: HashSet<usize>,
    /// Rated output of the plants beside its lines, and allocated load of
    /// each separate grid.
    pub rated: Vec<i32>,
    pub used: Vec<f64>,
    pub demand: f64,
    pub available: f64,
    pub unserved: f64,
    pub unserved_by_day: f64,
    pub reserve: f64,
    pub curtailed: f64,
    /// Load without any live line nearby, and load that a full grid refused.
    pub no_grid: f64,
    pub no_capacity: f64,
    /// What each separate grid lacks, and what it could still deliver.
    pub short: Vec<f64>,
    pub spare: Vec<f64>,
    /// Evening output of the largest plant, and the part of the evening load
    /// that sun, wind, water, ground heat and biomass can carry.
    pub largest: f64,
    pub renewable: f64,
    /// The least share of the vital load that a grid still carries when its
    /// largest plant stops.
    pub backup: f64,
    pub online: usize,
    pub offline: Vec<usize>,
    /// What the gas turbines burn for over the whole day.
    pub gas: f64,
    /// Charge of each battery when the night ends.
    pub charge: BTreeMap<usize, f64>,
}
impl Feeders {
    pub fn lit(&self, i: usize) -> bool {
        self.live.contains(&i)
    }
    /// The separate grids around a one-cell site, nearest first.
    pub fn near(&self, i: usize, n: usize, r: usize) -> Vec<usize> {
        let mut found: Vec<(usize, usize)> = Vec::new();
        for j in around(i, n, 1, r) {
            if !self.live.contains(&j) {
                continue;
            }
            let Some(&g) = self.group.get(&j) else {
                continue;
            };
            let d = (i % n).abs_diff(j % n).max((i / n).abs_diff(j / n));
            match found.iter_mut().find(|q| q.1 == g) {
                Some(q) => q.0 = q.0.min(d),
                None => found.push((d, g)),
            }
        }
        found.sort_unstable();
        found.into_iter().map(|q| q.1).collect()
    }
    pub fn grid_of(&self, i: usize) -> Option<usize> {
        self.group
            .get(&i)
            .copied()
            .filter(|_| self.live.contains(&i))
    }
}

/// Water and sewage mains (T449, T451), one unit for each building.
#[derive(Default)]
pub(super) struct Mains {
    pub sources: usize,
    pub offline: Vec<usize>,
    pub capacity: f64,
    pub used: f64,
    pub missed: f64,
}

pub(super) struct Supply {
    pub feeders: Feeders,
    pub mains: Mains,
    pub sewers: Mains,
    pub served: Vec<bool>,
    pub powered: HashSet<usize>,
    pub sewer: HashSet<usize>,
    /// Buildings with running water whose sewage no plant takes.
    pub untreated: usize,
    pub power: i32,
    pub operating_cents: i64,
    pub night_coverage: f64,
    pub power_service: f64,
    pub reserve_margin: f64,
    pub water: i32,
    pub roads: i32,
    pub transport: i32,
}

// T471 (90304–22). Base loads are in plant units. A building's priority
// is independent of its draw. Subdivision indices are never separate loads.
fn priority(k: Kind) -> usize {
    match k {
        Tower => 0,
        Home => 1,
        Shop | Park => 2,
        Factory | Office => 3,
        _ => match k.id() {
            "hospital" | "clinic" | "cottageSurgery" | "sewage" | "ambulance" | "recycling"
            | "megahosp" | "fireHQ" | "desalination" | "pumpStation" | "disasterCenter"
            | "grandMedical" | "gridControl" | "microgrid" | "riverIntake" | "groundwater"
            | "waterTreatment" | "serviceReservoir" | "boosterStation" | "advancedSewage"
            | "sewerLift" | "reclaimedWater" => 0,
            "fire"
            | "police"
            | "policeBox"
            | "school"
            | "library"
            | "post"
            | "station"
            | "airport"
            | "tramStation"
            | "university"
            | "grandlib"
            | "civichall"
            | "court"
            | "institute"
            | "grandStation"
            | "highschool"
            | "unicampus"
            | "civiccenter"
            | "hsrStation"
            | "edwardianLibrary"
            | "edwardianFireStation"
            | "boroughPolice" => 1,
            "parking" | "museum" | "theater" | "aquarium" | "zoo" | "amuse" | "cinema"
            | "convention" | "botanical" | "grandMall" | "faithCenter" | "hotel" | "resort"
            | "market" | "tvtower" | "marina" | "tradepost" | "pool" | "waterpark" | "skyrest"
            | "centralpark" | "grandPark" | "cultureComplex" | "adminCampus" | "foxFinchPub" => 2,
            _ => match k.entry().map(|e| e.class) {
                Some(Class::Housing) => 1,
                Some(Class::Commerce) => 2,
                _ => 3,
            },
        },
    }
}
/// Load before the time of day is applied (T475 ranks dark buildings by it).
pub(super) fn base_load(c: Cell, size: usize) -> f32 {
    let level = usize::from(c.level.clamp(1, 3)) - 1;
    match c.kind {
        Home if size == 1 => [1., 1.55, 2.25][level],
        Shop if size == 1 => [1.25, 2.15, 3.70][level],
        Home if size == 3 => 12.,
        Shop if size == 3 => 14.,
        Factory => [1.6, 3.1, 5.2][level],
        Tower => 1.6,
        Park => 0.2,
        k => match k.id() {
            "bess" | "pumpedStorage" | "hvSubstation" => 0.,
            "fire" | "police" | "parking" | "serviceReservoir" => 1.2,
            "school" | "wstation" => 1.5,
            "dump" | "library" => 1.,
            "stad" | "hospital" | "sewage" | "aquarium" | "institute" | "fireHQ" | "market"
            | "tradepost" | "brewery" | "centralpark" | "disasterCenter" | "gridControl"
            | "boosterStation" | "sewerLift" => 4.,
            "clinic" => 1.6,
            "post" | "policeBox" | "detentionBasin" => 0.8,
            "station" | "britishTerrace" | "socialHousing" => 2.4,
            "foxFinchPub" => 2.15,
            "port" | "prison" | "museum" | "theater" | "grandlib" | "civichall" | "botanical"
            | "greenhouse" | "marina" | "skyrest" | "grandPark" | "riverIntake" | "grainSilo"
            | "edwardianLibrary" => 3.,
            "airport" | "megaproject" | "civiccenter" | "fuelDepot" => 8.,
            "tramStation" | "fireStation2" => 1.8,
            "ambulance" => 1.4,
            "recycling" | "cinema" | "faithCenter" | "observatory" | "tvtower" | "pool"
            | "disasterRadar" | "groundwater" => 2.,
            "university" | "zoo" | "warehouse" | "highschool" | "pumpStation" | "steelYard" => 5.,
            "amuse" | "convention" | "hotel" | "waterpark" | "freight" | "upcycle" | "kitchen"
            | "coldStorage" => 6.,
            "court" => 2.5,
            "megahosp" | "resort" | "techpark" | "shipyard" | "desalination" | "waterTreatment" => {
                10.
            }
            "grandStation" | "sportsComplex" | "foodPlant" | "fertplant" | "distributionCenter" => {
                7.
            }
            "grandMall" | "hsrStation" | "reclaimedWater" | "bulkTerminal" => 12.,
            "unicampus" | "datacenter" | "cultureComplex" | "advancedSewage" => 14.,
            "megaport" | "grandMedical" | "containerPort" => 18.,
            "refinery" | "containerLogistics" | "gasDepot" => 9.,
            "steelMill" => 13.,
            "adminCampus" => 16.,
            "researchCampus" => 20.,
            "intermodalHub" => 11.,
            "constructedWetland" => 0.5,
            _ => size as f32 * 0.8,
        },
    }
}
// T471 L90314–22 and T487 L74100–08. Day, evening peak, night.
fn load_profile(c: Cell, size: usize, period: usize) -> f32 {
    let value = |d: f32, e: f32, n: f32| [d, e, n][period];
    let k = c.kind;
    let base = base_load(c, size);
    match k {
        Home | Shop if size > 1 => {
            return base
                * value(1.02, 0.88, 0.52)
                * if k == Shop { value(1., 1.02, 1.05) } else { 1. };
        }
        Home => return base * value(0.68, 1.36, 0.88),
        Shop => return base * value(1.28, 0.84, 0.34) * value(1., 1.02, 1.05),
        Factory => return base * value(1.02, 1., 0.82) * value(1., 1.03, 1.10),
        Tower => return base * value(1., 1., 0.92),
        Park => return base * value(1.02, 0.88, 0.52 * 0.78),
        Office => return base * value(1.02, 0.88, 0.52),
        _ => {}
    }
    let id = k.id();
    // T487 (74100–09): evening activity is applied after the time profile.
    let profile = match id {
        "foodPlant" | "warehouse" | "freight" | "datacenter" | "fertplant" | "refinery"
        | "steelMill" | "shipyard" | "containerLogistics" | "intermodalHub"
        | "distributionCenter" | "coldStorage" | "grainSilo" | "fuelDepot" | "gasDepot"
        | "steelYard" | "bulkTerminal" | "containerPort" => value(1.02, 1., 0.82),
        "station" | "airport" | "tramStation" | "grandStation" | "megaport" | "hsrStation" => {
            value(1.16, 1.28, 0.48)
        }
        "hospital" | "clinic" | "sewage" | "ambulance" | "recycling" | "megahosp"
        | "desalination" | "pumpStation" | "disasterCenter" | "grandMedical" | "riverIntake"
        | "groundwater" | "waterTreatment" | "serviceReservoir" | "boosterStation"
        | "advancedSewage" | "sewerLift" | "reclaimedWater" | "detentionBasin"
        | "constructedWetland" => value(1., 1., 0.92),
        _ if k.entry().is_some_and(|e| e.class == Class::Housing) => value(0.68, 1.36, 0.88),
        "foxFinchPub" => value(1.28, 0.84, 0.34),
        _ => value(1.02, 0.88, 0.52),
    };
    let mut v = base * profile;
    if matches!(
        id,
        "grandMall" | "bank" | "tradepost" | "skyrest" | "freight" | "datacenter" | "foxFinchPub"
    ) {
        v *= value(1., 1.02, 1.05);
    }
    if matches!(
        id,
        "stad"
            | "museum"
            | "theater"
            | "aquarium"
            | "zoo"
            | "amuse"
            | "cinema"
            | "convention"
            | "sportsComplex"
            | "grandMall"
            | "faithCenter"
            | "ferriswheel"
            | "guesthouse"
            | "hotel"
            | "resort"
            | "market"
            | "marina"
            | "icerink"
            | "skatepark"
            | "pool"
            | "hostel"
            | "chapel"
            | "waterpark"
            | "skyrest"
            | "cultureComplex"
    ) {
        v *= value(1., 1.07, 1.08);
    }
    if matches!(
        id,
        "oilwell"
            | "mine"
            | "foodPlant"
            | "warehouse"
            | "brewery"
            | "fertplant"
            | "refinery"
            | "steelMill"
            | "shipyard"
            | "containerLogistics"
            | "intermodalHub"
            | "distributionCenter"
            | "coldStorage"
            | "grainSilo"
            | "fuelDepot"
            | "gasDepot"
            | "steelYard"
            | "bulkTerminal"
            | "containerPort"
    ) {
        v *= value(1., 1.03, 1.10);
    }
    if matches!(
        id,
        "fire"
            | "police"
            | "fireStation2"
            | "prison"
            | "civichall"
            | "court"
            | "policeBox"
            | "fireHQ"
            | "firewatch"
            | "civiccenter"
            | "post"
            | "hospital"
            | "clinic"
            | "ambulance"
            | "megahosp"
            | "vetclinic"
            | "crematorium"
            | "cemetery"
            | "bigCemetery"
            | "station"
            | "port"
            | "airport"
            | "parking"
            | "tramStation"
            | "grandStation"
            | "megaport"
            | "disasterCenter"
            | "disasterRadar"
            | "grandMedical"
            | "adminCampus"
            | "hsrStation"
            | "utilityPortal"
            | "intermodalHub"
            | "bulkTerminal"
            | "containerPort"
    ) {
        v *= value(1., 1.04, 1.08);
    }
    if period == 2
        && let Some(entry) = k.entry()
    {
        v *= match entry.class {
            Class::Education => 0.84,
            Class::Park => 0.78,
            _ => 1.,
        };
    }
    // L90322, L90503: works on the water draw more when they are busy.
    v *= match id {
        "pumpStation" | "riverIntake" | "groundwater" | "boosterStation" => 0.35 + 0.25 * 0.85,
        "desalination" | "waterTreatment" | "advancedSewage" | "sewerLift" | "reclaimedWater" => {
            0.35 + 0.45 * 0.85
        }
        _ => 1.,
    };
    v
}

// L90272–86 / L90351–64: priority then map order. Cost is in
// thousandths per unit. Stored energy has zero dispatch cost.
fn tariff(k: Kind) -> (u8, i64) {
    if k == Power {
        return (4, 100);
    }
    match k.id() {
        "solar" => (0, 10),
        "solarFarm" => (0, 12),
        "wind" => (0, 20),
        "offshoreWind" => (0, 25),
        "nuclear" | "geo" => (1, 40),
        "smr" => (1, 50),
        "wasteIncinerator" | "biomass" => (2, 70),
        "hydro" => (3, 30),
        "ccgt" => (3, 80),
        "peaker" => (7, 160),
        "microgrid" => (8, 130),
        _ => (4, 60),
    }
}
struct Generator {
    order: u8,
    root: usize,
    cost: i64,
    output: [i64; 3],
    /// Sun, wind and ground heat run whether or not anyone needs them.
    surplus: bool,
    /// Counts as renewable: also water and biomass.
    green: bool,
    gas: bool,
}
/// Batteries, a pumped reservoir and the accumulators of a microgrid (T471):
/// power, energy and the share of the energy that comes back.
pub(super) fn battery(k: Kind) -> Option<[f64; 3]> {
    Some(match k.id() {
        "bess" => [70., 210., 0.90],
        "pumpedStorage" => [110., 440., 0.78],
        "microgrid" => [35., 90., 0.86],
        _ => return None,
    })
}
struct Store {
    root: usize,
    power: f64,
    energy: f64,
    yields: f64,
    charge: f64,
}
impl Store {
    /// What it can deliver at once.
    fn ready(&self) -> f64 {
        self.power.min(self.charge * self.yields)
    }
}
#[derive(Default)]
struct Dispatch {
    cost: i64,
    curtailed: i64,
    /// Evening output of the renewable plants.
    green: i64,
    /// Output of the gas turbines in hundredths, all day.
    gas: i64,
    /// What the batteries can add to the evening.
    stored: i64,
    /// Night output, or the output on offer when nobody wants any.
    night: i64,
}
// T471 L90364. Inputs are thousandths, dispatch is a two-decimal
// reading, and the delivered district lighting is a three-decimal reading.
fn published_dispatch(units: f64) -> i64 {
    let scaled = units * 100.;
    let cents = if scaled.fract() == 0.5 && units.mul_add(100., -scaled) < 0. {
        scaled.floor()
    } else {
        scaled.round()
    };
    cents as i64 * 10
}

#[test]
fn t471_dispatch_keeps_the_side_of_a_binary_half_cent() {
    // 87263 D3. Pump, industry, shop, industry, then public lighting.
    let peak = 1.6 + 1.648 + 1.071 + 1.648 + 0.218;
    assert_eq!(published_dispatch(peak), 6180);
    assert_eq!(published_dispatch(peak.next_up()), 6190);
}

fn night_service(service: i64, demand: i64, available: i64) -> i64 {
    let demand_hundredths = (demand + 5) / 10;
    if demand_hundredths == 0 {
        return if available > 0 { service } else { 0 };
    }
    let actual = (available.min(demand) + 5) / 10;
    (service as f64 * (actual as f64 / demand_hundredths as f64)).round() as i64
}
// L90349–71. Day, evening and night in turn. Batteries take the surplus of
// the day and the night. They cover the evening and the night after every
// plant but the peakers and the microgrids.
fn dispatch(units: &mut [Generator], stores: &mut [Store], draw: [i64; 3]) -> Dispatch {
    units.sort_unstable_by_key(|u| (u.order, u.root));
    let late = units.partition_point(|u| u.order < 7);
    let mut out = Dispatch::default();
    for (period, &want) in draw.iter().enumerate() {
        let (mut left, mut surplus, mut cost) = (want, 0, 0);
        let mut run = |g: &Generator, left: &mut i64| {
            let take = (*left).min(g.output[period]);
            *left -= take;
            cost += take * g.cost;
            if g.gas {
                out.gas += (take + 5) / 10;
            }
            if g.green && period == 1 {
                out.green += take;
            }
            take
        };
        for g in &units[..late] {
            let take = run(g, &mut left);
            if g.surplus {
                surplus += g.output[period] - take;
            }
        }
        let ready = stores.iter().map(Store::ready).sum::<f64>();
        if period == 1 {
            out.stored = (ready * 1000.).round() as i64;
        } else {
            for s in stores.iter_mut() {
                let room = (s.energy - s.charge) / s.yields;
                let take = s.power.min(room).min(surplus as f64 / 1000.);
                if take > 0. {
                    s.charge += take * s.yields;
                    surplus -= (take * 1000.).round() as i64;
                }
            }
        }
        out.curtailed += surplus.max(0);
        if period > 0 {
            for s in stores.iter_mut() {
                let give = s.ready().min(left as f64 / 1000.);
                if give > 0. {
                    s.charge = (s.charge - give / s.yields).max(0.);
                    left = (left - (give * 1000.).round() as i64).max(0);
                }
            }
        }
        for g in &units[late..] {
            run(g, &mut left);
        }
        // Each district rounds the cost of each period before the sum.
        out.cost += (cost + 5000) / 10000;
        if period == 2 {
            out.night = if want > 0 {
                want - left
            } else {
                units.iter().map(|g| g.output[2]).sum::<i64>() + (ready * 1000.).round() as i64
            };
        }
    }
    out
}

/// Treated water that a plant wants for cooling (T472).
fn cooling_water(k: Kind) -> f32 {
    if k == Power {
        return 5.;
    }
    match k.id() {
        "nuclear" => 20.,
        "ccgt" => 10.,
        "smr" => 8.,
        _ => 0.,
    }
}

/// The sky above the plants. Snow and drought come on top of the rain and
/// do not hide the sun.
#[derive(Clone, Copy, Default)]
struct Sky {
    season: usize,
    /// 0 clear, 1 rain, 2 storm.
    code: u8,
    drought: bool,
}

// T471 evening availability (90323–39), before incident derating.
fn generation(k: Kind, sky: Sky, organic: u32, cooling: f32, waste: bool, gas: f32) -> f32 {
    if k == Power {
        return 0.9 * cooling;
    }
    match k.id() {
        "solar" | "solarFarm" => 0.10 * [1., 1.08, 1., 0.78][sky.season],
        "wind" => {
            (match sky.code {
                2 => 1.05,
                1 => 0.88,
                _ => 0.72,
            }) * [1., 0.82, 1., 1.12][sky.season]
        }
        "offshoreWind" => {
            (match sky.code {
                2 => 1.08,
                1 => 0.98,
                _ => 0.82,
            }) * [1., 1., 1., 1.10][sky.season]
        }
        "nuclear" | "smr" => 0.95 * cooling,
        "geo" => 0.96,
        "hydro" => {
            if sky.drought {
                0.52
            } else {
                0.88
            }
        }
        "wasteIncinerator" => {
            if waste {
                0.85
            } else {
                0.65
            }
        }
        "ccgt" => 0.94 * cooling * gas.clamp(0.25, 1.),
        "peaker" => gas.clamp(0.25, 1.),
        "biomass" => (0.45 + organic as f32 * 0.06).min(0.95),
        "microgrid" => 0.75,
        _ => 1.,
    }
    .min(1.15)
}

impl Town {
    fn policy_demand(&self, k: Kind, p: f32, w: i32, mut power: f32, mut water: f32) -> (i32, i32) {
        let class = k.entry().map(|e| e.class);
        let housing = k == Home || class == Some(Class::Housing);
        let business = k == Shop
            || k.id() == "foxFinchPub"
            || (class == Some(Class::Commerce) && k.id().ends_with("005"));
        let protected = priority(k) < 2;
        if self.policy.eco_reg && !housing {
            power *= 0.95;
        }
        if self.policy.critical_reserve && !protected {
            power *= 0.96;
        }
        if self.policy.water_conserve && (housing || business) {
            water *= 0.90;
        }
        (
            (p * power * 1000.).round() as i32,
            (w as f32 * water * 1000.).round() as i32,
        )
    }
    pub(super) fn supply(&self) -> Supply {
        let n = self.n;
        let classic = n == N;
        let mut electric = Grid::default();
        let mut water = Grid::default();
        let mut sewer = Grid::default();
        let mut s = Supply {
            feeders: Feeders {
                backup: 1.,
                ..Feeders::default()
            },
            mains: Mains::default(),
            sewers: Mains::default(),
            served: vec![false; self.cells.len()],
            powered: HashSet::new(),
            sewer: HashSet::new(),
            untreated: 0,
            power: 0,
            operating_cents: 0,
            night_coverage: 1.,
            power_service: 1.,
            reserve_margin: 0.25,
            water: 0,
            roads: 0,
            transport: 0,
        };
        for i in self.occupied() {
            let k = self.cells[i].kind;
            // L88244, L90122, L94626: a traffic blockade does not remove a conductor.
            if k.is_road() {
                electric.lines.insert(i);
                if classic {
                    water.lines.insert(i);
                }
                if !self.road_closed(i) {
                    s.roads += k.road_cap();
                }
            }
        }
        for (&i, items) in &self.overlays {
            for &id in items {
                match Project(id).id() {
                    "wpipe" => {
                        water.lines.insert(i);
                        sewer.lines.insert(i);
                    }
                    "waterMain" => {
                        water.lines.insert(i);
                    }
                    "sewerMain" => {
                        sewer.lines.insert(i);
                    }
                    "hvline" | "lvline" | "udline" | "ugcable" => {
                        electric.lines.insert(i);
                    }
                    _ if self.road_closed(i) => {}
                    "flyover" | "interchange" => s.roads += 8,
                    "light" | "oneway" | "bikeLane" | "busLane" => s.roads += 2,
                    "bus" | "tram" | "rail" => s.transport += 2,
                    _ => {}
                }
            }
        }
        let mut sources = HashSet::new();
        let mut generators = Vec::new();
        let mut organic = 0;
        let mut cooling_need = 0.;
        let mut nameplate = HashMap::<usize, i64>::new();
        let mut control = HashSet::new();
        let mut raw = HashMap::<usize, i32>::new();
        let mut treatment = HashMap::<usize, i32>::new();
        let mut backup_power = HashMap::<usize, i32>::new();
        let mut backup_water = HashMap::<usize, i32>::new();
        let mut remote = Vec::new();
        for i in self.occupied() {
            let k = self.cells[i].kind;
            if self.availability(i) <= 0. {
                continue;
            }
            if !classic && matches!(k.id(), "farm" | "bigFarm" | "greenhouse" | "compost") {
                organic += 1;
            }
            let grid = match k.id() {
                "hvSubstation" | "substation" | "distSubstation" | "switchingStation"
                | "utilityPortal" => &mut electric,
                "pumpStation" | "valveStation" | "boosterStation" => &mut water,
                "sewerLift" => &mut sewer,
                _ => continue,
            };
            for line in footprint(i, n, k.size()).flat_map(|j| adjacent(j, n)) {
                if grid.lines.contains(&line) {
                    grid.relays.insert(line);
                }
            }
        }
        for i in self.occupied() {
            if self.availability(i) <= 0. {
                continue;
            }
            let k = self.cells[i].kind;
            let (grid, amount) = match k {
                Power => (
                    &mut electric,
                    if classic {
                        POWER
                    } else {
                        75 + 5 * i32::from(self.policy.eco_reg)
                    },
                ),
                Tower => (&mut water, if classic { WATER } else { 80 }),

                Project(_) => {
                    let Some(e) = k.entry() else { continue };
                    match e.class {
                        Class::Power if e.value > 0 => (&mut electric, e.value),
                        Class::Water
                            if matches!(e.id, "riverIntake" | "groundwater" | "waterTreatment") =>
                        {
                            (&mut water, 0)
                        }
                        Class::Water if e.value > 0 => (&mut water, e.value),
                        Class::Waste if matches!(e.id, "sewage" | "advancedSewage") => {
                            (&mut sewer, e.value)
                        }
                        Class::Waste if e.id == "wasteIncinerator" => (&mut electric, 80),
                        _ => continue,
                    }
                }
                _ => continue,
            };
            sources.insert(i);
            let station = k == Power
                || k.entry()
                    .is_some_and(|e| e.class == Class::Power || e.id == "wasteIncinerator");
            // T444: sun and wind follow a live grid. They never start one.
            let follows =
                !classic && matches!(k.id(), "solar" | "solarFarm" | "wind" | "offshoreWind");
            let near = footprint(i, n, k.size())
                .flat_map(|a| adjacent(a, n))
                .chain(footprint(i, n, k.size()))
                .find(|a| grid.lines.contains(a) && !follows);
            if !station {
                let works = if matches!(k.id(), "sewage" | "advancedSewage") {
                    &mut s.sewers
                } else {
                    &mut s.mains
                };
                works.sources += 1;
                if near.is_none() {
                    works.offline.push(i);
                }
            } else if near.is_none() {
                remote.push((i, amount));
            } else {
                s.feeders.online += 1;
            }
            if let Some(line) = near {
                let delivered = |v: i32| (v as f32 * self.availability(i)).round() as i32;
                let group = grid.connect(n, line, if station { 0 } else { delivered(amount) });
                if station {
                    generators.push((i, group, amount));
                    cooling_need += cooling_water(k);
                    s.powered.insert(i);
                }
                if let Some(e) = k.entry() {
                    match e.id {
                        "riverIntake" | "groundwater" => {
                            *raw.entry(group).or_default() += delivered(e.value)
                        }
                        "waterTreatment" => {
                            *treatment.entry(group).or_default() += delivered(e.value)
                        }
                        _ => {}
                    }
                }
                s.served[i] = true;
            }
        }
        electric.propagate(n);
        // T471 (L90229, L90384): off the street a plant or a battery still
        // joins the nearest live line within two cells. It cannot start a
        // dark one.
        let joins = |i: usize| {
            around(i, n, 1, 2)
                .filter_map(|j| electric.candidate(i, n, 1, j, 0))
                .min()
                .map(|(_, g)| g)
        };
        for (i, amount) in remote {
            let Some(g) = joins(i).filter(|_| !classic) else {
                s.feeders.offline.push(i);
                continue;
            };
            let k = self.cells[i].kind;
            s.feeders.online += 1;
            s.served[i] = true;
            s.powered.insert(i);
            cooling_need += cooling_water(k);
            generators.push((i, g, amount));
        }
        for (group, amount) in raw {
            water.available[group] +=
                i64::from(amount.min(treatment.get(&group).copied().unwrap_or_default()));
        }
        let mut stores: Vec<Vec<Store>> =
            (0..electric.available.len()).map(|_| Vec::new()).collect();
        for i in self.occupied() {
            let k = self.cells[i].kind;
            let Some(e) = k.entry() else { continue };
            if !classic && let Some([power, energy, yields]) = battery(k) {
                let charge = self.batteries.get(&i).copied().unwrap_or(energy * 0.5);
                let charge = charge.clamp(0., energy);
                let works = f64::from(self.availability(i));
                match joins(i).filter(|_| works > 0.02) {
                    Some(g) => stores[g].push(Store {
                        root: i,
                        power: power * works,
                        energy,
                        yields,
                        charge,
                    }),
                    None => _ = s.feeders.charge.insert(i, charge),
                }
            }
            if e.id == "gridControl"
                && self.availability(i) > 0.2
                && let Some(&g) = around(i, n, k.size(), 2).find_map(|j| electric.group.get(&j))
            {
                control.insert(g);
            }
            let beside = |network: &Grid| {
                footprint(i, n, k.size())
                    .flat_map(|a| adjacent(a, n))
                    .find_map(|j| network.group.get(&j).copied())
            };
            let (group, backup) = match e.id {
                "bess" | "pumpedStorage" if classic => (beside(&electric), &mut backup_power),
                "serviceReservoir" => (beside(&water), &mut backup_water),
                _ => continue,
            };
            if let Some(g) = group {
                *backup.entry(g).or_default() +=
                    (e.value as f32 * self.availability(i)).round() as i32;
            }
        }
        if self.weather == 4 && !classic {
            for (g, cap) in water.available.iter_mut().enumerate() {
                *cap = (*cap).min(
                    *cap * 3 / 4 + i64::from(backup_water.get(&g).copied().unwrap_or_default()),
                );
            }
        }
        water.propagate(n);
        sewer.propagate(n);
        // T472 (L90497, L90501): cooling takes a share of the treated water
        // that the customers on each main leave in the evening.
        let mut left: Vec<f64> = water.available.iter().map(|&v| v as f64).collect();
        if cooling_need > 0. && !classic {
            for i in self.occupied() {
                let Some(need) = mayor::evening_draw(self, i) else {
                    continue;
                };
                let k = self.cells[i].kind;
                let size = self.towers.get(&i).copied().unwrap_or_else(|| k.size());
                let main = footprint(i, n, size)
                    .chain(footprint(i, n, size).flat_map(|a| adjacent(a, n)))
                    .find_map(|j| water.group.get(&j));
                if let Some(&g) = main {
                    left[g] -= need;
                }
            }
        }
        let spare = left.iter().map(|v| v.max(0.)).sum::<f64>();
        let spare = ((spare * 100.).round() / 100.) as f32;
        let cooling = if cooling_need > 0. {
            let part = 0.78 + 0.22 * (spare * 0.2 / cooling_need).min(1.);
            (part * 1000.).round() / 1000.
        } else {
            1.
        };
        let mut supply: Vec<Vec<Generator>> =
            (0..electric.available.len()).map(|_| Vec::new()).collect();
        s.feeders.rated = vec![0; electric.available.len()];
        let sky = Sky {
            season: self.season(),
            code: self.weather_code(),
            drought: self.weather == 4,
        };
        for (i, g, v) in generators {
            // T450 (L90066): only a plant on the line counts for its district.
            let on_line = footprint(i, n, self.cells[i].kind.size())
                .flat_map(|a| adjacent(a, n))
                .any(|j| electric.live.contains(&j));
            if on_line {
                s.feeders.rated[g] += v;
            }
            let factor = if classic {
                1.
            } else {
                generation(
                    self.cells[i].kind,
                    sky,
                    organic,
                    cooling,
                    self.waste > 0,
                    self.market.gas_supply() as f32,
                )
            };
            let full = v as f32 * 1000. * self.availability(i);
            *nameplate.entry(g).or_default() += full.round() as i64;
            let peak = (full * factor).round() as i64;
            electric.available[g] += peak;
            if !classic {
                let kind = self.cells[i].kind;
                let (order, cost) = tariff(kind);
                let scale = |f: f32| (full * f).round() as i64;
                let output = match kind.id() {
                    "solar" | "solarFarm" => {
                        let wx = match sky.code {
                            0 => 1.,
                            1 => 0.58,
                            _ => 0.28,
                        };
                        [scale(wx * 10. * factor), peak, 0]
                    }
                    "hydro" => [scale(0.92 * factor), peak, scale(0.92 * factor)],
                    "peaker" => [scale(0.35 * factor), peak, peak],
                    "microgrid" => [scale(0.20), peak, peak],
                    _ => [peak; 3],
                };
                let surplus = matches!(
                    kind.id(),
                    "solar" | "solarFarm" | "wind" | "offshoreWind" | "geo"
                );
                s.feeders.largest = s.feeders.largest.max(peak as f64 / 1000.);
                supply[g].push(Generator {
                    root: i,
                    order,
                    cost,
                    output,
                    surplus,
                    green: surplus || matches!(kind.id(), "hydro" | "biomass"),
                    gas: matches!(kind.id(), "ccgt" | "peaker"),
                });
            }
        }
        for (g, backup) in backup_power {
            let cap = &mut electric.available[g];
            *cap = (*cap + i64::from(backup) * 1000).min(nameplate[&g].max(*cap));
        }
        for (g, list) in stores.iter_mut().enumerate() {
            // A control centre gets more out of every battery.
            for s in list.iter_mut().filter(|_| control.contains(&g)) {
                s.power *= 1.15;
                s.yields = (s.yields + 0.03).min(0.97);
            }
        }
        let mut capacity = electric.available.iter().sum::<i64>();
        s.water = water.available.iter().sum::<i64>() as i32;
        s.mains.capacity = f64::from(s.water);
        s.sewers.capacity = sewer.available.iter().sum::<i64>() as f64;
        // Reserve in thousandths, rounding the district total only once.
        // A one-unit household must not lose its 10% conservation saving.
        let (mut used_power, mut used_water) = (0i64, 0i64);
        // T137: in the web version a blizzard slows the traffic only.
        let cold = classic && self.hazard_days[8] > 0;
        let power_factor = self.policy.power * if cold { 1.2 } else { 1.0 };
        let water_factor = self.policy.water;
        for cap in &mut water.available {
            *cap *= 1000;
        }

        // T487: shared street lighting is a fractional load between tiers
        // one and two. Stable buckets retain map order for equal priorities.
        struct Load {
            i: usize,
            p: i32,
            w: i32,
            needs: bool,
            reserve: bool,
        }
        let mut demand = vec![0i64; electric.available.len()];
        let mut vital = vec![0i64; electric.available.len()];
        // L90393 and L90364 add individually rounded loads in root order
        // before publishing two decimals. A half-cent can fall on either
        // side of the threshold. Keep the binary sum for those ties.
        let mut peak = vec![0f64; electric.available.len()];
        let mut physical = vec![false; electric.available.len()];
        let mut loads: [Vec<Load>; 4] = Default::default();
        let mut offpeak = vec![[0i64; 2]; electric.available.len()];
        let mut road_weight = 0.0f64;
        let mut nodes = 0.0f64;
        let mut civic = 0.0;
        let mut night_civic = 0.0;
        let mut roads = 0;
        let mut lit = vec![0usize; electric.available.len()];
        for i in self.occupied() {
            let k = self.cells[i].kind;
            if k.is_road() {
                s.served[i] = electric.live.contains(&i);
                roads += 1;
                if !classic {
                    if s.served[i] {
                        lit[electric.group[&i]] += 1;
                    }
                    road_weight += match k.road_cap() {
                        1 => 0.55,
                        2 => 0.78,
                        4 => 1.04,
                        8 => 1.36,
                        _ => 1.78,
                    };
                    nodes += f64::from(u8::from(self.has(i, "bus")))
                        + 0.35 * f64::from(u8::from(self.has(i, "rail") || self.has(i, "tram")));
                }
                continue;
            }
            if self.availability(i) <= 0. {
                continue;
            }
            if sources.contains(&i)
                && (classic
                    || k == Power
                    || k.entry()
                        .is_some_and(|e| e.class == Class::Power || e.id == "wasteIncinerator"))
            {
                continue;
            }
            if !classic
                && k.entry().is_some_and(|e| {
                    matches!(
                        e.class,
                        Class::Education
                            | Class::Transit
                            | Class::Health
                            | Class::Culture
                            | Class::Safety
                            | Class::Tourism
                    )
                })
            {
                night_civic += (k.size() * k.size()).min(9) as f64 * 14.;
                civic += (k.size() * k.size()).min(9) as f64 * 10.;
                if matches!(
                    k.id(),
                    "station" | "airport" | "tramStation" | "grandStation" | "hsrStation"
                ) {
                    civic += 45. * k.size() as f64;
                    night_civic += 65. * k.size() as f64;
                }
            }
            let tier = if classic {
                0
            } else if let Some(&size) = self.towers.get(&i) {
                if size == 3 && k == Shop { 2 } else { 3 }
            } else {
                priority(k)
            };
            let c = self.cells[i];
            let size = self.towers.get(&i).copied().unwrap_or_else(|| k.size());
            let needs = k.zone().is_some()
                || k.entry()
                    .is_some_and(|e| !matches!(e.class, Class::Decor | Class::Park));
            let (p, w) = if classic {
                let (p, w) = if needs {
                    k.zone().map_or((1, 1), |z| LOAD[z])
                } else {
                    (0, 0)
                };
                (p as f32, w)
            } else {
                let w = if !needs || sources.contains(&i) {
                    0
                } else if self.towers.contains_key(&i) {
                    size as i32
                } else {
                    1
                };
                (
                    if k.entry().is_some_and(|e| e.class == Class::Decor) {
                        0.
                    } else {
                        load_profile(c, size, 1)
                    },
                    w,
                )
            };
            let (mut p, w) = self.policy_demand(k, p, w, power_factor, water_factor);

            // Vacant zones see live local streets but they do not submit a load.
            let reserve = classic || k.zone().is_none() || c.level > 0;
            if reserve {
                if !classic && p > 0 {
                    // L90231–43. A shared load belongs to the nearest live
                    // district. Break equal-distance ties by district index.
                    let group = around(i, n, size, 2)
                        .filter_map(|j| electric.candidate(i, n, size, j, 0))
                        .min()
                        .map(|(_, g)| g);
                    if let Some(g) = group {
                        if control.contains(&g) {
                            p = (p * 97 + 50) / 100;
                        }
                        demand[g] += i64::from(p);
                        vital[g] += if tier == 0 { i64::from(p) } else { 0 };
                        peak[g] += f64::from(p) / 1000.;
                        for (slot, period) in [0, 2].into_iter().enumerate() {
                            let mut q = self
                                .policy_demand(
                                    k,
                                    load_profile(c, size, period),
                                    0,
                                    power_factor,
                                    water_factor,
                                )
                                .0;
                            if control.contains(&g) {
                                q = (q * 97 + 50) / 100;
                            }
                            offpeak[g][slot] += i64::from(q);
                        }
                        physical[g] |= matches!(
                            k.id(),
                            "britishTerrace" | "foxFinchPub" | "edwardianLibrary"
                        );
                    } else {
                        // L90410: a building without any grid lacks its power
                        // by day as well.
                        let by_day = load_profile(c, size, 0);
                        let q = self.policy_demand(k, by_day, 0, power_factor, water_factor);
                        s.feeders.unserved_by_day += f64::from(q.0) / 1000.;
                    }
                }
                used_power += i64::from(p);
                used_water += i64::from(w);
            }
            loads[tier].push(Load {
                i,
                p,
                w,
                needs,
                reserve,
            });
        }
        let mut operating = 0i64;
        let mut served_lights = 0i64;
        let mut lighting = vec![0; lit.len()];
        let mut street = vec![0; lit.len()];
        // T487 L74091–97, L90389–91. Count the whole planned network, then
        // allocate its connected share in proportion to each district's roads.
        let light = (road_weight * 14. + 45. * nodes + civic).round();
        let night_light = (road_weight * 21. + 65. * nodes + night_civic).round();
        if !classic {
            for (g, cap) in electric.available.iter_mut().enumerate() {
                if roads > 0 {
                    let mut amount = (light * lit[g] as f64 / roads as f64).round() as i64;
                    if control.contains(&g) {
                        amount = (amount * 97 + 50) / 100;
                    }
                    let service = (night_light * lit[g] as f64 / roads as f64).round() as i64;
                    let mut late = service;
                    if control.contains(&g) {
                        late = (late * 97 + 50) / 100;
                    }
                    offpeak[g][1] += late;
                    lighting[g] = amount;
                    demand[g] += amount;
                    peak[g] += amount as f64 / 1000.;
                    used_power += amount;
                    street[g] = service;
                }
                // T471 L90364, L90399, L90403–04. Legacy pools distribute
                // the two-decimal dispatch, not nameplate or available supply.
                // Preserve the full physical amount for GPT-004 districts.
                // L90410: the dispatch is billed before load shedding.
                let draw = [offpeak[g][0], demand[g], offpeak[g][1]];
                let run = dispatch(&mut supply[g], &mut stores[g], draw);
                operating += run.cost;
                *cap += run.stored;
                capacity += run.stored;
                // L90406–08: peak priority does not apply at night. Use
                // actual pool dispatch and the original service quantity.
                served_lights += night_service(street[g], offpeak[g][1], run.night);
                let by_day = supply[g].iter().map(|unit| unit.output[0]).sum::<i64>();
                // L90364: every grid publishes its figures with two decimals.
                let cents = |units: f64| published_dispatch(units) as f64 / 1000.;
                let (load, most) = (peak[g], *cap as f64 / 1000.);
                let (short, spare) = (cents((load - most).max(0.)), cents((most - load).max(0.)));
                let f = &mut s.feeders;
                f.curtailed += run.curtailed as f64 / 1000.;
                f.renewable += run.green as f64 / 1000.;
                f.gas += run.gas as f64 / 100.;
                f.unserved_by_day += cents((offpeak[g][0] - by_day).max(0) as f64 / 1000.);
                f.demand += cents(load);
                f.unserved += short;
                f.reserve += spare;
                f.short.push(short);
                f.spare.push(spare);
                f.available += cents(most);
                if vital[g] > 0 {
                    let plants = supply[g].iter().map(|unit| unit.output[1]);
                    let cells = stores[g].iter().map(|s| s.power.min(s.charge) * 1000.);
                    let most = plants.chain(cells.map(|v| v as i64)).max();
                    let rest = (*cap - most.unwrap_or(0)).max(0);
                    f.backup = f.backup.min(rest as f64 / vital[g] as f64);
                }
                f.charge
                    .extend(stores[g].iter().map(|s| (s.root, s.charge)));
                let dispatched = (*cap).min(demand[g]);
                *cap = if physical[g] {
                    dispatched
                } else {
                    let measured = if dispatched == demand[g] {
                        peak[g]
                    } else {
                        dispatched as f64 / 1000.
                    };
                    published_dispatch(measured)
                };
            }
        }
        if !classic && night_light > 0. {
            s.night_coverage = (served_lights as f64 / night_light).clamp(0., 1.);
        }
        if !classic {
            let f = &mut s.feeders;
            let carried = (f.demand - f.unserved).max(0.001);
            f.renewable = (f.renewable / carried).min(1.);
            let apart = (used_power - demand.iter().sum::<i64>()).max(0) as f64 / 1000.;
            f.demand += apart;
            f.unserved += apart;
        }
        let dispatched = electric.available.clone();
        // T490 measures unserved evening demand before priority shedding.
        if !classic && used_power > 0 {
            let delivered = electric.available.iter().sum::<i64>();
            s.power_service = (delivered as f64 / used_power as f64).clamp(0., 1.);
            s.reserve_margin = (capacity - used_power) as f64 / used_power as f64;
        }
        // L90421: fixed plant upkeep is assessed separately in daily.rs.
        s.operating_cents = (operating * 12 + 50) / 100;
        for (tier, items) in loads.into_iter().enumerate() {
            if tier == 2 && !classic {
                for (cap, &amount) in electric.available.iter_mut().zip(&lighting) {
                    s.feeders.no_capacity += (amount - *cap).max(0) as f64 / 1000.;
                    *cap = (*cap - amount).max(0);
                }
            }
            for Load {
                i,
                p,
                w,
                needs,
                reserve,
            } in items
            {
                let k = self.cells[i].kind;
                let size = self.towers.get(&i).copied().unwrap_or_else(|| k.size());
                let nearby = || {
                    if classic {
                        Either::Cross(adjacent(i, n))
                    } else {
                        Either::Block(around(i, n, size, 2))
                    }
                };
                let street = |j: usize| {
                    self.cells[j].kind.is_road()
                        && (k.zone().is_none() || self.cells[j].kind.id() != "hwy")
                };
                if !needs && p == 0 {
                    s.served[i] = nearby().any(street);
                    continue;
                }
                let pole = |j: &usize| {
                    street(*j) || (!classic && k.zone().is_none() && electric.live.contains(j))
                };
                let b = nearby().find_map(|j| water.capacity(j, w));
                // T449, T451: only homes, shops and works count as customers,
                // and also while they are dark.
                let customer = reserve
                    && (k.zone().is_some() || k.entry().is_some_and(|e| e.class == Class::Housing));
                if customer && b.is_some() {
                    s.mains.used += 1.;
                }
                let Some(a) = nearby()
                    .filter(pole)
                    .filter_map(|j| electric.candidate(i, n, size, j, if reserve { p } else { 0 }))
                    .min()
                    .map(|(_, g)| g)
                else {
                    if reserve && !classic {
                        let missing = f64::from(p) / 1000.;
                        if nearby()
                            .filter(pole)
                            .any(|j| electric.capacity(j, 0).is_some())
                        {
                            s.feeders.no_capacity += missing;
                        } else {
                            s.feeders.no_grid += missing;
                        }
                        s.mains.missed += f64::from(w) / 1000.;
                    }
                    continue;
                };
                if classic && b.is_none() {
                    continue;
                }
                s.powered.insert(i);
                if reserve {
                    electric.available[a] -= i64::from(p);
                }
                if !needs || sources.contains(&i) {
                    s.served[i] = true;
                    continue;
                }
                if b.is_none() && reserve {
                    s.mains.missed += f64::from(w) / 1000.;
                }
                if let Some(b) = b {
                    if reserve {
                        water.available[b] -= i64::from(w);
                    }
                    for a in footprint(i, n, size) {
                        s.served[a] = true;
                    }
                    if let Some(d) = nearby().find_map(|j| sewer.capacity(j, 1)) {
                        s.sewer.insert(i);
                        if reserve {
                            sewer.available[d] -= 1;
                            s.sewers.used += f64::from(u8::from(customer));
                        }
                    } else if reserve && w > 0 {
                        s.untreated += 1;
                    }
                }
            }
        }
        s.power = ((capacity - used_power) as f64 / 1000.).round() as i32;
        s.water -= ((used_water + 999) / 1000) as i32;
        s.feeders.used = dispatched
            .iter()
            .zip(&electric.available)
            .map(|(&all, &left)| (all - left) as f64 / 1000.)
            .collect();
        s.feeders.group = electric.group;
        s.feeders.live = electric.live;
        s
    }
}

// Both map modes use stack-only iterators in the inner service loop.
enum Either<A, B> {
    Cross(A),
    Block(B),
}
impl<A: Iterator<Item = usize>, B: Iterator<Item = usize>> Iterator for Either<A, B> {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        match self {
            Self::Cross(i) => i.next(),
            Self::Block(i) => i.next(),
        }
    }
}

#[cfg(test)]
mod policy_cases {
    use super::*;
    #[test]
    fn h02_evening_dispatch_rounding_skips_the_last_factory_on_days_three_and_five() {
        // Reference seed 777: the census precedes growth, so use the previous
        // day's built sites. This intentionally tests allocation, not RNG.
        let n = 72;
        let mut t = Town {
            n,
            cells: vec![Cell::flat(Grass); n * n],
            sandbox: true,
            disasters: false,
            ..Town::default()
        };
        for x in 24..48 {
            t.place(37 * n + x, Road).unwrap();
        }
        t.place(37 * n + 48, Power).unwrap();
        t.place(37 * n + 23, Tower).unwrap();
        assert_eq!(t.supply().operating_cents, 6);
        let add = |t: &mut Town, i: usize, k: Kind| {
            t.place(i, k).unwrap();
            t.cells[i].level = 1;
        };
        add(&mut t, 2560, Factory);
        add(&mut t, 2772, Shop);
        add(&mut t, 2834, Home);
        // D3: 5.941 -> 5.94. The earlier factory loses to the later shop.
        assert_eq!(t.supply().operating_cents, 19);
        let day3 = t.stats();
        assert!(day3.powered.contains(&2772) && !day3.powered.contains(&2560));
        assert_eq!(day3.jobs, 4);
        add(&mut t, 2619, Home);
        add(&mut t, 2636, Factory);
        add(&mut t, 2853, Factory);
        // D4: 10.597 -> 10.60.
        assert_eq!(t.supply().operating_cents, 34);
        let day4 = t.stats();
        assert!(day4.powered.contains(&2853));
        assert_eq!(day4.jobs, 19);
        add(&mut t, 2782, Factory);
        add(&mut t, 2849, Factory);
        add(&mut t, 2850, Factory);
        // D5: 15.541 -> 15.54. Five of six factories receive service.
        assert_eq!(t.supply().operating_cents, 51);
        let day5 = t.stats();
        assert!(day5.powered.contains(&2850) && !day5.powered.contains(&2853));
        assert_eq!(day5.jobs, 29);
    }

    #[test]
    fn t487_lighting_is_proportional_to_night_dispatch() {
        for (demand, served) in [(53920, 384), (55810, 371), (59580, 347), (60460, 342)] {
            assert_eq!(night_service(393, demand, 52650), served);
        }
        assert_eq!(night_service(393, 53920, 0), 0);
        assert_eq!(night_service(393, 53920, 54000), 393);
    }

    #[test]
    fn dispatch_respects_merit_order_and_cannot_charge_unserved_load() {
        let plant = |root, order, cost, output, surplus| Generator {
            root,
            order,
            cost,
            output,
            surplus,
            green: surplus,
            gas: order == 7,
        };
        let mut units = [
            plant(0, 4, 100, [2000; 3], false),
            plant(1, 0, 10, [2000, 1000, 0], true),
        ];
        // Day all solar, evening 1 solar + 1 thermal, night capped at 2.
        let run = dispatch(&mut units, &mut [], [2000, 2000, 8000]);
        assert_eq!((run.cost, run.curtailed), (2 + 11 + 20, 0));
        assert_eq!((run.green, run.gas, run.night), (1000, 0, 2000));
        let run = dispatch(&mut units, &mut [], [500, 2000, 0]);
        assert_eq!((run.curtailed, run.night), (1500, 2000));
        let run = dispatch(&mut [], &mut [], [2500; 3]);
        assert_eq!((run.cost, run.curtailed, run.night), (0, 0, 0));
    }

    #[test]
    fn a_battery_keeps_the_sun_for_the_evening_before_the_peaker_starts() {
        let plant = |root, order, cost, output, surplus| Generator {
            root,
            order,
            cost,
            output,
            surplus,
            green: surplus,
            gas: order == 7,
        };
        let mut units = [
            plant(0, 0, 10, [50_000, 5_000, 0], true),
            plant(1, 7, 160, [7_000, 20_000, 20_000], false),
        ];
        let store = |charge| Store {
            root: 2,
            power: 30.,
            energy: 210.,
            yields: 0.9,
            charge,
        };
        // The day leaves 40 units. The battery takes 30 and keeps 27.
        let mut empty = [store(0.)];
        let run = dispatch(&mut units, &mut empty, [10_000, 35_000, 10_000]);
        assert_eq!(run.stored, 24_300);
        assert_eq!(run.curtailed, 10_000);
        // Evening: 5 sun, 24.3 stored, 5.7 gas. Night: 10 gas.
        assert!(empty[0].charge < 1e-9);
        assert_eq!((run.green, run.gas, run.night), (5_000, 1_570, 10_000));
        // A full battery serves the whole evening and half of the night.
        let mut full = [store(210.)];
        let run = dispatch(&mut units, &mut full, [50_000, 35_000, 10_000]);
        assert_eq!((run.stored, run.gas, run.night), (30_000, 0, 10_000));
        assert!((full[0].charge - (210. - 40. / 0.9)).abs() < 1e-9);
    }
    // Two homes share one radial feeder, with the utility sources at the far end.
    // A riot isolates the first home from traffic but not from either utility.
    fn occupied_block() -> (Town, usize, usize) {
        let n = 32;
        let mut t = Town {
            n,
            cells: vec![Cell::flat(Grass); n * n],
            sandbox: true,
            disasters: false,
            ..Town::default()
        };
        let pipe = Project(catalog::find("wpipe").unwrap());
        // Keep the store powered before the fire: 27 road segments draw
        // 0.295 and the fully occupied block dispatches 5.69 of 5.686.
        for x in 2..=28 {
            t.place(n * 10 + x, Road).unwrap();
            t.place(n * 10 + x, pipe).unwrap();
        }
        t.place(n * 9 + 24, Power).unwrap();
        t.place(n * 11 + 24, Tower).unwrap();
        let home = 9 * n + 13;
        let neighbor = 9 * n + 3;
        for i in [home, neighbor] {
            t.place(i, Home).unwrap();
            t.cells[i].level = 1;
            // Keep wealth fixed across the settlement. Otherwise the first
            // close assigns the lower tax band to these synthetic houses.
            t.market.plots.insert(i, (3, 1));
        }
        (t, home, neighbor)
    }

    #[test]
    fn a_house_without_a_grid_lacks_its_power_by_day_as_well() {
        let (mut t, _, _) = occupied_block();
        let short = |t: &Town| {
            let f = t.supply().feeders;
            (f.unserved, f.unserved_by_day)
        };
        let before = short(&t);
        let far = 25 * t.n + 25;
        t.place(far, Home).unwrap();
        t.cells[far].level = 1;
        let after = short(&t);
        assert!(after.0 > before.0 + 0.5 && after.1 > before.1 + 0.3);
        // L90364: a grid publishes its figures with two decimals.
        let f = t.supply().feeders;
        for v in f.short.iter().chain(&f.spare) {
            assert!((v * 100. - (v * 100.).round()).abs() < 1e-9, "{v}");
        }
    }

    #[test]
    fn plants_follow_the_sky_and_not_the_snow_or_the_heat() {
        let project = |id: &str| Project(catalog::find(id).unwrap());
        let (mut t, _, _) = occupied_block();
        t.place(11 * t.n + 15, project("solar")).unwrap();
        let mut day = |weather: u8, hazard: Option<usize>| {
            t.weather = weather;
            t.hazard_days = Default::default();
            if let Some(h) = hazard {
                t.hazard_days[h] = 5;
            }
            let f = t.supply().feeders;
            (f.demand, f.renewable + f.curtailed)
        };
        let clear = day(0, None);
        assert!(clear.1 > day(3, None).1);
        // Snow and drought lie over a clear sky here.
        assert_eq!([day(2, Some(8)), day(4, Some(7))], [clear; 2]);
        let wind = |code, season| {
            let sky = Sky {
                season,
                code,
                drought: false,
            };
            generation(project("wind"), sky, 0, 1., false, 1.)
        };
        assert_eq!([wind(0, 0), wind(1, 0), wind(2, 0)], [0.72, 0.88, 1.05]);
        let river = |drought| {
            let sky = Sky {
                drought,
                ..Sky::default()
            };
            generation(project("hydro"), sky, 0, 1., false, 1.)
        };
        assert_eq!([river(false), river(true)], [0.88, 0.52]);
    }

    #[test]
    fn riot_blocks_traffic_but_preserves_the_whole_feeder_and_population() {
        let (mut t, home, neighbor) = occupied_block();
        let base = t.stats();
        assert_eq!(base.pop, 16);
        t.hazard_days[5] = 1;
        t.recovery.riots.insert(home);
        t.sync_incident(home);
        let mut t: Town = serde_json::from_slice(&serde_json::to_vec(&t).unwrap()).unwrap();
        assert!(t.validate() && t.road_closed(home + t.n));
        let during = t.stats();
        assert!(during.served[home] && during.served[neighbor]);
        assert_eq!(
            (during.pop, during.power, during.water),
            (base.pop, base.power, base.water)
        );
        assert!((during.market.taxes[0] * 2. - base.market.taxes[0]).abs() < 1e-6);
        t.tick();
        assert!(!t.road_closed(home + t.n));
        assert!(!t.tax_suspended(home));
        assert_eq!(t.stats().market.taxes[0], base.market.taxes[0]);
    }

    #[test]
    fn plague_and_fire_suspend_tax_before_destruction_removes_residents() {
        let (mut t, home, neighbor) = occupied_block();
        t.recovery.fires.insert(home, 4);
        t.hazard_days[6] = 1;
        t.recovery.sick.insert(neighbor);
        t.sync_incident(home);
        t.sync_incident(neighbor);
        let during = t.stats();
        assert_eq!(during.pop, 16);
        assert_eq!(during.market.taxes[0], 0.);
        t.tick();
        let after = t.stats();
        assert!(t.recovery.ruins.contains(&home));
        assert!(!after.powered.contains(&home));
        assert_eq!(after.pop, 8);
        assert!(after.market.taxes[0] > 0.);
    }

    #[test]
    fn burning_store_keeps_its_connection_but_stops_trading() {
        let (mut t, _, _) = occupied_block();
        let shop = 11 * t.n + 8;
        t.place(shop, Shop).unwrap();
        t.cells[shop].level = 1;
        assert!(t.stats().market.taxes[1] > 0.);
        t.recovery.fires.insert(shop, 1);
        t.sync_incident(shop);
        let during = t.stats();
        assert!(during.powered.contains(&shop));
        assert_eq!(during.market.taxes[1], 0.);
    }

    #[test]
    fn evening_demand_tracks_level_category_and_time_profile() {
        let check = |kind, level| (1000. * load_profile(Cell { kind, level }, 1, 1)).round() as i32;
        assert_eq!(
            [check(Home, 1), check(Home, 2), check(Home, 3)],
            [1360, 2108, 3060]
        );
        assert_eq!(
            [check(Shop, 1), check(Shop, 2), check(Shop, 3)],
            [1071, 1842, 3170]
        );
        assert_eq!(
            [check(Factory, 1), check(Factory, 2), check(Factory, 3)],
            [1648, 3193, 5356]
        );
        let solar = Project(catalog::find("solar").unwrap());
        let source = |k, season, cooling| {
            let sky = Sky {
                season,
                ..Sky::default()
            };
            generation(k, sky, 0, cooling, false, 1.)
        };
        assert!(source(solar, 3, 1.) < source(solar, 0, 1.));
        assert_eq!(75. * source(Power, 0, 1.), 67.5);
        assert!(source(Power, 0, 0.78) < source(Power, 0, 1.));
    }

    #[test]
    fn limited_power_serves_later_homes_before_industry_in_map_order() {
        let n = 48;
        let mut t = Town {
            n,
            cells: vec![Cell::flat(Grass); n * n],
            sandbox: true,
            ..Town::default()
        };
        for x in 1..=38 {
            t.place(8 * n + x, Road).unwrap();
            t.place(8 * n + x, Project(catalog::find("wpipe").unwrap()))
                .unwrap();
        }
        t.place(7 * n + 1, Power).unwrap();
        t.place(9 * n + 1, Tower).unwrap();
        // Earlier rows of industrial lots must yield to later homes. The
        // lots drink all the water, so the plant runs short of cooling (T472)
        // and carries sixteen of these homes.
        for x in 2..=21 {
            for (row, k) in [(7, Factory), (9, Home)] {
                if k == Factory || x <= 17 {
                    let i = row * n + x;
                    t.place(i, k).unwrap();
                    t.cells[i].level = 3;
                }
            }
        }
        let s = t.supply();
        assert!((2..=17).all(|x| s.powered.contains(&(9 * n + x))));
        assert!((2..=21).all(|x| !s.powered.contains(&(7 * n + x))));
        for x in [16, 17] {
            t.place(9 * n + x, Clear).unwrap();
        }
        let reduced = t.supply();
        assert!(reduced.powered.contains(&(7 * n + 2)));
        assert!(!reduced.powered.contains(&(7 * n + 3)));
    }

    #[test]
    fn policy_factors_apply_to_the_relevant_consumers_only() {
        let mut t = Town::generate(72, 777, 1);
        t.policy.eco_reg = true;
        t.policy.critical_reserve = true;
        t.policy.water_conserve = true;
        let load = |k| t.policy_demand(k, 1., 1, 1., 1.);
        assert_eq!(load(Home), (1000, 900));
        assert_eq!(load(Shop), (912, 900));
        assert_eq!(load(Factory), (912, 1000));
        assert_eq!(load(Project(catalog::find("clinic").unwrap())), (950, 1000));
    }
}
