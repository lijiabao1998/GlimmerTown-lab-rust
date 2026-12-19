//! Activity model for the ledger. T491 works with all occupied parcels;
//! the 48 on-screen portraits are not a demand estimator.
use super::{GOLD, Kind, Life, MINT, MUTED, PANEL, Stats, TEXT, Town, Ui, catalog};
use crate::catalog::Class;
use crate::life::class;
use std::collections::{BTreeMap, HashMap};
#[path = "access.rs"]
mod access;
#[path = "labor.rs"]
mod labor;
use access::{Graph, Ride, Services, dist};

#[derive(Default)]
pub(super) struct Report {
    #[cfg(test)]
    pairs: Vec<(usize, usize, usize, [f32; 6])>,
    counts: [[f32; 6]; 5],
    trips: f64,
    // Latent demand, including trips for which no destination was available.
    latent: f32,
    board: [f32; 4],
    fare_trips: f64,
    space: f32,
    cars: f32,
    /// Walks, drives and lost trips before the T502 bicycles.
    plain: [f64; 3],
    // L103311 is the provisional price used by same-day T491 dispatch.
    parking_cost: Vec<f32>,
    // L106488–492 replaces that price after the T502 mode split.
    closing_parking_cost: Vec<f32>,
    origins: usize,
    excluded: usize,
}
#[derive(Default)]
struct Block {
    center: usize,
    first_building: Option<usize>,
    people: f32,
    supply: [f32; 5],
    parking: f32,
    roads: usize,
    bike: f32,
    // Car access uses the nearest open road within eight tiles of this block.
    start: Option<usize>,
    goals: [Option<usize>; 5],
}

fn width(n: usize) -> usize {
    Town::mobility_width(n)
}

fn parcels(t: &Town, s: &Stats, g: &Graph) -> Vec<Block> {
    let mut blocks = BTreeMap::<usize, Block>::new();
    let n = t.n;
    let b = width(n);
    // A blackout can leave a populated census with no powered firms.
    // L103263: each existing commercial zone still supplies max(8, 2.15*jobs)
    // shopping places. Empty test/legacy stats instead use tile estimates.
    let census = !s.market.active_positions.is_empty()
        || !s.market.public_posts.is_empty()
        || (s.jobs == 0 && !s.market.residents.is_empty());
    // L92909 takes the mobility census before L93392 fire damage. Read
    // those heads and jobs even when their tile was lost before presentation.
    let add = |blocks: &mut BTreeMap<usize, Block>, i: usize, people: f32, jobs: f32| {
        if i < n * n && (people > 0. || jobs > 0.) {
            let (x, y) = (i % n / b * b, i / n / b * b);
            let part = blocks.entry(y * n + x).or_default();
            part.center = (y + b / 2).min(n - 1) * n + (x + b / 2).min(n - 1);
            part.first_building = Some(i.min(part.first_building.unwrap_or(i)));
            part.people += people;
            part.supply[0] += jobs;
        }
    };
    for (&i, &people) in &s.market.residents {
        add(&mut blocks, i, people as f32, 0.);
    }
    for (&i, &jobs) in s
        .market
        .active_positions
        .iter()
        .chain(&s.market.public_posts)
    {
        add(&mut blocks, i, 0., jobs as f32);
    }
    for i in t.occupied().chain(t.layered_sites().filter(|&j| {
        matches!(
            t.cells[j].kind,
            Kind::Water | Kind::Tree | Kind::Grass | Kind::Hill
        )
    })) {
        let tile = t.cells[i];
        // T491 runs before the day’s zone growth (92909 vs 93229–54).
        // A newborn shop has no minimum shopping capacity until tomorrow.
        if matches!(
            tile.kind,
            Kind::Home | Kind::Shop | Kind::Factory | Kind::Office
        ) && (tile.level == 0 || t.born_today(i))
            && !s.market.active_positions.contains_key(&i)
        {
            continue;
        }
        let (x, y) = (i % n / b * b, i / n / b * b);
        let part = blocks.entry(y * n + x).or_default();
        part.center = (y + b / 2).min(n - 1) * n + (x + b / 2).min(n - 1);
        part.bike += g.racks(i) as f32;
        if tile.kind.is_road() {
            if !t.road_closed(i) {
                part.roads += 1;
            }
            continue;
        }
        if !matches!(
            tile.kind,
            Kind::Grass | Kind::Hill | Kind::Tree | Kind::Water
        ) {
            part.first_building = Some(i.min(part.first_building.unwrap_or(i)));
        }
        let entry = if let Kind::Project(k) = tile.kind {
            Some(catalog::get(k))
        } else {
            None
        };
        let size = entry.map_or_else(|| t.towers.get(&i).copied().unwrap_or(1), |e| e.size);
        let lv = (tile.level as usize).min(3);
        let val = entry.map_or(0., |e| e.value as f32);
        let mut jobs = [0.; 5];
        if entry.is_some_and(|e| e.id == "parking") {
            part.parking += 160.;
        }
        if s.market.residents.is_empty()
            && matches!(class(tile.kind), Some(Class::Housing))
            && crate::life::active_site(t, s, i)
        {
            let residents = if entry.is_some() {
                val
            } else if size == 2 {
                248.
            } else if size == 3 {
                656.
            } else if n == 20 {
                4. * lv as f32
            } else {
                [0., 8., 22., 54.][lv]
            };
            if residents > 0. {
                part.people += residents
                    * if s.served[i] {
                        1.
                    } else if size == 1 {
                        0.5
                    } else {
                        0.
                    };
            }
        } else if tile.kind == Kind::Park {
            jobs[4] = 45.;
        } else if n != 20
            && let Some([pupils, visitors, guests]) = entry.and_then(|e| capacity(e.id))
        {
            // Seats and beds need staff: last night's, or all of them where
            // none were counted yet. A sight needs only its upkeep.
            let open = f64::from(t.availability(i));
            let staff = s.market.civic_places.get(&i).copied().unwrap_or_else(|| {
                let light = if s.powered.contains(&i) { 1. } else { 0.3 };
                let places = entry.map_or(1., |e| t.service_places(e.id));
                open * light * t.street_share(i) * places
            }) as f32;
            jobs[2] = pupils * staff;
            jobs[3] = visitors * staff;
            jobs[4] = guests * open as f32;
        } else if crate::life::active_site(t, s, i) {
            match class(tile.kind) {
                Some(Class::Office | Class::Commerce) => {
                    jobs[0] = if entry.is_some() {
                        val
                    } else if size == 2 {
                        175.
                    } else if size == 3 {
                        462.
                    } else if n == 20 {
                        4. * lv as f32
                    } else {
                        [0., 5., 14., 38.][lv]
                    };
                    if tile.kind == Kind::Office && size == 1 {
                        jobs[0] = (jobs[0] * 1.5).floor();
                    }
                    if !s.served[i] {
                        jobs[0] *= 0.70;
                    }
                    if class(tile.kind) == Some(Class::Commerce) && jobs[0] > 0. {
                        jobs[1] = (jobs[0] * 2.15).max(8.);
                    }
                }
                Some(Class::Industry) => {
                    jobs[0] = if entry.is_some() {
                        val
                    } else if n == 20 {
                        7. * lv as f32
                    } else {
                        [0., 7., 20., 48.][lv]
                    };
                    if !s.served[i] {
                        jobs[0] *= 0.48;
                    }
                }
                Some(Class::Education) => jobs[2] = val,
                Some(Class::Health | Class::Safety) => jobs[3] = val,
                Some(Class::Tourism | Class::Culture | Class::Park) => jobs[4] = val,
                _ => {}
            }
        }
        // Census has already applied power, water, and input constraints.
        // Use active positions before employment and before the daily dispatch.
        if census {
            jobs[0] = s
                .market
                .active_positions
                .get(&i)
                .copied()
                .unwrap_or_default()
                .max(0.) as f32;
            // D19 lot 2987 had zero available jobs but still attracted
            // shoppers before it burned down. Its daily census survives.
            if class(tile.kind) == Some(Class::Commerce)
                && (lv > 0 || entry.is_some() || s.market.active_positions.contains_key(&i))
            {
                jobs[1] = (jobs[0] * 2.15).max(8.);
            }
            jobs[0] = 0.; // Counted in the pre-fire census above.
        }
        for (k, v) in jobs.into_iter().enumerate() {
            if v > 0. {
                part.supply[k] += v;
            }
        }
    }
    let mut parts: Vec<_> = blocks.into_values().collect();
    // L92547–51, L103271–73: JS inserts blocks on the first building
    // in row-major tile order, then scans roads. Stable population and
    // capacity sorts preserve that order when two blocks tie.
    parts.sort_by_key(|b| b.first_building.unwrap_or(usize::MAX));
    let pop = parts.iter().map(|b| b.people).sum::<f32>();
    let jobs = parts.iter().map(|b| b.supply[0]).sum::<f32>();
    for block in &mut parts {
        if s.market.residents.is_empty() {
            block.people *= s.pop.max(0) as f32 / pop.max(1.);
        }
        if !census {
            block.supply[0] *= s.jobs.max(0) as f32 / jobs.max(1.);
        }
        if block.people > 0. || block.supply.iter().any(|&v| v > 0.) {
            block.start = road_portal(t, block.center);
            block.goals = [block.start; 5];
        }
        block.parking += (block.roads as f32 * 0.55).min(24.);
    }
    parts
}

