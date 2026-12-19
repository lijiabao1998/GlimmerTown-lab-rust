//! T516A. Every fourth day, after the repairs and the building round, the
//! mayor looks through the whole catalogue for one building that the town
//! needs and can pay for.
use super::{desk::*, sites::Atlas, *};

/// Works that live on freight, and their upkeep. They need a better purse.
const CAPITAL: [(&str, f64); 5] = [
    ("steelMill", 13.),
    ("shipyard", 15.),
    ("containerLogistics", 18.),
    ("intermodalHub", 20.),
    ("containerPort", 36.),
];
pub(super) fn upkeep(id: &str) -> Option<f64> {
    CAPITAL.iter().find(|q| q.0 == id).map(|q| q.1)
}
/// Every building with a number of its own, except the networks, which the
/// relief desk looks after. Depots and heritage pieces stay with the player.
fn buildings() -> impl Iterator<Item = &'static str> {
    crate::import::numbered()
        .filter(|q| matches!(q.0, 6..=174 | 179..=221))
        .map(|q| q.1)
        .chain(["park"])
        .filter(|id| fund(id) != Fund::Infrastructure)
}

pub(super) fn run(t: &mut Town, s: &ClosingSurvey, v: &View) {
    if t.day < 40 || !t.day.is_multiple_of(4) || t.mayor.count >= LIMIT {
        return;
    }
    let purse = t.purse();
    let spare = f64::from(t.mayor.budget.reserve).max(150.);
    let thin = water::Cycle::new(t, &v.supply, &v.now.storm).low > 0.;
    let mut list = Vec::new();
    for id in buildings() {
        let k = kind_of(id);
        if k.entry().is_some_and(|e| e.rank > v.now.rank) {
            continue;
        }
        let cost = f64::from(k.cost());
        let wish = Wish {
            id,
            cost,
            size: k.size() as f64,
            count: v.now.roots.of(id),
        };
        let score = match upkeep(id) {
            Some(_) => wish.chain(&v.now),
            None if id == "valveStation" => (thin && wish.below(v.now.pop, 4000.)).then_some(94.),
            None => wish.special(t, &v.now).or_else(|| wish.general(t, &v.now)),
        };
        let Some(score) = score else { continue };
        let limit = match upkeep(id) {
            Some(daily) => t.capital_limit(v, id, daily).min(cost * 1.4),
            None if purse - cost >= spare && t.mayor.within(id, cost) => cost,
            None => continue,
        };
        if cost <= limit {
            let option = t.mayor.options.iter().find(|q| q.0 == id);
            let boost = option.map_or(0., |q| round(f64::from(q.1 - 50) * 0.18));
            list.push((score + boost, id, limit));
        }
    }
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| name(a.1).cmp(&name(b.1))));
    if list.is_empty() {
        return;
    }
    let atlas = Atlas::new(t);
    for (_, id, limit) in list.into_iter().take(12) {
        t.mayor.permit = upkeep(id).map(|_| (id, limit));
        let done = t.mayor_attempt(s, v, &atlas, id, false);
        t.mayor.permit = None;
        if done {
            return;
        }
    }
}
/// Names rank without regard to capitals.
fn name(id: &str) -> String {
    id.to_lowercase()
}

