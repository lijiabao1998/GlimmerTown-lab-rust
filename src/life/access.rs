//! T502: costs are hundredths of one nominal street tile. A route uses
//! connected nodes only. Dijkstra averages adjacent costs at each step.
use super::{Kind, Life, Stats, Town, catalog};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap},
};
const INF: f32 = f32::INFINITY;
pub(super) fn dist(a: usize, b: usize, n: usize) -> usize {
    (a % n).abs_diff(b % n) + (a / n).abs_diff(b / n)
}
fn around(i: usize, n: usize, r: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % n, i / n);
    (y.saturating_sub(r)..=(y + r).min(n - 1))
        .flat_map(move |v| (x.saturating_sub(r)..=(x + r).min(n - 1)).map(move |u| v * n + u))
        .filter(move |&j| dist(i, j, n) <= r)
}
fn adjacent(i: usize, n: usize) -> impl Iterator<Item = usize> {
    [
        (i >= n).then(|| i - n),
        (i % n + 1 < n).then_some(i + 1),
        (i / n + 1 < n).then_some(i + n),
        (!i.is_multiple_of(n)).then(|| i - 1),
    ]
    .into_iter()
    .flatten()
}
#[derive(Default, Clone, Copy)]
struct Node {
    cost: [u16; 3],
    rack: u16,
    transfer: bool,
    entrance: bool,
    light: bool,
    fly: bool,
    major: bool,
}
pub(super) struct Graph {
    nodes: Vec<Node>,
    n: usize,
}
type Map = HashMap<usize, u32>;
pub(super) struct Paths([Map; 3]);
impl Paths {
    pub(super) fn cost(&self, i: usize, k: usize) -> f32 {
        self.0[k].get(&i).map_or(INF, |&u| u as f32 / 100.)
    }
}
impl Graph {
    pub(super) fn new(t: &Town, s: &Stats) -> Self {
        let mut nodes = vec![Node::default(); t.cells.len()];
        let wet = match t.weather {
            1 => 0.5,
            2 => 1.,
            _ => 0.,
        };
        for i in t
            .occupied()
            .chain(t.layered_sites().filter(|&i| !t.cells[i].kind.is_road()))
        {
            let kind = t.cells[i].kind;
            if t.road_closed(i) {
                continue;
            }
            let id = if let Kind::Project(k) = kind {
                catalog::get(k).id
            } else {
                ""
            };
            let mut node = Node::default();
            if kind.is_road() {
                node.cost = match id {
                    "alley" => [100, 114, 200],
                    "coll" => [112, 118, 71],
                    "art" => [126, 142, 50],
                    "hwy" => [0, 0, 29],
                    _ => [103, 108, 100],
                };
                node.major = matches!(id, "art" | "hwy");
            }
            for key in std::iter::once(id).chain(t.layers(i).iter().map(|&k| catalog::get(k).id)) {
                match key {
                    "light" => node.light = true,
                    "interchange" => node.fly = true,
                    "footpath502" => node.cost[0] = 72,
                    "bikeLane" | "bikeLane502" => node.cost[1] = 62,
                    "bikePath502" | "stationCyclePath008" => node.cost = [82, 58, node.cost[2]],
                    "crossing502" => node.cost = [72, 90, node.cost[2]],
                    "footbridge502" => node.cost = [72, 82, node.cost[2]],
                    "underpass502" => node.cost = [82, 82, node.cost[2]],
                    "bikeRack502"
                    | "bikeHub502"
                    | "stationCycleParking008"
                    | "stationEntrance502"
                    | "stationEntranceLarge502"
                    | "stationEntrance008"
                    | "parkRide502"
                    | "walkTransfer502"
                    | "stationWalkTransfer008" => {
                        if node.cost[0] == 0 {
                            node.cost[0] = 78;
                        }
                        if node.cost[1] == 0 {
                            node.cost[1] = 88;
                        }
                        if key.contains("Rack") || key.contains("CycleParking") {
                            node.rack = 20;
                        }
                        if key == "bikeHub502" {
                            node.rack = 100;
                        }
                        node.transfer |= key.contains("Transfer");
                        node.entrance |= key.contains("Entrance");
                    }
                    _ => {}
                }
            }
            node.cost[0] = (f32::from(node.cost[0]) * (1. + wet * 0.10)).round() as u16;
            node.cost[1] = (f32::from(node.cost[1]) * (1. + wet * 0.28)).round() as u16;
            nodes[i] = node;
        }
        // T503: grade separation, signals and loss of signal power change
        // the cost of going through a junction. Delay uses the city load
        // where the Rust simulation has no directional approach counters.
        for i in t.occupied() {
            if nodes[i].cost[2] == 0 {
                continue;
            }
            let mut degree = 0;
            let mut major = nodes[i].major;
            for j in adjacent(i, t.n) {
                if nodes[j].cost[2] > 0 {
                    degree += 1;
                    major |= nodes[j].major;
                }
            }
            if degree < 3 {
                continue;
            }
            let signal = nodes[i].light || (degree == 4 && major);
            let (wait, capacity): (f32, f32) = if nodes[i].fly {
                (0.8, 1.36)
            } else if signal && s.served[i] && s.power >= 0 {
                (8.5, 0.94)
            } else if signal || degree >= 4 {
                (4.5, 0.78)
            } else {
                (3., 0.64)
            };
            let delay =
                (wait + (s.traffic as f32 / 100. / capacity - 0.58).max(0.) * 24.).clamp(0.4, 58.);
            nodes[i].cost[2] += (delay * 10.).round() as u16;
        }
        Self { nodes, n: t.n }
    }
    pub(super) fn portal(&self, root: usize, size: usize) -> Option<usize> {
        if self.nodes[root].cost != [0; 3] {
            return Some(root);
        }
        (0..size)
            .flat_map(|dy| (0..size).flat_map(move |dx| adjacent(root + dy * self.n + dx, self.n)))
            .find(|&i| self.nodes[i].cost != [0; 3])
    }
    // T502 uses the eight closest walk / bicycle nodes around the block centre.
    fn entrances(&self, i: usize, k: usize) -> Vec<(u32, usize)> {
        let mut nodes: Vec<_> = around(i, self.n, 4)
            .filter(|&j| self.nodes[j].cost[k] > 0)
            .map(|j| ((dist(i, j, self.n) * 100) as u32, j))
            .collect();
        nodes.sort_unstable();
        nodes.truncate(8);
        nodes
    }
    pub(super) fn block_paths(&self, center: usize, car: Option<usize>) -> Paths {
        Paths([
            self.search(self.entrances(center, 0), 0, 3800),
            self.search(self.entrances(center, 1), 1, 7200),
            car.map_or_else(Map::new, |i| self.shortest(i, 2, 16000)),
        ])
    }
    pub(super) fn block_cost(&self, paths: &Paths, center: usize, k: usize) -> f32 {
        self.entrances(center, k)
            .into_iter()
            .map(|(d, j)| paths.cost(j, k) + d as f32 / 100.)
            .filter(|&d| d <= [38., 72.][k])
            .fold(INF, f32::min)
    }
    fn shortest(&self, start: usize, k: usize, max: u32) -> Map {
        self.search(vec![(0, start)], k, max)
    }
    fn search(&self, starts: Vec<(u32, usize)>, k: usize, max: u32) -> Map {
        let mut d = Map::new();
        let mut q = BinaryHeap::new();
        for (cost, i) in starts {
            if self.nodes[i].cost[k] > 0 {
                d.insert(i, cost);
                q.push(Reverse((cost, i)));
            }
        }
        while let Some(Reverse((cost, i))) = q.pop() {
            if d[&i] != cost {
                continue;
            }
            for j in adjacent(i, self.n) {
                let edge = self.nodes[j].cost[k];
                if edge == 0 {
                    continue;
                }
                let next = cost + u32::from(edge + self.nodes[i].cost[k]) / 2;
                if next > max || d.get(&j).is_some_and(|&v| v <= next) {
                    continue;
                }
                d.insert(j, next);
                q.push(Reverse((next, j)));
            }
        }
        d
    }
    #[cfg(test)]
    pub(super) fn paths(&self, i: usize) -> Paths {
        Paths([
            self.shortest(i, 0, 3800),
            self.shortest(i, 1, 7200),
            self.shortest(i, 2, 16000),
        ])
    }
    #[cfg(test)]
    pub(super) fn station_paths(&self, i: usize) -> Paths {
        Paths([
            self.shortest(i, 0, 2200),
            self.shortest(i, 1, 4500),
            Map::new(),
        ])
    }
    pub(super) fn racks(&self, i: usize) -> usize {
        self.nodes[i].rack as usize
    }
}
#[derive(Clone, Copy, Default)]
pub(super) struct Ride {
    pub cost: f32,
    leg: usize,
    transfer: Option<usize>,
    pub first: usize,
    pub second: Option<usize>,
}
#[derive(Clone, Copy)]
struct Stop {
    tile: usize,
    portal: usize,
    pos: usize,
    rack: bool,
}
struct Route {
    left: f32,
    mode: usize,
    stops: Vec<Stop>,
    fixed: f32,
}
impl Route {
    fn leg(&self, a: usize, b: usize) -> f32 {
        if a == b {
            return INF;
        }
        self.fixed
            + self.stops[a].pos.abs_diff(self.stops[b].pos) as f32
                * [0.95, 0.72, 0.58, 0.52][self.mode]
    }
}
type Access = Vec<Option<(usize, f32)>>;
pub(super) struct Services {
    lines: Vec<Route>,
    changes: Vec<(usize, usize, usize, usize, f32)>,
}
impl Services {
    pub(super) fn new(l: &Life, t: &Town, g: &Graph) -> Self {
        let mut lines = vec![];
        for line in &l.network.lines {
            if !line.ready() || line.cap.iter().sum::<i32>() <= 0 {
                continue;
            }
            let mode = line.mode as usize;
            let mut stops = vec![];
            let mut cursor = 0;
            for (j, &tile) in line.stations.iter().enumerate() {
                if !line.serves(j) {
                    continue;
                }
                let size = if let Kind::Project(k) = t.cells[tile].kind {
                    catalog::get(k).size
                } else {
                    1
                };
                let Some(portal) = around(tile, t.n, 4)
                    .filter(|&q| g.nodes[q].entrance)
                    .min_by_key(|&q| dist(q, tile, t.n))
                    .or_else(|| g.portal(tile, size))
                else {
                    continue;
                };
                if let Some(off) = line.path[cursor..]
                    .iter()
                    .position(|&p| p == portal || p == tile)
                {
                    cursor += off;
                } else {
                    cursor = (cursor + 1).min(line.path.len() - 1);
                }
                stops.push(Stop {
                    tile,
                    portal,
                    pos: cursor,
                    rack: around(tile, t.n, 6).any(|i| g.nodes[i].rack > 0),
                });
            }
            if stops.len() < 2 {
                continue;
            }
            let crowd = match line.status() {
                "超載" => 8.,
                "擁擠" => 3.,
                _ => 0.,
            };
            let fare = [2., 2.4, 3.4, 2. + (line.path.len() as f32 / 30.).round()][mode]
                * [0.75, 1., 1.35][line.fare]
                * t.policy.fare;
            lines.push(Route {
                left: line.cap.iter().sum::<i32>() as f32,
                mode,
                stops,
                fixed: line.interval as f32 * 0.5 + fare * 1.8 + crowd,
            });
        }
        let mut locations = BTreeMap::<usize, Vec<(usize, usize)>>::new();
        let mut changes = vec![];
        for (i, a) in lines.iter().enumerate() {
            for (j, s) in a.stops.iter().enumerate() {
                for tile in around(s.tile, t.n, 2) {
                    let Some(nearby) = locations.get(&tile) else {
                        continue;
                    };
                    for &(k, h) in nearby {
                        if k == i {
                            continue;
                        }
                        let b = lines[k].stops[h];
                        let link = g.shortest(s.portal, 0, 550);
                        if !link.contains_key(&b.portal) {
                            continue;
                        }
                        let price = if link.keys().any(|&p| g.nodes[p].transfer) {
                            4.5
                        } else if t.policy.fare < 1. {
                            3.5
                        } else {
                            7.5
                        };
                        changes.push((i, j, k, h, price));
                        changes.push((k, h, i, j, price));
                    }
                }
                locations.entry(s.tile).or_default().push((i, j));
            }
        }
        Self { lines, changes }
    }
    // T491 charges capacity to every line involved in a journey.
    pub(super) fn board(&mut self, ride: Ride, want: f32) -> f32 {
        if want <= 0.001 || !ride.cost.is_finite() {
            return 0.;
        }
        let mut take = want.min(self.lines[ride.leg].left);
        if let Some(j) = ride.transfer {
            take = take.min(self.lines[j].left);
            self.lines[j].left -= take;
        }
        self.lines[ride.leg].left -= take;
        take
    }
    pub(super) fn empty(&self) -> bool {
        self.lines.is_empty()
    }
    pub(super) fn access(&self, path: &Paths) -> Access {
        self.lines
            .iter()
            .map(|l| {
                l.stops
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| {
                        let wd = path.cost(s.portal, 0);
                        let bd = path.cost(s.portal, 1);
                        let mut best = if wd <= 22. { wd * 1.05 } else { INF };
                        if s.rack && bd <= 45. {
                            best = best.min(bd * 0.52 + 2.8);
                        }
                        best.is_finite().then_some((i, best))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            })
            .collect()
    }
    pub(super) fn best(&self, from: &Access, to: &Access) -> Ride {
        let mut best = Ride {
            cost: INF,
            ..Ride::default()
        };
        for (i, l) in self.lines.iter().enumerate() {
            if let (Some((a, w)), Some((b, e))) = (from[i], to[i]) {
                let cost = l.leg(a, b) + w * 1.35 + e * 1.15;
                if cost < best.cost {
                    best = Ride {
                        cost,
                        leg: i,
                        transfer: None,
                        first: l.mode,
                        second: None,
                    };
                }
            }
        }
        for &(i, x, k, y, fee) in &self.changes {
            if let (Some((a, w)), Some((b, e))) = (from[i], to[k]) {
                let cost =
                    self.lines[i].leg(a, x) + self.lines[k].leg(y, b) + fee + w * 1.35 + e * 1.15;
                if cost < best.cost {
                    best = Ride {
                        cost,
                        leg: i,
                        transfer: Some(k),
                        first: self.lines[i].mode,
                        second: Some(self.lines[k].mode),
                    };
                }
            }
        }
        best
    }
}
