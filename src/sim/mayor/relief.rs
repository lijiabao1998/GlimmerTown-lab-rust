//! T474, T475. Before and after the building round the mayor repairs what
//! hurts most: first the power, then the other networks, then the homes that
//! are least content.
use super::{desk::*, sites::Atlas, *};

pub(super) fn run(t: &mut Town, s: &ClosingSurvey, traffic: &Traffic, rounds: usize) {
    for _ in 0..rounds {
        if t.mayor.count >= LIMIT {
            return;
        }
        let v = View::new(t, s, traffic);
        t.mayor.center = v.now.center;
        t.mayor.lane = best_lane(t, v.now.center);
        let mut r = Relief {
            t,
            s,
            v,
            atlas: None,
        };
        let done =
            r.power() || r.v.now.critical() && r.networks() || r.v.now.happy < FLOOR && r.homes();
        if !done {
            return;
        }
    }
}

struct Relief<'a> {
    t: &'a mut Town,
    s: &'a ClosingSurvey,
    v: View,
    /// Drawn once for all the searches of a round. The first success ends it.
    atlas: Option<Atlas>,
}

impl Relief<'_> {
    fn attempt(&mut self, id: &'static str, urgent: bool) -> bool {
        if !self.t.mayor_affords(id) {
            return false;
        }
        let Self { t, s, v, atlas } = self;
        let atlas = atlas.get_or_insert_with(|| Atlas::new(t));
        t.mayor_attempt(s, v, atlas, id, urgent)
    }
    fn count(&self, id: &str) -> f64 {
        self.v.now.roots.of(id)
    }
    /// At least one, and one more for every so many people.
    fn quota(&self, people: f64) -> f64 {
        (self.v.now.pop / people).ceil().max(1.)
    }
    /// The Web version never counts a missing kind as "too few" here, so the
    /// first one of these has to come from the building round or the player.
    fn expand(&mut self, id: &'static str, quota: f64, urgent: bool) -> bool {
        (1. ..quota).contains(&self.count(id)) && self.attempt(id, urgent)
    }

    fn power(&mut self) -> bool {
        if self.bridge() || self.last_mile() || self.remote_plant() {
            return true;
        }
        let p = &self.v.now.power;
        let gas = self.v.now.economy.gas;
        let pop = self.v.now.pop;
        let tight = p.margin() < 0.15;
        let wasted = p.curtailed > (p.demand * 0.04).max(6.);
        let short = p.unserved > 0.;
        let evening = p.evening_gap();
        let (stored, fragile) = (p.storage, p.fragile);
        let green = p.renewable > 0.25;
        if (wasted || tight) && stored < self.quota(3500.) && self.attempt("bess", true) {
            return true;
        }
        if (short || tight)
            && (evening && gas > 0.25 && self.attempt("peaker", true)
                || gas > 0.4 && self.attempt("ccgt", true)
                || pop > 2800. && self.attempt("smr", true)
                || self.count("solar") < 4. && self.attempt("solar", false))
        {
            return true;
        }
        pop > 1500.
            && fragile
            && self.count("microgrid") < self.quota(6000.)
            && self.attempt("microgrid", false)
            || pop > 3000.
                && self.count("gridControl") < 1.
                && (stored > 0. || green)
                && self.attempt("gridControl", false)
    }

    /// Two separate grids, one short and one with output to spare: join them.
    fn bridge(&mut self) -> bool {
        let f = &self.v.supply.feeders;
        let most = |list: &[f64]| {
            let mut best = (0, 0.);
            for (g, &v) in list.iter().enumerate() {
                if v > best.1 {
                    best = (g, v);
                }
            }
            best
        };
        let ((from, spare), (to, short)) = (most(&f.spare), most(&f.short));
        if short <= 0. || spare <= 0. || from == to || spare < (short * 0.35).max(2.) {
            return false;
        }
        let line = project("hvline");
        let start: Vec<_> = (0..self.t.cells.len())
            .filter(|&i| f.grid_of(i) == Some(to))
            .collect();
        let path = self.wire(&start, usize::MAX, true, |i| f.grid_of(i) == Some(from));
        self.lay(&path, line, 12, "兩個電網接通")
    }

    /// The largest consumer without power gets a line from the nearest live
    /// street.
    fn last_mile(&mut self) -> bool {
        let p = &self.v.now.power;
        if p.no_grid <= 0. && p.unserved <= 0. || p.available <= 0. && p.online <= 0. {
            return false;
        }
        let mut root = None;
        let mut most = 0.;
        for i in self.t.occupied() {
            if !built(self.t, i) || self.v.supply.powered.contains(&i) {
                continue;
            }
            let load = grid::base_load(self.t.cells[i], self.size(i));
            if load > most {
                (most, root) = (load, Some(i));
            }
        }
        let Some(root) = root else { return false };
        let line = project("lvline");
        let start = self.fringe(root, false);
        let f = &self.v.supply.feeders;
        let path = self.wire(&start, 26, false, |i| f.lit(i));
        path.len() >= 2 && self.lay(&path, line, 10, "接上沒電的房子")
    }

    /// A plant that stands away from every street.
    fn remote_plant(&mut self) -> bool {
        let f = &self.v.supply.feeders;
        let output = |i: usize| self.t.cells[i].kind.entry().map_or(75, |e| e.value);
        let Some(&root) = f
            .offline
            .iter()
            .max_by_key(|&&i| (output(i), std::cmp::Reverse(i)))
        else {
            return false;
        };
        let line = project("hvline");
        let path = self.wire(&self.fringe(root, true), usize::MAX, true, |i| {
            f.grid_of(i).is_some()
        });
        self.lay(&path, line, 8, "接上遠處的電廠")
    }

    fn size(&self, i: usize) -> usize {
        let k = self.t.cells[i].kind;
        self.t.towers.get(&i).copied().unwrap_or_else(|| k.size())
    }
    /// Free cells around a building: above, below, left and right in turn.
    fn fringe(&self, root: usize, pylons: bool) -> Vec<usize> {
        let (n, size) = (self.t.n, self.size(root));
        let (x, y) = (root % n, root / n);
        let mut out = Vec::new();
        for d in 0..size {
            for (x, y) in [
                (Some(x + d), y.checked_sub(1)),
                (Some(x + d), Some(y + size)),
                (x.checked_sub(1), Some(y + d)),
                (Some(x + size), Some(y + d)),
            ] {
                if let (Some(x), Some(y)) = (x, y)
                    && x < n
                    && y < n
                    && self.passable(y * n + x, pylons)
                {
                    out.push(y * n + x);
                }
            }
        }
        out
    }
    /// Ground that a line can cross: no building or track. Only a line on
    /// pylons crosses water and follows a bridge.
    fn passable(&self, i: usize, pylons: bool) -> bool {
        let t = &*self.t;
        (pylons || t.under(i).kind != Water)
            && !built(t, t.anchor(i))
            && !t.has(i, "rail")
            && !t.has(i, "tram")
            && !t.recovery.ruins.contains(&i)
    }
    /// The shortest way from one of the starts to the goal, goal first.
    fn wire(
        &self,
        start: &[usize],
        reach: usize,
        pylons: bool,
        goal: impl Fn(usize) -> bool,
    ) -> Vec<usize> {
        let n = self.t.n;
        let Some(&root) = start.first() else {
            return Vec::new();
        };
        let mut before: HashMap<usize, usize> = HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        let mut end = None;
        for &i in start {
            before.insert(i, i);
            queue.push_back(i);
            if goal(i) {
                end = Some(i);
                break;
            }
        }
        while end.is_none()
            && let Some(i) = queue.pop_front()
        {
            if (i % n).abs_diff(root % n) + (i / n).abs_diff(root / n) > reach {
                continue;
            }
            for j in beside(i, n) {
                if before.contains_key(&j) || !self.passable(j, pylons) {
                    continue;
                }
                before.insert(j, i);
                queue.push_back(j);
                if goal(j) {
                    end = Some(j);
                    break;
                }
            }
        }
        let mut path = Vec::new();
        let mut next = end;
        while let Some(i) = next {
            path.push(i);
            next = before.get(&i).copied().filter(|&j| j != i);
        }
        path
    }
    /// Lay the first cells of a line. The whole stretch counts as one work.
    fn lay(&mut self, path: &[usize], line: Kind, most: usize, why: &str) -> bool {
        let cells: Vec<_> = path
            .iter()
            .copied()
            .filter(|&i| {
                ["lvline", "udline", "hvline", "ugcable"]
                    .iter()
                    .all(|id| !self.t.has(i, id))
            })
            .take(most)
            .filter(|&i| self.t.check_site(i, line, false).is_ok())
            .collect();
        let cost: f64 = cells
            .iter()
            .map(|&i| f64::from(self.t.cost_at(i, line)))
            .sum();
        let purse = self.t.purse();
        if cells.is_empty()
            || purse < cost
            || !self
                .t
                .mayor
                .may_spend(Fund::Infrastructure, cost, true, purse)
        {
            return false;
        }
        let mut laid = 0;
        for i in cells {
            laid += u32::from(self.t.mayor_place(i, line).is_ok());
        }
        if laid > 0 {
            let day = self.t.day;
            self.t
                .mayor
                .direct(why, laid, cost, Fund::Infrastructure, day);
        }
        laid > 0
    }

    /// Networks that cannot carry the town any more (T470A).
    fn networks(&mut self) -> bool {
        let v = &self.v.now;
        let (day, pop) = (v.day, v.pop);
        let gas = v.economy.gas;
        let (p, w) = (&v.power, &v.water);
        let margin = p.margin();
        let wasted = p.curtailed > (p.demand * 0.06).max(8.);
        let short = p.unserved > 0.;
        let full = short || p.load() > 0.92 || margin < 0.08;
        let (stored, evening, fragile) = (p.storage, p.evening_gap(), p.fragile);
        let green = p.renewable > 0.25;
        let thirsty = w.load() > 0.86 || w.capacity <= 0. && pop > 500.;
        let flooded = v.storm.overflow > 0.;
        let refuse = v.refuse.load();
        let jammed = v.roots.road_load > 1.05;
        let rank = v.rank;
        let risky = v.disasters && pop > 900.;
        let prosperity = self.t.mayor.mode == Mode::Prosperity;
        let green_city = self.t.mayor.profile == Profile::Livability;
        if (wasted || margin < 0.10)
            && stored < self.quota(4000.)
            && day.is_multiple_of(3)
            && self.attempt("bess", true)
        {
            return true;
        }
        if full
            && day.is_multiple_of(3)
            && (evening && gas > 0.25 && self.attempt("peaker", true)
                || gas > 0.45 && pop > 900. && self.attempt("ccgt", true)
                || green_city && self.expand("hydro", self.quota(5000.), false)
                || pop > 3000. && prosperity && self.attempt("smr", false)
                || self.expand("solar", 3., false)
                || self.expand("wind", 3., false))
        {
            return true;
        }
        if prosperity
            && pop > 3500.
            && self.count("gridControl") < 1.
            && (stored > 0. || green)
            && day.is_multiple_of(17)
            && self.attempt("gridControl", false)
            || pop > 1500.
                && (short || fragile)
                && self.count("microgrid") < self.quota(6000.)
                && day.is_multiple_of(11)
                && self.attempt("microgrid", false)
            || thirsty && day % 3 == 1 && self.expand("desalination", self.quota(5000.), false)
        {
            return true;
        }
        if flooded
            && day.is_multiple_of(2)
            && (self.expand("pumpStation", self.quota(3000.), true) || self.levee())
        {
            return true;
        }
        if refuse > 1. && day % 2 == 1 {
            let plant = if green_city {
                if (1. ..(pop / 2500.).ceil()).contains(&self.count("compost")) {
                    "compost"
                } else {
                    "recycling"
                }
            } else if self.count("zi") > 12. {
                "upcycle"
            } else if pop > 1800. {
                "wasteIncinerator"
            } else {
                "dump"
            };
            if self.attempt(plant, true) {
                return true;
            }
        }
        jammed && day.is_multiple_of(2) && self.widen()
            || risky
                && day.is_multiple_of(7)
                && (self.count("shelterPark") < self.quota(3500.)
                    && self.attempt("shelterPark", false)
                    || pop > 1800.
                        && self.count("disasterCenter") < self.quota(6000.)
                        && self.attempt("disasterCenter", false)
                    || rank >= 10
                        && self.count("disasterRadar") < 1.
                        && self.attempt("disasterRadar", false))
            || self.spine()
            || prosperity && day.is_multiple_of(30) && self.adorn()
    }
    /// One placed cell with the usual permission.
    fn place(&mut self, i: usize, k: Kind, urgent: bool) -> bool {
        let cost = f64::from(self.t.cost_at(i, k));
        if self.t.check_site(i, k, false).is_err()
            || self.t.purse() < cost
            || !self.t.mayor_allows(self.s, i, k, cost, urgent)
            || self.t.mayor_place(i, k).is_err()
        {
            return false;
        }
        self.t.mayor_record(k, cost);
        true
    }
    fn levee(&mut self) -> bool {
        let wet: Vec<_> = self.t.recovery.urban_flood.iter().copied().collect();
        wet.into_iter()
            .any(|i| self.place(i, project("levee"), true))
    }
    /// The fullest street gets a junction, a light or another lane.
    fn widen(&mut self) -> bool {
        let t = &*self.t;
        let mut worst = (1., None);
        for (&i, &load) in &t.road_load {
            let ratio = self.v.strain(t, i, load);
            if t.cells[i].kind.is_road() && ratio > worst.0 {
                worst = (ratio, Some(i));
            }
        }
        let (load, Some(i)) = worst else { return false };
        let ways = adjacent(i, t.n)
            .filter(|&j| t.cells[j].kind.is_road())
            .count();
        let has = |id: &str| t.has(i, id);
        let lanes = t.cells[i].kind.road_cap();
        let (junction, flyover, light, lane) = (
            has("interchange"),
            has("flyover"),
            has("light"),
            has("busLane"),
        );
        let bus = has("bus");
        let next = match t.cells[i].kind {
            Road => Some("coll"),
            k => match k.id() {
                "alley" => Some("road"),
                "coll" => Some("art"),
                "art" => Some("hwy"),
                _ => None,
            },
        };
        load > 1.18 && ways >= 3 && !junction && self.place(i, project("interchange"), true)
            || load > 1.12 && lanes >= 4 && !flyover && self.place(i, project("flyover"), true)
            || ways >= 3 && !light && load > 1.05 && self.place(i, project("light"), false)
            || load > 1.12 && next.is_some_and(|id| self.place(i, kind_of(id), false))
            || load > 1.05 && !lane && bus && self.place(i, project("busLane"), false)
    }
    /// Stations for a town that drives too much, and docks for its ports.
    fn spine(&mut self) -> bool {
        let v = &self.v.now;
        if v.day < 90 || !v.day.is_multiple_of(12) {
            return false;
        }
        let car = if v.traffic.trips > 0. {
            v.traffic.car / v.traffic.trips
        } else {
            0.
        };
        let pop = v.pop;
        let rail = self.count("station") + self.count("grandStation") + self.count("hsrStation");
        if car > 0.58
            && pop > 1200.
            && self.count("tramStation") < 2.
            && self.attempt("tramStation", false)
            || (car > 0.62 || pop > 3000.)
                && pop > 2200.
                && rail < 2.
                && self.attempt("station", false)
        {
            return true;
        }
        let dock = project("dock");
        let ports: Vec<_> = self
            .t
            .occupied()
            .filter(|&i| matches!(self.t.cells[i].kind.id(), "port" | "marina"))
            .collect();
        let docks = self
            .t
            .layered_sites()
            .filter(|&i| self.t.has(i, "dock"))
            .count();
        if docks >= ports.len() * 2 {
            return false;
        }
        for root in ports {
            let cells: Vec<_> = around(root, self.t.n, self.size(root), 2).collect();
            if cells.into_iter().any(|i| self.place(i, dock, false)) {
                return true;
            }
        }
        false
    }
    /// Street furniture where people live, shop and rest.
    fn adorn(&mut self) -> bool {
        let deck = project("rdec");
        let t = &*self.t;
        let spots: Vec<_> = t
            .occupied()
            .filter(|&i| t.cells[i].kind.is_road() && !t.has(i, "rdec"))
            .filter(|&i| {
                around(i, t.n, 1, 2)
                    .filter(|&j| {
                        built(t, j)
                            && (matches!(t.cells[j].kind, Home | Shop | Park)
                                || matches!(t.cells[j].kind.id(), "centralpark" | "grandPark"))
                    })
                    .take(2)
                    .count()
                    == 2
            })
            .collect();
        spots.into_iter().any(|i| self.place(i, deck, false))
    }

    /// T474. The least content home that a service misses comes first.
    fn homes(&mut self) -> bool {
        let v = &self.v.now;
        if v.pop < 20. {
            return false;
        }
        let urgent = v.happy < 0.60;
        let jammed = v.roots.road_load > 1.05;
        let [fire, police, health, school, park] = v.roots.gaps;
        let bits = Cover::DESK;
        let mut gaps = [
            ("park", park, bits[4]),
            ("clinic", health, bits[2]),
            ("policeBox", police, bits[1]),
            ("fireStation2", fire, bits[0]),
            ("school", school, bits[3]),
        ];
        gaps.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (id, gap, bits) in gaps {
            if gap > 0.
                && let Some(i) = self.saddest(|r, i| !r.v.cover.has(i, bits))
                && self.settle(id, i, 10, urgent)
            {
                return true;
            }
        }
        let Some(i) = self.saddest(|_, _| true) else {
            return false;
        };
        let t = &*self.t;
        let reach = |id: &str, r: usize| {
            around(i, t.n, 1, r)
                .filter(|&j| t.anchor(j) == j && built(t, j) && tool(t.cells[j].kind) == id)
                .count()
        };
        let parks = reach("park", daily::service_area(Park).map_or(3, |a| a.1));
        let play = reach("playground", 4);
        parks < 2 && self.settle("park", i, 7, false)
            || play == 0 && self.settle("playground", i, 8, false)
            || jammed && self.widen()
    }
    fn saddest(&self, ok: impl Fn(&Self, usize) -> bool) -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        for i in self.t.occupied() {
            if !dwelling(self.t, i) || !ok(self, i) {
                continue;
            }
            let mood = self.s.brief.homes.get(&i).copied().unwrap_or(1.);
            if best.is_none_or(|b| mood < b.0) {
                best = Some((mood, i));
            }
        }
        best.map(|b| b.1)
    }
    /// The free site nearest to a home, with a preference for streets.
    fn settle(&mut self, id: &str, home: usize, r: usize, urgent: bool) -> bool {
        let k = kind_of(id);
        let n = self.t.n;
        let (hx, hy) = (home % n, home / n);
        let last = n - k.size() - 1;
        let mut best: Option<(f64, usize)> = None;
        for y in hy.saturating_sub(r).max(1)..=(hy + r).min(last) {
            for x in hx.saturating_sub(r).max(1)..=(hx + r).min(last) {
                let i = y * n + x;
                if self.t.check_site(i, k, false).is_err() {
                    continue;
                }
                let d = (x as f64 - hx as f64).hypot(y as f64 - hy as f64);
                let streets = around(i, n, 1, 2)
                    .filter(|&j| self.t.cells[j].kind.is_road())
                    .count();
                let score = 100. - d * 5. + streets as f64 * 3.;
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, i));
                }
            }
        }
        best.is_some_and(|b| self.place(b.1, k, urgent))
    }
}