// L103234–37 (T491). Daily places for lessons, appointments and outings.
fn capacity(id: &str) -> Option<[f32; 3]> {
    let (pupils, visitors, guests) = match id {
        "kindergarten" => (50., 0., 0.),
        "library" => (60., 70., 0.),
        "school" => (90., 0., 0.),
        "grandlib" | "edwardianLibrary" => (160., 0., 0.),
        "highschool" => (180., 0., 0.),
        "university" => (260., 0., 0.),
        "unicampus" => (520., 0., 0.),
        "policeBox" => (0., 50., 0.),
        "post" | "seniorCenter" | "vetclinic" => (0., 70., 0.),
        "police" | "clinic" | "prison" => (0., 80., 0.),
        "ambulance" | "court" => (0., 100., 0.),
        "civichall" | "fireHQ" => (0., 120., 0.),
        "hospital" => (0., 220., 0.),
        "civiccenter" => (0., 260., 0.),
        "megahosp" => (0., 360., 0.),
        "fire" | "fireStation2" => (0., 0., 0.),
        "pavilion" => (0., 0., 55.),
        "windmill" => (0., 0., 60.),
        "clockTower" | "harborlm" | "dogpark" => (0., 0., 70.),
        "fishpier" => (0., 0., 75.),
        "lighthouse" | "monument" | "skatepark" | "chapel" => (0., 0., 80.),
        "landmark" | "observatory" | "skytower" | "archway" | "ancienttree" | "icerink"
        | "pool" => (0., 0., 90.),
        "cinema" | "faithCenter" | "fountain" | "carousel" | "skyrest" => (0., 0., 100.),
        "museum" => (0., 0., 120.),
        "theater" | "marina" => (0., 0., 140.),
        "botanical" => (0., 0., 150.),
        "stad" | "grandPark" => (0., 0., 160.),
        "aquarium" | "ferriswheel" | "waterpark" => (0., 0., 180.),
        "zoo" | "sportsComplex" | "centralpark" | "adminCampus" | "researchCampus" => {
            (0., 0., 220.)
        }
        "amuse" | "grandMedical" | "cultureComplex" => (0., 0., 260.),
        _ => return None,
    };
    Some([pupils, visitors, guests])
}

