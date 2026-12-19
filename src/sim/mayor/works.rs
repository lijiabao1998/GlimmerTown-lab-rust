//! The day's building round, T793 `aiStep`. Fourteen actions and the cash go to
//! whatever comes first, so the order of the steps is part of the rules.
use super::{
    daily::Collection,
    pipes::{Districts, Lack},
    *,
};

const ACTIONS: usize = 14;

struct Round<'a> {
    t: &'a mut Town,
    s: &'a ClosingSurvey,
    cover: Cover,
    acts: usize,
    /// Fixed at the start of the round.
    poor: bool,
    reserve: f64,
    /// Cash set aside for a waste facility, together with one action.
    hold: Option<f64>,
    /// First and last column, first and last row.
    area: [usize; 4],
    center: (usize, usize),
}

/// The rows and columns along which the mayor's streets grow.
fn on_line(i: usize, n: usize) -> bool {
    (i % n).is_multiple_of(6) || (i / n).is_multiple_of(6)
}

/// What one pass over the buildings tells the round.
#[derive(Default)]
struct Scan {
    roads: usize,
    starters: usize,
    buildings: usize,
    /// Buildings other than parks.
    works: usize,
    parks: usize,
    /// Sites that a pipe may start from.
    taps: usize,
    dark: Vec<usize>,
    fires: Vec<usize>,
    ruins: Vec<usize>,
    count: HashMap<&'static str, usize>,
}
impl Scan {
    fn of(&self, id: &str) -> usize {
        self.count.get(id).copied().unwrap_or(0)
    }
}

/// Homes without a service, and why the dry ones are dry.
#[derive(Default)]
struct Gaps {
    fire: usize,
    police: usize,
    health: usize,
    school: usize,
    full: usize,
    cut_off: usize,
    no_pipe: usize,
    homes: usize,
    sum: (usize, usize),
    dry: (usize, usize),
}

pub(super) fn run(t: &mut Town, s: &ClosingSurvey) {
    let purse = t.purse();
    if purse < 80. && t.day > 3 {
        return;
    }
    let poor = purse < 800.;
    let cover = Cover::new(t);
    let mut round = Round {
        t,
        s,
        cover,
        acts: 0,
        poor,
        reserve: if poor { 50. } else { 350. },
        hold: None,
        area: [0; 4],
        center: (0, 0),
    };
    round.day();
}

