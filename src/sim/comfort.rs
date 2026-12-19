//! Ordinary RCI dwelling happiness. See Lab L92784–92914 and L93046–55.
//! Keep the local values until after the last clamp, including for upgrades.
use super::*;

pub(super) struct HomeInput {
    pub land: f64,
    pub pollution: u8,
    pub powered: bool,
    pub served: bool,
    pub sewer: bool,
}

#[derive(Default)]
struct Surroundings {
    parks: u8,
    services: u64,
    noise: u8,
}

// L90557–81. Each amenity gives its bonus once, with an extra bonus for
// multiple parks. A large building's coverage starts at the root tile.
const AMENITIES: &[(&str, usize, f64)] = &[
    ("playground", 4, 0.035),
    ("botanical", 10, 0.10),
    ("rdec", 2, 0.03),
    ("bus", 6, 0.04),
    ("stad", 10, 0.08),
    ("sportsComplex", 16, 0.11),
    ("museum", 8, 0.05),
    ("faithCenter", 8, 0.06),
    ("kindergarten", 6, 0.03),
    ("seniorCenter", 6, 0.03),
    ("market", 5, 0.02),
    ("dogpark", 4, 0.025),
    ("icerink", 6, 0.02),
    ("skatepark", 5, 0.025),
    ("pool", 6, 0.02),
    ("chapel", 5, 0.02),
    ("vetclinic", 5, 0.02),
    ("cgarden", 4, 0.015),
    ("centralpark", 8, 0.05),
    ("grandPark", 12, 0.07),
    ("cultureComplex", 16, 0.08),
    ("adminCampus", 16, 0.06),
    ("researchCampus", 18, 0.03),
    ("civiccenter", 9, 0.04),
    ("theater", 7, 0.05),
    ("cinema", 6, 0.04),
    ("library", 6, 0.04),
    ("post", 8, 0.03),
    ("bank", 5, 0.0),
];

fn amenity(id: &str) -> &str {
    match id {
        "villageHall" => "civiccenter",
        "highStreetPost" => "post",
        "municipalBaths" | "victorianBathsComplex014" | "bathsSwimmingHall014" => "pool",
        "regionalNaturalHistory010" | "heritageCountryManor014" => "museum",
        "manorConservatory014" => "botanical",
        "manorStableCourt014" => "centralpark",
        "edwardianTheatre013" => "theater",
        _ => id,
    }
}

// L90621–38. A separate noise field avoids counting road/industrial
// effects twice. The stencil is needed only on existing residences.
fn noise_source(id: &str) -> Option<(usize, f64)> {
    Some(match id {
        "airport" => (8, 50.),
        "stad" => (5, 26.),
        "sportsComplex" => (6, 30.),
        "amuse" => (5, 28.),
        "grandMall" => (4, 22.),
        "station" => (4, 20.),
        "grandStation" | "containerLogistics" => (5, 24.),
        "wasteIncinerator" | "distributionCenter" | "fuelDepot" | "steelYard" => (4, 18.),
        "ferriswheel" => (3, 16.),
        "intermodalHub" => (6, 28.),
        "gasDepot" => (4, 16.),
        "bulkTerminal" => (6, 30.),
        "containerPort" => (7, 36.),
        "dolphinarium" => (3, 14.),
        "festivalMarket" => (2, 12.),
        _ => return None,
    })
}

fn stamp(t: &Town, homes: &mut HashMap<usize, Surroundings>, i: usize, k: Kind) {
    let id = amenity(k.id());
    let park = k == Park
        || matches!(
            id,
            "basketballCourt" | "tennisCourt" | "playground" | "shelterPark"
        );
    let service = AMENITIES.iter().position(|a| a.0 == id);
    let noise = noise_source(id);
    let r = service
        .map_or(0, |j| AMENITIES[j].1)
        .max(noise.map_or(0, |a| a.0))
        .max(if park { 4 } else { 0 });
    if r == 0 {
        return;
    }
    for j in around(i, t.n, 1, r) {
        let Some(h) = homes.get_mut(&j) else { continue };
        let d = (i % t.n).abs_diff(j % t.n).max((i / t.n).abs_diff(j / t.n));
        if park && d <= 4 {
            h.parks = h.parks.saturating_add(1);
        }
        if let Some(k) = service
            && d <= AMENITIES[k].1
        {
            h.services |= 1 << k;
        }
        if let Some((radius, p)) = noise
            && d <= radius
        {
            h.noise = h
                .noise
                .saturating_add((p * (1. - d as f64 / (radius + 1) as f64)).round() as u8);
        }
    }
}

// L74816–69, L74898–74928 and L95392–95411. Seed a single road BFS.
// Each facility pools the capacity of roads touching its footprint.
#[derive(Default)]
struct District {
    capacity: f64,
    residents: f64,
    positions: f64,
}
#[derive(Default)]
struct Sanitation {
    roads: HashMap<usize, (usize, usize)>,
    districts: Vec<District>,
    positions: f64,
    capacity: f64,
}

