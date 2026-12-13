//! District household credit, T505/T509/T510. Social snapshots update
//! less often than interest or payroll. All feedback takes effect tomorrow.
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(super) struct Households {
    blocks: BTreeMap<u32, District>,
    ready: bool,
    risk: f64,
    credit: f64,
    burden: f64,
    pressure: f64,
    buyers: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct District {
    status: f64,
    trust: f64,
    mobility_ready: bool,
    access: f64,
    residents: f64,
    low: f64,
    middle: f64,
    cost: f64,
    start: f64,
    newcomers: f64,
    history: f64,
    liquid: f64,
    last_day: u32,
}

impl District {
    // L107774, L107777. Weekly migration compares two migration surveys,
    // independently of the intermediate five-day housing surveys. Keep
    // recent and established arrivals together for T510's origin share.
    fn update_mobility(&mut self, t: &Town, s: &Stats, evolve: bool) {
        let count = self.residents;
        let gain = if self.mobility_ready {
            count - self.start
        } else {
            0.
        };
        let admin = 0.34
            + 0.42 * s.market.public_staff_fill.unwrap_or(0.78)
            + 0.06
                * if t.cash < 0 {
                    0.55
                } else if s.income < 0 {
                    0.82
                } else {
                    1.
                };
        let service = (f64::from(s.education) + f64::from(s.health)) / 400.;
        let safety = sat(0.30 + 0.35 * self.access + 0.35 * f64::from(s.safety) / 100.);
        let housing = sat(
            s.market.affordability / 1.15 * 0.62 + sat((1. - s.market.occupancy) / 0.12) * 0.38
        );
        let absorption =
            sat(housing * 0.34 + service * 0.24 + 0.16 + self.access * 0.12 + admin * 0.14);
        let housing_pressure = sat((1. - housing) * 0.32 + s.market.pressure * 0.20);
        let pressure = sat((1. - absorption) * 0.48 + housing_pressure * 0.32);
        // Local services and composite access stand in for the detailed
        // T506 care/time budget and T507 innovation districts.
        let diversity = sat(1.5
            * (1.
                - self.low.powi(2)
                - self.middle.powi(2)
                - (1. - self.low - self.middle).powi(2)));
        let connected =
            sat((diversity * 0.48 + self.access * 0.20 + 0.01) * (0.385 + 0.13 * diversity));
        let civic = sat(0.22 + 0.034 + service * 0.22 + admin * 0.1 + connected * 0.08);
        let network = sat((0.694 - diversity * 0.06) * 0.35 + connected * 0.35 + civic * 0.30);
        let status = if self.mobility_ready {
            self.status
        } else {
            0.65
        };
        let target = sat(0.48 + 0.08 * (safety + admin - pressure));
        self.status = status + (target - status) * if evolve { 0.14 } else { 0.28 };
        let avoidance =
            sat((1. - self.status) * 0.46 + (1. - network) * 0.20 + (1. - service) * 0.12);
        let participation = sat(civic * 0.68 + (1. - avoidance) * 0.04);
        self.trust = fix(sat(participation * 0.52 + self.status * 0.48), 1e4);
        if evolve {
            let vacancy = sat(s.market.vacancies / f64::from(s.jobs.max(1)));
            let jobs =
                sat(vacancy * 0.45 + self.access * 0.38 + if vacancy > 0.1 { 0.17 } else { 0. });
            let pull = sat(self.access * 0.18
                + jobs * 0.2
                + 0.16 * 0.2 / 1.18
                + 0.12 * 0.13
                + safety * 0.1
                + absorption * 0.18
                + network * 0.06
                - housing_pressure * 0.16);
            let turnover = count * 0.0025 * (0.65 + pull * 0.75);
            let share = if t.immigration > 0 { 0.82 } else { 0.52 };
            self.newcomers = ((self.newcomers + gain.min(0.) - turnover).max(0.)
                + gain.max(0.) * share
                + turnover)
                .min(count);
        }
        self.start = count;
        self.mobility_ready = true;
    }
}

fn noise(seed: u32, k: u32) -> f64 {
    let word = k
        .wrapping_mul(374761393)
        .wrapping_add(51001u32.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(3266489917));
    let mixed = (word ^ (word >> 13)).wrapping_mul(1274126177);
    f64::from(mixed ^ (mixed >> 16)) / f64::from(u32::MAX)
}

impl Households {
    pub(super) fn valid(&self) -> bool {
        [
            self.risk,
            self.credit,
            self.burden,
            self.pressure,
            self.buyers,
        ]
        .into_iter()
        .all(|x| (0.0..=1.).contains(&x))
            && self.blocks.iter().all(|(&k, q)| {
                k / 10000 < 125
                    && k % 10000 < 125
                    && [q.low, q.middle, q.history, q.status, q.trust, q.access]
                        .into_iter()
                        .all(|x| (0.0..=1.).contains(&x))
                    && [q.residents, q.start, q.newcomers]
                        .into_iter()
                        .all(|v| (0.0..=1e7).contains(&v))
                    && (0.0..=620.).contains(&q.liquid)
                    && (0.0..=4.).contains(&q.cost)
            })
    }
    pub(super) fn risk(&self) -> f64 {
        if self.ready { self.risk } else { 0.12 }
    }
    pub(super) fn spending(&self) -> f64 {
        if !self.ready {
            return 1.;
        }
        (1. + (self.credit - 0.5) * 0.025 - self.burden * 0.025 - self.risk * 0.035)
            .clamp(0.94, 1.035)
    }
    pub(super) fn rent(&self) -> f64 {
        if !self.ready {
            return 1.;
        }
        (1. + self.pressure * 0.035 + self.buyers * 0.018 - (1. - self.credit) * 0.012)
            .clamp(0.94, 1.08)
    }
    fn survey(&mut self, t: &Town, market: &mut MarketState, s: &Stats, opened: &[usize]) {
        let w = Town::mobility_width(t.n);
        let mut totals = BTreeMap::<usize, comfort::Group>::new();
        // The census precedes construction, while the social survey can
        // already see a newly completed residence.
        for &i in s.market.residents.keys().chain(opened) {
            let c = t.cells[i];
            if c.kind != Home
                || c.level == 0
                || t.ailments.contains(&i)
                || t.deaths.contains_key(&i)
            {
                continue;
            }
            let (den, we) = market.plots.get(&i).copied().unwrap_or((3, 1));
            let band = match den {
                1 | 2 => 0,
                3 => 1,
                _ => 2,
            };
            let people = s.market.residents.get(&i).map_or_else(
                || {
                    let cap: f64 = [6., 7., 8., 10., 13.][usize::from(den) - 1];
                    (cap * market.occ[band]).round()
                },
                |&n| f64::from(n),
            );
            let (low, mid) = match we {
                0 => (0.72, 0.25),
                2 => (0.05, 0.25),
                _ => (0.28, 0.62),
            };
            let key = comfort::block(i, t.n);
            let b = totals.entry(key).or_default();
            let land = land_at(t, i, &s.coverage, &s.fumes);
            let land = if land == 0. { 128. } else { land };
            let cost = (HOUSING_COST[band]
                * (0.72 + 0.28 * land / 128.)
                * (0.92 + 0.08 * f64::from(t.policy.tax_r))
                * (0.78 + 0.22 * market.prices.clamp(0.7, 1.5))
                + 1.65 * t.commute.get(&i).copied().unwrap_or(0.)
                - 0.07 * t.opportunity(i) * 0.78)
                .clamp(0.34, 2.25)
                * self.rent();
            b.people += people;
            for (q, v) in b.incomes.iter_mut().zip([low, mid, 1. - low - mid]) {
                *q += v * people;
            }
            b.costs += cost * people;
            let pay = fix(t.market.purchase * [1.18, 1., 0.88][band], 1e3);
            b.buying += (pay / cost).clamp(0.3, 1.6) * people;
            b.access += t.opportunity(i) * people;
        }
        for q in self.blocks.values_mut() {
            q.residents = 0.;
        }
        totals.retain(|_, b| b.people > 0.);
        for (&i, b) in &totals {
            let k = ((i / t.n / w) * 10000 + i % t.n / w) as u32;
            let [low, mid, _] = b.incomes;
            let n = b.people;
            if n <= 0. {
                continue;
            }
            let h = noise(t.seed, k);
            let q = self.blocks.entry(k).or_insert_with(|| District {
                start: n,
                liquid: 165. + h * 145.,
                history: 0.36 + h * 0.28,
                last_day: t.day,
                ..Default::default()
            });
            q.residents = n;
            q.low = low / n;
            q.middle = mid / n;
            q.cost = fix(b.costs / n, 1e3).max(0.45);
            q.access = sat(b.access / n);
        }
        comfort::update_neighbours(t, market, totals);
    }

    pub(super) fn close(
        &mut self,
        t: &Town,
        market: &mut MarketState,
        s: &Stats,
        opened: &[usize],
        accounts: (f64, f64, f64),
    ) {
        if !self.ready
            || t.day.is_multiple_of(5)
            || t.day.is_multiple_of(7)
            || t.day.saturating_sub(2).is_multiple_of(7)
        {
            self.survey(t, market, s, opened);
        }
        let benchmark: f64 =
            0.035 + [0., 0.006, 0.019, -0.002, -0.011, 0.002][market.cycle as usize];
        let banks = t
            .occupied()
            .filter(|&i| t.cells[i].kind.id() == "bank")
            .count();
        let bank_access = if banks > 0 { 0.55 } else { 0.12 };
        let (firm, firm_default, cash) = accounts;
        let mut e = banks::Exposure {
            mortgage: 0.,
            consumer: 0.,
            firm,
            municipal: 0.,
            deposits: cash * 0.35,
            household_default: 0.,
            firm_default,
            banks,
            previous_risk: self.risk(),
            hidden_exposure: market.partners.hidden,
            municipal_refi: ((benchmark - 0.05) * 2.2).max(0.),
        };
        let mut people = 0.;
        let mut credit = 0.;
        let mut burden = 0.;
        let mut buyers = 0.;
        let mut assets = 0.;
        let mut losses = 0.;
        let employment = if s.market.workers <= 1 && s.pop == 0 {
            0.7
        } else {
            s.market.employment.clamp(0.3, 1.)
        };
        for (&key, q) in &mut self.blocks {
            let n = q.residents;
            if n <= 0. {
                continue;
            }
            let h = noise(t.seed, key);
            if !self.ready || t.day.is_multiple_of(7) {
                q.update_mobility(t, s, self.ready);
            }
            // L107774/888: use the last reported weekly share until
            // migration is recounted, even if a social survey runs first.
            let new = fix(sat(q.newcomers / q.start.max(1.)), 1e4);
            let hi = sat(1. - q.low - q.middle);
            let income = 0.64 * q.low + 1.03 * q.middle + 1.68 * hi;
            let own =
                (0.37 + 0.15 * q.middle + 0.22 * hi - 0.14 * new - 0.12 * (q.cost - 1.).max(0.))
                    .clamp(0.16, 0.82);
            let financed = own * (0.71 - 0.28 * hi);
            let fixed = financed * (0.70 + 0.08 * q.middle);
            let value = n * (760. + 1350. * income) * (0.88 + 0.20 * q.cost);
            let debt = value * (0.43 * fixed + 0.57 * (financed - fixed)) * (0.86 + 0.20 * h);
            let consumer = n * (28. + 56. * q.low + 22. * q.middle) * (0.08 + h * 0.08);
            let liquid = n * q.liquid * (0.78 + 0.35 * income);
            if self.ready && t.day > q.last_day {
                q.liquid = (q.liquid + 0.045 * (liquid / n - q.liquid)).clamp(35., 620.);
                q.history = (q.history + (0.004 - 0.006 * new) * f64::from(t.day - q.last_day))
                    .clamp(0.10, 0.98);
                q.last_day = t.day;
            }
            let trust = if q.mobility_ready { q.trust } else { 0.5 };
            let thin = (new * (1. - q.history) * (0.90 - 0.45 * trust)).min(0.55);
            let access =
                (0.28 + 0.28 * bank_access + 0.20 * q.history - thin - 0.24 * q.low * 0.38)
                    .clamp(0.05, 0.98);
            let service = (debt * (0.027 + h * 0.018 + benchmark + 0.017) / financed.max(0.01)
                + debt / 620.
                + consumer * 0.018)
                / 365.;
            let pay = sat(service / (n * (3.6 + 4.8 * income) * employment).max(1.));
            losses +=
                (debt + consumer) * ((pay - 0.24) * 1.6 + (1. - access) * 0.10).clamp(0., 0.55);
            e.mortgage += debt;
            e.consumer += consumer;
            e.deposits += liquid;
            assets += value + liquid;
            people += n;
            credit += n * access;
            burden += n * pay;
            buyers += n * sat(access * 0.60 * (1. - q.cost * 0.12));
        }
        e.household_default = losses / (e.mortgage + e.consumer).max(1.);
        self.credit = fix(credit / people.max(1.), 1e4);
        self.burden = fix(burden / people.max(1.), 1e4);
        self.buyers = fix(buyers / people.max(1.), 1e4);
        self.pressure = fix(
            // The pinned city's housing snapshot has no nested city
            // demandPressure field. T510 falls back to zero for that term.
            sat(0.35 * e.mortgage / assets.max(1.) + (benchmark - 0.04) * 0.9),
            1e4,
        );
        self.risk = fix(banks::systemic_risk(e), 1e4);
        #[cfg(test)]
        if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
            println!(
                "CREDIT,{},{},{},{},{},{},{}",
                t.seed, t.day, self.credit, self.risk, self.burden, self.pressure, self.buyers
            );
        }
        self.ready = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_credit_and_spending_are_separate_closes() {
        for (seed, key, credit) in [(777, 40003, 0.3417), (22, 50003, 0.3482)] {
            let h = noise(seed, key);
            let access = 0.28 + 0.12 * 0.28 + (0.36 + 0.28 * h) * 0.20 - 0.72 * 0.24 * 0.38;
            assert_eq!(fix(access, 1e4), credit);
        }
        let mut h = Households::default();
        assert_eq!(h.spending(), 1.);
        h.credit = 0.3482;
        h.risk = 0.2174;
        h.burden = 0.0418;
        h.ready = true;
        assert!((h.spending() - 0.987551).abs() < 1e-9);
    }
}
