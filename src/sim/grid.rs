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

pub(super) struct Supply {
    pub served: Vec<bool>,
    pub powered: HashSet<usize>,
    pub sewer: HashSet<usize>,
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
// T471 L90314–22 and T487 L74100–08. Day, evening peak, night.
fn load_profile(c: Cell, size: usize, period: usize) -> f32 {
    let value = |d: f32, e: f32, n: f32| [d, e, n][period];
    let k = c.kind;
    let level = usize::from(c.level.clamp(1, 3)) - 1;
    match k {
        Home | Shop if size > 1 => {
            let base = match (k, size) {
                (Home, 3) => 12.,
                (Shop, 3) => 14.,
                _ => size as f32 * 0.8,
            };
            return base
                * value(1.02, 0.88, 0.52)
                * if k == Shop { value(1., 1.02, 1.05) } else { 1. };
        }
        Home => return [1., 1.55, 2.25][level] * value(0.68, 1.36, 0.88),
        Shop => return [1.25, 2.15, 3.70][level] * value(1.28, 0.84, 0.34) * value(1., 1.02, 1.05),
        Factory => return [1.6, 3.1, 5.2][level] * value(1.02, 1., 0.82) * value(1., 1.03, 1.10),
        Tower => return 1.6 * value(1., 1., 0.92),
        Park => return 0.2 * value(1.02, 0.88, 0.52 * 0.78),
        Office => return 0.8 * value(1.02, 0.88, 0.52),
        _ => {}
    }
    let id = k.id();
    let base = match id {
        "bess" | "pumpedStorage" | "hvSubstation" => return 0.,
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
        "megahosp" | "resort" | "techpark" | "shipyard" | "desalination" | "waterTreatment" => 10.,
        "grandStation" | "sportsComplex" | "foodPlant" | "fertplant" | "distributionCenter" => 7.,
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
    };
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
    if matches!(
        id,
        "desalination"
            | "pumpStation"
            | "riverIntake"
            | "groundwater"
            | "waterTreatment"
            | "boosterStation"
            | "advancedSewage"
            | "sewerLift"
            | "reclaimedWater"
    ) {
        v *= 0.35 + 0.45 * 0.85;
    }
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
fn dispatch_cost(units: &mut [Generator], mut draw: [i64; 3]) -> i64 {
    units.sort_unstable_by_key(|u| (u.order, u.root));
    let mut cost = [0i64; 3];
    for g in units {
        for period in 0..3 {
            let take = draw[period].min(g.output[period]);
            draw[period] -= take;
            cost[period] += take * g.cost;
        }
    }
    // Per-pool, per-period cost is rounded before citywide aggregation.
    cost.into_iter().map(|q| (q + 5000) / 10000).sum()
}

// T471 evening availability (90323–39), before incident derating.
fn generation(k: Kind, season: usize, weather: u8, organic: u32, cooling: f32, waste: bool) -> f32 {
    if k == Power {
        return 0.9 * cooling;
    }
    match k.id() {
        "solar" | "solarFarm" => 0.10 * [1., 1.08, 1., 0.78][season],
        "wind" => {
            (match weather {
                2 => 1.05,
                1 => 0.88,
                _ => 0.72,
            }) * [1., 0.82, 1., 1.12][season]
        }
        "offshoreWind" => {
            (match weather {
                2 => 1.08,
                1 => 0.98,
                _ => 0.82,
            }) * [1., 1., 1., 1.10][season]
        }
        "nuclear" | "smr" => 0.95 * cooling,
        "geo" => 0.96,
        "hydro" => {
            if weather == 4 {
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
        "ccgt" => 0.94 * cooling,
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
            served: vec![false; self.cells.len()],
            powered: HashSet::new(),
            sewer: HashSet::new(),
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
        let mut expected_water = 0.;
        let mut nameplate = HashMap::<usize, i64>::new();
        let mut control = HashSet::new();
        let mut raw = HashMap::<usize, i32>::new();
        let mut treatment = HashMap::<usize, i32>::new();
        let mut backup_power = HashMap::<usize, i32>::new();
        let mut backup_water = HashMap::<usize, i32>::new();
        for i in self.occupied() {
            let k = self.cells[i].kind;
            if self.availability(i) <= 0. {
                continue;
            }
            if !classic {
                if matches!(k.id(), "farm" | "bigFarm" | "greenhouse" | "compost") {
                    organic += 1;
                }
                if k.zone().is_some() && self.cells[i].level > 0 {
                    expected_water += 1.;
                }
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
            let near = footprint(i, n, k.size())
                .flat_map(|a| adjacent(a, n))
                .chain(footprint(i, n, k.size()))
                .find(|a| grid.lines.contains(a));
            if let Some(line) = near {
                let delivered = |v: i32| (v as f32 * self.availability(i)).round() as i32;
                let generator = k == Power
                    || k.entry()
                        .is_some_and(|e| e.class == Class::Power || e.id == "wasteIncinerator");
                let group = grid.connect(n, line, if generator { 0 } else { delivered(amount) });
                if generator {
                    generators.push((i, group, amount));
                    cooling_need += if k == Power {
                        5.
                    } else {
                        match k.id() {
                            "nuclear" => 20.,
                            "ccgt" => 10.,
                            "smr" => 8.,
                            _ => 0.,
                        }
                    };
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
        for (group, amount) in raw {
            water.available[group] +=
                i64::from(amount.min(treatment.get(&group).copied().unwrap_or_default()));
        }
        for i in self.occupied() {
            let k = self.cells[i].kind;
            let Some(e) = k.entry() else { continue };
            if e.id == "gridControl"
                && self.availability(i) > 0.2
                && let Some(&g) = around(i, n, k.size(), 2).find_map(|j| electric.group.get(&j))
            {
                control.insert(g);
            }
            let (network, backup) = match e.id {
                "bess" | "pumpedStorage" => (&electric, &mut backup_power),
                "serviceReservoir" => (&water, &mut backup_water),
                _ => continue,
            };
            if let Some(&g) = footprint(i, n, k.size())
                .flat_map(|a| adjacent(a, n))
                .find_map(|j| network.group.get(&j))
            {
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
        electric.propagate(n);
        water.propagate(n);
        sewer.propagate(n);
        // T472 (90501): cooling water uses a share of spare treated water.
        // Estimate the spare from the native water graph before evening loads.
        let spare = (water.available.iter().sum::<i64>() as f32 - expected_water).max(0.);
        let cooling = if cooling_need > 0. {
            0.78 + 0.22 * (spare * 0.2 / cooling_need).min(1.)
        } else {
            1.
        };
        let mut supply: Vec<Vec<Generator>> =
            (0..electric.available.len()).map(|_| Vec::new()).collect();
        for (i, g, v) in generators {
            let factor = if classic {
                1.
            } else {
                generation(
                    self.cells[i].kind,
                    self.season(),
                    self.weather,
                    organic,
                    cooling,
                    self.waste > 0,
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
                        let wx = match self.weather {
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
                supply[g].push(Generator {
                    root: i,
                    order,
                    cost,
                    output,
                });
            }
        }
        for (g, backup) in backup_power {
            let cap = &mut electric.available[g];
            let before = *cap;
            *cap = (*cap + i64::from(backup) * 1000).min(nameplate[&g].max(*cap));
            if !classic && *cap > before {
                supply[g].push(Generator {
                    root: 0,
                    order: 6,
                    cost: 0,
                    output: [0, *cap - before, *cap - before],
                });
            }
        }
        let capacity = electric.available.iter().sum::<i64>();
        s.water = water.available.iter().sum::<i64>() as i32;
        // Reserve in thousandths, rounding the district total only once.
        // A one-unit household must not lose its 10% conservation saving.
        let (mut used_power, mut used_water) = (0i64, 0i64);
        let power_factor = self.policy.power * if self.hazard_days[8] > 0 { 1.2 } else { 1.0 };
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
                    // L90406–08: peak priority does not apply at night. Use
                    // actual pool dispatch and the original service quantity.
                    let available = supply[g].iter().map(|unit| unit.output[2]).sum::<i64>();
                    served_lights += night_service(service, offpeak[g][1], available);
                    lighting[g] = amount;
                    demand[g] += amount;
                    peak[g] += amount as f64 / 1000.;
                    used_power += amount;
                }
                // T471 L90364, L90399, L90403–04. Legacy pools distribute
                // the two-decimal dispatch, not nameplate or available supply.
                // Preserve the full physical amount for GPT-004 districts.
                // L90410: the dispatch is billed before load shedding.
                operating +=
                    dispatch_cost(&mut supply[g], [offpeak[g][0], demand[g], offpeak[g][1]]);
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
                let Some(a) = nearby()
                    .filter(|&j| {
                        street(j) || (!classic && k.zone().is_none() && electric.live.contains(&j))
                    })
                    .filter_map(|j| electric.candidate(i, n, size, j, if reserve { p } else { 0 }))
                    .min()
                    .map(|(_, g)| g)
                else {
                    continue;
                };
                let b = nearby().find_map(|j| water.capacity(j, w));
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
                        }
                    }
                }
            }
        }
        s.power = ((capacity - used_power) as f64 / 1000.).round() as i32;
        s.water -= ((used_water + 999) / 1000) as i32;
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
        let mut units = [
            Generator {
                root: 0,
                order: 4,
                cost: 100,
                output: [2000; 3],
            },
            Generator {
                root: 1,
                order: 0,
                cost: 10,
                output: [2000, 1000, 0],
            },
        ];
        // Day all solar, evening 1 solar + 1 thermal, night capped at 2.
        assert_eq!(dispatch_cost(&mut units, [2000, 2000, 8000]), 2 + 11 + 20);
        assert_eq!(dispatch_cost(&mut [], [2500; 3]), 0);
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
        let source = |k, season, cooling| generation(k, season, 0, 0, cooling, false);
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
        // Earlier rows of industrial lots must yield to later homes.
        for x in 2..=21 {
            for (row, k) in [(7, Factory), (9, Home)] {
                let i = row * n + x;
                t.place(i, k).unwrap();
                t.cells[i].level = 3;
            }
        }
        let s = t.supply();
        assert!((2..=21).all(|x| s.powered.contains(&(9 * n + x))));
        assert!((2..=21).all(|x| !s.powered.contains(&(7 * n + x))));
        t.place(9 * n + 21, Clear).unwrap();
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