// T468 scans Manhattan rings, breaking ties in row-major order. Use this
// only as an entry point. A Dijkstra path between both portals is required.
fn road_portal(t: &Town, center: usize) -> Option<usize> {
    let x = center % t.n;
    let y = center / t.n;
    for r in 0usize..=8 {
        for v in y.saturating_sub(r)..=(y + r).min(t.n - 1) {
            let dx = r - v.abs_diff(y);
            for u in [x.wrapping_sub(dx), x + dx] {
                if u < t.n {
                    let j = v * t.n + u;
                    if t.cells[j].kind.is_road() && !t.road_closed(j) {
                        return Some(j);
                    }
                }
            }
        }
    }
    None
}
// Lab 103282: a car requires connected road portals. Its generalized fare
// uses the distance between district centres, not the length of the driveway.
fn car_distance(paths: &access::Paths, o: &Block, d: &Block, p: usize, n: usize) -> f32 {
    if d.goals[p].is_some_and(|dest| paths.cost(dest, 2).is_finite()) {
        dist(o.center, d.center, n) as f32
    } else {
        f32::INFINITY
    }
}
fn budget(people: f32, p: usize, s: &Stats, purchasing: f64) -> f32 {
    let pp = if purchasing > 0. {
        (purchasing as f32).clamp(0.45, 1.45)
    } else {
        1.
    };
    let h = (s.happy as f32 / 100.).clamp(0., 1.);
    people
        * [
            0.60 * 0.30,
            0.065 * (0.72 + pp * 0.28).clamp(0.72, 1.16),
            0.035,
            0.025 * (0.94 + h * 0.08),
            0.04 * (0.78 + h * 0.30) * (0.82 + 0.55 * 0.28),
        ][p]
}

#[derive(Clone, Copy)]
struct Choice {
    #[cfg(test)]
    from: usize,
    to: usize,
    weight: f32,
    costs: [f32; 4],
    rides: [Ride; 3],
    bike_distance: f32,
}