fn frontage(t: &Town, i: usize) -> impl Iterator<Item = usize> + '_ {
    let side = t
        .towers
        .get(&i)
        .copied()
        .unwrap_or_else(|| t.cells[i].kind.size());
    footprint(i, t.n, side)
        .flat_map(move |j| adjacent(j, t.n))
        .filter(|&j| t.cells[j].kind.is_road())
}
impl Sanitation {
    fn build(t: &Town, formal: bool, disposal: i32) -> Self {
        let mut out = Self::default();
        let mut links: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut seeds = Vec::new();
        let mut distance = VecDeque::new();
        for i in t.occupied() {
            let cap = match t.cells[i].kind.id() {
                "dump" => 40.,
                "wasteIncinerator" => 100.,
                "recycling" => 30.,
                "compost" => 60.,
                "upcycle" => 40.,
                _ => continue,
            };
            if !formal {
                out.capacity += cap;
                if !matches!(t.cells[i].kind.id(), "dump" | "wasteIncinerator") {
                    continue;
                }
            }
            let mut roads = frontage(t, i);
            let Some(first) = roads.next() else { continue };
            seeds.push((first, cap));
            distance.push_back(first);
            for j in roads {
                links.entry(first).or_default().push(j);
                links.entry(j).or_default().push(first);
                distance.push_back(j);
            }
        }
        if !formal && out.capacity == 0. {
            out.capacity = f64::from(disposal);
        }
        for (first, cap) in seeds {
            if formal {
                out.capacity += cap;
            }
            let id = if let Some(&(_, id)) = out.roads.get(&first) {
                id
            } else {
                let id = out.districts.len();
                out.districts.push(District::default());
                let mut stack = vec![first];
                while let Some(i) = stack.pop() {
                    if out.roads.insert(i, (usize::MAX, id)).is_some() {
                        continue;
                    }
                    stack.extend(adjacent(i, t.n).filter(|&j| t.cells[j].kind.is_road()));
                    stack.extend(links.get(&i).into_iter().flatten().copied());
                }
                id
            };
            out.districts[id].capacity += cap;
        }
        for i in &distance {
            out.roads.get_mut(i).unwrap().0 = 0;
        }
        while let Some(i) = distance.pop_front() {
            let next = out.roads[&i].0 + 1;
            for j in adjacent(i, t.n) {
                if let Some((d, _)) = out.roads.get_mut(&j)
                    && next < *d
                {
                    *d = next;
                    distance.push_back(j);
                }
            }
        }
        out
    }
    fn route(&self, t: &Town, i: usize) -> Option<(usize, usize)> {
        frontage(t, i)
            .filter_map(|j| self.roads.get(&j).copied())
            .min()
    }
}

/// T445, T452. Today's rounds of the refuse trucks, as the mayor reads them.
#[derive(Default)]
pub(in crate::sim) struct Collection {
    map: Sanitation,
    demand: Vec<f64>,
    pub total: f64,
    /// Refuse on a street that no facility reaches, and without any street.
    pub dead: f64,
    pub roadless: f64,
    pub overflow: f64,
    pub overloaded: usize,
    /// Separate street networks, with or without a facility.
    pub districts: usize,
    /// Facilities without a street, and homes or firms that nobody visits.
    pub offline: Vec<usize>,
    pub missed: Vec<usize>,
}
impl Collection {
    pub fn survey(
        t: &Town,
        residents: &BTreeMap<usize, i32>,
        staff: &super::market::Payroll,
    ) -> Self {
        let map = Sanitation::build(t, true, 0);
        let mut out = Self {
            demand: vec![0.; map.districts.len()],
            ..Self::default()
        };
        let rate = if t.policy.garbage < 1. { 0.85 } else { 1. };
        for i in t.occupied() {
            let c = t.cells[i];
            let housing = c.kind == Home && c.level > 0
                || c.kind.entry().is_some_and(|e| e.class == Class::Housing);
            let client = housing || matches!(c.kind, Shop | Factory) && c.level > 0;
            if matches!(
                c.kind.id(),
                "dump" | "wasteIncinerator" | "recycling" | "compost" | "upcycle"
            ) && frontage(t, i).next().is_none()
            {
                out.offline.push(i);
            }
            if !client {
                continue;
            }
            let route = map.route(t, i);
            if route.is_none() {
                out.missed.push(i);
            }
            let made = if housing {
                f64::from(residents.get(&i).copied().unwrap_or(0)) * 0.05
            } else if c.kind == Factory {
                staff.iter().find(|q| q.0 == i).map_or(0., |q| q.2) * 0.08
            } else {
                0.
            } * rate;
            out.total += made;
            match route {
                Some((_, d)) => out.demand[d] += made,
                None if frontage(t, i).next().is_some() => out.dead += made,
                None => out.roadless += made,
            }
        }
        out.overflow = out.dead;
        for (d, &q) in map.districts.iter().zip(&out.demand) {
            out.overflow += (q - d.capacity).max(0.);
            out.overloaded += usize::from(d.capacity > 0. && q > d.capacity + 1e-9);
        }
        let mut seen: HashSet<usize> = map.roads.keys().copied().collect();
        out.districts = map.districts.len();
        for i in t.occupied() {
            if !t.cells[i].kind.is_road() || !seen.insert(i) {
                continue;
            }
            out.districts += 1;
            let mut stack = vec![i];
            while let Some(i) = stack.pop() {
                stack.extend(
                    adjacent(i, t.n).filter(|&j| t.cells[j].kind.is_road() && seen.insert(j)),
                );
            }
        }
        out.map = map;
        out
    }
    /// The network that runs over most: its number, load and overflow.
    pub fn worst(&self) -> Option<(usize, f64, f64)> {
        let mut worst: Option<(usize, f64, f64)> = None;
        for (id, (d, &q)) in self.map.districts.iter().zip(&self.demand).enumerate() {
            let load = q / d.capacity;
            if d.capacity > 0. && q > d.capacity && worst.is_none_or(|w| load > w.1) {
                worst = Some((id, load, q - d.capacity));
            }
        }
        worst
    }
    pub fn capacity(&self) -> f64 {
        self.map.capacity
    }
    pub fn reaches(&self, road: usize) -> bool {
        self.map.roads.contains_key(&road)
    }
    /// A site of that size stands on a street of the network.
    pub fn touches(&self, t: &Town, i: usize, size: usize, id: usize) -> bool {
        footprint(i, t.n, size)
            .flat_map(|j| adjacent(j, t.n))
            .any(|j| self.map.roads.get(&j).is_some_and(|q| q.1 == id))
    }
}

