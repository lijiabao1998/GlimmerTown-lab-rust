//! Firm-level balance sheets (T510), updated after labor allocation.
//! A saved close is the only input to tomorrow's hiring decision.
use super::*;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(super) struct Firms {
    rows: BTreeMap<usize, Account>,
    last_day: u32,
    trade_day: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Account {
    kind: Kind,
    cash: f64,
    debt: f64,
    history: f64,
    arrears: f64,
    defaulted: bool,
    credit: f64,
    risk: f64,
    gap: f64,
    innovation: Option<Innovation>,
    supplier: Option<usize>,
    relationship: f64,
    trade_factor: f64,
}

// L107872: the web implementation uses Number for the initial sum and
// signed 32-bit seed, then Math.imul for the avalanche step.
fn financial_hash(root: usize, k: u32, salt: u32, seed: u32) -> f64 {
    let n = root as f64 * 374761393.
        + f64::from(k) * 668265263.
        + f64::from(salt) * 2246822519.
        + f64::from(seed as i32) * 3266489917.;
    let x = n.rem_euclid(4294967296.) as u32;
    let x = (x ^ (x >> 13)).wrapping_mul(1274126177);
    f64::from(x ^ (x >> 16)) / f64::from(u32::MAX)
}
// L87060 and L107515: innovation is spatial, independent of the finance seed.
fn local_hash(root: usize, n: usize, salt: u32) -> f64 {
    let x = (root % n) as u32;
    let y = (root / n) as u32;
    let a = (x ^ 0x9e3779b1)
        .wrapping_mul(374761393)
        .wrapping_add((y ^ salt).wrapping_mul(668265263));
    let b = (a ^ (a >> 13)).wrapping_mul(1274126177);
    f64::from(b ^ (b >> 16)) / f64::from(u32::MAX)
}
fn sector(k: Kind) -> u32 {
    if k == Factory { 3 } else { 2 }
}
fn lerp_value(x: f64, target: f64, fraction: f64) -> f64 {
    x + (target - x) * fraction
}
fn four(x: f64) -> f64 {
    fix(x, 1e4)
}

impl Account {
    fn new(t: &Town, i: usize, jobs: f64) -> Self {
        let kind = t.cells[i].kind;
        let hash = |salt| financial_hash(i, sector(kind), salt, t.seed);
        let a = hash(51011);
        let b = hash(51012);
        Self {
            kind,
            cash: jobs * (10. + 18. * a),
            debt: jobs * (24. + 42. * b),
            history: 0.34 + 0.42 * a,
            arrears: 0.,
            defaulted: false,
            credit: 0.5,
            risk: 0.,
            gap: 0.,
            innovation: None,
            supplier: None,
            relationship: 0.,
            trade_factor: 1.,
        }
    }
    fn valid(&self) -> bool {
        matches!(self.kind, Factory | Shop | Office)
            && [self.cash, self.debt, self.arrears]
                .into_iter()
                .all(|v| (0.0..=1e14).contains(&v))
            && [
                self.history,
                self.credit,
                self.risk,
                self.gap,
                self.relationship,
            ]
            .into_iter()
            .all(|v| (0.0..=1.).contains(&v))
            && self.supplier.is_none_or(|n| n < 6)
            && (0.90..=1.08).contains(&self.trade_factor)
            && self.innovation.as_ref().is_none_or(Innovation::valid)
    }
    fn financial_multiplier(&self) -> f64 {
        (1. - self.gap * 0.075 - self.risk * 0.055 + (self.credit - 0.5) * 0.035).clamp(0.90, 1.045)
    }
    // T510 L107889. The credit gap is measured before drawing working
    // capital. Interest coverage uses the pre-draw debt and today's receipts.
    fn settle(&mut self, jobs: f64, workers: f64, util: f64, benchmark: f64, risk: f64, days: f64) {
        let (management, finance, productivity) =
            self.innovation.as_ref().map_or((0.45, 0.4, 1.), |v| {
                (four(v.management), v.report_finance, four(v.productivity))
            });
        let sales = workers * (5.2 + sat(productivity / 1.18) * 2.6) * (0.55 + 0.45 * util);
        let margin = sales - workers * 3.5;
        let need = jobs * if self.kind == Factory { 24. } else { 16. };
        let access =
            (0.23 + management * 0.18 + finance * 0.17 + self.history * 0.18 + util * 0.13)
                .clamp(0.04, 0.98);
        let spread = 0.025 + (1. - access) * 0.075 + if self.defaulted { 0.06 } else { 0. };
        let interest = self.debt * (benchmark + spread).clamp(0.015, 0.28) / 365.;
        let earnings = margin - interest;
        let coverage = if interest > 0. {
            (margin / interest).clamp(0., 8.)
        } else {
            8.
        };
        let supply = access * (1. - risk * 0.30);
        let shortfall = sat((need - self.cash) / need);
        self.credit = four(access);
        self.gap = four(sat(shortfall - supply * 0.70));
        if days > 0. {
            self.cash = (self.cash + earnings * days * 0.15).max(0.);
            if self.cash < need * 0.35 && access > 0.40 && !self.defaulted {
                let draw = (need * 0.12)
                    .min(need * 0.55 - self.cash)
                    .min(need * access * 0.10);
                self.debt += draw;
                self.cash += draw;
            } else if self.cash > need * 0.72 && self.debt > 0. {
                let repay = self
                    .debt
                    .min(self.cash - need * 0.58)
                    .min(self.debt * 0.018 * days);
                self.debt -= repay;
                self.cash -= repay;
            }
            let overdue = if earnings < 0. {
                (need * 0.08).min(-earnings * 0.10 * days)
            } else {
                -self.arrears * 0.025 * days
            };
            self.arrears = (self.arrears + overdue).max(0.);
            if self.arrears > need * 0.24 || (coverage < 0.35 && self.debt > need * 0.9) {
                self.defaulted = true;
            } else if self.arrears < need * 0.08 && coverage > 1.2 {
                self.defaulted = false;
            }
            self.history = (self.history + if self.defaulted { -0.015 } else { 0.003 } * days)
                .clamp(0.08, 0.98);
        }
        self.risk = four(sat((1. - access) * 0.18
            + (1. - coverage).max(0.) * 0.25
            + self.arrears / need * 0.55));
        // L107928. Credit feedback affects the next innovation review.
        if let Some(inn) = self.innovation.as_mut() {
            let target = self.credit * 0.58 + (1. - self.gap) * 0.27 + (1. - self.risk) * 0.15;
            inn.finance = lerp_value(inn.finance, target, 0.22);
        }
    }
}

// T507 L107520–31. Use the explicit missing-district fallback from
// L107536 until T505/506 district stocks are available. No research,
// AI, policy programs, or external shocks are assumed.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Innovation {
    management: f64,
    digital: f64,
    absorptive: f64,
    trust: f64,
    finance: f64,
    report_finance: f64,
    idea: f64,
    translated: f64,
    adoption: f64,
    process: f64,
    productivity: f64,
    fit: f64,
    last: u32,
}
impl Innovation {
    fn new(i: usize, n: usize, k: u32, day: u32) -> Self {
        let hash = |s: u32| local_hash(i, n, s + k * 997);
        let management = 0.42 + hash(50701) * 0.24 + if k == 2 { 0.05 } else { 0. };
        let digital = 0.32 + hash(50702) * 0.25;
        let finance = 0.35 + hash(50706) * 0.30 + if k == 2 { 0.07 } else { 0. };
        Self {
            management,
            digital,
            finance,
            report_finance: four(finance),
            absorptive: 0.30 + hash(50703) * 0.23,
            trust: 0.34 + 0.35 * 0.36 + hash(50705) * 0.18,
            idea: 0.08,
            translated: 0.04,
            adoption: 0.12 + digital * 0.18,
            process: 0.22 + management * 0.18,
            productivity: 1.,
            fit: 0.35,
            last: day,
        }
    }
    fn valid(&self) -> bool {
        (0.84..=1.18).contains(&self.productivity)
            && [
                self.management,
                self.digital,
                self.absorptive,
                self.trust,
                self.finance,
                self.report_finance,
                self.idea,
                self.translated,
                self.adoption,
                self.process,
                self.fit,
            ]
            .into_iter()
            .all(|x| (0.0..=1.).contains(&x))
    }
    fn factor(&self) -> f64 {
        (1. + (self.productivity - 1.) * 0.42
            + (self.adoption - 0.30) * 0.025
            + (self.fit - 0.40) * 0.02)
            .clamp(0.94, 1.10)
    }
    fn review(&mut self, day: u32, util: f64, industrial: bool, market: f64, logistics: f64) {
        let days = f64::from(day.saturating_sub(self.last).max(1));
        self.last = day;
        let (idea, translate, diffuse, process) = if industrial {
            if self.management > 0.58 {
                (0.86, 1.12, 1.08, 0.12)
            } else {
                (0.78, 1.18, 1.13, 0.)
            }
        } else if self.digital > 0.58 {
            (0.72, 1.14, 1.04, 0.10)
        } else {
            (0.62, 1.06, 1.22, 0.)
        };
        let m = self.management;
        self.management = lerp_value(m, 0.35 + 0.55 * 0.18 + 0.35 * 0.12 + util * 0.10, 0.10);
        self.digital = lerp_value(
            self.digital,
            0.30 + 0.25 * 0.16 + if industrial { 0.03 } else { 0.08 },
            0.11,
        );
        self.absorptive = lerp_value(
            self.absorptive,
            0.27 + 0.25 * 0.18 + 0.25 * 0.08 + m * 0.10,
            0.10,
        );
        self.trust = lerp_value(self.trust, 0.30 + 0.35 * 0.34 + m * 0.16, 0.08);
        self.finance = lerp_value(self.finance, 0.30 + market * 0.14 + logistics * 0.10, 0.09);
        self.report_finance = four(self.finance);
        let talent = 0.25 * 0.36 + 0.55 * 0.25 + 0.6 * 0.14 + 0.18 * 0.25;
        let frontier = 0.20 / 12.;
        let research = if industrial { 0.22 } else { 0.16 };
        let effort = research * 0.36 + talent * 0.18 + frontier * 0.10;
        let novelty = self.trust * 0.25 + self.management * 0.18 + talent * 0.19 + frontier * 0.20;
        let flow = (effort * novelty * idea * (0.55 + 0.45 * (1. - self.idea))).min(0.18);
        self.idea = sat(self.idea * (1. - 0.008 * days / 7.) + flow);
        let complement = self
            .management
            .min(self.digital)
            .min(self.absorptive)
            .min(self.finance)
            * 0.52
            + (self.management + self.digital + self.absorptive + self.finance) * 0.07
            + 0.55 * 0.10
            + logistics * 0.05
            + market * 0.05;
        let ability = self.management * 0.2
            + self.finance * 0.18
            + self.absorptive * 0.18
            + complement * 0.18
            + market * 0.10;
        self.translated = lerp_value(
            self.translated,
            (self.idea * ability * translate).min(self.idea),
            0.14,
        )
        .min(self.idea);
        let spread = self.absorptive * 0.22
            + self.digital * 0.18
            + self.management * 0.16
            + logistics * 0.08
            + market * 0.08;
        self.adoption = lerp_value(
            self.adoption,
            (self.translated * spread * diffuse).min(self.translated),
            0.13,
        )
        .min(self.translated);
        self.process = lerp_value(
            self.process,
            self.management * 0.32 + self.adoption * 0.25 + util * 0.12 + process,
            0.10,
        );
        self.fit = sat(complement * 0.58 + 0.25 * 0.12);
        let target = 0.89
            + self.adoption * 0.15
            + self.process * 0.07
            + self.management * 0.06
            + self.fit * 0.05;
        self.productivity = lerp_value(self.productivity, target.clamp(0.86, 1.18), 0.12);
    }
}