struct Wish {
    id: &'static str,
    cost: f64,
    size: f64,
    /// How many of them already stand.
    count: f64,
}
impl Wish {
    /// One, and one more for every so many people.
    fn below(&self, pop: f64, people: f64) -> bool {
        self.count < (pop / people).ceil().max(1.)
    }
    /// The next link of a chain whose earlier links already stand.
    fn chain(&self, v: &Reading) -> Option<f64> {
        let r = &v.roots;
        let ports = r.of("port") + r.of("marina") + r.of("bulkTerminal") + r.of("containerPort");
        let works = r.of("zi") + r.of("refinery") + r.of("steelMill");
        let e = &v.economy;
        let goods = e.wares[1].demand;
        let pop = v.pop;
        let shelves = if e.shelves > 0. { e.shelves } else { 60. };
        let full = e.stock >= shelves * 0.7;
        let (need, score) = match self.id {
            "steelMill" => {
                let mines = r.of("mine");
                (mines > 0. && self.count < (mines / 2.).ceil(), 91.)
            }
            "shipyard" => {
                let mills = r.of("steelMill");
                (
                    mills > 0. && ports > 0. && self.count < (mills / 2.).ceil(),
                    88.,
                )
            }
            "containerLogistics" => (
                pop >= 1400.
                    && works >= 6.
                    && (goods > 15. || e.trade > 8.)
                    && (e.logistics < 0.96 || full || e.trade > 20.)
                    && self.below(pop, 6500.),
                84.,
            ),
            "intermodalHub" => (
                pop >= 1800.
                    && works >= 6.
                    && r.of("station") + r.of("grandStation") + r.of("hsrStation") > 0.
                    && (goods > 20. || e.trade > 12.)
                    && self.below(pop, 8000.),
                84.,
            ),
            _ => (
                pop >= 2600.
                    && works >= 8.
                    && ports > 0.
                    && e.trade > 24.
                    && self.below(pop, 12_000.),
                84.,
            ),
        };
        need.then_some(score)
    }
    /// Buildings with a condition of their own.
    fn special(&self, t: &Town, v: &Reading) -> Option<f64> {
        let r = &v.roots;
        let (pop, happy) = (v.pop, v.happy);
        let wells = r.of("oilwell") + r.of("gaswell");
        let dark = v.power.no_grid > 0. || v.power.unserved > 0.;
        let split = v.power.grids > 1. || v.power.no_grid > 3.;
        let (need, score) = match self.id {
            "refinery" => (
                wells > 0. && self.count < (wells / 2.).ceil() && v.net > 8.,
                92.,
            ),
            "socialHousing" => (
                pop > 600. && v.demand[0] > 0.25 && self.below(pop, 3000.),
                78. + v.demand[0] * 10.,
            ),
            "basketballCourt" => (pop > 350. && happy < 0.78 && self.below(pop, 1800.), 61.),
            "tennisCourt" => (pop > 700. && happy < 0.80 && self.below(pop, 2600.), 58.),
            "playground" => (pop > 250. && r.gaps[4] > 0. && self.below(pop, 1400.), 67.),
            "distSubstation" => (dark && self.below(pop, 3500.), 96.),
            "switchingStation" => (pop > 1800. && split && self.below(pop, 6000.), 80.),
            "utilityPortal" => (
                pop > 4500. && t.mayor.mode == Mode::Prosperity && self.below(pop, 12_000.),
                62.,
            ),
            "disasterCenter" => (v.disasters && pop > 1800. && self.below(pop, 6000.), 70.),
            "shelterPark" => (v.disasters && pop > 900. && self.below(pop, 3500.), 68.),
            "disasterRadar" => (v.disasters && v.rank >= 10 && self.count < 1., 66.),
            _ => return None,
        };
        need.then_some(score)
    }
    /// Everything else follows the size of the town.
    fn general(&self, t: &Town, v: &Reading) -> Option<f64> {
        let id = self.id;
        if matches!(
            id,
            "refinery"
                | "socialHousing"
                | "basketballCourt"
                | "tennisCourt"
                | "playground"
                | "riverIntake"
                | "groundwater"
                | "waterTreatment"
                | "serviceReservoir"
                | "boosterStation"
                | "advancedSewage"
                | "sewerLift"
                | "reclaimedWater"
                | "detentionBasin"
                | "constructedWetland"
                | "distSubstation"
                | "switchingStation"
                | "utilityPortal"
                | "disasterCenter"
                | "shelterPark"
                | "disasterRadar"
        ) {
            return None;
        }
        let (pop, happy) = (v.pop, v.happy);
        let least = round(self.cost * 0.35 + self.size * 120.).max(160.);
        let people = (self.cost * 0.65 + self.size * 500.).max(900.);
        if pop < least || !self.below(pop, people) {
            return None;
        }
        let rich = t.mayor.mode == Mode::Prosperity;
        let (fund, works) = (fund(id), industry(id));
        let lodging = matches!(id, "guesthouse" | "hotel" | "resort" | "hostel");
        if major(id, self.cost) && (!rich || v.net < 12.)
            || fund == Fund::Culture && !rich && happy > 0.68
            || works && v.demand[2] < 0.08 && v.job_ratio() > 0.9
            || lodging && v.economy.tourists <= v.roots.beds()
        {
            return None;
        }
        let gaps = v.roots.gaps[..4].iter().sum::<f64>();
        let score = match fund {
            Fund::Services => 55. + gaps / v.roots.homes.max(1.) * 25.,
            Fund::Culture => 48. + (1. - happy) * 25.,
            _ if works => 52. + v.demand[2].max(0.) * 20.,
            _ => 50.,
        };
        let area = match fund {
            Fund::Transit => Area::Transit,
            Fund::Services => Area::Services,
            Fund::Culture => Area::Culture,
            _ if works => Area::Industry,
            _ => Area::Growth,
        };
        Some(score + t.mayor.profile.weight(area))
    }
}