impl Round<'_> {
    fn day(&mut self) {
        let n = self.t.n;
        let mut power = self.t.supply();
        let scan = self.scan(&power);
        let r = self.t.mayor.radius;
        let (cx, cy) = self.center;
        self.area = [
            cx.saturating_sub(r).max(1),
            (cx + r).min(n - 2),
            cy.saturating_sub(r).max(1),
            (cy + r).min(n - 2),
        ];
        if scan.roads == 0 {
            for x in cx.saturating_sub(2)..=(cx + 2).min(n - 1) {
                self.build(cy * n + x, Road, false);
            }
            return;
        }
        if self.join() {
            power = self.t.supply();
        }
        self.power(&scan, &power);
        self.rescue(&scan);
        for &i in &scan.fires {
            if self.money() < 110. {
                break;
            }
            self.t.cash -= 30;
            self.t.recovery.fires.remove(&i);
            let day = self.t.day;
            self.t
                .mayor
                .direct("現場滅火", 1, 30., Fund::Emergency, day);
        }
        for &i in &scan.ruins {
            self.build(i, Clear, false);
        }
        let mut waste = self.waste();
        if waste.able {
            self.hold = Some(price(if waste.burn {
                "wasteIncinerator"
            } else {
                "dump"
            }));
        }
        let saving = self.poor && self.s.census.pop > 150;
        self.streets(saving);
        let mut mended = self.pipes(&scan, &mut power);
        self.zones(saving);
        self.services(&scan, &mut power, &mut mended, saving);
        self.provisions(&scan, &mut waste);
        self.advance(&scan);
        if !self.poor {
            let m = &mut self.t.mayor;
            if self.acts == 0 {
                m.radius = (m.radius + 2).min(n);
            } else if self.t.day.is_multiple_of(20) {
                m.radius = (m.radius + 1).min(n);
            }
        }
    }

    fn money(&self) -> f64 {
        self.t.purse()
    }
    /// Cash above the base price of a tool.
    fn afford(&self, k: Kind, spare: f64) -> bool {
        self.money() > f64::from(k.cost()) + spare
    }
    fn net(&self) -> f64 {
        self.s.brief.net
    }

    fn build(&mut self, i: usize, k: Kind, urgent: bool) -> bool {
        let held = if urgent { None } else { self.hold };
        if self.acts >= ACTIONS - usize::from(held.is_some()) {
            return false;
        }
        let cost = f64::from(self.t.cost_at(i, k));
        if self.money() < cost + self.reserve + held.unwrap_or(0.)
            || self.t.check_site(i, k, false).is_err()
            || !self.t.mayor_allows(self.s, i, k, cost, urgent)
            || self.t.mayor_place(i, k).is_err()
        {
            return false;
        }
        if k == Clear {
            self.cover.refresh(self.t);
        } else {
            self.cover.stamp(self.t, i, k);
        }
        self.acts += 1;
        self.t.mayor_record(k, cost);
        true
    }

    /// Fell trees, lift a zone or clear a ruin when that frees a site (T305).
    fn clear_and_build(&mut self, i: usize, k: Kind, parks: bool) -> bool {
        let (n, size) = (self.t.n, k.size());
        if self.poor || self.acts >= ACTIONS - 1 || i % n + size > n || i / n + size > n {
            return false;
        }
        if self.t.check_site(i, k, false).is_ok() {
            return self.build(i, k, false);
        }
        let mut score = 0;
        let mut open = true;
        let mut blocks = Vec::new();
        for j in footprint(i, n, size) {
            let c = self.t.cells[j];
            let ruin = self.t.recovery.ruins.contains(&j);
            let built = built(self.t, j);
            let zoned = c.kind.zone().is_some();
            if !(c.kind == Tree || zoned || ruin || built) {
                if self.t.under(j).kind == Water {
                    return false;
                }
                open &= self.t.unbuilt(j);
                continue;
            }
            if self.t.has(j, "wpipe") || self.t.has(j, "waterMain") || self.t.has(j, "sewerMain") {
                return false;
            }
            score += if ruin {
                0
            } else if built {
                if self.t.anchor(j) != j {
                    return false;
                } else if self.t.recovery.abandoned.contains(&j) {
                    0
                } else if c.kind == Park && parks {
                    3
                } else {
                    return false;
                }
            } else {
                usize::from(zoned)
            };
            blocks.push(j);
        }
        if blocks.is_empty() || score > 6 {
            return false;
        }
        let price = f64::from(self.t.cost_at(i, k));
        if self.money() < price + (size * size * 2) as f64 + self.reserve + 150. {
            return false;
        }
        // T793 clears the ground first and asks afterwards. A plant that may not
        // be built, or whose lot a street crosses, then costs the town its
        // roadside trees and zones every day.
        let allowed = open && self.t.mayor_allows(self.s, i, k, price, false);
        if !allowed {
            return false;
        }
        for j in blocks {
            let _ = self.t.mayor_place(j, Clear);
        }
        self.cover.refresh(self.t);
        self.build(i, k, false)
    }

    fn window(&self) -> impl Iterator<Item = usize> + use<> {
        let ([x0, x1, y0, y1], n) = (self.area, self.t.n);
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| y * n + x))
    }
    /// The cells exactly `r` steps away, row by row.
    fn ring(&self, (x, y): (usize, usize), r: usize) -> impl Iterator<Item = usize> + use<> {
        let n = self.t.n;
        (y.saturating_sub(r)..=(y + r).min(n - 1)).flat_map(move |yy| {
            (x.saturating_sub(r)..=(x + r).min(n - 1))
                .filter(move |&xx| xx.abs_diff(x).max(yy.abs_diff(y)) == r)
                .map(move |xx| yy * n + xx)
        })
    }
    /// The first cell of the window that satisfies the test and can be built.
    fn first(&mut self, k: Kind, urgent: bool, ok: impl Fn(&Self, usize) -> bool) -> bool {
        for i in self.window() {
            if ok(self, i) && self.build(i, k, urgent) {
                return true;
            }
        }
        false
    }
    fn road_beside(&self, i: usize) -> bool {
        adjacent(i, self.t.n).any(|j| self.t.cells[j].kind.is_road())
    }
    fn lot_on_road(&self, i: usize, size: usize) -> bool {
        let n = self.t.n;
        i % n + size <= n && i / n + size <= n && footprint(i, n, size).any(|j| self.road_beside(j))
    }
    fn road_near(&self, i: usize, r: usize) -> bool {
        around(i, self.t.n, 1, r).any(|j| self.t.cells[j].kind.is_road())
    }
    fn homes_near(&self, i: usize) -> bool {
        around(i, self.t.n, 1, 3).any(|j| self.t.cells[j].kind == Home)
    }

    fn scan(&mut self, power: &grid::Supply) -> Scan {
        let mut s = Scan::default();
        let n = self.t.n;
        let (mut sx, mut sy) = (0, 0);
        for i in self.t.occupied() {
            let k = self.t.cells[i].kind;
            if k.is_road() {
                s.roads += 1;
                continue;
            }
            if !built(self.t, i) {
                continue;
            }
            let id = entry(self.t, i);
            *s.count.entry(id).or_default() += 1;
            s.buildings += 1;
            sx += i % n;
            sy += i / n;
            if k == Park {
                s.parks += 1;
            } else {
                s.works += 1;
            }
            if matches!(
                id,
                "plant" | "nuclear" | "hydro" | "geo" | "wasteIncinerator"
            ) {
                s.starters += 1;
            }
            if matches!(id, "water" | "sewage" | "desalination" | "pumpStation") {
                s.taps += 1;
            }
            if s.dark.len() < 24
                && (matches!(k, Home | Shop | Factory) && !self.t.towers.contains_key(&i)
                    || id == "socialHousing")
                && !power.powered.contains(&i)
            {
                s.dark.push(i);
            }
            if s.fires.len() < 4 && self.t.recovery.fires.contains_key(&i) {
                s.fires.push(i);
            }
        }
        let r = &self.t.recovery;
        let wrecks: BTreeSet<usize> = r.ruins.iter().chain(&r.abandoned).copied().collect();
        s.ruins = wrecks.into_iter().take(6).collect();
        self.center = if s.buildings > 0 {
            (mean(sx, s.buildings), mean(sy, s.buildings))
        } else {
            (n / 2, n / 2)
        };
        s
    }

    /// T450. A full district gets its own plant, a dark street its own
    /// starter, and only then does the whole town grow.
    fn power(&mut self, scan: &Scan, power: &grid::Supply) {
        let n = self.t.n;
        let grid = &power.feeders;
        let geo = project("geo");
        let rated: i32 = grid.rated.iter().sum();
        let spare = |g: usize| f64::from(grid.rated[g]) - grid.used[g].min(grid.rated[g].into());
        let (mut full, mut lost) = (None, None);
        if scan.starters > 0 {
            for &i in &scan.dark {
                let near = grid.near(i, n, 2);
                if near.is_empty() {
                    lost = lost.or(Some(i));
                } else if near.iter().all(|&g| spare(g) <= 0.) {
                    full = Some(near[0]);
                    break;
                }
            }
        }
        let kinds = self.plants();
        let mut done = false;
        if let Some(g) = full
            && !self.poor
            && self.afford(geo, self.reserve + 300.)
        {
            done = self.plant(&kinds, |r, i, size| {
                i % n + size <= n
                    && i / n + size <= n
                    && footprint(i, n, size).any(|j| {
                        adjacent(j, n)
                            .any(|q| r.t.cells[q].kind.is_road() && grid.grid_of(q) == Some(g))
                    })
            });
        }
        if let Some(i) = lost
            && !done
            && self.afford(geo, self.reserve + 250.)
        {
            let reach = (self.t.mayor.radius + 4).min(10);
            'rings: for r in 1..=reach {
                for j in self.ring((i % n, i / n), r) {
                    if !self.t.cells[j].kind.is_road() || grid.lit(j) {
                        continue;
                    }
                    for q in beside(j, n) {
                        if self.build(q, geo, false) {
                            done = true;
                            break 'rings;
                        }
                    }
                }
            }
        }
        let short = f64::from(rated) < (scan.works + 6) as f64 && full.is_none();
        if !done && ((scan.starters == 0 && self.afford(geo, 150.)) || (!self.poor && short)) {
            self.plant(&kinds, |r, i, size| r.lot_on_road(i, size));
            if short && !self.poor {
                'second: for k in kinds {
                    for i in self.window() {
                        if self.lot_on_road(i, k.size()) && self.clear_and_build(i, k, true) {
                            break 'second;
                        }
                    }
                }
            }
        }
        // T444. Enough output, yet streets beyond the ninety-step reach.
        let relay = project("substation");
        let dark = self
            .t
            .occupied()
            .filter(|&i| self.t.cells[i].kind.is_road() && !grid.lit(i))
            .count();
        if scan.starters > 0
            && !self.poor
            && f64::from(rated) >= (scan.works + 6) as f64
            && dark > 8
            && scan.of("substation") < scan.roads.div_ceil(120).max(1)
            && self.afford(relay, self.reserve + 500.)
        {
            'edge: for i in self.window() {
                let street = |j: usize| self.t.cells[j].kind.is_road();
                if !street(i) || !grid.lit(i) || !beside(i, n).any(|j| street(j) && !grid.lit(j)) {
                    continue;
                }
                for j in beside(i, n) {
                    if self.build(j, relay, false) {
                        break 'edge;
                    }
                }
            }
        }
    }

    /// A nuclear station for a full purse, otherwise one of the small plants.
    /// T793 waits for the nuclear station, which a new town may not build, so
    /// a town that starts with $9,000 never has any light there.
    fn plants(&self) -> Vec<Kind> {
        let nuclear = project("nuclear");
        let large = self.afford(nuclear, 9000.).then_some(nuclear);
        let small = if self.afford(Power, 2500.) {
            Power
        } else {
            project("geo")
        };
        large.into_iter().chain([small]).collect()
    }
    fn plant(&mut self, kinds: &[Kind], ok: impl Fn(&Self, usize, usize) -> bool) -> bool {
        kinds.iter().any(|&k| {
            let size = k.size();
            self.first(k, false, |r, i| ok(r, i, size))
        })
    }

    /// T348. A town that spent its money on bridges can never light a street.
    fn rescue(&mut self, scan: &Scan) {
        let (n, geo) = (self.t.n, project("geo"));
        if scan.starters > 0
            || self.s.census.pop > 0
            || self.t.day <= 25
            || self.money() >= f64::from(geo.cost()) + 150.
        {
            return;
        }
        let mut best = None;
        let mut top = -1_i32;
        for (i, c) in self.t.cells.iter().enumerate() {
            if c.kind == Water || c.kind.is_road() || built(self.t, i) {
                continue;
            }
            let streets = around(i, n, 1, 3)
                .filter(|&j| self.t.cells[j].kind.is_road())
                .count() as i32;
            let score = streets + if self.road_beside(i) { 1000 } else { 0 };
            if score > top {
                (top, best) = (score, Some(i));
            }
        }
        let Some(i) = best else { return };
        let grant = f64::from(geo.cost()) + 900.;
        if self.money() < grant {
            self.t.cash = grant as i32;
            self.t.market.drop_cents();
        }
        if top < 1000 {
            let (x, y) = (i % n, i / n);
            let mut link = None;
            let mut near = usize::MAX;
            for j in self.t.occupied() {
                let d = (j % n).abs_diff(x) + (j / n).abs_diff(y);
                if self.t.cells[j].kind.is_road() && d < near {
                    (near, link) = (d, Some(j));
                }
            }
            if let Some(j) = link {
                use std::cmp::Ordering::*;
                let toward = |a: usize, b: usize| match a.cmp(&b) {
                    Less => a + 1,
                    Equal => a,
                    Greater => a - 1,
                };
                let side = y * n + toward(x, j % n);
                let down = toward(y, j / n) * n + x;
                if side != i && self.t.under(side).kind != Water {
                    self.build(side, Road, false);
                } else if self.t.under(down).kind != Water {
                    self.build(down, Road, false);
                }
            }
        }
        if self.build(i, geo, false) {
            self.t
                .note("緊急補助到帳：城市沒有電源，已先建一座地熱電廠");
        }
    }

    /// T264. Streets every sixth row and column, always joined to the network.
    /// Streets only grow along every sixth row and column. In the Web version
    /// a short street of the player that touches none of them stays alone, and
    /// the town around it starves. Here it first gets the cheapest way to the
    /// next line.
    fn join(&mut self) -> bool {
        let t = &*self.t;
        let n = t.n;
        let mut best: Option<((i32, usize), Vec<usize>)> = None;
        for i in t.occupied().filter(|&i| t.cells[i].kind.is_road()) {
            if on_line(i, n) {
                return false;
            }
            let (x, y) = (i % n, i / n);
            // To the left, to the right, up and down.
            let ways: [(usize, usize); 4] = [(x, 1), (n - 1 - x, 1), (y, n), (n - 1 - y, n)];
            for (k, (room, step)) in ways.into_iter().enumerate() {
                let next = |d: usize| {
                    if k % 2 == 0 {
                        i - d * step
                    } else {
                        i + d * step
                    }
                };
                let Some(far) = (1..=room.min(5)).find(|&d| on_line(next(d), n)) else {
                    continue;
                };
                let way: Vec<_> = (1..=far).map(next).collect();
                if way.iter().any(|&j| t.check_site(j, Road, false).is_err()) {
                    continue;
                }
                let price = way.iter().map(|&j| t.cost_at(j, Road)).sum();
                if best.as_ref().is_none_or(|(b, _)| (price, far) < *b) {
                    best = Some(((price, far), way));
                }
            }
        }
        let mut laid = false;
        for j in best.map(|(_, way)| way).unwrap_or_default() {
            laid |= self.build(j, Road, false);
        }
        laid
    }

    fn streets(&mut self, saving: bool) {
        let n = self.t.n;
        let mut budget = match (saving, self.poor) {
            (true, _) => 0,
            (_, true) => 2,
            _ => 6,
        };
        let coll = project("coll");
        for i in self.window() {
            if budget == 0 {
                break;
            }
            let (x, y) = (i % n, i / n);
            if !on_line(i, n) || self.t.cells[i].kind.is_road() || !self.road_beside(i) {
                continue;
            }
            let k = if x.is_multiple_of(18) || y.is_multiple_of(18) {
                coll
            } else {
                Road
            };
            if self.build(i, k, false) {
                budget -= 1;
            }
        }
    }

    /// The shared main runs along the middle of the blocks. The result tells
    /// whether a source was joined to the network.
    fn pipes(&mut self, scan: &Scan, power: &mut grid::Supply) -> bool {
        let n = self.t.n;
        let pipe = project("wpipe");
        let before = self.acts;
        if scan.taps > 0 {
            let mut budget = if self.poor { 2 } else { 4 };
            for i in self.window() {
                if budget == 0 {
                    break;
                }
                if !(i % n % 6 == 3 || i / n % 6 == 3)
                    || self.t.has(i, "wpipe")
                    || self.t.cells[i].kind.is_road()
                    || built(self.t, i)
                {
                    continue;
                }
                let joined = beside(i, n).any(|j| {
                    self.t.has(j, "wpipe")
                        || matches!(
                            tool(self.t.cells[j].kind),
                            "water" | "sewage" | "desalination" | "pumpStation"
                        )
                });
                if joined && self.build(i, pipe, false) {
                    budget -= 1;
                }
            }
        }
        if self.acts > before {
            *power = self.t.supply();
        }
        if power.mains.offline.is_empty() || !self.afford(pipe, self.reserve) {
            return false;
        }
        for root in power.mains.offline.clone() {
            if self.stub(root, pipe, false) {
                *power = self.t.supply();
                return true;
            }
        }
        false
    }
    /// One length of pipe at the side of a source (T449, T451). The drain of
    /// a treatment plant may also run under streets and houses.
    fn stub(&mut self, root: usize, pipe: Kind, buried: bool) -> bool {
        let n = self.t.n;
        let size = self.t.cells[root].kind.size();
        for a in footprint(root, n, size) {
            for j in beside(a, n) {
                let open = !self.t.cells[j].kind.is_road() && !built(self.t, j);
                if (open || buried)
                    && !self.t.has(j, "wpipe")
                    && self.t.under(j).kind != Water
                    && self.build(j, pipe, true)
                {
                    return true;
                }
            }
        }
        false
    }

    fn zones(&mut self, saving: bool) {
        let [r, c, i] = self.s.brief.demand;
        let k = if r >= c && r >= i {
            Home
        } else if c >= i {
            Shop
        } else {
            Factory
        };
        let mut budget = if saving { 4 } else { 6 };
        for i in self.window() {
            if budget == 0 {
                break;
            }
            let here = self.t.cells[i].kind;
            if here.zone().is_some()
                || here.is_road()
                || here == Water
                || built(self.t, i)
                || !self.road_near(i, 2)
            {
                continue;
            }
            // Factories and homes keep three cells apart.
            let rival = match k {
                Home => Some(Factory),
                Factory => Some(Home),
                _ => None,
            };
            if rival.is_some_and(|z| around(i, self.t.n, 1, 3).any(|j| self.t.cells[j].kind == z)) {
                continue;
            }
            if self.build(i, k, false) {
                budget -= 1;
            }
        }
    }

    fn lacks(&self, i: usize, id: &str, power: &grid::Supply) -> bool {
        match id {
            "fire" => !self.cover.has(i, Cover::FIRE),
            "police" => !self.cover.has(i, Cover::POLICE),
            "clinic" => !self.cover.has(i, Cover::NURSE),
            "school" => !self.cover.has(i, Cover::SCHOOL),
            _ => !power.served[i],
        }
    }

    fn services(&mut self, scan: &Scan, power: &mut grid::Supply, mended: &mut bool, saving: bool) {
        let n = self.t.n;
        let pipe = project("wpipe");
        let mut gaps = Gaps::default();
        let net = Districts::water(self.t);
        if self.t.day.is_multiple_of(2) {
            for i in self.t.occupied() {
                if !home(self.t, i) {
                    continue;
                }
                let mut lacking = false;
                for (id, count) in [
                    ("fire", &mut gaps.fire),
                    ("police", &mut gaps.police),
                    ("clinic", &mut gaps.health),
                    ("school", &mut gaps.school),
                ] {
                    if self.lacks(i, id, power) {
                        *count += 1;
                        lacking = true;
                    }
                }
                if power.powered.contains(&i) && !power.served[i] {
                    lacking = true;
                    if around(i, n, 1, 2).any(|j| net.feeds(j)) {
                        gaps.full += 1;
                    } else if around(i, n, 1, 2).any(|j| self.t.has(j, "wpipe")) {
                        gaps.cut_off += 1;
                    } else {
                        gaps.no_pipe += 1;
                        gaps.dry.0 += i % n;
                        gaps.dry.1 += i / n;
                    }
                }
                if lacking {
                    gaps.sum.0 += i % n;
                    gaps.sum.1 += i / n;
                    gaps.homes += 1;
                }
            }
        }
        // T449. Homes without a pipe need a pipe, not another tower.
        if !*mended
            && gaps.no_pipe >= 4
            && power.mains.capacity > 0.
            && self.afford(pipe, self.reserve)
        {
            let (tx, ty) = (
                mean(gaps.dry.0, gaps.no_pipe),
                mean(gaps.dry.1, gaps.no_pipe),
            );
            let mut best = None;
            let mut seen = 0;
            for i in self.window() {
                if self.t.has(i, "wpipe")
                    || self.t.cells[i].kind.is_road()
                    || self.t.cells[i].kind == Water
                    || built(self.t, i)
                    || self.t.check_site(i, pipe, false).is_err()
                    || !beside(i, n).any(|j| net.feeds(j))
                {
                    continue;
                }
                let d = (i % n).abs_diff(tx) + (i / n).abs_diff(ty);
                if best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, i));
                }
                seen += 1;
                if seen >= 80 {
                    break;
                }
            }
            if let Some((_, i)) = best
                && self.build(i, pipe, true)
            {
                *mended = true;
                *power = self.t.supply();
            }
        }
        if self.s.census.pop >= 500 {
            self.sewers(&gaps, power);
        }
        if self.t.weather_code() > 0 && self.afford(pipe, self.reserve) {
            self.drains();
        }
        if self.t.day.is_multiple_of(5) && self.money() > self.reserve + 120. {
            self.stations();
        }
        if gaps.homes > 0 && (!self.poor || saving) && self.net() > 1. {
            self.service(scan, &gaps, power);
        }
    }

    /// T289. Among forty free sites near the gap, take the one that reaches
    /// most of the homes without the service.
    fn service(&mut self, scan: &Scan, gaps: &Gaps, power: &grid::Supply) {
        let n = self.t.n;
        let dry = gaps.full
            + gaps.cut_off
            + if scan.of("water") + scan.of("desalination") == 0 {
                gaps.no_pipe
            } else {
                0
            };
        let mut order: Vec<(&str, usize)> = [
            ("fire", gaps.fire, 8),
            ("police", gaps.police, 8),
            ("clinic", gaps.health, 8),
            ("school", gaps.school, 8),
            ("water", dry, if self.s.census.pop > 60 { 8 } else { 9999 }),
        ]
        .into_iter()
        .filter(|q| q.1 >= q.2)
        .map(|q| (q.0, q.1))
        .collect();
        if self.poor {
            order.sort_by_key(|q| kind_of(q.0).cost());
        } else {
            order.sort_by_key(|q| std::cmp::Reverse(q.1));
        }
        let Some(&(id, _)) = order.first() else {
            return;
        };
        let k = kind_of(id);
        let center = (mean(gaps.sum.0, gaps.homes), mean(gaps.sum.1, gaps.homes));
        // Towers stand on the line that the main will follow.
        let site = |r: &Self, i: usize| {
            let (a, b) = (i % n % 6, i / n % 6);
            r.road_near(i, 2)
                && (id != "water" || a == 3 && (b == 1 || b == 5) || b == 3 && (a == 1 || a == 5))
        };
        let reach = if id == "water" { 3 } else { 6 };
        let mut best: Option<(usize, std::cmp::Reverse<usize>, usize)> = None;
        let mut seen = 0;
        for r in 1..=8 {
            if seen >= 40 {
                break;
            }
            for i in self.ring(center, r) {
                if !site(self, i) || self.t.check_site(i, k, false).is_err() {
                    continue;
                }
                seen += 1;
                let score = around(i, n, 1, reach)
                    .filter(|&j| home(self.t, j) && self.lacks(j, id, power))
                    .count();
                let d = (i % n).abs_diff(center.0) + (i / n).abs_diff(center.1);
                let rank = (score, std::cmp::Reverse(d));
                if best.is_none_or(|b| rank > (b.0, b.1)) {
                    best = Some((rank.0, rank.1, i));
                }
            }
        }
        if let Some((_, _, i)) = best {
            self.build(i, k, false);
            return;
        }
        for r in 1..=6 {
            for i in self.ring(center, r) {
                if site(self, i) && self.clear_and_build(i, k, false) {
                    return;
                }
            }
        }
    }

    /// T451. From 500 people every home needs a drain to a treatment plant.
    fn sewers(&mut self, gaps: &Gaps, power: &mut grid::Supply) {
        let n = self.t.n;
        let (pipe, plant) = (project("wpipe"), project("sewage"));
        let mut mended = false;
        if power.sewers.sources == 0
            && !self.poor
            && gaps.homes > 0
            && self.afford(plant, self.reserve)
        {
            let center = (mean(gaps.sum.0, gaps.homes), mean(gaps.sum.1, gaps.homes));
            let site = (1..n)
                .flat_map(|r| self.ring(center, r))
                .find(|&i| self.t.check_site(i, plant, false).is_ok());
            if let Some(i) = site
                && self.build(i, plant, true)
            {
                mended = true;
                *power = self.t.supply();
            }
        }
        if !power.sewers.offline.is_empty() && self.afford(pipe, self.reserve) {
            for root in power.sewers.offline.clone() {
                if self.stub(root, pipe, true) {
                    mended = true;
                    *power = self.t.supply();
                    break;
                }
            }
        }
        if mended {
            return;
        }
        let (mut missing, mut sum) = (0, (0, 0));
        let mut short: Vec<(usize, usize)> = Vec::new();
        let mut count = 0;
        let mut net = Districts::sewage(self.t);
        // T442. The day was counted with yesterday's population. When a town
        // reaches 500 people, only its new buildings have no drain yet.
        let first = self.s.previous.population < 500;
        let born = |t: &Town, i: usize| t.established.get(&i) == Some(&t.day);
        for (i, lack) in net.lacks(self.t) {
            if first && !born(self.t, i) {
                continue;
            }
            let districts = match lack {
                Lack::Pipe => {
                    missing += 1;
                    sum.0 += i % n;
                    sum.1 += i / n;
                    continue;
                }
                Lack::Source(d) => vec![d],
                Lack::Room(all) => all,
            };
            count += 1;
            for d in districts {
                match short.iter_mut().find(|q| q.0 == d) {
                    Some(q) => q.1 += 1,
                    None => short.push((d, 1)),
                }
            }
        }
        if missing >= 4 && power.sewers.capacity > 0. && self.afford(pipe, self.reserve) {
            let (tx, ty) = (mean(sum.0, missing), mean(sum.1, missing));
            let away = |i: usize| (i % n).abs_diff(tx) + (i / n).abs_diff(ty);
            if let Some(&end) = net.fed.iter().min_by_key(|&&i| away(i)) {
                let next = beside(end, n)
                    .filter(|&i| away(i) < away(end) && self.t.check_site(i, pipe, false).is_ok())
                    .min_by_key(|&i| away(i));
                if let Some(i) = next
                    && self.build(i, pipe, true)
                {
                    *power = self.t.supply();
                    return;
                }
            }
        }
        if count >= 4 && !self.poor && self.afford(plant, self.reserve) {
            // The first of equals, so the list is read from its end.
            let Some(&(d, _)) = short.iter().rev().max_by_key(|q| q.1) else {
                return;
            };
            for &i in &net.cells[d] {
                for j in beside(i, n) {
                    if self.build(j, plant, true) {
                        *power = self.t.supply();
                        return;
                    }
                }
            }
        }
    }

    /// T454. On a rainy day, carry the storm drain one step further or add a
    /// pump to the district that runs over.
    fn drains(&mut self) {
        let n = self.t.n;
        let (pipe, pump) = (project("wpipe"), project("pumpStation"));
        let net = self.t.runoff();
        let (missing, sum) = net.undrained(self.t);
        if missing >= 3 {
            let (tx, ty) = (mean(sum.0, missing), mean(sum.1, missing));
            let mut best = None;
            let mut seen = 0;
            'cells: for i in net.live() {
                for j in beside(i, n) {
                    if self.t.check_site(j, pipe, false).is_err() {
                        continue;
                    }
                    seen += 1;
                    let d = (j % n).abs_diff(tx) + (j / n).abs_diff(ty);
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, j));
                    }
                    if seen >= 100 {
                        break 'cells;
                    }
                }
            }
            if let Some((_, i)) = best
                && self.build(i, pipe, true)
            {
                return;
            }
        }
        let dry: Vec<_> = self
            .t
            .occupied()
            .filter(|&i| {
                self.t.cells[i].kind == pump && !beside(i, n).any(|j| self.t.has(j, "wpipe"))
            })
            .collect();
        for i in dry {
            for j in beside(i, n) {
                if self.build(j, pipe, true) {
                    return;
                }
            }
        }
        let Some((cells, outlet, over)) = net.worst() else {
            return;
        };
        let sites = cells.iter().flat_map(|&i| beside(i, n));
        if !outlet {
            // The district needs a pipe that touches open water.
            for j in sites {
                if beside(j, n).any(|q| self.t.under(q).kind == Water) && self.build(j, pipe, true)
                {
                    return;
                }
            }
        } else if over && !self.poor && self.afford(pump, self.reserve) {
            for j in sites {
                if self.build(j, pump, true) {
                    return;
                }
            }
        }
    }

    /// T455. Give a cut-off station its street, or the case its own station.
    fn stations(&mut self) {
        let n = self.t.n;
        let crews = self.t.crews();
        for field in &crews {
            for &root in &field.offline {
                let size = self.t.cells[root].kind.size();
                for a in footprint(root, n, size) {
                    for j in beside(a, n) {
                        if self.road_beside(j) && self.build(j, Road, false) {
                            return;
                        }
                    }
                }
            }
        }
        if self.poor {
            return;
        }
        let r = &self.t.recovery;
        let block = |i: &usize| {
            matches!(self.t.cells[*i].kind, Home | Shop | Factory) && !self.t.towers.contains_key(i)
        };
        let cases: [Vec<usize>; 3] = [
            r.fires.keys().copied().filter(block).collect(),
            r.crime.iter().copied().filter(block).collect(),
            self.t
                .ailments
                .iter()
                .copied()
                .filter(|&i| home(self.t, i))
                .collect(),
        ];
        for (field, (cases, id)) in
            crews
                .iter()
                .zip(cases.into_iter().zip(["fire", "policeBox", "ambulance"]))
        {
            let k = project(id);
            for i in cases {
                let mut roads: Vec<_> = self.t.frontage(i).collect();
                roads.sort_unstable();
                roads.dedup();
                if roads.is_empty() || roads.iter().any(|j| field.reach.contains(j)) {
                    continue;
                }
                for a in roads {
                    for j in beside(a, n) {
                        if self.build(j, k, false) {
                            return;
                        }
                    }
                }
            }
        }
    }

    fn waste(&self) -> Waste {
        let b = &self.s.brief;
        let formal = self.s.census.pop >= 500;
        let map = formal
            .then(|| Collection::survey(self.t, &self.s.census.market.residents, &self.s.accounts));
        let worst = map.as_ref().and_then(Collection::worst);
        let over = match worst {
            Some((_, load, _)) => load > 1.,
            None => b.waste_ratio > 1.,
        };
        let gap = worst.map_or((b.waste - b.waste_capacity).max(0.), |w| w.2);
        let able = b.waste > 0. && over && self.money() >= price("dump") + self.reserve;
        Waste {
            over: b.waste > 0. && over,
            able,
            burn: able
                && gap > 40.
                && !self.poor
                && self.net() > 10.
                && self.money() > price("wasteIncinerator") + self.reserve + 100.,
            district: worst.map(|w| w.0),
            map,
        }
    }

    /// Food, waste, parks and the larger works that a town can afford.
    fn provisions(&mut self, scan: &Scan, waste: &mut Waste) {
        let n = self.t.n;
        let pop = self.s.census.pop;
        let day = self.t.day;
        let food = self.s.census.market.desk.harvest;
        let happy = self.s.brief.happy;
        let farm = project("farm");
        if food == 0 && pop > 60 && self.afford(farm, 100.) {
            self.first(farm, false, |_, _| true);
        }
        let mut mended = false;
        if waste.map.is_some() {
            *waste = self.waste();
            mended = self.collection(waste);
        }
        if !mended && waste.over {
            self.tip(waste);
        }
        self.hold = None;
        if happy < 0.5
            && pop > 40
            && self.afford(Park, 100.)
            && (scan.parks as f64) < (scan.buildings as f64 * 0.25).ceil()
        {
            self.first(Park, false, |r, i| r.road_near(i, 1));
        }
        if self.poor {
            return;
        }
        let faith = project("faithCenter");
        if pop > 100
            && happy < 0.66
            && scan.of("faithCenter") < scan.buildings.div_ceil(70).max(1)
            && self.afford(faith, self.reserve)
            && self.net() > 2.
        {
            self.first(faith, false, |r, i| r.road_near(i, 2));
        }
        if day.is_multiple_of(30) && self.net() > 5. && self.money() > 2000. {
            self.renew();
        }
        if day.is_multiple_of(3) {
            let mut budget = 2;
            for i in self.window() {
                if budget == 0 {
                    break;
                }
                let ground = self.t.cells[i].ground();
                if i % n % 6 == 3
                    && i / n % 6 == 3
                    && (ground.kind == Hill || ground == Cell::flat(Grass))
                    && self.t.cells[i].kind.open()
                    && self.road_near(i, 3)
                    && !self.road_near(i, 2)
                    && self.build(i, Park, false)
                {
                    budget -= 1;
                }
            }
        }
        let meals = (f64::from(pop) / 12.).ceil() as i32;
        for (id, least, spare) in [("greenhouse", 250, 900.), ("bigFarm", 150, 800.)] {
            let k = project(id);
            if pop > least && food < meals && self.afford(k, spare) {
                self.first(k, false, |_, _| true);
            }
        }
        let m = &self.s.census.market;
        let cannery = project("foodPlant");
        let store = project("warehouse");
        let mall = project("grandMall");
        if self.t.goods >= m.goods_cap && self.afford(store, 900.) {
            self.first(store, false, |r, i| r.road_near(i, 2));
        }
        if scan.of("foodPlant") == 0 && food > 40 && self.afford(cannery, 1200.) {
            self.first(cannery, false, |r, i| r.road_near(i, 2));
        }
        if pop > 240
            && self.afford(mall, 500.)
            && scan.of("grandMall") < (pop as usize).div_ceil(450)
        {
            self.first(mall, false, |r, i| r.road_near(i, 2));
        }
    }

    /// T445. A facility without a street takes nothing in, and a street that
    /// no facility reaches needs its own.
    fn collection(&mut self, waste: &Waste) -> bool {
        let n = self.t.n;
        let Some(map) = &waste.map else { return false };
        let dump = project("dump");
        if !map.offline.is_empty() && self.money() > f64::from(Road.cost()) + self.reserve {
            for &root in &map.offline {
                let size = self.t.cells[root].kind.size();
                for a in footprint(root, n, size) {
                    for j in beside(a, n) {
                        if self.road_beside(j) && self.build(j, Road, true) {
                            return true;
                        }
                    }
                }
            }
        }
        if waste.district.is_some()
            || map.missed.len() < 4
            || self.poor
            || !self.afford(dump, self.reserve)
        {
            return false;
        }
        for &i in &map.missed {
            for r in 1..=5 {
                for a in self.ring((i % n, i / n), r) {
                    if !self.t.cells[a].kind.is_road() || map.reaches(a) {
                        continue;
                    }
                    for j in beside(a, n) {
                        if self.build(j, dump, true) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn tip(&mut self, waste: &Waste) {
        let n = self.t.n;
        let (dump, burner) = (project("dump"), project("wasteIncinerator"));
        let touches = |r: &Self, i: usize, size: usize| {
            r.lot_on_road(i, size)
                && match (&waste.map, waste.district) {
                    (Some(map), Some(id)) => map.touches(r.t, i, size, id),
                    _ => true,
                }
        };
        if waste.burn
            && self.first(burner, true, |r, i| {
                touches(r, i, 2) && !r.homes_near(i) && !r.homes_near(i + n + 1)
            })
        {
            return;
        }
        if !waste.able || self.first(dump, true, |r, i| touches(r, i, 1)) || self.poor {
            return;
        }
        for i in self.window() {
            if touches(self, i, 1) && self.clear_and_build(i, dump, true) {
                return;
            }
        }
    }

    /// T306. Old one-storey homes on dear land make room for taller ones.
    fn renew(&mut self) {
        let mut renewed = 0;
        for i in self.window() {
            if !home(self.t, i)
                || self.t.cells[i].level != 1
                || self.t.recovery.fires.contains_key(&i)
                || self.t.recovery.riots.contains(&i)
                || self.t.ailments.contains(&i)
                || self.t.deaths.contains_key(&i)
            {
                continue;
            }
            let age = self
                .t
                .day
                .saturating_sub(self.t.established.get(&i).copied().unwrap_or(self.t.day));
            let land = daily::land_at(self.t, i, &self.s.census.coverage, &self.s.census.fumes);
            if age <= 40 || land < 155. {
                continue;
            }
            // The plot keeps its zone, so a new home may follow at once.
            if self.t.mayor_place(i, Clear).is_ok() {
                renewed += 1;
                self.acts += 1;
            }
            if renewed >= 2 || self.acts >= ACTIONS {
                break;
            }
        }
        if renewed > 0 {
            self.t.note(&format!("都市更新：{renewed} 戶老屋拆除重建"));
        }
    }

    /// T324. The services, culture and industry of a town that earns enough
    /// to keep them. The list turns with the day, so its tail gets a chance.
    fn advance(&mut self, scan: &Scan) {
        let c = &self.s.census;
        let pop = c.pop;
        let tax: f64 = c.market.taxes.iter().sum();
        if self.poor
            || pop <= 140
            || self.net() <= (tax * 0.08).max(6.)
            || self.money() <= 1400.
            || !self.t.day.is_multiple_of(2)
            || self.acts >= ACTIONS
        {
            return;
        }
        let mut wants = wants(&Survey {
            pop: f64::from(pop),
            rank: self.t.high_rank,
            net: self.net(),
            money: self.money(),
            waste: self.s.brief.waste_ratio,
            crime: self.t.recovery.crime.len(),
            schooling: self.schooling(),
            tourists: c.tourists,
            beds: scan.of("guesthouse") * 8
                + scan.of("hotel") * 40
                + scan.of("resort") * 110
                + scan.of("hostel") * 14,
            food: c.market.desk.harvest,
            disasters: self.t.disasters,
            scan,
        });
        if pop > 900 && self.net() > 15. && self.t.day.is_multiple_of(40) {
            self.landmark(scan, &mut wants);
        }
        let cap = if pop > 800 { 2 } else { 1 };
        let turn = if self.t.day % 4 == 2 {
            self.t.day as usize
        } else {
            0
        };
        let mut done = 0;
        for w in 0..wants.len() {
            if done >= cap || self.acts >= ACTIONS {
                break;
            }
            let (id, wanted, site) = wants[(w + turn) % wants.len()];
            let k = kind_of(id);
            if !wanted || self.money() < f64::from(k.cost()) + self.reserve + 600. {
                continue;
            }
            if self.first(k, true, |r, i| r.suits(i, site)) {
                done += 1;
            }
        }
        let bus = project("bus");
        if pop > 350 && self.t.day.is_multiple_of(10) && self.afford(bus, self.reserve + 400.) {
            self.stops(bus);
        }
    }
    fn suits(&self, i: usize, site: Site) -> bool {
        let n = self.t.n;
        let deposit = |v: u8| self.t.resources.get(i) == Some(&v) && self.t.market.deposit_left(i);
        match site {
            Site::Street => self.road_near(i, 2),
            Site::Apart => !self.homes_near(i) && self.lot_on_road(i, 2),
            Site::Shore => {
                let (x, y) = (i % n, i / n);
                self.road_near(i, 2)
                    && (y.saturating_sub(1)..(y + 3).min(n)).any(|yy| {
                        (x.saturating_sub(1)..(x + 3).min(n))
                            .any(|xx| self.t.under(yy * n + xx).kind == Water)
                    })
            }
            Site::Oil => deposit(1),
            Site::Ore => deposit(2),
        }
    }
    fn landmark(&self, scan: &Scan, wants: &mut Vec<Want>) {
        const SIGHTS: [(&str, i32); 22] = [
            ("ferriswheel", 17),
            ("monument", 17),
            ("archway", 17),
            ("skytower", 17),
            ("observatory", 17),
            ("clockTower", 8),
            ("fountain", 8),
            ("windmill", 8),
            ("carousel", 17),
            ("pavilion", 8),
            ("harborlm", 8),
            ("lighthouse", 8),
            ("ancienttree", 8),
            ("watertowerlm", 8),
            ("skyLantern", 8),
            ("aquaShow", 8),
            ("festivalMarket", 6),
            ("glampsite", 1),
            ("balloonBase", 12),
            ("dolphinarium", 12),
            ("glowGarden", 6),
            ("whaleWatch", 8),
        ];
        let all: usize = SIGHTS.iter().map(|q| scan.of(q.0)).sum();
        if all >= (self.s.census.pop as usize).div_ceil(1200) {
            return;
        }
        let pick = SIGHTS.iter().find(|q| {
            self.t.high_rank >= q.1
                && scan.of(q.0) == 0
                && self.afford(kind_of(q.0), self.reserve + 300.)
        });
        if let Some(q) = pick {
            wants.push((q.0, true, Site::Street));
        }
    }
    /// Mean school score of the homes (T342).
    fn schooling(&self) -> f64 {
        let homes: Vec<_> = self.t.occupied().filter(|&i| home(self.t, i)).collect();
        if homes.is_empty() {
            return 0.;
        }
        let lunch = if self.t.policy.school_lunch { 63. } else { 50. };
        homes
            .iter()
            .map(|&i| {
                [
                    (Cover::SCHOOL, lunch),
                    (Cover::UNIVERSITY, 90.),
                    (Cover::LIBRARY, 35.),
                    (Cover::HIGH, 70.),
                    (Cover::CAMPUS, 120.),
                ]
                .into_iter()
                .map(|(bit, v)| if self.cover.has(i, bit) { v } else { 0. })
                .sum::<f64>()
                .min(255.)
            })
            .sum::<f64>()
            / homes.len() as f64
    }
    /// Bus stops stand on the street beside dense homes.
    fn stops(&mut self, bus: Kind) {
        let n = self.t.n;
        let mut budget = 2;
        for i in self.window() {
            if budget == 0 || self.acts >= ACTIONS {
                break;
            }
            if !self.t.cells[i].kind.is_road()
                || self.t.layered_sites().any(|j| {
                    self.t.has(j, "bus")
                        && (j % n).abs_diff(i % n).max((j / n).abs_diff(i / n)) <= 6
                })
                || around(i, n, 1, 3)
                    .filter(|&j| home(self.t, j))
                    .take(5)
                    .count()
                    < 5
            {
                continue;
            }
            if self.build(i, bus, true) {
                budget -= 1;
            }
        }
    }
}

fn price(id: &str) -> f64 {
    f64::from(kind_of(id).cost())
}

/// The state of the waste service at one moment of the round.
struct Waste {
    over: bool,
    able: bool,
    burn: bool,
    district: Option<usize>,
    map: Option<Collection>,
}

#[derive(Clone, Copy)]
enum Site {
    Street,
    /// Away from homes, on a street.
    Apart,
    Shore,
    Oil,
    Ore,
}
type Want = (&'static str, bool, Site);

struct Survey<'a> {
    pop: f64,
    rank: i32,
    net: f64,
    money: f64,
    waste: f64,
    crime: usize,
    schooling: f64,
    tourists: i32,
    beds: usize,
    food: i32,
    disasters: bool,
    scan: &'a Scan,
}

#[rustfmt::skip]
fn wants(s: &Survey) -> Vec<Want> {
    use Site::*;
    let p = s.pop;
    let c = |id| s.scan.of(id);
    // One more while the town has fewer than one for so many people.
    let per = |id, n: f64| (c(id) as f64) < (p / n).ceil();
    let grown = |n: f64| (p / n).floor() as usize;
    let rank = |n| s.rank >= n;
    let farms = c("farm") + c("bigFarm");
    let guests = s.tourists;
    let full = (s.beds as i32) < guests;
    vec![
        ("ambulance", p > 200. && per("ambulance", 800.), Street),
        ("hospital", p > 350. && per("hospital", 1200.), Street),
        ("megahosp", p > 2200. && per("megahosp", 2600.), Street),
        ("policeBox", p > 150. && per("policeBox", 600.), Street),
        ("fireStation2", p > 900. && per("fireStation2", 1600.), Street),
        ("fireHQ", p > 1800. && per("fireHQ", 3200.), Street),
        ("cemetery", p > 250. && per("cemetery", 1100.), Street),
        ("bigCemetery", p > 1800. && per("bigCemetery", 3600.), Street),
        ("library", p > 250. && per("library", 700.), Street),
        ("post", p > 300. && per("post", 900.), Street),
        ("university", p > 600. && s.schooling < 70. && per("university", 1800.), Street),
        ("grandlib", rank(6) && p > 1500. && per("grandlib", 3200.), Street),
        ("recycling", p > 400. && s.waste > 0.7 && per("recycling", 1000.), Street),
        ("sewage", p > 500. && per("sewage", 1300.), Apart),
        ("prison", s.crime > 4 && p > 700. && per("prison", 1800.), Apart),
        ("court", s.crime > 2 && p > 1000. && per("court", 2200.), Street),
        ("cinema", rank(6) && p > 500. && per("cinema", 1500.), Street),
        ("museum", rank(6) && p > 700. && per("museum", 2000.), Street),
        ("theater", rank(6) && p > 1000. && per("theater", 2500.), Street),
        ("botanical", p > 1200. && per("botanical", 3000.), Street),
        ("stad", p > 800. && per("stad", 2500.), Street),
        ("sportsComplex", p > 2500. && per("sportsComplex", 5200.), Street),
        ("civichall", p > 800. && c("civichall") < 1, Street),
        ("convention", p > 1600. && per("convention", 4200.), Street),
        ("institute", rank(12) && p > 1200. && per("institute", 3200.), Street),
        ("wstation", s.disasters && p > 700. && c("wstation") < 1, Street),
        ("station", p > 600. && per("station", 1600.), Street),
        ("grandStation", p > 2000. && c("grandStation") < 1, Street),
        ("parking", c("zc") > 30 && per("parking", 500.) && c("parking") < c("zc").div_ceil(50), Street),
        ("port", p > 1200. && per("port", 3200.), Shore),
        ("airport", p > 2500. && c("airport") < grown(6000.).max(1), Apart),
        ("ranch", p > 350. && c("ranch") == 0, Street),
        ("aquarium", rank(6) && p > 1400. && per("aquarium", 4000.), Street),
        ("zoo", rank(6) && p > 1800. && per("zoo", 4500.), Street),
        ("amuse", rank(6) && p > 2200. && per("amuse", 5000.), Street),
        ("solar", s.money > 15000. && p > 800. && c("solar") < 3, Street),
        ("wind", s.money > 15000. && p > 800. && c("wind") < 3, Street),
        ("oilwell", p > 800. && c("oilwell") < 3, Oil),
        ("mine", p > 800. && c("mine") < 3, Ore),
        ("guesthouse", guests > 20 && full && per("guesthouse", 600.), Street),
        ("hotel", guests > 80 && full && p > 800. && per("hotel", 1800.), Street),
        ("resort", guests > 200 && p > 2000. && per("resort", 4200.), Street),
        ("kindergarten", p > 300. && per("kindergarten", 900.), Street),
        ("seniorCenter", p > 400. && per("seniorCenter", 1000.), Street),
        ("bank", p > 1000. && c("bank") < 1 + grown(3000.), Street),
        ("market", farms > 2 && per("market", 1500.), Street),
        ("compost", s.waste > 0.6 && p > 300. && per("compost", 1200.), Street),
        ("tvtower", rank(10) && p > 1500. && c("tvtower") < 1, Street),
        ("marina", rank(8) && guests > 60 && c("marina") < 2, Shore),
        ("tradepost", farms + c("greenhouse") > 3 && per("tradepost", 2000.), Street),
        ("dogpark", p > 350. && per("dogpark", 1100.), Street),
        ("icerink", p > 600. && per("icerink", 2000.), Street),
        ("skatepark", p > 450. && per("skatepark", 1400.), Street),
        ("firewatch", p > 80. && per("firewatch", 700.), Street),
        ("pool", p > 500. && per("pool", 1600.), Street),
        ("fishpier", p > 250. && c("fishpier") < 3, Shore),
        ("hostel", guests > 40 && full && per("hostel", 1000.), Street),
        ("chapel", p > 700. && per("chapel", 2500.), Street),
        ("brewery", s.food > 30 && per("brewery", 2500.), Street),
        ("waterpark", guests > 150 && p > 1500. && per("waterpark", 3500.), Street),
        ("vetclinic", c("dogpark") > 0 && p > 400. && per("vetclinic", 1500.), Street),
        ("skyrest", rank(12) && p > 1800. && c("skyrest") < 2, Street),
        ("cgarden", p > 150. && per("cgarden", 800.), Street),
        ("gaswell", p > 600. && s.net > 8. && s.money > 3200. && c("gaswell") < 2, Oil),
        ("fertplant", p > 900. && s.net > 10. && farms > 1 && c("gaswell") > 0 && per("fertplant", 3000.), Street),
        ("kitchen", p > 1100. && s.net > 10. && c("gaswell") > 0 && per("kitchen", 2600.), Street),
        ("fishfarm", p > 450. && s.net > 6. && c("fishfarm") < 2, Shore),
        ("crematorium", p > 800. && per("crematorium", 2500.), Apart),
        ("highschool", p > 500. && per("highschool", 1400.), Street),
        ("techpark", rank(13) && p > 1600. && per("techpark", 4000.), Street),
        ("freight", c("zi") > 15 && per("freight", 2200.), Street),
        ("upcycle", s.waste > 0.5 && p > 600. && per("upcycle", 2000.), Street),
        ("centralpark", p > 900. && per("centralpark", 2600.), Street),
        ("grandPark", p > 1800. && per("grandPark", 6000.), Street),
        ("grandMedical", rank(15) && p > 4500. && per("grandMedical", 11000.), Street),
        ("cultureComplex", rank(16) && p > 4200. && c("cultureComplex") < 1 + grown(14000.), Street),
        ("adminCampus", rank(18) && p > 6500. && c("adminCampus") < 1, Street),
        ("researchCampus", rank(19) && p > 7000. && c("researchCampus") < 1 + grown(16000.), Street),
        ("unicampus", rank(14) && p > 2200. && c("unicampus") < 1 + grown(6000.), Street),
        ("megaport", rank(18) && p > 3500. && c("megaport") < 1, Apart),
        ("civiccenter", p > 1200. && c("civiccenter") < 1, Street),
        ("datacenter", rank(13) && p > 1400. && per("datacenter", 3000.), Street),
        ("megaproject", rank(22) && s.money > f64::from(kind_of("megaproject").cost()) + 20000. && c("megaproject") < 1, Apart),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    const SIDE: usize = 72;

    /// Open ground, money in the bank and the closing figures of one day.
    fn field(build: impl Fn(&mut Town)) -> (Town, ClosingSurvey) {
        let mut t = Town {
            n: SIDE,
            cells: vec![Cell::flat(Grass); SIDE * SIDE],
            cash: 60_000,
            disasters: false,
            ..Town::default()
        };
        build(&mut t);
        let s = t.tick_before_survey().expect("a mapped town");
        t.mayor.open(t.day);
        t.mayor.budget = Budget {
            total: 20_000,
            reserve: 300,
            caps: [9000; 6],
        };
        (t, s)
    }
    fn round<'a>(t: &'a mut Town, s: &'a ClosingSurvey) -> Round<'a> {
        Round {
            cover: Cover::new(t),
            t,
            s,
            acts: 0,
            poor: false,
            reserve: 350.,
            hold: None,
            area: [1, SIDE - 2, 1, SIDE - 2],
            center: (SIDE / 2, SIDE / 2),
        }
    }
    fn house(t: &mut Town, i: usize) {
        t.place(i, Home).unwrap();
        t.cells[i].level = 1;
    }

    #[test]
    fn a_short_street_of_the_player_gets_a_way_to_the_grid() {
        let roads = |t: &Town| -> Vec<_> {
            (0..t.cells.len())
                .filter(|&i| t.cells[i].kind.is_road())
                .map(|i| (i % SIDE, i / SIDE))
                .collect()
        };
        // A bridge on the left would cost more, so the way leads to the right.
        let (mut t, s) = field(|t| {
            t.cells[39 * SIDE + 37] = Cell::flat(Water);
            t.place(39 * SIDE + 39, Road).unwrap();
        });
        assert!(round(&mut t, &s).join());
        assert_eq!(roads(&t), [(39, 39), (40, 39), (41, 39), (42, 39)]);
        // From now on the street grows as usual.
        assert!(!round(&mut t, &s).join());
        round(&mut t, &s).streets(false);
        assert_eq!(roads(&t).len(), 10);
        // At the edge of the map there is only one way.
        let (mut t, s) = field(|t| t.place(SIDE - 1 + 3 * SIDE, Road).unwrap());
        assert!(round(&mut t, &s).join());
        assert_eq!(roads(&t).len(), 4);
    }

    #[test]
    fn a_treatment_plant_drains_under_the_houses_around_it() {
        let (pipe, plant) = (project("wpipe"), project("sewage"));
        let root = 20 * SIDE + 20;
        let (mut t, s) = field(|t| {
            for i in [root - SIDE - 1, root - SIDE + 1] {
                t.cells[i] = Cell::flat(Water);
            }
            t.place(root, plant).unwrap();
            let size = plant.size();
            let yard: Vec<_> = around(root, SIDE, size, 1).collect();
            for i in around(root, SIDE, size, 2) {
                if !yard.contains(&i) {
                    t.place(i, Road).unwrap();
                }
            }
            for i in yard {
                if t.cells[i].kind == Grass {
                    house(t, i);
                }
            }
        });
        let mut r = round(&mut t, &s);
        // The first pipe of a water works keeps to open ground.
        assert!(!r.stub(root, pipe, false));
        assert!(r.stub(root, pipe, true));
        let pipes: Vec<_> = (0..t.cells.len()).filter(|&i| t.has(i, "wpipe")).collect();
        assert_eq!(pipes.len(), 1);
        assert_eq!(t.cells[pipes[0]].kind, Home);
        assert!(t.supply().sewers.offline.is_empty());
    }

    #[test]
    fn pipes_without_a_treatment_plant_get_one_of_their_own() {
        let (pipe, plant) = (project("wpipe"), project("sewage"));
        let works = |t: &Town| {
            t.occupied()
                .filter(|&i| t.cells[i].kind == plant && t.anchor(i) == i)
                .collect::<Vec<_>>()
        };
        let (mut t, mut s) = field(|t| {
            // A working drain in the north, and dead pipes in the south.
            for (x, y) in [(9, 9), (11, 9), (34, 48), (34, 49)] {
                t.cells[y * SIDE + x] = Cell::flat(Water);
            }
            t.place(10 * SIDE + 10, plant).unwrap();
            for x in 10..16 {
                t.place((10 + plant.size()) * SIDE + x, pipe).unwrap();
            }
            for x in 30..38 {
                t.place(50 * SIDE + x, pipe).unwrap();
                t.place(53 * SIDE + x, Road).unwrap();
                house(t, 52 * SIDE + x);
            }
        });
        s.previous.population = 500;
        let mut r = round(&mut t, &s);
        let mut power = r.t.supply();
        assert_eq!(power.sewers.sources, 1);
        assert!(power.sewers.offline.is_empty() && power.sewers.capacity > 0.);
        r.sewers(&Gaps::default(), &mut power);
        assert_eq!(power.sewers.sources, 2);
        assert!(power.sewers.offline.is_empty());
        let built = works(&t);
        assert_eq!(built.len(), 2);
        let south = footprint(built[1], SIDE, plant.size())
            .flat_map(|a| beside(a, SIDE))
            .any(|j| j / SIDE == 50 && t.has(j, "wpipe"));
        assert!(south);
    }

    #[test]
    fn on_the_day_of_five_hundred_people_only_new_houses_need_a_drain() {
        let (pipe, plant) = (project("wpipe"), project("sewage"));
        let (mut t, mut s) = field(|t| {
            for x in [9, 11] {
                t.cells[9 * SIDE + x] = Cell::flat(Water);
            }
            t.place(10 * SIDE + 10, plant).unwrap();
            for x in 10..16 {
                t.place((10 + plant.size()) * SIDE + x, pipe).unwrap();
            }
            for x in 30..35 {
                house(t, 12 * SIDE + x);
            }
        });
        let pipes = |t: &Town| (0..t.cells.len()).filter(|&i| t.has(i, "wpipe")).count();
        let mut ask = |people: i32, t: &mut Town| {
            s.previous.population = people;
            let mut r = round(t, &s);
            let mut power = r.t.supply();
            r.sewers(&Gaps::default(), &mut power);
            pipes(t)
        };
        assert_eq!((pipes(&t), ask(499, &mut t)), (6, 6));
        // The next day they count as well, and the drain grows towards them.
        assert_eq!(ask(500, &mut t), 7);
        for x in 30..35 {
            t.established.insert(12 * SIDE + x, t.day);
        }
        assert_eq!(ask(499, &mut t), 8);
    }

    #[test]
    fn only_allowed_work_clears_its_ground() {
        let (farm, size) = (project("farm"), project("farm").size());
        let (lot, crossed) = (20 * SIDE + 20, 40 * SIDE + 20);
        let (mut t, s) = field(|t| {
            for root in [lot, crossed] {
                for i in footprint(root, SIDE, size) {
                    t.cells[i] = Cell::flat(Tree);
                }
            }
            t.cells[crossed + SIDE + 1] = Cell::flat(Grass);
            t.place(crossed + SIDE + 1, Road).unwrap();
            // Nobody has lived in this house for a long time.
            t.cells[lot + 1] = Cell::flat(Grass);
            house(t, lot + 1);
            t.recovery.abandoned.insert(lot + 1);
        });
        assert!(t.check_site(lot, farm, false).is_err());
        let trees = |t: &Town, root: usize| {
            footprint(root, SIDE, size)
                .filter(|&i| t.cells[i].kind == Tree)
                .count()
        };
        let (wood, cash) = (size * size - 1, t.cash);
        // The player put this building off for ninety days.
        t.mayor.denials.insert(tool(farm).into(), t.day + 90);
        assert!(!round(&mut t, &s).clear_and_build(lot, farm, false));
        assert_eq!((trees(&t, lot), t.cash), (wood, cash));
        assert_eq!(t.cells[lot + 1].kind, Home);
        t.mayor.denials.clear();
        // Felling around a street would free nothing.
        assert!(!round(&mut t, &s).clear_and_build(crossed, farm, false));
        assert_eq!((trees(&t, crossed), t.cash), (wood, cash));
        assert!(round(&mut t, &s).clear_and_build(lot, farm, false));
        assert_eq!((trees(&t, lot), t.cells[lot].kind), (0, farm));
    }
}
