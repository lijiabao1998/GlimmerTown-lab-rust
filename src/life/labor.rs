//! Daily block-level job matching (Lab 103312–25).
//! Employment is capped separately by the market on the next day.
use super::{BTreeMap, Graph, HashMap, Life, Services, Stats, Town, dist, parcels};

fn smooth(t: &Town, previous: &BTreeMap<usize, f64>, root: usize, target: f64) -> f64 {
    let prev = t
        .access_jobs
        .get(&root)
        .map_or(1., |&v| previous.get(&root).copied().unwrap_or(v));
    let mix = (1. - f64::from(t.mobility_grace) / 14.).max(0.15);
    let soft = 1. + mix * (target.clamp(0., 1.) - 1.);
    ((prev + (soft - prev) * 0.38) * 10000.).round() / 10000.
}

fn give(left: &mut f64, want: f64) -> f64 {
    let n = left.min(want);
    if n <= 0.02 {
        return 0.;
    }
    *left -= n;
    n
}
fn top(v: &mut Vec<(usize, f64)>, n: usize) {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(n);
}

fn center(i: usize, n: usize) -> usize {
    Town::mobility_center(i, n)
}

// L107280, 107425, 107797. Each wrapper clamps before the next
// multiplier. Rounding the published access before payroll changes wages.
fn surveyed_access(raw: f64, factors: [f64; 3]) -> f64 {
    factors.into_iter().fold(raw, |v, m| (v * m).clamp(0., 1.))
}

impl Life {
    /// Apply the completed social survey to tomorrow's payroll. Never
    /// feed the adjusted figure back into the daily T491 smoothing.
    pub(crate) fn apply_work_access(&mut self, t: &mut Town) {
        let mut access = std::mem::take(&mut t.access_jobs);
        for (i, factors) in t.survey_labor() {
            // L103324: a closed workplace can have no T491 observation.
            // Restore the neutral input before applying its district survey.
            let raw = self
                .network
                .raw_access
                .entry(i)
                .or_insert_with(|| access.get(&i).copied().unwrap_or(1.));
            access.insert(i, surveyed_access(*raw, factors));
        }
        t.access_jobs = access;
    }