impl Report {
    // L103306–46 accumulates the ranked OD rows before mode splitting.
    // Rounding the sum or changing the order can flip a half-tenth.
    fn record_trips(&mut self, take: f32) {
        self.trips += (f64::from(take) * 1000.).round() / 1000.;
    }
    fn shown_trips(&self) -> f64 {
        crate::sim::fixed(self.trips, 10.)
    }
    pub(super) fn read(l: &Life, t: &Town, s: &Stats) -> Self {
        let graph = Graph::new(t, s);
        let blocks = parcels(t, s, &graph);
        Self::with_grid(l, t, s, &graph, &blocks)
    }
    fn with_grid(l: &Life, t: &Town, s: &Stats, graph: &Graph, blocks: &[Block]) -> Self {
        let mut services = Services::new(l, t, graph);
        let mut report = Self {
            space: blocks.iter().map(|b| b.parking.max(5.)).sum(),
            ..Self::default()
        };
        let mut origins: Vec<_> = blocks.iter().filter(|b| b.people > 0.).collect();
        origins.sort_by(|a, b| b.people.total_cmp(&a.people));
        origins.truncate(if t.n <= 216 { 150 } else { 180 });
        report.origins = origins.len();
        let targets: [Vec<usize>; 5] = std::array::from_fn(|purpose| {
            let mut list: Vec<_> = (0..blocks.len())
                .filter(|&i| blocks[i].supply[purpose] > 0.)
                .collect();
            list.sort_by(|&i, &j| blocks[j].supply[purpose].total_cmp(&blocks[i].supply[purpose]));
            list.truncate(if t.n <= 216 { 80 } else { 100 });
            list
        });
        let mut remaining: Vec<_> = blocks
            .iter()
            .map(|b| {
                std::array::from_fn::<_, 5, _>(|p| b.supply[p] * [0.38, 1.15, 0.55, 1.15, 1.15][p])
            })
            .collect();
        let mut data: [Vec<(Choice, f32)>; 5] = Default::default();
        let mut pressure = vec![0.; blocks.len()];
        let mut access = HashMap::new();
        let [prior, current] = l.network.buying_power;
        let purchasing = if current > 0. {
            prior
        } else {
            s.market.purchasing
        };
        for o in origins {
            let paths = graph.block_paths(o.center, o.start);
            let origin = services.access(&paths);
            for p in 0..5 {
                let qty = budget(o.people, p, s, purchasing);
                report.latent += qty;
                if qty <= 0.05 {
                    continue;
                }
                let mut rank: Vec<_> = targets[p]
                    .iter()
                    .copied()
                    .filter(|&i| remaining[i][p] > 0.02)
                    .map(|i| {
                        let b = &blocks[i];
                        let d = dist(o.center, b.center, t.n);
                        (
                            i,
                            b.supply[p] * (if d == 0 { 1.32 } else { 1. }) / (4. + d as f32 * 0.42),
                        )
                    })
                    .collect();
                rank.sort_by(|a, b| b.1.total_cmp(&a.1));
                let mut options = vec![];
                for (i, _) in rank.into_iter().take(12) {
                    let block = &blocks[i];
                    let same = o.center == block.center;
                    let wd = if same {
                        1.
                    } else {
                        graph.block_cost(&paths, block.center, 0)
                    };
                    let bd = if same {
                        1.
                    } else {
                        graph.block_cost(&paths, block.center, 1)
                    };
                    let car = car_distance(&paths, o, block, p, t.n);
                    let target = access.entry(block.center).or_insert_with(|| {
                        if services.empty() {
                            Vec::new()
                        } else {
                            services.access(&graph.block_paths(block.center, None))
                        }
                    });
                    let rides = services.options(&origin, target);
                    let costs = [
                        (wd * 1.03).max(1.4),
                        if block.bike > 0. {
                            (bd * 0.55 + 2.5 + (8. - block.bike).max(0.) * 0.12).max(2.2)
                        } else {
                            f32::INFINITY
                        },
                        7. + car * 0.98 + t.surveyed_delay(o.start),
                        rides[0].cost * [0.93, 1., 0.95, 0.96, 1.08][p],
                    ];
                    let mut destinations = costs;
                    destinations[2] += l.network.parking_costs[0]
                        .get(&block.center)
                        .copied()
                        .unwrap_or_default();
                    let best = destinations.into_iter().fold(f32::INFINITY, f32::min);
                    if !best.is_finite() {
                        continue;
                    }
                    let weight = block.supply[p] / (4. + if same { 1. } else { best }).powf(1.22);
                    options.push(Choice {
                        #[cfg(test)]
                        from: o.center,
                        to: i,
                        weight,
                        costs,
                        rides,
                        bike_distance: if block.bike > 0. { bd } else { f32::INFINITY },
                    });
                }
                options.sort_by(|a, b| b.weight.total_cmp(&a.weight));
                options.truncate(7);
                let sum = options.iter().map(|q| q.weight).sum::<f32>();
                let mut used = 0.;
                let mut assigned = [0.; 7];
                for pass in 0..2 {
                    if pass == 1 && used >= 0.72 * qty {
                        break;
                    }
                    for (j, q) in options.iter().enumerate() {
                        let want = if pass == 0 {
                            qty * q.weight / sum
                        } else {
                            qty - used
                        };
                        let take = remaining[q.to][p].min(want);
                        if take > 0.02 {
                            remaining[q.to][p] -= take;
                            used += take;
                            assigned[j] += (take * 1000.).round() / 1000.;
                        }
                    }
                }
                for (q, v) in options.into_iter().zip(assigned) {
                    if v <= 0. {
                        continue;
                    }

                    data[p].push((q, v));
                }
            }
        }
        for (p, rows) in data.iter_mut().enumerate() {
            rows.sort_by(|a, b| b.1.total_cmp(&a.1));
            let cap = [160, 100, 90, 80, 90][p];
            report.excluded += rows.len().saturating_sub(cap);
            rows.truncate(cap);
            for (choice, take) in rows.iter() {
                pressure[choice.to] += take * [0.42, 0.56, 0.34, 0.34, 0.48][p];
            }
        }
        report.parking_cost = pressure
            .iter()
            .zip(blocks)
            .map(|(d, b)| 6.5 * (d / b.parking.max(5.)).min(2.5))
            .collect();
        pressure.fill(0.);
        // T491 computes parking pressure from all represented OD rows before
        // splitting modes. T502 reassigns riders to bicycles afterwards.
        // 103308: all purposes compete for the same vehicle capacity, with
        // larger OD rows boarding first and stable ties in purpose order.
        let mut ranked: Vec<_> = data
            .into_iter()
            .enumerate()
            .flat_map(|(p, rows)| {
                rows.into_iter()
                    .map(move |(choice, take)| (p, choice, take))
            })
            .collect();
        ranked.sort_by(|a, b| b.2.total_cmp(&a.2));
        for (p, choice, take) in ranked {
            report.record_trips(take);
            let mut costs = choice.costs;
            costs[2] += report.parking_cost[choice.to];
            let assigned = services.allocate(choice.rides, costs[0], costs[2], take);
            let ride = assigned.direct + assigned.transfer;
            let mut walk = assigned.walk;
            let mut car = if costs[2].is_finite() {
                (take - walk - ride).max(0.)
            } else {
                0.
            };
            let mut unserved = (take - walk - ride - car).max(0.);
            for (sum, v) in report.plain.iter_mut().zip([walk, car, unserved]) {
                *sum += f64::from(v);
            }
            // L103341 publishes a one-decimal OD ledger. T502 parking
            // consumes those rows, not all trips or the aggregate car mode.
            let mut parked = od_tenth(car, take);
            if choice.bike_distance <= 72. {
                rebalance_bikes(
                    od_tenth(take, take),
                    choice.bike_distance,
                    &mut od_tenth(walk, take),
                    &mut parked,
                    &mut od_tenth(unserved, take),
                );
            }
            let parking = parked * [0.42, 0.56, 0.34, 0.34, 0.48][p];
            pressure[choice.to] += parking;
            report.cars += parking;
            let bike = rebalance_bikes(
                take,
                choice.bike_distance,
                &mut walk,
                &mut car,
                &mut unserved,
            );
            #[cfg(test)]
            report.pairs.push((
                p,
                choice.from,
                blocks[choice.to].center,
                [take, walk, car, ride, bike, unserved],
            ));
            report.counts[p][0] += walk;
            report.counts[p][1] += bike;
            report.counts[p][2] += car;
            report.counts[p][5] += unserved;
            report.counts[p][3] += assigned.direct;
            report.counts[p][4] += assigned.transfer;
            // T468 L93672 counts one half of a transfer journey, even
            // though the capacity model charged a seat on both operators.
            report.fare_trips += f64::from(assigned.surface) + 0.5 * f64::from(assigned.transfer);
            for (total, count) in report.board.iter_mut().zip(assigned.board) {
                *total += count;
            }
        }
        report.closing_parking_cost = pressure
            .iter()
            .zip(blocks)
            .map(|(d, b)| 6.5 * (d / b.parking.max(5.)).min(2.5))
            .collect();
        report
    }
}