// T505, L107247–252, 107271, 107281. District housing stress is a
// previous-close input, not a citywide surcharge. Keep the unrounded stock.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Neighbourhood {
    bond: f64,
    incumbents: f64,
    risk: f64,
}

fn milli(v: f64) -> f64 {
    (v * 1000.).round() / 1000.
}
impl Neighbourhood {
    pub(super) fn valid(&self) -> bool {
        [self.bond, self.incumbents, self.risk]
            .into_iter()
            .all(|v| (0.0..=1.).contains(&v))
    }
    fn adjustment(&self) -> f64 {
        self.risk * 0.018 - milli(self.bond) * 0.004
    }
}

pub(super) fn block(i: usize, n: usize) -> usize {
    let w = Town::mobility_width(n);
    i / n / w * w * n + i % n / w * w
}

#[derive(Default)]
pub(super) struct Group {
    pub(super) people: f64,
    pub(super) incomes: [f64; 3],
    pub(super) costs: f64,
    pub(super) buying: f64,
    pub(super) access: f64,
    pub(super) opportunity: Option<f64>,
    institutions: f64,
    count: usize,
}

impl Group {
    /// L107249. A public building that employs someone this morning.
    pub(super) fn institution(&mut self, id: &str) {
        self.count += 1;
        self.institutions += match id {
            "school" | "library" | "university" | "grandlib" | "kindergarten" | "highschool"
            | "unicampus" | "civiccenter" | "cultureComplex" | "adminCampus" | "researchCampus" => {
                1.15
            }
            "botanical" | "faithCenter" | "seniorCenter" | "market" | "dogpark" | "centralpark"
            | "basketballCourt" | "tennisCourt" | "playground" | "shelterPark" | "grandPark" => 1.,
            _ => 0.55,
        };
    }
    pub(super) fn cohesion(&self) -> f64 {
        (0.10 + self.institutions / (2 + self.count) as f64).min(1.)
    }
    fn observe(&self, previous: Option<Neighbourhood>) -> Neighbourhood {
        let shares = self.incomes.map(|q| q / self.people);
        let diversity = ((1. - shares.iter().map(|a| a * a).sum::<f64>()) * 1.5).clamp(0., 1.);
        let inst = self.cohesion();
        let stay = previous.map_or(1., |p| p.incumbents);
        let new = milli(0.40 + stay * 0.28 + inst * 0.14 - diversity * 0.06);
        let bond = previous.map_or(new, |p| p.bond * 0.94 + new * 0.06);
        let cost = self.costs / self.people;
        let access = self.access / self.people;
        // L107252. Use the income-weighted opportunity score independently
        // of the accessibility term. They represent different quantities.
        let avg = self.opportunity.unwrap_or(access);
        let pressure =
            ((avg - 0.62) * 0.9 + (cost - 1.).max(0.) * 0.45 + access * 0.12).clamp(0., 1.);
        let low = (self.buying / self.people * 0.78).clamp(0., 1.);
        let risk = (pressure * shares[0] * (1. - low) + (cost - 1.15).max(0.) * 0.12).clamp(0., 1.);
        Neighbourhood {
            bond,
            incumbents: (stay - risk * 0.008 + 0.0015 * (1. - risk)).clamp(0.25, 1.),
            risk: milli(risk),
        }
    }
}

pub(super) fn update_neighbours(t: &Town, next: &mut MarketState, groups: BTreeMap<usize, Group>) {
    let day = t.day;
    // T505 and T506 each rebuild on day 5. T507 and T509 invoke both
    // on day 7. Coincident settlements use the updated stock each time.
    // T508 also refreshes innovation seven days after first settlement.
    let passes = 2 * usize::from(day.is_multiple_of(5))
        + 4 * usize::from(day.is_multiple_of(7))
        + 2 * usize::from(day.saturating_sub(2).is_multiple_of(7));
    if passes == 0 && !next.neighbours.is_empty() {
        return;
    }
    let old = std::mem::take(&mut next.neighbours);
    for (i, g) in groups {
        let mut district = g.observe(old.get(&i).copied());
        for _ in 1..passes {
            district = g.observe(Some(district));
        }
        next.neighbours.insert(i, district);
    }
}