// T508 L107639–49, L107657–60. Ordinary supplier knowledge only.
// The account API has no current commodity-level shock or export exposure.
fn review_trade(a: &mut Account, t: &Town, i: usize, day: u32) {
    let m = &t.market;
    let k = sector(a.kind);
    let hash = |s: u32| local_hash(i, t.n, 508000 + k * 977 + s * 37);
    let load = if m.trade_capacity > 0 {
        1. - f64::from(m.remaining) / f64::from(m.trade_capacity)
    } else {
        0.
    };
    let readiness = 0.48 + (m.ports * 0.055).min(0.27) + m.logistics * 0.14;
    let delays = [0.14, 0.14, 0.18, 0.13, 0.04, 0.10]
        .map(|d| (d + (load - 0.72).max(0.) * 0.45 + (1. - readiness) * 0.18).clamp(0., 0.95));
    let reliability = [0.84, 0.77, 0.70, 0.73, 0.86, 0.81];
    let supplier = *a.supplier.get_or_insert_with(|| {
        a.relationship = 0.28 + hash(4) * 0.42;
        let affinity = if k == 3 {
            [23., 39., 11., 2., 6., 19.]
        } else {
            [12., 42., 4., 3., 18., 21.]
        };
        let mut weights = [0.; 6];
        for j in 0..6 {
            let phase = [7., 31., 61., 97., 127., 163.][j];
            let wave = 0.5 + 0.5 * ((f64::from(day) + phase) * 0.043).sin();
            let available = four(reliability[j] * (0.94 + wave * 0.08) * (1. - delays[j] * 0.28));
            let price = four([1.18, 0.80, 0.91, 0.87, 1.03, 1.10][j] * (1. + delays[j] * 0.20));
            weights[j] = affinity[j] * available / price;
        }
        let mut threshold = hash(1) * weights.iter().sum::<f64>();
        weights
            .iter()
            .position(|w| {
                threshold -= w;
                threshold <= 0.
            })
            .unwrap_or(4)
    });
    let productivity = [
        0.98 * 0.96,
        0.60 * 0.78,
        0.28 * 0.72,
        0.30 * 0.76,
        0.48 * 0.83,
        0.74 * 0.91,
    ][supplier];
    let knowledge = four(productivity * (1. - delays[supplier] * 0.08))
        * (0.35 + 0.65 * a.innovation.as_ref().map_or(0.4, |v| four(v.absorptive)))
        * (0.45 + 0.55 * a.relationship);
    a.trade_factor = (1. + knowledge * 0.026 - m.partners.delay * 0.035).clamp(0.90, 1.08);
    a.relationship = lerp_value(a.relationship, 0.40 + reliability[supplier] * 0.35, 0.08);
}