// The source generates thousandths before its one-decimal OD export. If a
// mode takes the entire row, recover its f64 decimal first (0.35 -> 0.3).
fn od_tenth(amount: f32, total: f32) -> f32 {
    let v = if amount == total {
        (f64::from(total) * 1000.).round() / 1000.
    } else {
        f64::from(amount)
    };
    let scaled = v * 10.;
    let units = if scaled.fract() == 0.5 && v.mul_add(10., -scaled) < 0. {
        scaled.floor()
    } else {
        scaled.round()
    };
    (units / 10.) as f32
}
impl Life {
    /// Today's trips as the mayor reads them, before any new construction.
    pub(crate) fn traffic(&self, t: &Town, s: &Stats) -> crate::sim::mayor::Traffic {
        let r = Report::read(self, t, s);
        let lines: Vec<_> = self
            .network
            .lines
            .iter()
            .filter(|l| l.ready() && l.fleet > 0 && !l.paused)
            .collect();
        let load = |n: i32, cap: i32| f64::from(n) / f64::from(cap.max(1));
        let mut modes: Vec<_> = lines.iter().map(|l| l.mode as u8).collect();
        modes.sort_unstable();
        modes.dedup();
        crate::sim::mayor::Traffic {
            trips: r.trips,
            walk: r.plain[0],
            car: r.plain[1],
            unserved: r.plain[2],
            peak: lines
                .iter()
                .flat_map(|l| l.demand.iter().zip(l.cap).map(|(&n, c)| load(n, c)))
                .fold(0., f64::max),
            station: lines
                .iter()
                .filter(|l| l.mode == super::Mode::Metro)
                .map(|l| {
                    let room = [260, 650, 1200][usize::from(l.hall_level()).min(2)];
                    let most = l.demand.iter().copied().max().unwrap_or(0);
                    load(most, room * l.stations.len() as i32)
                })
                .fold(0., f64::max),
            modes: modes.len(),
            transfers: r.counts.iter().any(|c| c[4] > 0.),
            parking: f64::from(r.cars / r.space.max(1.)),
        }
    }
}
#[cfg(test)]
impl Life {
    pub(crate) fn trace_pairs(&self, t: &Town, s: &Stats) {
        let w = width(t.n);
        for (p, from, to, parts) in Report::read(self, t, s).pairs {
            let [trips, walk, car, ride, bike, left] = parts;
            // The T491 row value came from a thousandths allocation.
            // Recover its decimal precision before displaying tenths.
            let trips = (f64::from(trips) * 1000.).round() / 1000.;
            println!(
                "OD,{},{},{p},{},{},{},{},{trips:.1},{walk:.1},{car:.1},{ride:.1},{bike:.1},{left:.1}",
                t.seed,
                t.day,
                from % t.n / w,
                from / t.n / w,
                to % t.n / w,
                to / t.n / w
            );
        }
    }
    pub(crate) fn od_count(&self, t: &Town, s: &Stats) -> f64 {
        Report::read(self, t, s).trips
    }
    pub(crate) fn reported_trips(&self, t: &Town, s: &Stats) -> f64 {
        Report::read(self, t, s).shown_trips()
    }
}
// L106503–510. Transfers from the other modes conserve the trip total.
fn rebalance_bikes(
    trips: f32,
    distance: f32,
    walk: &mut f32,
    car: &mut f32,
    unserved: &mut f32,
) -> f32 {
    if distance > 72. {
        return 0.;
    }
    let target =
        (trips * ((48. - distance) / 42.).clamp(0., 0.62)).min(*car + *unserved + *walk * 0.28);
    if target <= 0.05 {
        return 0.;
    }
    let a = unserved.min(target * 0.62);
    *unserved -= a;
    let b = car.min((target - a) * 0.78);
    *car -= b;
    let c = walk.min(target - a - b);
    *walk -= c;
    a + b + c
}
impl Report {
    pub(super) fn draw(&self, u: &mut Ui<'_>, phone: bool) {
        let (x, y, w, step, pitch, sz) = if phone {
            (12, 125, 366, 49, 52, 14)
        } else {
            (70, 178, 1135, 159, 56, 19)
        };
        u.text(
            x + 6,
            y,
            sz,
            MINT,
            format!(
                "街區旅次   {} 個出發區   省略 {} 列",
                self.origins, self.excluded
            ),
        );
        for (i, name) in ["目的", "步行", "單車", "汽車", "直達", "轉乘", "未服務"]
            .iter()
            .enumerate()
        {
            u.text(x + 6 + step * i as i32, y + 43, sz, GOLD, name);
        }
        for (i, name) in ["工作", "購物", "教育", "服務", "休閒"].iter().enumerate() {
            let ay = y + 76 + i as i32 * pitch;
            u.0.panel(x, ay, w, pitch - 5, PANEL);
            u.text(x + 6, ay + 11, sz, TEXT, name);
            for (j, count) in self.counts[i].iter().enumerate() {
                u.text(
                    x + 6 + (j + 1) as i32 * step,
                    ay + 11,
                    sz,
                    TEXT,
                    format!("{count:.1}"),
                );
            }
        }
        let total = self.shown_trips();
        let missing = self.counts.iter().map(|r| r[5]).sum::<f32>();
        let ay = y + 85 + pitch * 5;
        u.text(
            x + 6,
            ay,
            sz,
            MINT,
            format!(
                "需求 {:.1}   旅次 {total:.1}   未服務 {missing:.1}",
                self.latent
            ),
        );
        u.text(
            x + 6,
            ay + 36,
            sz,
            TEXT,
            format!(
                "停車需求 {:.1}   車位 {:.0}   缺位 {:.1}",
                self.cars,
                self.space,
                (self.cars - self.space).max(0.)
            ),
        );
        u.text(
            x + 6,
            ay + 72,
            sz,
            TEXT,
            format!(
                "公車 {:.1}   輕軌 {:.1}   鐵路 {:.1}   地鐵 {:.1}",
                self.board[0], self.board[1], self.board[2], self.board[3]
            ),
        );
        u.text(x + 6, ay + 108, sz, MUTED, "日均旅次估計，轉乘計兩次上車。");
        u.text(
            x + 6,
            ay + 140,
            sz,
            MUTED,
            "無目的地與截斷列只列需求，不計旅次。",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Cell;
    fn fixture() -> (Town, usize) {
        let mut t = Town::generate(72, 777, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        let a = 15 * 72 + 6;
        // The origin block is centred on (4,12); include the approach to its south.
        for i in a - 2..=a + 50 {
            t.place(i, Kind::Road).unwrap();
        }
        (t, a)
    }
    fn edge(t: &Town, l: &Life, x: usize, y: usize) -> Ride {
        let g = Graph::new(t, &t.stats());
        let services = Services::new(l, t, &g);
        services.best(
            &services.access(&g.station_paths(x)),
            &services.access(&g.station_paths(y)),
        )
    }
    #[test]
    fn direct_transfer_and_unserved_are_exclusive() {
        let (mut t, a) = fixture();
        let mut l = Life::default();
        let bus = Kind::Project(catalog::find("bus").unwrap());
        for i in [a, a + 25, a + 50] {
            t.place(i, bus).unwrap();
        }
        for x in [a, a + 25] {
            l.route_point("busrt", x, &t).unwrap();
        }
        assert!(edge(&t, &l, a, a + 25).cost.is_finite());
        assert!(!edge(&t, &l, a, a).cost.is_finite());
        assert!(!edge(&t, &l, a, a + 50).cost.is_finite());
        l.network.new_line(crate::life::transit::Mode::Bus).unwrap();
        for x in [a + 25, a + 50] {
            l.route_point("busrt", x, &t).unwrap();
        }
        let two = edge(&t, &l, a, a + 50);
        assert_eq!(two.second, Some(1));
        let expected = l
            .network
            .lines
            .iter()
            .map(|line| line.interval as f32 * 0.5 + 25. * 0.95 + 2. * 1.8)
            .sum::<f32>()
            + 7.5;
        assert!((two.cost - expected).abs() < 1e-4);
        assert!(two.cost.is_finite());
        l.network.lines[1].paused = true;
        l.refresh(&t, &t.stats());
        assert!(!edge(&t, &l, a, a + 50).cost.is_finite());
        l.network.lines[1].paused = false;
        t.place(a + 38, Kind::Clear).unwrap();
        l.refresh(&t, &t.stats());
        assert!(!edge(&t, &l, a, a + 50).cost.is_finite());
        t.place(a + 38, Kind::Road).unwrap();
        l.refresh(&t, &t.stats());
        assert_eq!(edge(&t, &l, a, a + 50).cost, two.cost);
    }
    #[test]
    fn two_isolated_bus_corridors_charge_both_legs_and_leave_spill_unserved() {
        let (mut t, a) = fixture();
        let mut l = Life::default();
        // Two disconnected road networks. Stops 24 and 26 form a complex
        // at radius 2 despite the gap. Neither line spans the OD on its own.
        t.place(a + 25, Kind::Clear).unwrap();
        let bus = Kind::Project(catalog::find("bus").unwrap());
        for i in [a, a + 24, a + 26, a + 50] {
            t.place(i, bus).unwrap();
        }
        for x in [a, a + 24] {
            l.route_point("busrt", x, &t).unwrap();
        }
        l.network.new_line(crate::life::transit::Mode::Bus).unwrap();
        for x in [a + 26, a + 50] {
            l.route_point("busrt", x, &t).unwrap();
        }
        let mut s = t.stats();
        s.market.residents.insert(a, 100);
        s.market.active_positions.insert(a + 50, 100.);
        l.network.lines[0].cap = [10; 4];
        l.network.lines[1].cap = [2, 1, 2, 1];
        // qa/transfer-probe.mjs: seed 777, two disconnected 25-tile roads.
        // The isolated Lab fixture fixes the headways and disables T501
        // rescaling to test the T491 and T502 assignment independently.
        l.network.lines[0].interval = 10;
        l.network.lines[1].interval = 12;
        let transfer_cost = |town: &Town| {
            let g = Graph::new(town, &s);
            let service = Services::new(&l, town, &g);
            let access = |x| service.access(&g.block_paths(12 * town.n + x, None));
            let ride = service.best(&access(4), &access(52));
            assert!(ride.second.is_some());
            ride.cost
        };
        assert!((transfer_cost(&t) - 86.84).abs() < 1e-4);
        let mut passage = t.clone();
        let link = Kind::Project(catalog::find("walkTransfer502").unwrap());
        passage.place(14 * t.n + 31, link).unwrap();
        assert!((transfer_cost(&passage) - 83.84).abs() < 1e-4);
        passage.policy.fare = 0.92;
        assert!((transfer_cost(&passage) - 82.84).abs() < 1e-4);
        // Block (7,1) has no street within four tiles of (60,12).
        // Move one lot west into block (6,1), served at (52,15).
        assert_eq!(Report::read(&l, &t, &s).counts[0], [0.; 6]);
        s.market.active_positions.clear();
        s.market.active_positions.insert(a + 49, 100.);
        let r = Report::read(&l, &t, &s);
        // Work budget 100*.6*.3=18. The second line can take six riders.
        assert_eq!(r.counts[0], [0., 0., 0., 0., 6., 12.]);
        assert_eq!(r.board, [12., 0., 0., 0.]);
        l.network.lines[1].cap = [0; 4];
        assert_eq!(Report::read(&l, &t, &s).counts[0], [0.; 6]);
        l.network.lines[1].cap = [10; 4];
        let full = Report::read(&l, &t, &s);
        assert!((full.counts[0][4] - 18.).abs() < 1e-4);
        // A broken first segment must remove the pair entirely.
        t.place(a + 12, Kind::Clear).unwrap();
        l.refresh(&t, &t.stats());
        assert_eq!(Report::read(&l, &t, &s).counts[0], [0.; 6]);
        t.place(a + 12, Kind::Road).unwrap();
        l.refresh(&t, &t.stats());
        assert!(Report::read(&l, &t, &s).counts[0][4] > 0.);
    }
    #[test]
    fn blocks_have_demand_before_any_portrait_is_sampled() {
        assert_eq!(
            [72, 144, 216, 432, 648, 1000].map(width),
            [8, 8, 10, 16, 24, 24]
        );
        let (mut t, a) = fixture();
        let home = a - t.n;
        let job = home + 12;
        t.place(home, Kind::Home).unwrap();
        t.place(job, Kind::Shop).unwrap();
        t.cells[home].level = 3;
        t.cells[job].level = 3;
        let mut s = t.stats();
        s.pop = 100;
        s.jobs = 100;
        s.served.fill(true);
        s.market.purchasing = 1.;
        let l = Life::default();
        let before = Report::read(&l, &t, &s);
        assert!((l.od_count(&t, &s) - 24.5).abs() < 0.001);
        assert!((before.counts[0].iter().sum::<f32>() - 18.).abs() < 0.001);
        assert!(before.counts[0][0] > 0. && before.counts[0][2] > 0.);
        assert_eq!(before.counts[0][1], 0.);
        t.place(a + 6, Kind::Clear).unwrap();
        let cut = Report::read(&l, &t, &s);
        assert_eq!(cut.latent, before.latent);
        assert_eq!(l.od_count(&t, &s), 0.);
        t.place(a + 6, Kind::Road).unwrap();
        assert_eq!(Report::read(&l, &t, &s).counts, before.counts);
    }
    #[test]
    fn a_clinic_takes_as_many_visitors_as_last_nights_staff_can_see() {
        let (mut t, a) = fixture();
        let clinic = a - t.n;
        let kind = Kind::Project(catalog::find("clinic").unwrap());
        t.place(clinic, kind).unwrap();
        let mut s = t.stats();
        let visitors = |s: &Stats| {
            let blocks = parcels(&t, s, &Graph::new(&t, s));
            blocks.iter().map(|b| b.supply[3]).sum::<f32>()
        };
        // Nobody has counted the staff of a building that opens today.
        s.powered.insert(clinic);
        assert_eq!(visitors(&s), 80.);
        s.powered.clear();
        assert!((visitors(&s) - 24.).abs() < 1e-4);
        s.market.civic_places.insert(clinic, 0.5);
        assert_eq!(visitors(&s), 40.);
        s.market.civic_places.insert(clinic, 0.);
        assert_eq!(visitors(&s), 0.);
    }
    #[test]
    fn powered_dry_second_row_zones_make_trips_and_respect_cuts() {
        let (mut t, a) = fixture();
        let home = a - 2 * t.n + 1;
        let shop = home + 12;
        t.place(home, Kind::Home).unwrap();
        t.place(shop, Kind::Shop).unwrap();
        t.cells[home].level = 2;
        t.cells[shop].level = 2;
        let mut s = t.stats();
        s.powered.extend([home, shop]);
        s.served.fill(false);
        s.pop = 10;
        s.jobs = 9;
        s.market.purchasing = 0.75;
        let l = Life::default();
        // Work 10*.6*.3, shopping 10*.065*(.72+.28*.75), rounded per OD.
        let trips = l.od_count(&t, &s);
        assert!((trips - 2.4045).abs() < 0.001);
        s.powered.remove(&shop);
        assert_eq!(l.od_count(&t, &s), 0.);
        s.powered.insert(shop);
        t.place(a + 6, Kind::Clear).unwrap();
        assert_eq!(l.od_count(&t, &s), 0.);
        t.place(a + 6, Kind::Road).unwrap();
        assert_eq!(l.od_count(&t, &s), trips);
    }
    #[test]
    fn quarter_22_ranked_od_rows_preserve_individual_thousandths() {
        for (trips, expected) in [
            ([0.716, 0.332, 0.328, 0.274], 1.7),
            ([0.730, 0.344, 0.316, 0.260], 1.6),
        ] {
            let mut r = Report::default();
            for take in trips {
                r.record_trips(take);
            }
            assert_eq!(r.shown_trips(), expected);
        }
    }
    #[test]
    fn quarter_22_d37_blackout_keeps_shopping_without_creating_work() {
        // Lab quarter-detail, D37. Three commercial plots in block 50003
        // and thirteen in 50004 all lost power. The three occupied homes
        // still generate shopping trips from 50002 at D36 purchasing power.
        let mut t = Town::generate(72, 22, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        t.day = 37;
        t.weather = 0;
        for x in 18..=40 {
            t.place(42 * 72 + x, Kind::Road).unwrap();
        }
        for i in [
            2911, 2912, 2913, 2914, 2915, 2983, 2984, 2985, 2986, 3128, 3129, 3131, 3199, 3200,
            3202, 3203,
        ] {
            t.cells[i] = Cell {
                kind: Kind::Shop,
                level: 1,
            };
        }
        t.rebuild_sites();
        let mut s = t.stats();
        s.market.residents = BTreeMap::from([(2901, 6), (2902, 6), (2903, 6)]);
        s.market.active_positions.clear();
        s.powered.clear();
        s.pop = 18;
        s.jobs = 0;
        let mut life = Life::default();
        life.network.buying_power = [0.687, 0.444];
        let report = Report::read(&life, &t, &s);
        let rows: Vec<_> = report
            .pairs
            .iter()
            .map(|(p, o, d, a)| (*p, *o, *d, a[0]))
            .collect();
        assert_eq!(rows, [(1, 3188, 3204, 0.772), (1, 3188, 3196, 0.296)]);
        assert_eq!(life.od_count(&t, &s), 1.068);
        assert_eq!(report.counts[0], [0.; 6]);
        t.place(42 * 72 + 24, Kind::Clear).unwrap();
        assert_eq!(life.od_count(&t, &s), 0.);
    }
    #[test]
    fn district_41021_d3_tied_origins_follow_first_building_not_block_corner() {
        // The town has eight residents in each origin but just 5*.38
        // work trips available. The northernmost building is in block 2.
        let mut t = Town::generate(72, 41021, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        t.day = 3;
        t.weather = 0;
        for x in 11..=28 {
            t.place(36 * 72 + x, Kind::Road).unwrap();
        }
        t.place(36 * 72 + 10, Kind::Tower).unwrap();
        t.place(36 * 72 + 29, Kind::Power).unwrap();
        let mut s = t.stats();
        s.pop = 16;
        s.jobs = 5;
        s.market.residents = BTreeMap::from([(2540, 8), (2751, 8)]);
        s.market.active_positions.insert(2762, 5.);
        let report = Report::read(&Life::default(), &t, &s);
        let trips: Vec<_> = report
            .pairs
            .iter()
            .map(|(p, o, d, a)| (*p, *o, *d, a[0]))
            .collect();
        assert_eq!(trips, [(0, 2612, 2620, 1.44), (0, 2604, 2620, 0.46)]);
    }

    #[test]
    fn h02_fire_does_not_erase_earlier_census_or_duplicate_surviving_jobs() {
        let (t, _) = fixture();
        let mut s = t.stats();
        let g = Graph::new(&t, &s);
        // Seed 777 lost home 2766 on D18 and 2765 on D22, after dispatch.
        for (home, residents, pop, jobs) in [(2766, 6, 60, 117), (2765, 5, 76, 105)] {
            assert_eq!(t.cells[home].kind, Kind::Grass);
            s.market.residents = BTreeMap::from([(home, residents), (2834, pop - residents)]);
            s.market.active_positions = BTreeMap::from([(2772, 4.), (2560, jobs as f64 - 4.)]);
            let blocks = parcels(&t, &s, &g);
            assert_eq!(blocks.iter().map(|b| b.people).sum::<f32>(), pop as f32);
            assert_eq!(blocks.iter().map(|b| b.supply[0]).sum::<f32>(), jobs as f32);
        }
    }
    // Reconstruct the captured H02 D3 census without running the economy.
    // The three new buildings visible on D3 entered after mobility dispatch.
    #[test]
    fn h02_seed22_d3_work_only_then_new_shop_becomes_eligible() {
        let mut t = Town::generate(72, 22, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        t.day = 3;
        t.weather = 0;
        let start = 42 * 72 + 20;
        for j in start..start + 24 {
            t.place(j, Kind::Road).unwrap();
        }
        for (i, k, age) in [
            (2906, Kind::Home, 1),
            (3195, Kind::Home, 1),
            (2919, Kind::Factory, 1),
            (2922, Kind::Factory, 0),
            (2983, Kind::Shop, 0),
            (3207, Kind::Factory, 0),
        ] {
            t.place(i, k).unwrap();
            t.cells[i].level = 1;
            t.restore_zone_age(i, age);
        }
        let mut s = t.stats();
        s.pop = 16;
        s.jobs = 5;
        s.traffic = 0;
        s.market.purchasing = 0.469;
        s.market.residents = BTreeMap::from([(2906, 8), (3195, 8)]);
        s.market.active_positions = BTreeMap::from([(2919, 5.)]);
        s.powered.extend([2906, 3195, 2919, 2922, 2983, 3207]);
        let mut life = Life::default();
        assert!(life.commute_penalties(&t).is_empty());
        let r = Report::read(&life, &t, &s);
        assert!((life.od_count(&t, &s) - 1.9).abs() < 0.0001);
        assert_eq!(r.counts[1], [0.; 6]);
        assert_eq!((r.counts[0][0] * 10.).round(), 12.);
        assert_eq!((r.counts[0][2] * 10.).round(), 7.);
        assert_eq!((r.cars * 10.).round(), 3.);
        assert_eq!(r.space, 20.);
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&2919], 1.);
        let home_center = 44 * 72 + 28;
        assert_eq!(life.network.opportunities[&home_center], 16);
        assert_eq!(life.network.opportunities[&(home_center + 8)], 24);
        assert!((life.commute_penalties(&t)[&2906] - 0.1596).abs() < 1e-8);
        let saved = serde_json::to_string(&life).unwrap();
        let restored: Life = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.commute_penalties(&t), life.commute_penalties(&t));
        t.day += 1;
        s.market
            .active_positions
            .extend([(2983, 4.), (2922, 5.), (3207, 5.)]);
        s.jobs = 19;
        life.network.buying_power = [0.469, 0.469];
        let r = Report::read(&life, &t, &s);
        assert_eq!((r.counts[1].iter().sum::<f32>() * 10.).round(), 9.);
        assert_eq!((r.counts[0].iter().sum::<f32>() * 100.).round(), 276.);
        assert_eq!((r.counts[1].iter().sum::<f32>() * 100.).round(), 89.);
        s.market.purchasing = 1.;
        t.mobility_grace = 11;
        let matched = life.labor_access(&t, &s);
        let same_day = Report::read(&life, &t, &s);
        assert_eq!((life.od_count(&t, &s) * 10.).round(), 36.);
        assert_eq!((same_day.counts[1].iter().sum::<f32>() * 100.).round(), 89.);
        assert_eq!(matched[&2983], 1.);
        assert!((matched[&2919] - 0.9548).abs() < 0.002);
        assert!((matched[&2922] - 0.9373).abs() < 0.002);
    }
    #[test]
    fn bike_rebalance_preserves_riders_and_respects_cutoff() {
        let (mut walk, mut cars, mut missed) = (4., 4., 2.);
        assert_eq!(
            rebalance_bikes(10., 73., &mut walk, &mut cars, &mut missed),
            0.
        );
        let bike = rebalance_bikes(10., 20., &mut walk, &mut cars, &mut missed);
        assert!((bike - 6.2).abs() < 1e-5);
        assert_eq!(missed, 0.);
        assert!((walk + cars + missed + bike - 10.).abs() < 1e-5);
    }

    #[test]
    fn wet_weather_and_signal_power_change_network_cost() {
        let (mut t, a) = fixture();
        let mid = a + 4;
        t.place(mid + t.n, Kind::Road).unwrap();
        t.place(mid - t.n, Kind::Road).unwrap();
        t.place(mid, Kind::Project(catalog::find("light").unwrap()))
            .unwrap();
        let mut s = t.stats();
        s.served[mid] = true;
        s.power = 10;
        s.traffic = 0;
        t.weather = 0;
        let on = Graph::new(&t, &s).paths(a);
        assert!((on.cost(a + 8, 0) - 8.24).abs() < 0.001);
        assert!((on.cost(a + 8, 2) - 8.84).abs() < 0.001);
        s.served[mid] = false;
        t.weather = 2;
        let off = Graph::new(&t, &s).paths(a);
        assert!(off.cost(a + 8, 0) > on.cost(a + 8, 0));
        assert!((off.cost(a + 8, 2) - 8.44).abs() < 0.001);
    }
}