#[cfg(test)]
#[test]
fn t505_block_stocks_reduce_stress_until_displacement() {
    let mut g = Group {
        people: 100.,
        incomes: [72., 25., 3.],
        costs: 100.,
        buying: 75.,
        ..Default::default()
    };
    let a = g.observe(None);
    assert_eq!(a.bond, 0.656);
    assert_eq!(a.adjustment(), -0.002624);
    g.costs = 180.;
    g.access = 90.;
    let b = g.observe(Some(a));
    assert!(b.risk > 0. && b.incumbents < a.incumbents && b.adjustment() > 0.);
    assert!(b.valid());
}

// T454 L91124-59. Pipe components share capacity, but effective reach
// starts only at a working pump. Keep this sparse even on million-cell maps.
#[derive(Default)]
pub(crate) struct Drainage {
    n: usize,
    factor: f64,
    pipes: HashMap<usize, (usize, u16)>,
    allocation: HashMap<usize, Option<(usize, bool)>>,
    load: Vec<f64>,
    demand: Vec<f64>,
    capacity: Vec<f64>,
    outlet: Vec<bool>,
    /// Today's storm water, and the part that meets a main without a pump.
    pub(in crate::sim) total: f64,
    pub(in crate::sim) dead: f64,
}
impl Drainage {
    /// Buildings without any main nearby, and the sum of their columns and rows.
    pub(in crate::sim) fn undrained(&self, t: &Town) -> (usize, (usize, usize)) {
        self.allocation
            .iter()
            .filter(|&(&i, a)| a.is_none() && !t.cells[i].kind.is_road())
            .fold((0, (0, 0)), |(n, (x, y)), (&i, _)| {
                (n + 1, (x + i % self.n, y + i / self.n))
            })
    }
    /// Mains within reach of a working pump, district by district.
    pub(in crate::sim) fn live(&self) -> Vec<usize> {
        let mut cells: Vec<_> = self
            .pipes
            .iter()
            .filter(|q| q.1.1 <= 90)
            .map(|(&i, &(d, _))| (d, i))
            .collect();
        cells.sort_unstable();
        cells.into_iter().map(|q| q.1).collect()
    }
    /// The most loaded district: its mains, whether it has an outlet, and
    /// whether it runs over.
    pub(in crate::sim) fn worst(&self) -> Option<(Vec<usize>, bool, bool)> {
        let mut worst = None;
        for (d, &load) in self.load.iter().enumerate() {
            if self.demand[d] > 0. && worst.is_none_or(|w: usize| load > self.load[w]) {
                worst = Some(d);
            }
        }
        let d = worst?;
        let mut cells: Vec<_> = self
            .pipes
            .iter()
            .filter(|q| q.1.0 == d)
            .map(|q| *q.0)
            .collect();
        cells.sort_unstable();
        Some((cells, self.outlet[d], self.load[d] > 1.))
    }
    pub(in crate::sim) fn overflow(&self) -> f64 {
        self.demand
            .iter()
            .zip(&self.capacity)
            .map(|(d, c)| (d - c).max(0.))
            .sum()
    }
    fn district(&self, i: usize, radius: usize) -> Option<(usize, bool)> {
        if self.pipes.is_empty() {
            return None;
        }
        around(i, self.n, 1, radius)
            .filter_map(|j| {
                let &(d, hops) = self.pipes.get(&j)?;
                let dx = (i % self.n).abs_diff(j % self.n);
                let dy = (i / self.n).abs_diff(j / self.n);
                Some((hops > 90, dx.max(dy), hops, d))
            })
            .min()
            .map(|(dead, _, _, d)| (d, !dead))
    }

    fn penalty(&self, i: usize) -> f64 {
        if self.factor == 0. {
            return 0.;
        }
        let Some(&Some((d, true))) = self.allocation.get(&i) else {
            return (0.025 * self.factor + 0.018).min(0.065);
        };
        let load = self.load[d];
        if load > 1. {
            (0.025 + (load - 1.) * 0.05).min(0.08)
        } else if load >= 0.85 {
            0.012
        } else {
            0.
        }
    }

    pub(crate) fn severity(&self, i: usize) -> f64 {
        match self.allocation.get(&i) {
            None => 0.,
            Some(Some((d, true))) => {
                let load = self.load[*d];
                if load > 1. {
                    (0.55 + (load - 1.)).min(1.4)
                } else {
                    0.
                }
            }
            _ => 0.75,
        }
    }

    pub(crate) fn clear_chance(&self, i: usize, urban: bool) -> f64 {
        let district = self
            .allocation
            .get(&i)
            .copied()
            .unwrap_or_else(|| self.district(i, 2));
        let Some((d, _)) = district else {
            return if urban { 0.08 } else { 0.15 };
        };
        let load = self.load[d];
        if !urban {
            if load < 1. { 0.28 } else { 0.15 }
        } else if load < 0.85 {
            0.62
        } else if load <= 1. {
            0.40
        } else {
            0.10
        }
    }
}