impl Mayor {
    /// Whether today's envelopes still hold this much.
    fn within(&self, id: &str, cost: f64) -> bool {
        let fund = fund(id);
        let free = self.approved(id, self.last_day)
            || self.autonomy == Autonomy::Full && self.mode == Mode::Prosperity;
        essential(id)
            || major(id, cost) && free
            || self.spent[fund as usize] + cost
                <= f64::from(self.budget.caps[fund as usize]).max(60.)
                && self.total() + cost <= f64::from(self.budget.total).max(120.)
    }
}
impl Town {
    /// The most that a work of heavy industry may cost today.
    fn capital_limit(&self, v: &View, id: &str, daily: f64) -> f64 {
        let m = &self.mayor;
        if m.mode == Mode::Crisis
            || v.now.happy < 0.65
            || v.now.critical()
            || v.now.net < daily + 8.
            || m.denials.get(id).is_some_and(|&d| d > self.day)
        {
            return 0.;
        }
        let reserve = f64::from(m.budget.reserve).max(350.);
        let cash = self.purse().min(v.now.money);
        (cash - reserve - daily * 90.).min((cash - reserve) * 0.22)
    }
    /// A plot beside a street. Shipyards and ports also need the water at
    /// their edge, a freight terminal the railway.
    pub(super) fn roadside_site(&self, k: Kind, score: impl Fn(usize) -> f64) -> Option<usize> {
        let (n, size, id) = (self.n, k.size(), tool(k));
        let roads: Vec<_> = (0..self.cells.len())
            .filter(|&i| self.cells[i].kind.is_road())
            .collect();
        let step = roads.len().div_ceil(384).max(1);
        let ring = |i: usize, ok: &dyn Fn(usize) -> bool| {
            around(i, n, size, 1).any(|j| ok(j) && footprint(i, n, size).all(|q| q != j))
        };
        let quay = matches!(id, "shipyard" | "containerPort");
        let rail = id == "intermodalHub";
        let mut seen = HashSet::new();
        let mut best: Option<(f64, usize)> = None;
        for &road in roads.iter().step_by(step) {
            let (x, y, w) = ((road % n) as i64, (road / n) as i64, size as i64);
            for o in 0..w {
                for (x, y) in [
                    (x - o, y + 1),
                    (x - o, y - w),
                    (x + 1, y - o),
                    (x - w, y - o),
                ] {
                    if x < 1 || y < 1 || x + w >= n as i64 || y + w >= n as i64 {
                        continue;
                    }
                    let i = y as usize * n + x as usize;
                    if seen.len() >= 4096 || !seen.insert(i) {
                        continue;
                    }
                    if !ring(i, &|j| self.cells[j].kind.is_road())
                        || quay && !ring(i, &|j| self.under(j).kind == Water)
                        || rail && !ring(i, &|j| self.has(j, "rail"))
                        || self.check_site(i, k, false).is_err()
                    {
                        continue;
                    }
                    let score = score(i);
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, i));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }
}