    // L103311, T502: T505 reads the byte field after the final car split.
    pub(crate) fn district_parking(&self) -> BTreeMap<usize, u8> {
        self.network.parking_costs[1]
            .iter()
            .map(|(&center, &cost)| (center, ((cost / 13.).clamp(0., 1.) * 255.).round() as u8))
            .collect()
    }
    pub(crate) fn take_district_scores(&mut self) -> BTreeMap<usize, [u8; 5]> {
        std::mem::take(&mut self.network.district_scores)
    }
    /// L103262. Places in the schools, and in the other services, by district.
    pub(crate) fn take_district_places(&mut self) -> BTreeMap<usize, [f64; 2]> {
        std::mem::take(&mut self.network.district_places)
    }
    /// T491 composite opportunity score at each residential anchor.
    pub(crate) fn opportunity_scores(&self, t: &Town) -> BTreeMap<usize, u8> {
        let scores = &self.network.combined;
        if scores.is_empty() {
            return BTreeMap::new();
        }
        t.occupied()
            .filter(|&i| {
                let c = t.cells[i];
                super::class(c.kind) == Some(super::Class::Housing)
                    && (c.level > 0 || matches!(c.kind, super::Kind::Project(_)))
            })
            .map(|i| (i, scores.get(&center(i, t.n)).copied().unwrap_or_default()))
            .collect()
    }
    // 103349 refreshes the penalty from the previous dispatch, not a
    // geometrical radius. Zero accessibility is distinct from an empty cache.
    pub(crate) fn commute_penalties(&self, t: &Town) -> BTreeMap<usize, f64> {
        let access = &self.network.opportunities;
        if access.is_empty() {
            return BTreeMap::new();
        }
        t.occupied()
            .filter(|&i| {
                let c = t.cells[i];
                super::class(c.kind) == Some(super::Class::Housing)
                    && (c.level > 0 || matches!(c.kind, super::Kind::Project(_)))
            })
            .map(|i| {
                let score = f64::from(access.get(&center(i, t.n)).copied().unwrap_or_default());
                // L103349 writes to a Float32Array before T488 calculates rent.
                (
                    i,
                    f64::from(((1. - score / 100.) * 0.19).clamp(0., 0.19) as f32),
                )
            })
            .collect()
    }
    pub(crate) fn labor_access(&mut self, t: &Town, s: &Stats) -> BTreeMap<usize, f64> {
        // L92909 dispatch uses the previous economy; L93676 closes today's
        // purchasing power only after transport has been assigned.
        self.network.buying_power = [self.network.buying_power[1], s.market.purchasing];
        self.network.parking_costs.swap(0, 1);
        self.network.parking_costs[1].clear();
        self.network.fare_trips = 0.;
        let jobs = &s.market.active_positions;
        let posts = &s.market.public_posts;
        let previous = std::mem::take(&mut self.network.opportunities);
        self.network.combined.clear();
        self.network.district_scores.clear();
        self.network.district_places.clear();
        let raw = std::mem::take(&mut self.network.raw_access);
        // No dense network allocation for vacant cities, even on 1000².
        if s.pop <= 0 && !jobs.values().chain(posts.values()).any(|&v| v > 0.) {
            self.network.referrals.clear();
            self.network.connected.clear();
            return jobs
                .iter()
                .filter(|(_, v)| **v > 0.)
                .map(|(&i, _)| (i, smooth(t, &raw, i, 0.)))
                .collect();
        }
        let g = Graph::new(t, s);
        let services = Services::new(self, t, &g);
        let b = parcels(t, s, &g);
        self.network.district_places = b
            .iter()
            .map(|q| (q.center, [q.supply[2], q.supply[3]].map(f64::from)))
            .filter(|(_, places)| *places != [0.; 2])
            .collect();
        let n = t.n;
        let block = |i| center(i, n);
        let report = super::Report::with_grid(self, t, s, &g, &b);
        // T502 closes the ledger with car trips only; the same-day job
        // dispatch below still reads all-mode parking from L103311.
        self.network.fare_trips = report.fare_trips;
        self.network.parking_costs[1] = b
            .iter()
            .zip(&report.closing_parking_cost)
            .filter_map(|(block, &cost)| (cost > 0.).then_some((block.center, cost)))
            .collect();
        #[cfg(test)]
        if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
            for (p, from, to, v) in &report.pairs {
                println!("TRIPS,{},{},{p},{from},{to},{:.3}", t.seed, t.day, v[0]);
            }
        }
        let indices: BTreeMap<_, _> = b.iter().enumerate().map(|(i, q)| (q.center, i)).collect();
        // L103261: a block offers private and public posts to one labour pool.
        let mut private = vec![0.; b.len()];
        let mut public = vec![0.; b.len()];
        for (map, total) in [(jobs, &mut private), (posts, &mut public)] {
            for (&root, &qty) in map {
                if qty > 0.
                    && let Some(&i) = indices.get(&block(root))
                {
                    total[i] += qty;
                }
            }
        }
        let capacity: Vec<f64> = private.iter().zip(&public).map(|(a, b)| a + b).collect();
        let mut left = capacity.clone();
        let mut workers: Vec<_> = b
            .iter()
            .enumerate()
            .filter(|(_, q)| q.people > 0.)
            .map(|(i, q)| (i, f64::from(q.people) * 0.60))
            .collect();
        let total = workers.iter().map(|q| q.1).sum::<f64>();
        let mut dests: Vec<_> = capacity
            .iter()
            .copied()
            .enumerate()
            .filter(|q| q.1 > 0.)
            .collect();
        let large = n > 216;
        top(&mut workers, if large { 180 } else { 150 });
        top(&mut dests, if large { 120 } else { 100 });
        let mut selected = 0.;
        let mut used = 0.;
        let mut reachable = vec![false; b.len()];
        let mut cache = HashMap::new();
        let mut combined = BTreeMap::new();
        let mut detail = BTreeMap::new();
        // L103327–29: normalize against all capacity, then bound the set
        // screened for distance. Keep purpose and final rounding separate.
        let mut scales = [0f64; 5];
        let targets: [Vec<(usize, f64)>; 5] = std::array::from_fn(|p| {
            let mut values: Vec<_> = b
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    (
                        i,
                        if p == 0 {
                            capacity[i]
                        } else {
                            f64::from(d.supply[p])
                        },
                    )
                })
                .filter(|(_, v)| *v > 0.)
                .collect();
            scales[p] = (values.iter().map(|q| q.1).sum::<f64>() * 0.18).max(if p == 0 {
                18.
            } else {
                10.
            });
            top(&mut values, if large { 80 } else { 60 });
            values
        });
        let mut next = BTreeMap::new();
        // Share a route search between the assignment and the T491 job
        // opportunity field, even when a workplace has no local housing.
        let mut run = |oi: usize, assign: bool, left: &[f64]| {
            let o = &b[oi];
            let mut cheap = Vec::new();
            if assign {
                cheap.extend(
                    dests
                        .iter()
                        .filter(|&&(i, _)| left[i] > 0.02)
                        .map(|&(i, q)| (i, q / (5. + 0.5 * dist(o.center, b[i].center, n) as f64))),
                );
                top(&mut cheap, 14);
            }
            let paths = g.block_paths(o.center, o.start);
            let from = services.access(&paths);
            let mut pair_cost = |i: usize, p: usize| {
                let d = &b[i];
                let mut cost = if oi == i {
                    1.4
                } else {
                    (g.block_cost(&paths, d.center, 0) * 1.03).max(1.4)
                };
                if d.bike > 0. {
                    let bike = g.block_cost(&paths, d.center, 1);
                    cost = cost.min((bike * 0.55 + 2.5 + (8. - d.bike).max(0.) * 0.12).max(2.2));
                }
                let car = super::car_distance(&paths, o, d, 0, n);
                cost =
                    cost.min(7. + car * 0.98 + t.surveyed_delay(o.start) + report.parking_cost[i]);
                if !services.empty() {
                    let to = cache
                        .entry(i)
                        .or_insert_with(|| services.access(&g.block_paths(d.center, None)));
                    cost =
                        cost.min(services.best(&from, to).cost * [0.93, 1., 0.95, 0.96, 1.08][p]);
                }
                f64::from(cost)
            };
            let mut options = Vec::new();
            let mut evaluated = Vec::new();
            for (i, _) in cheap {
                let cost = pair_cost(i, 0);
                evaluated.push((i, cost));
                if cost.is_finite() {
                    options.push((i, capacity[i] / (5. + cost).powf(1.18)));
                    reachable[i] = true;
                }
            }
            let mut scores = [0u8; 5];
            for (p, destinations) in targets.iter().enumerate() {
                if destinations.is_empty() {
                    continue;
                }
                let mut nearby: Vec<_> = destinations
                    .iter()
                    .map(|&(i, q)| (i, q / (1. + 0.28 * dist(o.center, b[i].center, n) as f64)))
                    .collect();
                top(&mut nearby, 14);
                let mut value = 0.;
                for (i, _) in nearby {
                    let cost = if i == oi {
                        1.
                    } else if (p == 0 || services.empty())
                        && let Some((_, c)) = evaluated.iter().find(|q| q.0 == i)
                    {
                        *c
                    } else {
                        let c = pair_cost(i, p);
                        if services.empty() {
                            evaluated.push((i, c));
                        }
                        c
                    };
                    let supply = if p == 0 {
                        capacity[i]
                    } else {
                        f64::from(b[i].supply[p])
                    };
                    if cost.is_finite() {
                        value += supply * (-cost / 28.).exp();
                    }
                }
                scores[p] = ((1. - (-value / scales[p]).exp()) * 100.).round() as u8;
            }
            #[cfg(test)]
            if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
                println!(
                    "OPTIONS,{},{},{},{},{},{}",
                    t.seed, t.day, o.center, scores[0], scores[1], report.parking_cost[oi]
                );
            }
            detail.insert(o.center, scores);
            next.insert(o.center, scores[0]);
            let weighted = scores
                .into_iter()
                .zip([35u32, 20, 15, 15, 15])
                .map(|(q, w)| u32::from(q) * w)
                .sum::<u32>();
            combined.insert(o.center, ((weighted + 50) / 100) as u8);
            options
        };
        for &(oi, budget) in &workers {
            selected += budget;
            let mut options = run(oi, true, &left);
            top(&mut options, 9);
            let sum = options.iter().map(|q| q.1).sum::<f64>();
            let mut got = 0.;
            for &(i, score) in &options {
                got += give(&mut left[i], budget * score / sum);
            }
            if got < budget * 0.78 {
                for &(i, _) in &options {
                    got += give(&mut left[i], budget - got);
                    if got >= budget - 0.02 {
                        break;
                    }
                }
            }
            used += got;
        }

        // All small-city blocks and the highest demand large-city workplaces
        // get opportunity scores. Avoid a Dijkstra pass per empty terrain tile.
        for (i, o) in b.iter().enumerate() {
            if workers.iter().any(|q| q.0 == i) {
                continue;
            }
            if !large || dests.iter().any(|q| q.0 == i) || o.people > 0. && b.len() <= 300 {
                run(i, false, &left);
            }
        }
        self.network.opportunities = next;
        self.network.combined = combined;
        self.network.district_scores = detail;
        // L103315 uses the previous settlement's opportunity percentage.
        // Do not use it to bridge a severed transport network.
        let weights: Vec<_> = left
            .iter()
            .enumerate()
            .filter_map(|(i, &rem)| {
                if rem <= 0.02 || !reachable[i] {
                    return None;
                }
                let score =
                    f64::from(previous.get(&b[i].center).copied().unwrap_or_default()) / 100.;
                (score > 0.).then_some((i, rem * (0.15 + 0.85 * score)))
            })
            .collect();
        let sum = weights.iter().map(|q| q.1).sum::<f64>();
        let extra = (total - selected).max(0.);
        for &(i, weight) in &weights {
            used += give(&mut left[i], extra * weight / sum);
        }
        for &(i, _) in &weights {
            if total - used <= 0.02 {
                break;
            }
            used += give(&mut left[i], total - used);
        }
        // T505 and T506 also run during T507–509 surveys. A shop just
        // opened in a mixed-use block joins that survey before it first
        // offers jobs. Its first payroll sees the same local constraints.
        if t.day.is_multiple_of(5)
            || t.day.is_multiple_of(7)
            || t.day.saturating_sub(2).is_multiple_of(7)
        {
            self.network.referrals.clear();
            let mut incomes = BTreeMap::<usize, [f64; 3]>::new();
            for (&root, &pop) in &s.market.residents {
                if pop <= 0 {
                    continue;
                }
                let band = t.market.plots.get(&root).map_or(1, |q| q.1);
                let distribution = match band {
                    0 => [0.72, 0.25, 0.03],
                    2 => [0.05, 0.25, 0.70],
                    _ => [0.28, 0.62, 0.10],
                };
                let a = incomes.entry(block(root)).or_default();
                for (item, w) in a.iter_mut().zip(distribution) {
                    *item += w * f64::from(pop);
                }
            }
            let old = std::mem::take(&mut self.network.connected);
            let cover = t.district_cover();
            let new_firms = t.occupied().filter(|&i| {
                t.born_today(i)
                    && matches!(
                        t.cells[i].kind,
                        super::Kind::Shop | super::Kind::Factory | super::Kind::Office
                    )
            });
            for root in jobs
                .iter()
                .filter_map(|(&i, &qty)| (qty > 0.).then_some(i))
                .chain(new_firms)
            {
                let center = block(root);
                let Some(&i) = indices.get(&center) else {
                    continue;
                };
                let Some(income) = incomes.get(&center) else {
                    continue;
                };
                let district = &b[i];
                if district.people <= 0.
                    || district.supply[2..].iter().any(|&x| x > 0.)
                    || cover.contains_key(&center)
                {
                    continue;
                }
                // We can bound T506 without synthesizing capability records
                // in districts with no services or parks. Served districts
                // retain their existing access until those inputs are known.
                if s.health > 0 || s.education > 0 {
                    continue;
                }
                let all = self.network.combined.get(&center).copied().unwrap_or(0);
                let local = self
                    .network
                    .opportunities
                    .get(&center)
                    .copied()
                    .unwrap_or(0);
                let (referral, stock) = ordinary_referral(
                    district,
                    *income,
                    all,
                    local,
                    s.market.affordability,
                    old.get(&center).copied(),
                );
                self.network.connected.insert(center, stock);
                self.network.referrals.insert(root, referral);
            }
        }
        // L103318–19. Both kinds of employer receive their part of the match.
        let share = |i: usize, slots: f64| {
            let all = capacity[i];
            (all - left[i]) * slots / all.max(1.) / slots.max(1.)
        };
        let mut access: BTreeMap<_, _> = jobs
            .iter()
            .filter_map(|(&root, &qty)| {
                if qty <= 0. {
                    return None;
                }
                let i = *indices.get(&block(root))?;
                let value = smooth(t, &raw, root, share(i, private[i]));
                if let Some(&referral) = self.network.referrals.get(&root) {
                    // Exposure applies to payroll only. The next day's T491
                    // smoothing always starts from the unmodified access.
                    self.network.raw_access.insert(root, value);
                    return Some((root, unserved_workplace(value, referral)));
                }
                Some((root, value))
            })
            .collect();
        for (&root, &qty) in posts {
            if qty > 0.
                && let Some(&i) = indices.get(&block(root))
            {
                access.insert(root, smooth(t, &raw, root, share(i, public[i])));
            }
        }
        for (&root, &referral) in &self.network.referrals {
            if t.born_today(root) {
                self.network.raw_access.insert(root, 1.);
                access
                    .entry(root)
                    .or_insert_with(|| unserved_workplace(1., referral));
            }
        }
        access
    }
}