impl Town {
    pub(crate) fn runoff(&self) -> Drainage {
        let n = self.n;
        let mut out = Drainage {
            n,
            ..Default::default()
        };
        let rain = match self.weather_code() {
            1 => 1.,
            2 => 1.8,
            _ => 0.,
        };
        if !self.disasters || (rain == 0. && self.recovery.flood.is_empty()) {
            return out;
        }
        out.factor =
            rain * (1. + (f64::from(self.recovery.rain.saturating_sub(2)) * 0.08).min(0.55));
        let pipes: BTreeSet<_> = self
            .layered_sites()
            .filter(|&i| self.has(i, "wpipe"))
            .collect();
        let pump = |j: usize| self.cells[j].kind.id() == "pumpStation";
        let mut capacities = Vec::new();
        let mut sources = VecDeque::new();
        for &start in &pipes {
            if out.pipes.contains_key(&start) {
                continue;
            }
            let d = capacities.len();
            let mut stack = vec![start];
            let mut pumps = BTreeSet::new();
            let mut outlet = false;
            while let Some(i) = stack.pop() {
                if out.pipes.contains_key(&i) {
                    continue;
                }
                out.pipes.insert(i, (d, u16::MAX));
                for j in adjacent(i, n) {
                    outlet |= self.under(j).kind == Water;
                    if pipes.contains(&j) {
                        stack.push(j);
                    }
                    if pump(j) && pumps.insert(j) {
                        stack.extend(adjacent(j, n).filter(|k| pipes.contains(k)));
                    }
                }
            }
            let mut capacity = 0.;
            if outlet {
                for j in pumps {
                    let availability = f64::from(self.availability(j));
                    if availability <= 0.02 {
                        continue;
                    }
                    capacity += 60. * availability;
                    sources.extend(
                        adjacent(j, n)
                            .filter(|k| pipes.contains(k))
                            .map(|k| (k, 0u16)),
                    );
                }
            }
            capacities.push(capacity);
            out.outlet.push(outlet);
        }
        while let Some((i, hop)) = sources.pop_front() {
            let Some((_, distance)) = out.pipes.get_mut(&i) else {
                continue;
            };
            if hop >= *distance {
                continue;
            }
            *distance = hop;
            if hop < 90 {
                sources.extend(adjacent(i, n).map(|j| (j, hop + 1)));
            }
        }
        out.demand.resize(capacities.len(), 0.);
        if rain > 0. {
            let mut green = HashSet::new();
            if !pipes.is_empty() {
                for i in self.occupied() {
                    let kind = self.cells[i].kind;
                    let radius = match kind.id() {
                        "centralpark" => 8,
                        "grandPark" => 12,
                        _ if kind == Park => 4,
                        _ => continue,
                    };
                    green.extend(around(i, n, 1, radius));
                }
            }
            for i in self.occupied() {
                let c = self.cells[i];
                let k = c.kind;
                let road = k.is_road();
                if pump(i) || k.zone().is_some() && c.level == 0 {
                    continue;
                }
                let a = out.district(i, if road { 1 } else { 2 });
                out.allocation.insert(i, a);
                let base = match k {
                    _ if road => 0.06,
                    Home => 0.38,
                    Shop | Office => 0.52,
                    Factory | Power | Tower => 0.68,
                    Park => 0.10,
                    _ => match k.entry().map(|e| e.class) {
                        Some(Class::Housing) => 0.38,
                        Some(Class::Commerce | Class::Office) => 0.52,
                        Some(Class::Power | Class::Water | Class::Industry) => 0.68,
                        Some(Class::Park) => 0.10,
                        Some(Class::Food) => 0.16,
                        _ => 0.30,
                    },
                };
                let area = k.size().clamp(1, 3).pow(2);
                let relief = if !green.contains(&i) {
                    1.
                } else if road {
                    0.78
                } else {
                    0.72
                };
                let water = base * (1. + (area - 1) as f64 * 0.22) * relief * out.factor;
                out.total += water;
                let Some((d, live)) = a else { continue };
                out.demand[d] += water;
                if !live && capacities[d] <= 0. {
                    out.dead += water;
                }
            }
        }
        out.load = out
            .demand
            .iter()
            .zip(&capacities)
            .map(|(&load, &cap)| if cap > 0. { load / cap } else { f64::INFINITY })
            .collect();
        out.capacity = capacities;
        out
    }
}

struct HomeMood {
    i: usize,
    h: f64,
    burden: f64,
    rebate: f64,
    pickup: Option<(usize, usize)>,
}
pub(super) struct Moods<'a> {
    t: &'a Town,
    pop: i32,
    season: usize,
    sewage: bool,
    drainage: Drainage,
    nearby: HashMap<usize, Surroundings>,
    sanitation: Sanitation,
    grief: HashSet<usize>,
    homes: Vec<HomeMood>,
}

