//! Separate distribution graphs. Each generator feeds one component, so a
//! generator sitting between two disconnected roads cannot duplicate power.
use super::*;

#[derive(Default)]
struct Grid {
    lines: HashSet<usize>,
    group: HashMap<usize, usize>,
    available: Vec<i32>,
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
        self.available[group] += amount;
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

    fn capacity(&self, i: usize, need: i32) -> Option<usize> {
        if !self.live.contains(&i) {
            return None;
        }
        let group = self.group[&i];
        (self.available[group] >= need).then_some(group)
    }
}

pub(super) struct Supply {
    pub served: Vec<bool>,
    pub powered: HashSet<usize>,
    pub sewer: HashSet<usize>,
    pub power: i32,
    pub water: i32,
    pub roads: i32,
    pub transport: i32,
}
impl Town {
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
            water: 0,
            roads: 0,
            transport: 0,
        };
        for i in self.occupied() {
            let k = self.cells[i].kind;
            if k.is_road() {
                electric.lines.insert(i);
                if classic {
                    water.lines.insert(i);
                }
                s.roads += k.road_cap();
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
                    "flyover" | "interchange" => s.roads += 8,
                    "light" | "oneway" | "bikeLane" | "busLane" => s.roads += 2,
                    "bus" | "tram" | "rail" => s.transport += 2,
                    _ => {}
                }
            }
        }
        let mut sources = HashSet::new();
        let mut raw = HashMap::<usize, i32>::new();
        let mut treatment = HashMap::<usize, i32>::new();
        let mut backup_power = HashMap::<usize, i32>::new();
        let mut backup_water = HashMap::<usize, i32>::new();
        for i in self.occupied() {
            let k = self.cells[i].kind;
            if self.incidents.contains_key(&i) {
                continue;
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
            if self.incidents.contains_key(&i) {
                continue;
            }
            let k = self.cells[i].kind;
            let (grid, amount) = match k {
                Power => (&mut electric, if classic { POWER } else { 75 }),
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
                        Class::Waste if e.id == "wasteIncinerator" && self.waste > 0 => {
                            (&mut electric, 80)
                        }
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
                let group = grid.connect(n, line, amount);
                if let Some(e) = k.entry() {
                    match e.id {
                        "riverIntake" | "groundwater" => *raw.entry(group).or_default() += e.value,
                        "waterTreatment" => *treatment.entry(group).or_default() += e.value,
                        _ => {}
                    }
                }
                s.served[i] = true;
            }
        }
        for (group, amount) in raw {
            water.available[group] +=
                amount.min(treatment.get(&group).copied().unwrap_or_default());
        }
        for i in self.occupied() {
            let k = self.cells[i].kind;
            let Some(e) = k.entry() else { continue };
            let (network, backup) = match e.id {
                "bess" | "pumpedStorage" => (&electric, &mut backup_power),
                "serviceReservoir" => (&water, &mut backup_water),
                _ => continue,
            };
            if let Some(&g) = footprint(i, n, k.size())
                .flat_map(|a| adjacent(a, n))
                .find_map(|j| network.group.get(&j))
            {
                *backup.entry(g).or_default() += e.value;
            }
        }
        // Batteries and reservoirs offset seasonal derating, never producing
        // power or treated water in an otherwise isolated district.
        for (g, cap) in electric.available.iter_mut().enumerate() {
            let ratio = if classic {
                100
            } else {
                [100, 90, 100, 85][self.season()]
            };
            let base = ((*cap as i64 * ratio) / 100) as i32;
            *cap = (*cap).min(base + backup_power.get(&g).copied().unwrap_or_default());
        }
        if self.weather == 4 && !classic {
            for (g, cap) in water.available.iter_mut().enumerate() {
                *cap = (*cap).min(*cap * 3 / 4 + backup_water.get(&g).copied().unwrap_or_default());
            }
        }
        electric.propagate(n);
        water.propagate(n);
        sewer.propagate(n);
        s.power = electric.available.iter().sum();
        s.water = water.available.iter().sum();
        let nominal = (s.power, s.water);
        let power_factor = self.policy.power * if self.hazard_days[8] > 0 { 1.2 } else { 1.0 };
        let water_factor = self.policy.water;
        for cap in &mut electric.available {
            *cap = (*cap as f32 / power_factor.max(0.1)).floor() as i32;
        }
        for cap in &mut water.available {
            *cap = (*cap as f32 / water_factor.max(0.1)).floor() as i32;
        }

        for i in self.occupied() {
            let c = self.cells[i];
            let k = c.kind;
            if k.is_road() {
                s.served[i] = electric.live.contains(&i);
                continue;
            }
            if sources.contains(&i) || self.incidents.contains_key(&i) {
                continue;
            }
            let size = self.towers.get(&i).copied().unwrap_or_else(|| k.size());
            let needs = k.zone().is_some()
                || (k
                    .entry()
                    .is_some_and(|e| !matches!(e.class, Class::Decor | Class::Park)));
            let (p, w) = if !needs {
                (0, 0)
            } else if classic {
                k.zone().map_or((1, 1), |z| LOAD[z])
            } else {
                (
                    (size as i32).max(1),
                    if self.towers.contains_key(&i) {
                        size as i32
                    } else {
                        1
                    },
                )
            };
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
            // Unbuilt zones are eligible on powered local streets and do
            // not reserve an entire district's capacity before anyone moves in.
            let reserve = classic || k.zone().is_none() || c.level > 0;
            if reserve {
                s.power -= p;
                s.water -= w;
            }
            if !needs {
                s.served[i] = nearby().any(street);
                continue;
            }
            let Some(a) = nearby()
                .filter(|&j| street(j))
                .find_map(|j| electric.capacity(j, p))
            else {
                continue;
            };
            let b = nearby().find_map(|j| water.capacity(j, w));
            if classic && b.is_none() {
                continue;
            }
            s.powered.insert(i);
            if reserve {
                electric.available[a] -= p;
            }
            if let Some(b) = b {
                if reserve {
                    water.available[b] -= w;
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
        // Capacity is floored above. Round usage up as well, so fractional
        // emergency demand never appears as spare capacity in the HUD.
        s.power = nominal.0 - ((nominal.0 - s.power) as f32 * power_factor).ceil() as i32;
        s.water = nominal.1 - ((nominal.1 - s.water) as f32 * water_factor).ceil() as i32;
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