// 107247–52, 107273. Baseline mixed-use block without public institutions.
// City affordability approximates local budgets. T509 migration is separate.
fn ordinary_referral(
    d: &super::Block,
    income: [f64; 3],
    all: u8,
    access: u8,
    affordability: f64,
    previous: Option<f64>,
) -> (f64, f64) {
    let pop = f64::from(d.people).max(1.);
    let hhi = income.into_iter().map(|q| (q / pop).powi(2)).sum::<f64>();
    let diversity = ((1. - hhi) * 1.5).clamp(0., 1.);
    let jobs = f64::from(d.supply[0]);
    let mix = (jobs.min(pop * 0.8) + f64::from(d.supply[1]).min(pop * 0.6)) / (pop * 1.5);
    let exposure = diversity * 0.48 + mix * 0.22 + f64::from(all) * 0.002 + 0.01;
    let bias = 0.64 - 0.025 - diversity * 0.13 + if pop > 18. { 0.07 } else { 0. };
    let connected = (exposure * (1. - bias) * 1000.).round() / 1000.;
    let aff = affordability.clamp(0.3, 1.6);
    let environment = 1. - 0.28 * jobs / (jobs + pop * 0.25).max(1.);
    let gap = (0.03 * f64::from(access) / 100. - 0.01 * (0.42 + 0.7 * 0.16)
        + 0.03 * environment
        + 0.07 * ((aff * 0.92 + 0.08) / 1.1).min(1.)
        - 0.10 * (aff * 0.78 / 1.1).min(1.))
    .clamp(0., 1.);
    let stock = social_stock(previous, connected);
    let published = (stock * 1000.).round() / 1000.;
    ((1. + published * 0.08 - 0.025 * gap).clamp(1., 1.18), stock)
}