impl<'a> Moods<'a> {
    pub(super) fn new(t: &'a Town, pop: i32, disposal: i32, season: usize) -> Self {
        let mut nearby: HashMap<_, _> = t
            .occupied()
            .filter(|&i| {
                t.cells[i].kind == Home && t.cells[i].level > 0 && !t.towers.contains_key(&i)
            })
            .map(|i| (i, Surroundings::default()))
            .collect();
        let mut sewage = false;
        let drainage = t.runoff();
        if !nearby.is_empty() {
            for i in t.occupied() {
                let k = t.cells[i].kind;
                if k.id() == "sewage" {
                    sewage = true;
                }
                if k == Park || matches!(k, Project(_)) {
                    stamp(t, &mut nearby, i, k);
                }
            }
            for i in t.layered_sites() {
                for &id in t.layers(i) {
                    stamp(t, &mut nearby, i, Project(id));
                }
            }
        }
        let sanitation = Sanitation::build(t, pop >= 500, disposal);
        Self {
            t,
            pop,
            season,
            sewage,
            drainage,
            nearby,
            sanitation,
            grief: t.grief(),
            homes: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, i: usize, v: HomeInput) {
        let t = self.t;
        let env = self.nearby.remove(&i).unwrap_or_default();
        let (density, wealth) = t.market.plots.get(&i).copied().unwrap_or((3, 1));
        let sensitivity = [0.5, 1., 2.][wealth as usize];
        let road = market::road_class(t, i, 1) as usize;
        let mut h = 0.62 + t.event_happy() + [0., 0.05, 0.02, 0., -0.05, -0.12][road];
        h += match env.parks {
            0 => 0.,
            1 => 0.16,
            _ => 0.22,
        };
        let mut bank = false;
        let mut bus = false;
        let mut stadium = false;
        for (bit, &(name, _, bonus)) in AMENITIES.iter().enumerate() {
            if env.services & (1 << bit) == 0 {
                continue;
            }
            match name {
                "bank" => bank = true,
                "bus" => bus = true,
                "stad" => stadium = true,
                "sportsComplex" if stadium => h -= 0.08,
                "icerink" if self.season == 3 => h += 0.03,
                "pool" if self.season == 1 => h += 0.03,
                _ => {}
            }
            h += bonus;
        }
        let mut factories = 0;
        let mut power = 0;
        let mut crime = 0;
        for j in around(i, t.n, 1, 4) {
            let c = t.cells[j];
            if c.kind == Factory
                && c.level > 0
                && (i % t.n).abs_diff(j % t.n).max((i / t.n).abs_diff(j / t.n)) <= 3
            {
                factories += 1;
            }
            if c.kind == Power {
                power += 1;
            }
            if c.kind.zone().is_some() && c.level > 0 && t.recovery.crime.contains(&j) {
                crime += 1;
            }
        }
        h -= f64::from(factories) * 0.09;
        h -= f64::from(power) * 0.18;
        h -= f64::from(v.pollution) * 0.006 * sensitivity;
        h -= f64::from(env.noise) * 0.004 * sensitivity;
        if t.high_rank >= 25 {
            h += 0.02;
        }
        h += f64::from(t.policy.happy) / 100.;
        h -= (0.03 * f64::from(t.congestion(i))).min(0.15);
        h -= f64::from(crime) * 0.05 * sensitivity;
        let commute = t.commute.get(&i).copied().unwrap_or(0.);
        h -= commute;
        h -= self.drainage.penalty(i);
        // L90508. Only the disconnected/D and fully served cases
        // are represented by the current binary utility input.
        if !v.served {
            h -= 0.20;
        }
        // T38 illness is distinct from the T137 plague tax suspension.
        if self.grief.contains(&i) {
            h -= 0.10;
        }
        if t.deaths.contains_key(&i) {
            h -= 0.55;
        }
        if t.ailments.contains(&i) {
            h -= 0.35;
        }
        let collected = self.pop < 500 || v.sewer;
        if !collected && t.cells[i].level >= 3 {
            h -= 0.04;
        }
        if !v.powered {
            h -= 0.30;
        }
        h -= match t.weather_code() {
            1 => 0.02,
            2 => 0.05,
            _ => 0.,
        };
        if self.season == 3 {
            h -= 0.02;
        }
        // L76390–91, L76397, L76406, L76415. Today's band pay
        // uses purchasing power from the previous close. Local housing
        // cost uses the individual parcel, not the citywide average.
        let k = match density {
            1 | 2 => 0,
            3 => 1,
            _ => 2,
        };
        let land = if v.land == 0. { 128. } else { v.land };
        let transit = t.opportunity(i) * 0.78 + if bus { 0.22 * 0.18 } else { 0. };
        let relief = if bank { [0.07, 0.06, 0.035][k] } else { 0. };
        let base = [1.30, 1., 0.74][k];
        let cost = (base
            * (0.72 + 0.28 * (land / 128.).clamp(0., 2.))
            * (0.92 + 0.08 * f64::from(t.policy.tax_r))
            * (0.78 + 0.22 * t.market.prices.clamp(0.7, 1.5))
            + 1.65 * commute
            - 0.07 * transit
            - relief)
            .clamp(0.34, 2.25)
            * t.market.housing_adjustment_at(i);
        let cost = cost.clamp(0.34, 2.45);
        let pay = market::resident_pay(t.market.purchase, k);
        h += t.market.night_mood;
        let base = ((0.92 - pay / cost) * 0.065).clamp(0., 0.065);
        let extra = t
            .market
            .neighbours
            .get(&block(i, t.n))
            .map_or(0., Neighbourhood::adjustment);
        #[cfg(test)]
        if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
            println!(
                "RENT,{},{},{i},{cost},{pay},{base},{extra}",
                t.seed,
                t.day + 1
            );
        }
        let burden = (base + extra).clamp(0., 0.09);
        h -= burden;
        self.homes.push(HomeMood {
            i,
            h: h.clamp(0.05, 1.),
            burden,
            rebate: if self.sewage && collected {
                f64::from(factories) * 0.025
            } else {
                0.
            },
            pickup: self.sanitation.route(t, i),
        });
    }

    pub(super) fn burdens(&self) -> Vec<(usize, f64)> {
        self.homes.iter().map(|a| (a.i, a.burden)).collect()
    }

