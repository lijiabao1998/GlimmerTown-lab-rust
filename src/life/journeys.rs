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
    counts: [[f32; 6]; 5],
    // Latent demand, including trips for which no destination was available.
    latent: f32,
    board: [f32; 4],
    space: f32,
    cars: f32,
    origins: usize,
    excluded: usize,
}
#[derive(Default)]
struct Block {
    center: usize,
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
    match n {
        0..=144 => 8,
        145..=216 => 10,
        217..=432 => 16,
        _ => 24,
    }
}

fn parcels(t: &Town, s: &Stats, g: &Graph) -> Vec<Block> {
    let mut blocks = BTreeMap::<usize, Block>::new();
    let n = t.n;
    let b = width(n);
    for i in t.occupied().chain(t.layered_sites().filter(|&j| {
        matches!(
            t.cells[j].kind,
            Kind::Water | Kind::Tree | Kind::Grass | Kind::Hill
        )
    })) {
        let tile = t.cells[i];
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
        if !s.market.residents.is_empty() && class(tile.kind) == Some(Class::Housing) {
            let residents = s.market.residents.get(&i).copied().unwrap_or_default();
            if residents > 0 {
                part.people += residents as f32;
            }
        } else if matches!(class(tile.kind), Some(Class::Housing))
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
        if !s.market.active_positions.is_empty() {
            jobs[0] = s
                .market
                .active_positions
                .get(&i)
                .copied()
                .unwrap_or_default()
                .max(0.) as f32;
            if class(tile.kind) == Some(Class::Commerce) && (lv > 0 || entry.is_some()) {
                jobs[1] = (jobs[0] * 2.15).max(8.);
            }
        }
        for (k, v) in jobs.into_iter().enumerate() {
            if v > 0. {
                part.supply[k] += v;
            }
        }
    }
    let mut parts: Vec<_> = blocks.into_values().collect();
    let pop = parts.iter().map(|b| b.people).sum::<f32>();
    let jobs = parts.iter().map(|b| b.supply[0]).sum::<f32>();
    for block in &mut parts {
        if s.market.residents.is_empty() {
            block.people *= s.pop.max(0) as f32 / pop.max(1.);
        }
        if s.market.active_positions.is_empty() {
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
fn budget(people: f32, p: usize, s: &Stats) -> f32 {
    let pp = if s.market.purchasing > 0. {
        (s.market.purchasing as f32).clamp(0.45, 1.45)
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
    to: usize,
    weight: f32,
    costs: [f32; 4],
    ride: Ride,
}

impl Report {
    pub(super) fn read(l: &Life, t: &Town, s: &Stats) -> Self {
        let graph = Graph::new(t, s);
        let mut services = Services::new(l, t, &graph);
        let blocks = parcels(t, s, &graph);
        let mut report = Self {
            space: blocks.iter().map(|b| b.parking).sum(),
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
        for o in origins {
            let paths = graph.block_paths(o.center, o.start);
            let origin = services.access(&paths);
            for p in 0..5 {
                let qty = budget(o.people, p, s);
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
                    let car = block.goals[p].map_or(f32::INFINITY, |dest| paths.cost(dest, 2));
                    let target = access.entry(block.center).or_insert_with(|| {
                        if services.empty() {
                            Vec::new()
                        } else {
                            services.access(&graph.block_paths(block.center, None))
                        }
                    });
                    let ride = services.best(&origin, target);
                    let costs = [
                        (wd * 1.03).max(1.4),
                        if block.bike > 0. {
                            (bd * 0.55 + 2.5 + (8. - block.bike).max(0.) * 0.12).max(2.2)
                        } else {
                            f32::INFINITY
                        },
                        7. + car * 0.98
                            + (s.traffic as f32 / 100.).clamp(0., 2.) * 7.
                            + 6.5 * (pressure[i] / block.parking.max(5.)).min(2.),
                        ride.cost * [0.93, 1., 0.95, 0.96, 1.08][p],
                    ];
                    let best = costs.iter().copied().fold(f32::INFINITY, f32::min);
                    if !best.is_finite() {
                        continue;
                    }
                    let weight = block.supply[p] / (4. + if same { 1. } else { best }).powf(1.22);
                    options.push(Choice {
                        to: i,
                        weight,
                        costs,
                        ride,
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
                    let share = shares(q.costs);
                    pressure[q.to] += v * share[2] * [0.42, 0.56, 0.34, 0.34, 0.48][p];
                    data[p].push((q, v));
                }
            }
        }
        for (p, rows) in data.iter_mut().enumerate() {
            rows.sort_by(|a, b| b.1.total_cmp(&a.1));
            let cap = [160, 100, 90, 80, 90][p];
            report.excluded += rows.len().saturating_sub(cap);
            for &(choice, take) in rows.iter().take(cap) {
                let part = shares(choice.costs);
                for (k, v) in part[..3].iter().enumerate() {
                    report.counts[p][k] += take * v;
                }
                let desired = take * part[3];
                let ride = services.board(choice.ride, desired);
                // No seats: drive if a road path exists, otherwise count
                // the generated OD as unserved, retaining it in total trips.
                report.counts[p][if choice.costs[2].is_finite() { 2 } else { 5 }] += desired - ride;
                report.counts[p][3 + usize::from(choice.ride.second.is_some())] += ride;
                report.board[choice.ride.first] += ride;
                if let Some(m) = choice.ride.second {
                    report.board[m] += ride;
                }
            }
        }
        report.cars = pressure.into_iter().sum();
        report
    }
}
#[cfg(test)]
impl Life {
    pub(crate) fn od_count(&self, t: &Town, s: &Stats) -> f32 {
        let r = Report::read(self, t, s);
        r.counts.iter().flatten().sum()
    }
}
fn shares(costs: [f32; 4]) -> [f32; 4] {
    let mut w = costs.map(|v| if v.is_finite() { 1. / (v * v) } else { 0. });
    let total = w.iter().sum::<f32>();
    if total > 0. {
        for value in &mut w {
            *value /= total;
        }
    }
    w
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
        let total = self.counts.iter().flatten().sum::<f32>();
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
        assert_eq!(two.second, Some(0));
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