impl Firms {
    pub(super) fn valid(&self) -> bool {
        self.trade_day <= self.last_day
            && self.rows.iter().all(|(&i, row)| {
                i < 1_000_000
                    && row.valid()
                    && row
                        .innovation
                        .as_ref()
                        .is_none_or(|v| v.last <= self.last_day)
            })
    }
    pub(super) fn multiplier(&self, i: usize, kind: Kind, base: f64) -> f64 {
        // L76469, L107550, L107676, L107933. Round between wrappers.
        let raw = four(sat(base));
        let Some(a) = self.rows.get(&i).filter(|a| a.kind == kind) else {
            return raw;
        };
        let innovation = a.innovation.as_ref().map_or(1., Innovation::factor);
        let adjusted = four(sat(raw * (innovation * a.trade_factor).clamp(0.88, 1.15)));
        four(sat(adjusted * a.financial_multiplier()))
    }
    fn totals(&self) -> (f64, f64, f64) {
        let mut debt = 0.;
        let mut cash = 0.;
        let mut losses = 0.;
        for a in self.rows.values() {
            let owed = fix(a.debt, 100.);
            debt += owed;
            losses += owed * a.risk;
            cash += fix(a.cash, 100.);
        }
        (debt, if debt > 0. { losses / debt } else { 0. }, cash)
    }
    pub(super) fn close(
        &mut self,
        t: &Town,
        accounts: &[(usize, i32, f64, f64)],
        systemic_risk: f64,
    ) -> (f64, f64, f64) {
        let day = t.day.saturating_add(1);
        if day <= self.last_day {
            return self.totals();
        }
        let benchmark = 0.035 + [0., 0.006, 0.019, -0.002, -0.011, 0.002][t.market.cycle as usize];
        let trade = self.trade_day == 0 || day.saturating_sub(self.trade_day) >= 7;
        let review = trade || day.is_multiple_of(7);
        let mut next = BTreeMap::new();
        for &(i, n, employed, util) in accounts {
            let Some(cell) = t.cells.get(i) else {
                continue;
            };
            let k = cell.kind;
            if n <= 0
                || !matches!(k, Factory | Shop | Office)
                || !employed.is_finite()
                || !util.is_finite()
            {
                continue;
            }
            let jobs = f64::from(n);
            let old = self.rows.remove(&i).filter(|a| a.kind == k);
            let days = if self.last_day == 0 {
                0.
            } else if old.is_some() {
                f64::from(day - self.last_day)
            } else {
                1.
            };
            let mut a = old.unwrap_or_else(|| Account::new(t, i, jobs));
            if review {
                let m = &t.market;
                let industrial = k == Factory;
                let (logistics, market) = if industrial {
                    (
                        0.48 + 0.52 * m.logistics,
                        (0.46 + 0.54 * m.multiplier - (m.goods_ratio - 0.82).max(0.) * 0.30)
                            .clamp(0.36, 1.),
                    )
                } else {
                    let retail = if m.retail > 0. { m.retail } else { 0.72 };
                    (
                        0.54 + 0.46 * m.logistics,
                        (0.36 + 0.36 * m.purchase + 0.28 * (retail / 0.82).min(1.2))
                            .clamp(0.42, 1.),
                    )
                };
                let market = sample(sat(sample(market) * a.financial_multiplier()));
                let inn = a
                    .innovation
                    .get_or_insert_with(|| Innovation::new(i, t.n, sector(k), day));
                inn.review(day, sat(util), industrial, market, sample(sat(logistics)));
            }
            if trade {
                review_trade(&mut a, t, i, day);
            }
            a.settle(
                jobs,
                employed.clamp(0., jobs),
                sat(util),
                benchmark,
                sat(systemic_risk),
                days,
            );
            next.insert(i, a);
        }
        self.rows = next;
        self.last_day = day;
        if trade {
            self.trade_day = day;
        }
        self.totals()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t510_credit_is_assessed_before_the_first_missed_interest_payment() {
        let mut t = Town::blank();
        t.seed = 777;
        // T793 measured row: a level-one industrial account with no payroll.
        t.n = 72;
        t.cells = vec![Cell::flat(Grass); 72 * 72];
        t.cells[2854] = Cell {
            kind: Factory,
            level: 1,
        };
        let mut a = Account::new(&t, 2854, 7.);
        let seed = financial_hash(2854, 3, 51011, t.seed);
        assert!((seed - 0.03540840675947).abs() < 1e-10);
        a.settle(7., 0., 0., 0.035, 0.2118, 1.);
        assert_eq!((a.credit, a.gap, a.risk), (0.4429, 0.2665, 0.3503));
        assert!(a.defaulted && a.arrears > 0.);
        assert!((a.financial_multiplier() - 0.9587475).abs() < 1e-8);
        a.settle(7., 4., 4. / 7., 0.035, 0.2137, 1.);
        assert!(!a.defaulted);
    }
    #[test]
    fn t510_reloads_keep_credit_and_replacing_a_business_resets_its_history() {
        let mut t = Town::blank();
        t.cells[12] = Cell {
            kind: Factory,
            level: 1,
        };
        t.cells[56] = Cell {
            kind: Shop,
            level: 1,
        };
        let rows = [(12, 7, 0., 0.), (56, 5, 4., 0.8)];
        let mut a = Firms::default();
        let result = a.close(&t, &rows, 0.2);
        assert!(result.0 > 0. && result.1 > 0. && result.2 > 0.);
        assert_eq!(a.close(&t, &rows, 0.2), result);
        let mut b: Firms = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
        assert!(b.valid());
        t.day += 1;
        assert_eq!(a.close(&t, &rows, 0.2), b.close(&t, &rows, 0.2));
        assert!(a.multiplier(12, Factory, 0.8) < 0.8);
        assert_eq!(a.multiplier(12, Shop, 0.8), 0.8);
        b.rows.get_mut(&12).unwrap().risk = f64::NAN;
        assert!(!b.valid());
        t.day += 1;
        assert_eq!(a.close(&t, &[], 0.2), (0., 0., 0.));
        assert_eq!(a.multiplier(12, Factory, 0.8), 0.8);
    }
}