    // L92912–14: buying power uses the mean after collection and before food.
    pub(super) fn before_meals(&self) -> f64 {
        if self.homes.is_empty() {
            0.60
        } else {
            self.homes.iter().map(|a| a.h).sum::<f64>() / self.homes.len() as f64
        }
    }

    pub(super) fn loads(
        &mut self,
        residents: &BTreeMap<usize, i32>,
        positions: &BTreeMap<usize, f64>,
    ) {
        if self.pop < 500 {
            return;
        }
        let san = &mut self.sanitation;
        for (&i, &p) in residents {
            if let Some((_, id)) = san.route(self.t, i) {
                san.districts[id].residents += f64::from(p);
            }
        }
        // Only aggregate factory employment is exposed. Allocate it
        // by the actual active positions of each factory, never by area.
        for (&i, &jobs) in positions {
            if self.t.cells[i].kind != Factory {
                continue;
            }
            san.positions += jobs;
            if let Some((_, id)) = san.route(self.t, i) {
                san.districts[id].positions += jobs;
            }
        }
    }

    #[cfg(test)]
    fn finish(
        mut self,
        industrial_employed: f64,
        food_supply: f64,
        tourists: i32,
    ) -> (f64, HashMap<usize, f64>, f64) {
        let ratio = self.collect_waste(industrial_employed);
        let (city, local) = self.meals(food_supply, tourists);
        (city, local, ratio)
    }

    /// What the connected facilities can take in a day.
    pub(super) fn waste_capacity(&self) -> f64 {
        self.sanitation.capacity
    }
    pub(super) fn collect_waste(&mut self, industrial_employed: f64) -> f64 {
        let multiplier = if self.t.policy.garbage < 1. { 0.85 } else { 1. };
        let waste = (f64::from(self.pop) * 0.05 + industrial_employed * 0.08) * multiplier;
        let san = &self.sanitation;
        let ratio = if san.capacity > 0. {
            (waste / san.capacity).clamp(0., 2.)
        } else {
            2.
        };
        let global = if waste > 0. {
            (ratio - 1.).max(0.) * 0.15
        } else {
            0.
        };
        let per_position = if san.positions > 0. {
            industrial_employed / san.positions
        } else {
            0.
        };
        for home in &mut self.homes {
            let (overload, reach) = if self.pop < 500 {
                (
                    global,
                    if home.pickup.is_none_or(|(dist, _)| dist > 18) {
                        0.045
                    } else {
                        0.
                    },
                )
            } else if let Some((dist, id)) = home.pickup {
                let q = &san.districts[id];
                let load = (q.residents * 0.05 + q.positions * per_position * 0.08) * multiplier
                    / q.capacity;
                (
                    (load - 1.).max(0.) * 0.15,
                    if dist > 18 { 0.045 } else { 0. },
                )
            } else {
                (0., 0.06)
            };
            let h = (home.h - overload).clamp(0.05, 1.);
            home.h = (h - reach).clamp(0.05, 1.);
        }
        ratio
    }

