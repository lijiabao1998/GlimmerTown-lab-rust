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
impl Town {
    // T502's distance map is cached by network revision, not calendar day.
    // Only roads and active travel infrastructure change the graph. Avoid
    // invalidating on every new house or workplace in the district.
    pub(crate) fn active_route_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.n.hash(&mut h);
        let active = |id: &str| {
            id.ends_with("502")
                || id == "bikeLane"
                || id.starts_with("station") && id.ends_with("008")
        };
        for i in self.occupied() {
            let kind = self.cells[i].kind;
            let id = if let Kind::Project(k) = kind {
                catalog::get(k).id
            } else {
                ""
            };
            if kind.is_road() || active(id) {
                (i, id, self.road_closed(i)).hash(&mut h);
            }
        }
        for i in self.layered_sites() {
            for &k in self.layers(i) {
                if active(catalog::get(k).id) {
                    (i, k).hash(&mut h);
                }
            }
        }
        h.finish()
    }
}
impl Graph {
    pub(super) fn new(t: &Town, s: &Stats) -> Self {
        let mut nodes = vec![Node::default(); t.cells.len()];
        let wet = match t.mobility_weather() {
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
        self.near_nodes(i, k, 4)
    }
    fn near_nodes(&self, i: usize, k: usize, radius: usize) -> Vec<(u32, usize)> {
        let mut nodes: Vec<_> = around(i, self.n, radius)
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
#[derive(Clone, Copy)]
pub(super) struct Ride {
    pub cost: f32,
    leg: usize,
    pub second: Option<usize>,
}
impl Ride {
    const NONE: Self = Self {
        cost: INF,
        leg: 0,
        second: None,
    };
}
type Ref = (usize, usize);
type Seed = (u32, usize);
struct Stop {
    tile: usize,
    pos: usize,
    walk: Vec<Seed>,
    bike: Vec<Seed>,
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
            + self.stops[a].pos.abs_diff(self.stops[b].pos).max(1) as f32
                * [0.95, 0.72, 0.58, 0.52][self.mode]
    }
}
type Access = Vec<Option<(usize, f32)>>;
type Hub = (usize, usize, f32);
type Changes = BTreeMap<(usize, usize), Vec<Hub>>;
pub(super) struct Services {
    lines: Vec<Route>,
    changes: Changes,
}
#[derive(Default)]
pub(super) struct Allocation {
    pub walk: f32,
    pub direct: f32,
    pub transfer: f32,
    pub surface: f32,
    pub board: [f32; 4],
}
fn access_cost(seeds: &[Seed], path: &Paths, mode: usize) -> f32 {
    seeds
        .iter()
        .map(|&(d, i)| path.cost(i, mode) + d as f32 / 100.)
        .fold(INF, f32::min)
}
// L106425/431. Resolve a surface facility to specific station references.
// Rust saves contain the facility tile but not the historical reference.
fn nearest(refs: &[Ref], tile: usize, n: usize, radius: usize, limit: usize) -> Vec<Ref> {
    let mut near: Vec<_> = refs
        .iter()
        .filter_map(|&(mode, station)| {
            let distance = dist(tile, station, n);
            (distance <= radius).then_some((distance, mode, station))
        })
        .collect();
    near.sort_by_cached_key(|&(d, m, i)| (d, [0, 3, 2, 1][m], i.to_string()));
    let mut result = vec![];
    for (_, mode, station) in near.into_iter().take(limit) {
        if !result.contains(&(mode, station)) {
            result.push((mode, station));
        }
    }
    result
}
// L103178–183: a complex includes all stations connected by a chain of
// two-tile links. Non-running stations can join the cluster, not the ride.
fn complexes(lines: &[Route], refs: &[Ref], n: usize, integrated: bool) -> Changes {
    let mut pending: std::collections::BTreeSet<_> = refs.iter().map(|p| p.1).collect();
    let mut roots = BTreeMap::new();
    while let Some(root) = pending.pop_first() {
        let mut frontier = vec![root];
        while let Some(i) = frontier.pop() {
            roots.insert(i, root);
            for j in around(i, n, 2) {
                if pending.remove(&j) {
                    frontier.push(j);
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, BTreeMap<usize, usize>> = BTreeMap::new();
    for (i, l) in lines.iter().enumerate() {
        for (j, s) in l.stops.iter().enumerate() {
            // L103194: all member stations tie at distance zero, first wins.
            groups
                .entry(roots[&s.tile])
                .or_default()
                .entry(i)
                .or_insert(j);
        }
    }
    let mut changes = Changes::new();
    let cost = if integrated { 3.5 } else { 7.5 };
    for members in groups.values() {
        for (&i, &a) in members {
            for (&k, &b) in members {
                if i != k {
                    changes.entry((i, k)).or_default().push((a, b, cost));
                }
            }
        }
    }
    changes
}
// L103279, 106470: a passage can improve the hub selected for an existing
// ordered line pair. A passage alone never adds a new pair to T491.
fn passage(changes: &mut Changes, lines: &[Route], first: Ref, second: Ref) {
    let find = |i: usize, r: Ref| {
        lines[i]
            .stops
            .iter()
            .position(|s| (lines[i].mode, s.tile) == r)
    };
    for (&(i, k), hubs) in changes.iter_mut() {
        for (a, b) in [(first, second), (second, first)] {
            if let (Some(x), Some(y)) = (find(i, a), find(k, b)) {
                if !hubs.contains(&(x, y, 4.5)) {
                    hubs.push((x, y, 4.5));
                }
                break;
            }
        }
    }
}
impl Services {
    pub(super) fn new(l: &Life, t: &Town, g: &Graph) -> Self {
        let mut lines = vec![];
        let mut configured: Vec<_> = l.network.lines.iter().collect();
        // Bus, rail, tram, metro. Preserve the source tie order.
        configured.sort_by_key(|line| ([0, 2, 1, 3][line.mode as usize], line.slot));
        let mut refs = vec![];
        let mut facilities = std::collections::BTreeSet::new();
        for line in &configured {
            if !line.built {
                continue;
            }
            for &tile in &line.stations {
                if !line.mode.station(t, tile) {
                    continue;
                }
                refs.push((line.mode as usize, tile));
                facilities.extend(
                    around(tile, t.n, 5).filter(|&j| g.nodes[j].entrance || g.nodes[j].transfer),
                );
            }
        }
        let mut entries = BTreeMap::<Ref, Vec<usize>>::new();
        let mut passages = vec![];
        for i in facilities {
            if g.nodes[i].entrance
                && let [r] = nearest(&refs, i, t.n, 4, 1).as_slice()
            {
                entries.entry(*r).or_default().push(i);
            }
            if g.nodes[i].transfer
                && let [a, b, ..] = nearest(&refs, i, t.n, 5, 6).as_slice()
            {
                passages.push((*a, *b));
            }
        }
        for line in configured {
            let cap = line.cap.iter().sum::<i32>();
            if !line.ready() || cap <= 0 || line.stations.iter().any(|&i| !line.mode.station(t, i))
            {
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
                let portal = g.portal(tile, size);
                if let Some(off) = line.path[cursor..]
                    .iter()
                    .position(|&p| p == tile || Some(p) == portal)
                {
                    cursor += off;
                } else {
                    cursor = (cursor + 1).min(line.path.len() - 1);
                }
                // L106447–451. Query block distances in reverse: edge costs
                // are symmetric; only the two endpoint seed costs differ.
                let seeds = |k| {
                    let mut out: Vec<Seed> = vec![];
                    if let Some(doors) = entries.get(&(mode, tile)) {
                        for &e in doors {
                            for (d, v) in g.near_nodes(e, k, 1) {
                                if !out.iter().any(|&(_, p)| p == v) {
                                    out.push((d * 3 / 10, v));
                                }
                            }
                        }
                    }
                    if out.is_empty() {
                        g.near_nodes(tile, k, 3)
                    } else {
                        out
                    }
                };
                let bike = if around(tile, t.n, 6).any(|i| g.nodes[i].rack > 0) {
                    seeds(1)
                } else {
                    vec![]
                };
                stops.push(Stop {
                    tile,
                    pos: cursor,
                    walk: seeds(0),
                    bike,
                });
            }
            if stops.len() < 2 {
                continue;
            }
            // L103189, L103192–196. Bus fares are fixed for route choice.
            // The daily dispatcher creates fresh services with no peak load.
            let fare = [
                2.,
                2.4,
                3.4,
                (2. + (line.path.len() as f32 / 30.).round()) * [0.75, 1., 1.35][line.fare],
            ][mode];
            lines.push(Route {
                left: cap as f32,
                mode,
                stops,
                fixed: line.interval as f32 * 0.5 + fare * 1.8,
            });
        }
        let mut changes = complexes(&lines, &refs, t.n, t.policy.fare > 0. && t.policy.fare < 1.);
        for (a, b) in passages {
            passage(&mut changes, &lines, a, b);
        }
        Self { lines, changes }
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
                        let wd = access_cost(&s.walk, path, 0);
                        let bd = access_cost(&s.bike, path, 1);
                        let mut best = if wd <= 22. { wd * 1.05 } else { INF };
                        if bd <= 45. {
                            best = best.min(bd * 0.52 + 2.8);
                        }
                        best.is_finite().then_some((i, best))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            })
            .collect()
    }
    pub(super) fn best(&self, from: &Access, to: &Access) -> Ride {
        self.options(from, to)[0]
    }
    pub(super) fn options(&self, from: &Access, to: &Access) -> [Ride; 3] {
        let mut best = [Ride::NONE; 3];
        let mut consider = |ride: Ride| {
            if let Some(j) = best.iter().position(|other| ride.cost < other.cost) {
                best[j..].rotate_right(1);
                best[j] = ride;
            }
        };
        for (i, line) in self.lines.iter().enumerate() {
            if let (Some((a, w)), Some((b, e))) = (from[i], to[i]) {
                consider(Ride {
                    cost: line.leg(a, b) + w * 1.35 + e * 1.15,
                    leg: i,
                    second: None,
                });
            }
        }
        for (&(i, k), hubs) in &self.changes {
            if let (Some((a, w)), Some((b, e))) = (from[i], to[k]) {
                let cost = hubs
                    .iter()
                    .map(|&(x, y, fee)| {
                        self.lines[i].leg(a, x)
                            + self.lines[k].leg(y, b)
                            + fee
                            + w * 1.35
                            + e * 1.15
                    })
                    .fold(INF, f32::min);
                consider(Ride {
                    cost,
                    leg: i,
                    second: Some(k),
                });
            }
        }
        best
    }
    // L103339–341: capacity limits apply after inverse-square mode choice.
    // A full service retains its weight. Never re-auction its excess riders.
    pub(super) fn allocate(
        &mut self,
        rides: [Ride; 3],
        walk: f32,
        car: f32,
        trips: f32,
    ) -> Allocation {
        let mut out = Allocation::default();
        let weight = |v: f32| if v.is_finite() { 1. / (v * v) } else { 0. };
        let weights = rides.map(|r| {
            if r.cost <= car * 1.65 {
                weight(r.cost)
            } else {
                0.
            }
        });
        let den = weight(walk) + weight(car) + weights.iter().sum::<f32>();
        if den <= 0. {
            return out;
        }
        out.walk = trips * weight(walk) / den;
        for (ride, w) in rides.into_iter().zip(weights) {
            if w <= 0. {
                continue;
            }
            let mut take = (trips * w / den).min(self.lines[ride.leg].left);
            if let Some(k) = ride.second {
                take = take.min(self.lines[k].left);
            }
            if take <= 0.001 {
                continue;
            }
            for i in [Some(ride.leg), ride.second].into_iter().flatten() {
                self.lines[i].left -= take;
                out.board[self.lines[i].mode] += take;
            }
            if ride.second.is_some() {
                out.transfer += take;
            } else {
                out.direct += take;
                if self.lines[ride.leg].mode != 3 {
                    out.surface += take;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(mode: usize, tiles: [usize; 2], fixed: f32, capacity: f32) -> Route {
        Route {
            mode,
            left: capacity,
            fixed,
            stops: tiles
                .into_iter()
                .map(|tile| Stop {
                    tile,
                    pos: tile - tiles[0],
                    walk: vec![],
                    bike: vec![],
                })
                .collect(),
        }
    }
    fn close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
    }
    #[test]
    fn two_leg_cost_uses_only_the_bound_passage_and_not_a_nearby_path() {
        // L103196–198. Ten-minute bus, twelve-minute tram. Each line
        // contributes 27.6 before transfer and the two access walks.
        let lines = vec![
            service(0, [4, 24], 5. + 2. * 1.8, 16.),
            service(1, [26, 50], 6. + 2.4 * 1.8, 7.),
        ];
        let refs = [(0, 4), (0, 24), (1, 26), (1, 50)];
        let changes = complexes(&lines, &refs, 72, false);
        let mut s = Services { lines, changes };
        let from = vec![Some((0, 2.)), None];
        let to = vec![None, Some((1, 1.5))];
        close(s.best(&from, &to).cost, 67.125);
        passage(&mut s.changes, &s.lines, (0, 24), (1, 27));
        close(s.best(&from, &to).cost, 67.125);
        passage(&mut s.changes, &s.lines, (0, 24), (1, 26));
        close(s.best(&from, &to).cost, 64.125);
        s.changes = complexes(&s.lines, &refs, 72, true);
        passage(&mut s.changes, &s.lines, (0, 24), (1, 26));
        close(s.best(&from, &to).cost, 63.125);
        assert!(!s.best(&vec![Some((1, 0.)), None], &to).cost.is_finite());
        assert!(!s.best(&from, &vec![None, Some((0, 0.))]).cost.is_finite());
        let offers = s.options(&from, &to);
        assert!(!offers[1].cost.is_finite(), "one offer per ordered pair");
        let used = s.allocate(offers, INF, INF, 20.);
        assert_eq!(
            (used.transfer, used.direct, used.board),
            (7., 0., [7., 7., 0., 0.])
        );
        assert_eq!((s.lines[0].left, s.lines[1].left), (9., 0.));
        assert_eq!(s.allocate(offers, INF, INF, 20.).transfer, 0.);
        assert_eq!(s.lines[0].left, 9.);
    }
    #[test]
    fn passage_cannot_invent_a_pair_but_chained_station_complex_can() {
        let lines = vec![service(0, [4, 24], 5., 8.), service(1, [28, 50], 6., 7.)];
        let mut refs = vec![(0, 4), (0, 24), (1, 28), (1, 50)];
        let mut changes = complexes(&lines, &refs, 72, false);
        passage(&mut changes, &lines, (0, 24), (1, 28));
        assert!(changes.is_empty());
        // The inactive rail platform groups the two active lines without
        // becoming an active service or an extra candidate in its own right.
        refs.push((2, 26));
        let connected = complexes(&lines, &refs, 72, false);
        assert_eq!(connected.len(), 2);
        assert_eq!(connected[&(0, 1)], vec![(1, 0, 7.5)]);
        assert_eq!(connected[&(1, 0)], vec![(0, 1, 7.5)]);
        let duplicate = [(0, 24), (0, 24), (1, 26), (1, 31)];
        assert_eq!(nearest(&duplicate, 25, 72, 5, 6), vec![(0, 24), (1, 26)]);
    }
    #[test]
    fn three_cheapest_direct_routes_share_weights_even_when_full() {
        let lines = (0..4).map(|_| service(0, [4, 8], 6.2, 100.)).collect();
        let mut s = Services {
            lines,
            changes: Changes::new(),
        };
        let origin = vec![Some((0, 0.)); 4];
        let dest = vec![Some((1, 0.)); 4];
        let rides = s.options(&origin, &dest);
        assert_eq!(rides.map(|r| r.leg), [0, 1, 2]);
        assert!(
            s.options(&origin, &origin)
                .iter()
                .all(|r| !r.cost.is_finite())
        );
        // Each of five equally weighted alternatives gets one fifth.
        s.lines[0].left = 3.;
        let used = s.allocate(rides, 10., 10., 100.);
        close(used.walk, 20.);
        close(used.direct, 43.);
        close(100. - used.walk - used.direct, 37.);
        close(s.lines[3].left, 100.);
        // A fully saturated line still has a share in the next OD row.
        let repeat = s.allocate(rides, 10., 10., 100.);
        close(repeat.direct, 40.);
        close(repeat.walk, 20.);
    }
    #[test]
    fn road_filter_includes_exactly_one_point_six_five_times_car_cost() {
        let lines = vec![
            service(0, [4, 8], 12.7, 100.),
            service(0, [4, 8], 12.71, 100.),
        ];
        let mut s = Services {
            lines,
            changes: Changes::new(),
        };
        let rides = s.options(&vec![Some((0, 0.)); 2], &vec![Some((1, 0.)); 2]);
        close(rides[0].cost, 16.5);
        let used = s.allocate(rides, INF, 10., 100.);
        close(used.direct, 100. / (1. + 1.65 * 1.65));
        assert_eq!(s.lines[1].left, 100.);
        close(s.allocate(rides, INF, INF, 10.).direct, 10.);
        assert!(s.lines[1].left < 100.);
    }
}