// 107271, 107291, 107409, 107437: the five-day social step updates once,
// then capability requests a second update. Every enterprise reads from
// the same immutable previous district snapshot, regardless of firm count.
fn social_stock(previous: Option<f64>, observed: f64) -> f64 {
    let prior = previous.unwrap_or(observed);
    let first = prior * 0.94 + observed * 0.06;
    (first * 0.94 + observed * 0.06).clamp(0., 1.)
}

fn unserved_workplace(value: f64, referral: f64) -> f64 {
    // In the basic unserved district, physical <= .46, mental <= .80,
    // recovery <= 7.65/8*.55+.18. Even that upper bound hits the .90
    // floor in L107405/416. Never extrapolate it to serviced districts.
    let ceiling: f64 = 0.46 * 0.38 + 0.80 * 0.25 + (7.65 / 8. * 0.55 + 0.18) * 0.37;
    let factor = (0.92 + (ceiling - 0.72) * 0.28).clamp(0.90, 1.055);
    ((value * referral).min(1.) * factor * 1e6).round() / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Cell, Kind};

    #[test]
    fn quarterly_workplace_surveys_change_payroll_without_rounding_the_inputs() {
        // quarter-detail.json. These factors are from finance.survey
        // and the preceding T491 record for each individual employer.
        for (raw, factors, expected, pay) in [
            (
                0.904,
                [1.020925, 0.9, 1.0009975136],
                0.8314531393150444,
                3.33,
            ),
            (
                0.319,
                [1.021565, 0.9, 1.001726417],
                0.29379765460612595,
                1.18,
            ),
        ] {
            let v = surveyed_access(raw, factors);
            assert!((v - expected).abs() < 1e-12);
            assert_eq!((v * 400.).round() / 100., pay);
        }
        assert_eq!(surveyed_access(1., [1.1, 0.9, 1.]), 0.9);
    }
    #[test]
    fn district_87263_closes_parking_on_cars_before_next_day_dispatch() {
        // qa/district-probe.mjs: isolate the D19–20 census from city growth.
        // The D18 ledger uses T502 car flows, not the preliminary T491 totals.
        let mut t = Town::generate(72, 87263, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        t.day = 19;
        t.mobility_grace = 0;
        t.weather = 0;
        for y in 33..=52 {
            t.place(y * 72 + 47, Kind::Road).unwrap();
        }
        let shops = [
            2925, 2926, 2928, 2929, 2997, 3000, 3001, 3070, 3072, 3073, 3141, 3142, 3145,
        ];
        for i in shops {
            t.place(i, Kind::Shop).unwrap();
            t.cells[i].level = 1;
            t.restore_zone_age(i, 1);
        }
        let mut s = t.stats();
        s.pop = 42;
        s.jobs = 132;
        s.market.residents = [3213, 3217, 3286, 3357, 3360, 3430, 3504]
            .into_iter()
            .map(|i| (i, 6))
            .collect();
        s.market.active_positions = shops.into_iter().map(|i| (i, 4.)).collect();
        for root in [
            2493, 2494, 2496, 2569, 2641, 2710, 2713, 2781, 2784, 2785, 2853, 2854, 2857, 3645,
            3646, 3648,
        ] {
            s.market.active_positions.insert(root, 5.);
        }
        let mut l = Life::default();
        l.network.parking_costs[1] = BTreeMap::from([
            (3212, 0.4186),
            (3220, 0.7462),
            (2636, 0.3276),
            (2644, 0.6006),
            (3788, 0.1638),
            (3796, 0.2184),
        ]);
        l.network.buying_power[1] = 0.687;
        s.market.purchasing = 0.689;
        t.access_jobs.insert(2569, 0.2005);
        t.access_jobs = l.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&2569], 0.1663);
        let closing = &l.network.parking_costs[1];
        assert!((closing[&3212] - 0.364).abs() < 1e-5);
        assert!((closing[&3220] - 0.8008).abs() < 1e-5);
        t.day = 20;
        s.market.purchasing = 0.679;
        t.access_jobs = l.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&2569], 0.1451);
    }

    #[test]
    fn social_referrals_carry_block_history_through_crowding() {
        let first = social_stock(None, 0.293);
        assert!((first - 0.293).abs() < 1e-12);
        let next = social_stock(Some(first), 0.248);
        assert!((next - 0.287762).abs() < 1e-12);
        let published = (next * 1000.).round() / 1000.;
        let effective = unserved_workplace(0.8499, 1. + published * 0.08 - 0.025 * 0.04);
        assert_eq!((400. * effective).round(), 313.);
    }

    #[test]
    fn labor_dispatch_follows_broken_and_restored_road() {
        let mut t = Town::generate(72, 777, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        let road = t.n * 12 + 4;
        for i in road..=road + 16 {
            t.place(i, Kind::Road).unwrap();
        }
        let home = road - t.n;
        let job = home + 16;
        t.place(home, Kind::Home).unwrap();
        t.place(job, Kind::Shop).unwrap();
        t.cells[home].level = 1;
        t.cells[job].level = 1;
        let mut s = t.stats();
        s.pop = 10;
        s.jobs = 6;
        s.market.residents.insert(home, 10);
        s.market.active_positions.insert(job, 6.);
        t.mobility_grace = 0;
        let mut life = Life::default();
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&job], 1.);
        // Hold the census constant to isolate network reachability from power.
        t.place(road + 8, Kind::Clear).unwrap();
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&job], 0.62);
        t.place(road + 8, Kind::Road).unwrap();
        assert_eq!(life.labor_access(&t, &s)[&job], 0.7644);
        t.access_jobs.clear();
        s.market.active_positions.insert(job, 12.);
        assert_eq!(life.labor_access(&t, &s)[&job], 0.81);
    }
    #[test]
    fn captured_d3_opportunity_uses_household_blocks_and_all_purposes() {
        for (seed, y, x, home, new_home, firm, kind, slots, pop, expected) in [
            (777, 37, 24, 2834, Some(2619), 2772, Kind::Shop, 4., 8, 14),
            (22, 42, 20, 2906, None, 2919, Kind::Factory, 5., 16, 6),
        ] {
            let mut t = Town::generate(72, seed, 3);
            t.cells.fill(Cell {
                kind: Kind::Grass,
                level: 0,
            });
            for u in 0..24 {
                t.place(y * 72 + x + u, Kind::Road).unwrap();
            }
            t.day = 3;
            t.weather = 0;
            for i in [Some(home), new_home, Some(firm)].into_iter().flatten() {
                t.place(i, if i == firm { kind } else { Kind::Home })
                    .unwrap();
                t.cells[i].level = 1;
            }
            if let Some(i) = new_home {
                t.restore_zone_age(i, 0);
            }
            let mut s = t.stats();
            s.traffic = 0;
            s.pop = pop;
            s.market.residents.insert(home, pop);
            s.market.active_positions.insert(firm, slots);
            let mut life = Life::default();
            life.labor_access(&t, &s);
            let scores = life.opportunity_scores(&t);
            assert_eq!(scores[&home], expected);
            if let Some(i) = new_home {
                assert_eq!(scores[&i], expected);
            }
        }
    }

    #[test]
    fn seed22_d6_access_factor_caps_payroll_without_changing_t491() {
        let mut t = Town::generate(72, 22, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        let home = 2906;
        let shop = 2983;
        t.place(home, Kind::Home).unwrap();
        t.place(shop, Kind::Shop).unwrap();
        t.cells[home].level = 1;
        t.cells[shop].level = 1;
        let mut s = t.stats();
        s.pop = 16;
        s.health = 0;
        s.education = 0;
        s.market.residents.insert(home, 16);
        s.market.active_positions.insert(shop, 4.);
        let mut life = Life::default();
        t.day = 4;
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&shop], 1.);
        t.day = 5;
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(life.network.raw_access[&shop], 1.);
        assert_eq!(4. * t.access_jobs[&shop], 3.6);
        t.day = 6;
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(life.network.raw_access[&shop], 1.);
        assert_eq!(t.access_jobs[&shop], 0.90);
        t.day = 10;
        s.health = 100;
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&shop], 1.);
    }

    #[test]
    fn labor_grace_is_city_wide_and_vacant_jobs_decay() {
        let mut t = Town::generate(72, 22, 3);
        let mut s = t.stats();
        s.pop = 0;
        let root = 123;
        s.market.active_positions.insert(root, 5.);
        t.mobility_grace = 14;
        let mut life = Life::default();
        assert_eq!(life.labor_access(&t, &s)[&root], 0.943);
        t.mobility_grace = 7;
        assert_eq!(life.labor_access(&t, &s)[&root], 0.81);
        t.mobility_grace = 0;
        assert_eq!(life.labor_access(&t, &s)[&root], 0.62);
        s.market.active_positions.insert(root, 0.);
        assert!(life.labor_access(&t, &s).is_empty());
    }
}