    pub(super) fn meals(self, food_supply: f64, tourists: i32) -> (f64, HashMap<usize, f64>) {
        let food = if self.pop > 0 || tourists > 0 {
            ((food_supply - 0.50) * 0.11).clamp(-0.06, 0.05)
        } else {
            0.
        };
        let mut sum = 0.;
        let mut local = HashMap::with_capacity(self.homes.len());
        for home in self.homes {
            let h = (home.h + food).clamp(0.05, 1.);
            let h = (h + home.rebate).clamp(0.05, 1.);
            local.insert(home.i, h);
            sum += h;
        }
        let city = if local.is_empty() {
            0.60
        } else {
            sum / local.len() as f64
        };
        (city, local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> (Town, usize) {
        let mut t = Town::generate(72, 777, 1);
        t.cells.fill(Cell {
            kind: Grass,
            level: 0,
        });
        t.sites.clear();
        let i = t.n * 12 + 8;
        add_site(&mut t, i, Home);
        (t, i)
    }

    fn add_site(t: &mut Town, i: usize, k: Kind) {
        t.cells[i] = Cell {
            kind: k,
            level: u8::from(k.zone().is_some()),
        };
        t.sites.insert(i);
    }

    fn project(id: &str) -> Kind {
        Project(catalog::ITEMS.iter().position(|e| e.id == id).unwrap() as u16)
    }

    fn connected() -> HomeInput {
        HomeInput {
            land: 128.,
            pollution: 0,
            powered: true,
            served: true,
            sewer: true,
        }
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-10, "{a} vs {b}");
    }

    #[test]
    fn public_buildings_tie_a_district_together() {
        let mut group = Group::default();
        near(group.cohesion(), 0.10);
        group.institution("school");
        near(group.cohesion(), 0.10 + 1.15 / 3.);
        group.institution("police");
        near(group.cohesion(), 0.10 + 1.70 / 4.);
        for _ in 0..40 {
            group.institution("library");
        }
        near(group.cohesion(), 1.);
    }

    #[test]
    fn t454_first_rain_saturation_and_storm_penalties_use_the_morning_sky() {
        let (mut t, i) = block();
        let mood = |t: &Town| {
            let mut m = Moods::new(t, 8, 0, 0);
            m.add(i, connected());
            m.before_meals()
        };
        t.disasters = true;
        t.weather = 1;
        near(mood(&t), 0.62 - 0.043 - 0.02);
        t.recovery.rain = 3;
        near(mood(&t), 0.62 - 0.045 - 0.02);
        t.weather = 3;
        near(mood(&t), 0.62 - 0.065 - 0.05);
        t.disasters = false;
        near(mood(&t), 0.62 - 0.05);
    }

    #[test]
    fn t454_pump_needs_a_connected_outlet_to_prevent_urban_flooding() {
        let (mut t, i) = block();
        t.weather = 1;
        t.disasters = true;
        let bare = t.runoff();
        near(bare.severity(i), 0.75);
        near(bare.clear_chance(i, true), 0.08);
        near(bare.clear_chance(i, false), 0.15);
        add_site(&mut t, i + 3, project("pumpStation"));
        t.overlays
            .insert(i + 2, vec![catalog::find("wpipe").unwrap()]);
        let dead = t.runoff();
        near(dead.severity(i), 0.75);
        near(dead.penalty(i), 0.043);
        t.cells[i + 2 + t.n].kind = Water;
        let online = t.runoff();
        near(online.severity(i), 0.);
        near(online.penalty(i), 0.);
        near(online.clear_chance(i, true), 0.62);
        near(online.clear_chance(i, false), 0.28);
    }

    #[test]
    fn empty_and_half_fed_keep_neutral_mood() {
        let (t, i) = block();
        let empty = Moods::new(&t, 0, 0, 0);
        near(empty.before_meals(), 0.60);
        near(empty.finish(0., 1., 0).0, 0.6);
        let mut homes = Moods::new(&t, 8, 0, 0);
        homes.add(i, connected());
        near(homes.before_meals(), 0.62);
        let ratio = homes.collect_waste(0.);
        near(homes.before_meals(), 0.62 - 0.15 - 0.045);
        let (city, loc) = homes.meals(0.5, 0);
        near(ratio, 2.);
        near(loc[&i], 0.62 - 0.15 - 0.045);
        near(city, loc[&i]);
    }

    #[test]
    fn sanitation_clamps_before_food_and_before_averaging() {
        let (mut t, i) = block();
        let j = i + 10;
        add_site(&mut t, j, Home);
        let mut homes = Moods::new(&t, 8, 0, 0);
        homes.add(
            i,
            HomeInput {
                served: false,
                powered: false,
                ..connected()
            },
        );
        homes.add(j, connected());
        let (city, loc, _) = homes.finish(0., 1., 0);
        near(loc[&i], 0.05 + 0.05);
        near(loc[&j], 0.62 - 0.15 - 0.045 + 0.05);
        near(city, (0.10 + 0.475) / 2.);
        assert!(loc[&j] > 0.45 && city < 0.45);
    }

    #[test]
    fn illness_and_plague_have_separate_happiness_effects() {
        let (mut t, i) = block();
        let j = i + 8;
        add_site(&mut t, j, Home);
        t.ailments.insert(i);
        t.recovery.sick.insert(j);
        let mut homes = Moods::new(&t, 8, 40, 0);
        homes.add(i, connected());
        homes.add(j, connected());
        let (_, local, _) = homes.finish(0., 0.5, 0);
        near(local[&i], 0.62 - 0.35 - 0.045);
        near(local[&j], 0.62 - 0.045);
    }

    #[test]
    fn commute_changes_both_direct_cost_and_local_rent() {
        let (mut t, i) = block();
        t.commute.insert(i, 0.19);
        let mut homes = Moods::new(&t, 0, 0, 0);
        homes.add(i, connected());
        let rent = (0.92 - 1. / (1. + 0.19 * 1.65)) * 0.065;
        near(homes.finish(0., 1., 0).0, 0.62 - 0.19 - rent - 0.045);
    }

    #[test]
    fn stacked_parks_and_small_city_sewage_rebate() {
        let (mut t, i) = block();
        add_site(&mut t, i + 4, Park);
        add_site(&mut t, i + 2, Park);
        add_site(&mut t, i + 3, Factory);
        add_site(&mut t, i + 10, project("sewage"));
        let mut homes = Moods::new(&t, 8, 40, 0);
        homes.add(
            i,
            HomeInput {
                sewer: false,
                ..connected()
            },
        );
        near(
            homes.finish(0., 0.5, 0).0,
            0.62 + 0.16 + 0.06 - 0.09 - 0.045 + 0.025,
        );
    }

    #[test]
    fn collection_distance_and_formal_disconnected_district() {
        let (mut t, i) = block();
        let start = i + t.n;
        add_site(&mut t, start - 1, project("dump"));
        for j in start..=start + 19 {
            add_site(&mut t, j, Road);
        }
        add_site(&mut t, i + 18, Home);
        add_site(&mut t, i + 19, Home);
        add_site(&mut t, i + 28, Home);
        let mut homes = Moods::new(&t, 500, 40, 0);
        for j in [i + 18, i + 19, i + 28] {
            homes.add(j, connected());
        }
        homes.loads(&BTreeMap::from([(i + 18, 500)]), &BTreeMap::new());
        let (_, loc, ratio) = homes.finish(0., 0.5, 0);
        near(ratio, 25. / 40.);
        near(loc[&(i + 18)], 0.64);
        near(loc[&(i + 19)], 0.64 - 0.045);
        near(loc[&(i + 28)], 0.62 - 0.06);
    }
}
