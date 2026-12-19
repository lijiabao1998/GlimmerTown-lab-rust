//! Native daily market. Reference line numbers refer to the playable Lab
//! index.html (e4129584); currency is settled once in Town::tick.
use super::*;
#[path = "banks.rs"]
mod banks;
#[path = "firm.rs"]
mod firm;
#[path = "growth.rs"]
mod growth;
#[path = "households.rs"]
mod households;

// Morning observations are consumed after the district capability survey.
pub(in crate::sim) type PayRow = (usize, i32, f64, f64);
pub(in crate::sim) type Payroll = Vec<PayRow>;
pub(in crate::sim) const FOOD: usize = 0;
pub(in crate::sim) const GOODS: usize = 1;
pub(in crate::sim) const FUEL: usize = 2;
pub(in crate::sim) const STEEL: usize = 3;
pub(in crate::sim) const GAS: usize = 4;
pub(in crate::sim) const RAW: usize = 5;
const BUY: [f64; 6] = [1.35, 2.8, 2.55, 3.20, 1.45, 1.75];
const SELL: [f64; 6] = [1.05, 2.35, 2., 2.55, 1.10, 1.20];

fn fix(x: f64, scale: f64) -> f64 {
    (x * scale).round() / scale
}
// L76480. Number.toFixed rounds the binary input, not the already
// rounded product with 100. At a halfway product retain its residual.
fn payroll(x: f64) -> f64 {
    banks::fixed(x, 100.)
}
fn labor_rate(headcount: f64, workers: i32) -> f64 {
    banks::fixed(headcount / f64::from(workers.max(1)), 1e4)
}
pub(super) fn resident_pay(purchase: f64, band: usize) -> f64 {
    banks::fixed(purchase * [1.18, 1., 0.88][band], 1000.)
}
fn sample(x: f64) -> f64 {
    fix(x, 1000.)
}
fn rate(a: f64, b: f64) -> f64 {
    if b > 0. { (a / b).clamp(0., 1.) } else { 1. }
}
fn sat(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn signal(x: f64) -> f64 {
    x.clamp(-1., 1.)
}
pub(super) fn bar(x: f64) -> i32 {
    (50. + 50. * signal(x)).round() as i32
}

// L75072–76 cold start, L75187–94 and L75207 world prices.
fn first_price(day: u32, s: usize) -> f64 {
    let d = day as f64;
    ((1. + 0.20 * (d * 0.61).sin() + 0.10 * (d * 0.173 + 2.3).sin())
        * [1., 0.95, 0.85, 1.22][s]
        * if day % 53 < 4 { 1.35 } else { 1. })
    .clamp(0.6, 1.8)
}
fn prices(day: u32, s: usize) -> [f64; 6] {
    let d = day as f64;
    std::array::from_fn(|k| {
        let phase = [0.4, 1.2, 2.1, 2.9, 3.7, 4.4][k];
        let season = match k {
            FOOD => [1., 0.96, 0.90, 1.12][s],
            FUEL | GAS => [0.98, 1.08, 1., 1.12][s],
            STEEL | RAW => [1., 1.03, 1.05, 0.98][s],
            _ => 1.,
        };
        sample(
            ((1. + 0.075 * (d * 0.071 + phase).sin() + 0.045 * (d * 0.019 + phase * 1.7).sin())
                * season)
                .clamp(0.82, 1.22),
        )
    })
}

// T508 L107605–17, 107644–54, 107664, 107674. At the close, route
// today's actual shipments. Tomorrow's buyers see those partners' quotes.
// This models ordinary trade without special GPN programs or external shocks.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Partners {
    #[serde(default)]
    hidden: f64,
    #[serde(default)]
    knowledge: f64,
    #[serde(default = "normal_delivery")]
    delivery: f64,
    price: [f64; 6],
    available: [f64; 6],
    demand: [f64; 6],
    delay: f64,
}
fn normal_delivery() -> f64 {
    1.
}
impl Default for Partners {
    fn default() -> Self {
        Self {
            hidden: 0.,
            delivery: 1.,
            knowledge: 0.,
            price: [1.; 6],
            available: [1.; 6],
            demand: [1.; 6],
            delay: 0.10 + (1. - (0.48 + 0.72 * 0.14)) * 0.18,
        }
    }
}
impl Partners {
    fn valid(&self) -> bool {
        (0.0..=1.).contains(&self.hidden)
            && (0.0..=1.).contains(&self.knowledge)
            && (0.0..=1.).contains(&self.delivery)
            && self.price.iter().all(|p| (0.68..=1.55).contains(p))
            && self.available.iter().all(|p| (0.0..=1.08).contains(p))
            && self.demand.iter().all(|p| (0.0..=1.12).contains(p))
            && (0.0..=0.95).contains(&self.delay)
    }
    fn quote(&self, day: u32, season: usize) -> [f64; 6] {
        let base = prices(day, season);
        std::array::from_fn(|k| {
            sample((base[k] * self.price[k].clamp(0.72, 1.45)).clamp(0.58, 1.75))
        })
    }
    fn buy(&self, pool: &mut Quota, k: usize, requested: f64) -> i32 {
        let n = requested.floor().max(0.);
        let f = self.available[k];
        let q = if f >= 0.999 {
            n
        } else if f < 0.18 {
            0.
        } else {
            (n * f + 1e-9).floor().max(1.).min(n)
        };
        pool.take(q)
    }
    fn sell(&self, pool: &mut Quota, k: usize, requested: f64) -> i32 {
        let n = requested.floor().max(0.);
        pool.take((n * self.demand[k].clamp(0.12, 1.10) + 1e-9).min(n))
    }
    // Largest remainders, then lexical partner ID, as in L107648.
    fn allocate(total: i32, weights: [f64; 6]) -> [i32; 6] {
        let sum = weights.iter().sum::<f64>();
        let raw = weights.map(|v| f64::from(total) * v / sum);
        let mut shares = raw.map(|v| v.floor() as i32);
        let mut order = [1, 3, 0, 5, 4, 2];
        order.sort_by(|&a, &b| raw[b].fract().total_cmp(&raw[a].fract()));
        for &j in order
            .iter()
            .take((total - shares.iter().sum::<i32>()) as usize)
        {
            shares[j] += 1;
        }
        shares
    }
    fn close(day: u32, r: &MarketReport, ports: f64, rail: f64) -> Self {
        // Columns: frontier, factory, resource, foodbelt, market, hub.
        const BUYERS: [[f64; 6]; 6] = [
            [4., 5., 7., 58., 13., 13.],
            [12., 42., 4., 3., 18., 21.],
            [3., 6., 62., 5., 7., 17.],
            [6., 39., 38., 1., 3., 13.],
            [3., 5., 64., 3., 7., 18.],
            [23., 39., 11., 2., 6., 19.],
        ];
        const MARKETS: [[f64; 6]; 6] = [
            [8., 9., 5., 8., 46., 24.],
            [16., 16., 6., 6., 36., 20.],
            [5., 27., 8., 10., 27., 23.],
            [11., 29., 8., 3., 27., 22.],
            [5., 28., 6., 10., 28., 23.],
            [20., 22., 7., 4., 28., 19.],
        ];
        let port =
            (0.48 + (ports * 0.055).min(0.27) + (rail * 0.018).min(0.10) + r.logistics * 0.14)
                .clamp(0., 1.15);
        let load = if r.capacity > 0 {
            1. - f64::from(r.remaining) / f64::from(r.capacity)
        } else {
            0.
        };
        let mut skills = [0.98, 0.60, 0.28, 0.30, 0.48, 0.74];
        let mut delay = [0.14, 0.14, 0.18, 0.13, 0.04, 0.10];
        let mut prices = [1.18, 0.80, 0.91, 0.87, 1.03, 1.10];
        let mut availability = [0.84, 0.77, 0.70, 0.73, 0.86, 0.81];
        let mut demand = [0.96, 0.78, 0.72, 0.76, 0.83, 0.91];
        for (j, phase) in [7., 31., 61., 97., 127., 163.].into_iter().enumerate() {
            let wave = 0.5 + 0.5 * ((f64::from(day) + phase) * 0.043).sin();
            let d = (delay[j] + (load - 0.72).max(0.) * 0.45 + (1. - port) * 0.18).clamp(0., 0.95);
            skills[j] = banks::fixed(skills[j] * demand[j] * (1. - 0.08 * d), 1e4);
            delay[j] = fix(d, 1e4);
            prices[j] = fix(prices[j] * (1. + 0.20 * d), 1e4);
            availability[j] = fix(
                availability[j] * (0.94 + wave * 0.08) * (1. - d * 0.28),
                1e4,
            );
            demand[j] = fix(0.76 + demand[j] * 0.16 + (0.5 - wave) * 0.08, 1e4);
        }
        // T508, L107618/650/664. Eastbound suppliers share a route.
        // Weight second-tier exposure by the actual imported quantities.
        let [f, m, resource, _, _, h] = std::array::from_fn(|j| {
            fix(
                [0.28, 0.43, 0.58, 0.49, 0.24, 0.36][j] + delay[j] * 0.12,
                1e4,
            )
        });
        let upstream = [
            0.20 * m + 0.08 * resource + 0.30 * h,
            0.22 * f + 0.32 * resource + 0.22 * h,
            0.18 * h,
            0.18 * resource + 0.20 * h,
            0.22 * m + 0.25 * h,
            0.18 * f + 0.20 * m + 0.15 * resource,
        ];
        let mut result = Self::default();
        let (mut wait, mut shipped) = (0., 0.);
        for k in 0..6 {
            for (imports, volume) in [(true, r.imports[k]), (false, r.exports[k])] {
                if volume <= 0 {
                    continue;
                }
                let weights = std::array::from_fn(|j| {
                    if imports {
                        BUYERS[k][j] * availability[j] / prices[j]
                    } else {
                        MARKETS[k][j] * demand[j]
                    }
                });
                let shares = Self::allocate(volume, weights);
                let average = |values: [f64; 6]| {
                    fix(
                        shares
                            .iter()
                            .zip(values)
                            .map(|(&n, v)| f64::from(n) / f64::from(volume) * v)
                            .sum(),
                        1e4,
                    )
                };
                if imports {
                    let dominant = *shares.iter().max().unwrap();
                    let busiest = dominant.max(shares[0] + shares[1]);
                    let tier = shares
                        .into_iter()
                        .zip(upstream)
                        .map(|(n, x)| f64::from(n) * x)
                        .sum::<f64>();
                    // L107650–64. Each commodity reports a rounded upstream
                    // concentration before the volume-weighted portfolio pass.
                    let hidden =
                        f64::from(dominant) * 0.30 + tier * 0.38 + f64::from(busiest) * 0.32;
                    result.hidden +=
                        banks::fixed(hidden / f64::from(volume), 1e4) * f64::from(volume);
                    result.price[k] = average(prices);
                    result.available[k] = average(availability);
                } else {
                    result.demand[k] = average(demand);
                }
                result.knowledge += shares
                    .iter()
                    .zip(skills)
                    .map(|(&n, k)| f64::from(n) * k)
                    .sum::<f64>();
                wait += shares
                    .iter()
                    .zip(delay)
                    .map(|(&n, d)| f64::from(n) * d)
                    .sum::<f64>();
                shipped += f64::from(volume);
            }
        }
        result.hidden = banks::fixed(
            result.hidden / f64::from(r.imports.iter().sum::<i32>().max(1)),
            1e4,
        );
        // L107664. The knowledge index includes both flows. Delivery
        // covers imports alone but uses the unrounded delay of all routes.
        if shipped > 0. {
            result.knowledge = banks::fixed(result.knowledge / shipped, 1e4);
            let imports = r.imports.iter().sum::<i32>();
            if imports > 0 {
                let availability = r
                    .imports
                    .iter()
                    .zip(result.available)
                    .map(|(&n, a)| f64::from(n) * a)
                    .sum::<f64>()
                    / f64::from(imports);
                result.delivery =
                    banks::fixed(sat(availability * (1. - 0.38 * wait / shipped)), 1e4);
            }
        }
        result.delay = if shipped > 0. {
            fix(wait / shipped, 1e4)
        } else {
            0.
        };
        result
    }
}

#[derive(Clone, Debug, Default)]
pub struct MarketReport {
    // Transient survey input. Morning land values survive same-day crime,
    // fire and demolition. Accessibility comes from the day's T491 pass.
    pub(super) land_snapshot: BTreeMap<usize, f64>,
    pub(crate) night_safety: Option<f64>,
    pub(crate) night_activity: Option<f64>,
    pub(super) access_snapshot: BTreeMap<usize, [u8; 5]>,
    pub(super) parking_snapshot: BTreeMap<usize, u8>,
    pub(super) place_snapshot: BTreeMap<usize, [f64; 2]>,
    pub public_staff_fill: Option<f64>,
    /// Share of its seats and beds that each public building had staff for
    /// last night. The morning's trips go by it (L103398).
    pub(crate) civic_places: BTreeMap<usize, f64>,
    pub indicators: Option<[f64; 4]>,
    pub active_positions: BTreeMap<usize, f64>,
    /// Posts open today in each public building (T495).
    pub public_posts: BTreeMap<usize, f64>,
    pub residents: BTreeMap<usize, i32>,
    pub rating: Option<u8>,
    pub transport_balance: f64,
    pub taxes: [f64; 3],
    pub workers: i32,
    pub employed: f64,
    pub vacancies: f64,
    pub employment: f64,
    pub wage: f64,
    pub imports: [i32; 6],
    pub exports: [i32; 6],
    pub local: [f64; 6],
    pub supply: [f64; 6],
    pub import_cost: i32,
    pub export_gold: i32,
    pub capacity: i32,
    pub remaining: i32,
    pub retail_capacity: f64,
    pub purchasing: f64,
    pub utilization: f64,
    pub goods_made: i32,
    pub goods_need: i32,
    pub goods_cap: i32,
    pub living: f64,
    pub logistics: f64,
    pub cycle: u8,
    pub goods_stock: f64,
    pub pressure: f64,
    pub occupancy: f64,
    pub affordability: f64,
    pub housing_signal: f64,
    pub(super) industry_jobs: i32,
    pub(super) commerce_jobs: i32,
    /// The closing figures behind the mayor's list of problems.
    pub(in crate::sim) desk: Figures,
}

/// Quantities that the city report only shows as ratios.
#[derive(Clone, Debug, Default)]
pub(in crate::sim) struct Figures {
    /// Food grown today, without earlier orders.
    pub harvest: i32,
    /// Demand and local output of each commodity.
    pub wanted: [f64; 6],
    pub made: [f64; 6],
    /// Homes that people with low incomes still need (T488).
    pub social_need: f64,
    /// Firms, the posts they could offer and the staff they have (T489).
    pub firms: usize,
    pub posts: i32,
    pub staff: f64,
    pub use_rate: f64,
    /// The weakest firm waits for streets, power, water or freight.
    pub works_first: bool,
    /// Pulse of the economy and strain on households (T490).
    pub pulse: f64,
    pub strain: f64,
}

/// The firm furthest below its capacity: utilization, idle posts, root and
/// whether a public work holds it back.
type Weakest = Option<(f64, f64, usize, bool)>;
fn weaker(now: &mut Weakest, next: (f64, f64, usize, bool)) {
    let lower = now.is_none_or(|old| {
        next.0
            .total_cmp(&old.0)
            .then(old.1.total_cmp(&next.1))
            .then(next.2.cmp(&old.2))
            .is_lt()
    });
    if lower {
        *now = Some(next);
    }
}

// Native save additionally retains the causal one-day lag, so loading a
// native city and continuing produces the same results as uninterrupted play.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MarketState {
    pub(super) neighbours: BTreeMap<usize, comfort::Neighbourhood>,
    pub(super) night_mood: f64,
    pub(crate) safety_last_night: Option<f64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    civic_places: BTreeMap<usize, f64>,
    firms: firm::Firms,
    household: households::Households,
    pub milestones: u8,
    pub best_stars: u8,
    pub plots: BTreeMap<usize, (u8, u8)>,
    pub(in crate::sim) housing_demands: [f64; 4],
    // T512. The previous close stores option values in ten-thousandths.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    site_options: BTreeMap<usize, u16>,
    pub(super) affordability: [f64; 4],
    pub(super) remainder: f64,
    pub supplies: f64,
    pub trade_capacity: i32,
    pub remaining: i32,
    pub reserved: i32,
    pub ordered_food: i32,
    partners: Partners,
    extracted: BTreeMap<usize, u16>,
    hiring: BTreeMap<usize, (Kind, i32)>,
    occ: [f64; 4],
    fuel_fraction: f64,
    steel_fraction: f64,
    ships: i32,
    progress: f64,
    pub(in crate::sim) population: i32,
    visitors: i32,
    happiness: f64,
    pub(super) ready: bool,
    pub(super) prices: f64,
    pub(super) purchase: f64,
    retail: f64,
    capacity: f64,
    goods_ratio: f64,
    export_signal: f64,
    multiplier: f64,
    supply: [f64; 6],
    /// Share of the gas demand that yesterday's wells and imports met.
    gas_flow: f64,
    employment: f64,
    logistics: f64,
    goods_flow: f64,
    ports: f64,
    exporting: bool,
    cycle: u8,
    candidate: u8,
    count: u8,
    grace: u8,
    history: Vec<f64>,
    fertilizer: bool,
}
impl Default for MarketState {
    fn default() -> Self {
        Self {
            neighbours: Default::default(),
            night_mood: 0.,
            safety_last_night: None,
            civic_places: BTreeMap::new(),
            firms: Default::default(),
            household: Default::default(),
            milestones: 0,
            best_stars: 0,
            plots: BTreeMap::new(),
            housing_demands: [0.; 4],
            site_options: BTreeMap::new(),
            affordability: [1.; 4],
            remainder: 0.,
            supplies: 0.,
            trade_capacity: 0,
            remaining: 0,
            reserved: 0,
            ordered_food: 0,
            partners: Partners::default(),
            extracted: BTreeMap::new(),
            hiring: BTreeMap::new(),
            occ: [1.; 4],
            fuel_fraction: 0.,
            steel_fraction: 0.,
            ships: 0,
            progress: 0.,
            population: 0,
            visitors: 0,
            happiness: 0.6,
            ready: false,
            prices: 1.,
            purchase: 1.,
            retail: 0.,
            capacity: 0.,
            goods_ratio: 0.,
            export_signal: 0.,
            multiplier: 1.,
            supply: [1.; 6],
            gas_flow: 1.,
            employment: 1.,
            logistics: 1.,
            goods_flow: 0.,
            ports: 0.,
            exporting: false,
            cycle: 0,
            candidate: 0,
            count: 0,
            grace: 21,
            history: Vec::new(),
            fertilizer: false,
        }
    }
}
impl MarketState {
    /// A grant sets the purse to whole dollars.
    pub(in crate::sim) fn drop_cents(&mut self) {
        self.remainder = 0.;
    }
    /// The gas turbines can only burn what arrives (T482).
    pub(in crate::sim) fn gas_supply(&self) -> f64 {
        self.gas_flow
    }
    /// Something is left in the ground below that well or mine.
    pub(in crate::sim) fn deposit_left(&self, i: usize) -> bool {
        self.extracted.get(&i).is_none_or(|&n| n < 240)
    }
    // L74702, L93729–34 and L93747–76. Population pays one step per
    // settlement. Stars pay the new rating, not the difference in ratings.
    pub(super) fn balance(&mut self, t: &Town, s: &Stats, opened: &[usize], accounts: &[PayRow]) {
        let mut report = std::mem::take(&mut self.household);
        report.close(t, self, s, opened, accounts);
        self.household = report;
        self.scan_sites(t, s);
    }
    // T510 uses one rate for households and businesses, from today's
    // closing T490 cycle. Opening prices still come from yesterday.
    fn benchmark(&self) -> f64 {
        0.035 + [0., 0.006, 0.019, -0.002, -0.011, 0.002][self.cycle as usize]
    }
    pub(super) fn growth_modifier(&self) -> f64 {
        growth::feedback(
            self.household.mobility_growth(),
            self.household.finance_growth(),
        )
    }
    pub(super) fn housing_adjustment(&self) -> f64 {
        self.household.rent()
    }
    pub(super) fn housing_adjustment_at(&self, i: usize) -> f64 {
        // L110112. This is the ordinary residential site premium. Managed
        // redevelopment projects and their construction discount are separate.
        let option = f64::from(self.site_options.get(&i).copied().unwrap_or_default()) / 1e4;
        self.housing_adjustment() * (1. + 0.105 * option)
    }

    // T512 L110118-121, L110130, L110148. Scan after today's survey, including
    // sick households. Only tomorrow's rents use the refreshed site values.
    fn scan_sites(&mut self, t: &Town, s: &Stats) {
        self.site_options.clear();
        for (&i, &(density, _)) in &self.plots {
            let Some(&Cell { kind: Home, level }) = t.cells.get(i) else {
                continue;
            };
            if level == 0 || t.towers.contains_key(&i) {
                continue;
            }
            let band = match density {
                1 | 2 => 0,
                3 => 1,
                _ => 2,
            };
            let demand = sat(self.housing_demands[band] * 0.5 + 0.5);
            let opportunity = t.opportunity(i);
            let bus = around(i, t.n, 1, 3).any(|j| t.has(j, "bus"));
            let transit = sat(0.78 * opportunity + if bus { 0.22 * 0.18 } else { 0. });
            let assessment = s
                .market
                .land_snapshot
                .get(&i)
                .copied()
                .unwrap_or_else(|| land_at(t, i, &s.coverage, &s.fumes));
            let land = if assessment == 0. { 128. } else { assessment } / 255.;
            let pressure = demand * 0.38 + transit * 0.25 + opportunity * 0.22 + land * 0.15;
            if pressure <= 0.50 {
                continue;
            }
            let capacity = |lv: u8, den: u8| {
                let base = [0., 8., 22., 54.][usize::from(lv.min(3))];
                (base * DENSITY_SCALE[usize::from(den.clamp(1, 5) - 1)]).round()
            };
            let built = capacity(level, density);
            let allowed = capacity(level + u8::from(pressure > 0.70), density + 1);
            if allowed > built {
                let gap = (allowed - built) / allowed;
                let value = gap
                    * (0.24 + transit * 0.24 + opportunity * 0.22 + demand * 0.20 + land * 0.10);
                let points = (banks::fixed(sat(value), 1e4) * 1e4).round() as u16;
                if points > 0 {
                    self.site_options.insert(i, points);
                }
            }
        }
    }
    pub(super) fn awards(&mut self, pop: i32, rating: u8) -> (i32, i32) {
        const STEPS: [(i32, i32); 8] = [
            (50, 300),
            (150, 600),
            (400, 1000),
            (900, 1600),
            (1600, 2600),
            (2600, 4000),
            (4000, 6000),
            (7000, 10000),
        ];
        let mut milestone = 0;
        let mut stars = 0;
        if let Some(&(threshold, payout)) = STEPS.get(self.milestones as usize)
            && pop >= threshold
        {
            self.milestones += 1;
            milestone = payout;
        }
        if pop >= 50 && rating > self.best_stars {
            self.best_stars = rating;
            stars = i32::from(rating) * 500;
        }
        (milestone, stars)
    }
}
impl MarketState {
    pub fn valid(&self) -> bool {
        self.neighbours
            .iter()
            .all(|(&i, q)| i < 1_000_000 && q.valid())
            && self
                .safety_last_night
                .is_none_or(|x| (0.0..=1.0).contains(&x))
            && (-0.012..=0.014).contains(&self.night_mood)
            && self
                .civic_places
                .iter()
                .all(|(&i, q)| i < 1_000_000 && (0.0..=1.14).contains(q))
            && self.household.valid()
            && self
                .site_options
                .iter()
                .all(|(&i, &value)| i < 1_000_000 && (1..=10_000).contains(&value))
            && self.firms.valid()
            && self.affordability.iter().all(|q| (0.3..=1.65).contains(q))
            && self.partners.valid()
            && self.milestones <= 8
            && self.best_stars <= 5
            && (-50.0..50.0).contains(&self.remainder)
            && self.plots.iter().all(|(&i, &(density, wealth))| {
                i < 1_000_000 && (1..=5).contains(&density) && wealth < 3
            })
            && self
                .housing_demands
                .iter()
                .all(|v| (-1.0..=1.0).contains(v))
            && (0.0..=1.).contains(&self.gas_flow)
            && (0.0..=1e9).contains(&self.supplies)
            && (0..=100_000_000).contains(&self.trade_capacity)
            && (0..=self.trade_capacity).contains(&self.remaining)
            && (0..=100_000_000).contains(&self.reserved)
            && (0..=100_000_000).contains(&self.ordered_food)
            && (0..=2_000_000).contains(&self.ships)
            && (0.0..30.).contains(&self.progress)
            && (0.0..1.).contains(&self.steel_fraction)
            && (0.0..1.).contains(&self.fuel_fraction)
            && self
                .extracted
                .iter()
                .all(|(&i, &n)| i < 1_000_000 && n <= 240)
            && self.hiring.iter().all(|(&i, &(k, n))| {
                i < 1_000_000
                    && (0..=10_000).contains(&n)
                    && (!matches!(k, Project(_)) || k.entry().is_some())
            })
            && self.occ.iter().all(|v| (0.35..=1.).contains(v))
            && self.cycle < 6
            && self.candidate < 6
            && self.count <= 7
            && self.grace <= 21
            && (0..=100_000_000).contains(&self.population)
            && (0..=100_000_000).contains(&self.visitors)
            && (0.0..=1.).contains(&self.happiness)
            && self.history.len() <= 7
            && self
                .history
                .iter()
                .chain(self.supply.iter())
                .all(|v| (0.0..=1.).contains(v))
            && [
                self.prices,
                self.purchase,
                self.capacity,
                self.retail,
                self.goods_ratio,
                self.export_signal,
                self.multiplier,
                self.employment,
                self.logistics,
                self.goods_flow,
                self.ports,
            ]
            .iter()
            .all(|x| (0.0..=1e9).contains(x))
    }
    // L75134–49 and L93210–19. R uses today's labor, C and I use the
    // previous close. A newly started market still has a legacy first day.
    #[cfg(test)]
    fn demand(
        &self,
        r: &MarketReport,
        pop: i32,
        jobs: i32,
        happy: i32,
        stores: i32,
        subsidy: i32,
    ) -> [i32; 3] {
        self.pressure(r, pop, jobs, happy as f64 / 100., stores, subsidy)
            .map(bar)
    }
    fn pressure(
        &self,
        r: &MarketReport,
        pop: i32,
        jobs: i32,
        happy: f64,
        stores: i32,
        subsidy: i32,
    ) -> [f64; 3] {
        let p = pop as f64;
        let legacy_r = 0.70 * signal((1.2 * jobs as f64 + 25. - 0.60 * p) / 70.)
            + 0.30 * signal((happy - 0.60) * 1.2);
        let housing = signal(
            legacy_r * 0.55
                + 0.30 * signal((r.employment - 0.90) / 0.10)
                + 0.15 * signal((r.wage - 1.) / 0.40),
        );
        let c = signal((p / stores.max(1) as f64 - 3.) / 6.);
        let i = signal(
            (0.8 * r.commerce_jobs as f64 - r.industry_jobs as f64) / 40. + subsidy as f64 / 100.,
        );
        let commerce = if self.ready && self.capacity > 0. {
            commercial_pressure(c, self.purchase, self.retail, 1. - self.supply[GOODS])
        } else {
            c
        };
        let industry = if self.ready {
            0.18 * i + 0.72 * (1. - self.supply[GOODS]) + 0.38 * self.export_signal
                - 0.42 * sat((self.goods_ratio - 0.62) / 0.38)
                + 0.25 * (self.multiplier - 1.)
        } else {
            i
        };
        [
            signal(housing * 0.42 + 0.58 * r.housing_signal),
            commerce,
            signal(industry),
        ]
    }
}
#[cfg(test)]
pub(super) fn active_commerce(
    legacy: f64,
    purchasing: f64,
    utilization: f64,
    shortage: f64,
) -> i32 {
    bar(commercial_pressure(
        legacy,
        purchasing,
        utilization,
        shortage,
    ))
}
fn commercial_pressure(legacy: f64, purchasing: f64, utilization: f64, shortage: f64) -> f64 {
    signal(
        legacy * 0.18
            + signal((purchasing - 1.) / 0.35) * 0.34
            + signal((utilization - 0.72) / 0.45) * 0.62
            - shortage * 0.22,
    )
}

// L92875–80. Public positions do not consume the industrial RC allocation.
fn public_jobs(id: &str) -> i32 {
    match id {
        "school" | "bigCemetery" | "landmark" | "fireStation2" | "bank" | "marina"
        | "tradepost" | "wstation" | "mine" => 8,
        "stad" | "fireHQ" | "university" | "zoo" | "civichall" => 20,
        "clinic" | "library" | "greenhouse" | "sewage" | "recycling" | "clockTower"
        | "kindergarten" | "compost" | "hostel" | "vetclinic" | "crematorium" | "grandPark"
        | "fishfarm" | "pumpStation" => 4,
        "post" | "geo" | "ambulance" | "icerink" | "chapel" => 5,
        "cemetery" | "ranch" | "wind" | "solar" | "guesthouse" | "centralpark"
        | "socialHousing" | "shelterPark" => 2,
        "station" | "hydro" | "wasteIncinerator" | "faithCenter" | "museum" | "hotel"
        | "highschool" | "upcycle" => 12,
        "grandStation" | "nuclear" | "resort" => 30,
        "sportsComplex" | "airport" | "megaproject" | "unicampus" => 40,
        "port" | "prison" | "observatory" | "theater" | "market" | "skyrest" | "desalination" => 10,
        "parking" | "dogpark" | "firewatch" | "cgarden" | "basketballCourt" | "tennisCourt"
        | "playground" => 1,
        "tramStation" | "cinema" | "oilwell" | "tvtower" | "gaswell" | "disasterRadar" => 6,
        "farm" | "seniorCenter" | "skatepark" | "pool" | "fishpier" | "substation" => 3,
        "bigFarm" | "botanical" | "civiccenter" => 18,
        "aquarium" | "court" | "disasterCenter" => 14,
        "amuse" => 24,
        "grandlib" | "waterpark" => 16,
        "convention" => 35,
        "institute" => 22,
        "megahosp" => 28,
        "grandMedical" => 85,
        "cultureComplex" => 70,
        "adminCampus" => 120,
        "researchCampus" => 140,
        "megaport" => 60,
        _ => 0,
    }
}
fn retailer(e: &catalog::Entry) -> bool {
    e.class == Class::Commerce && !matches!(e.id, "market" | "tradepost")
        || e.id == "workersCornerShop"
}
fn enterprise(e: &catalog::Entry) -> bool {
    retailer(e) || PROCESS.contains(&e.id) || LOGISTICS.contains(&e.id)
}

// L103231–33 (T491). Posts that the daily dispatch can trace to a building.
fn public_posts(id: &str) -> i32 {
    match id {
        "fire" | "school" | "wstation" => 8,
        "police" | "prison" | "theater" | "tennisCourt" => 10,
        "hospital" | "airport" | "botanical" | "civiccenter" | "waterTreatment" => 18,
        "clinic" | "library" | "policeBox" | "kindergarten" | "seniorCenter" | "vetclinic"
        | "sewerLift" | "detentionBasin" | "constructedWetland" | "valveStation" => 4,
        "post" | "groundwater" | "serviceReservoir" | "utilityPortal" => 5,
        "station" | "fireStation2" | "museum" | "playground" => 12,
        "tramStation" | "ambulance" | "cinema" | "riverIntake" => 6,
        "university" | "zoo" | "civichall" | "fireHQ" => 20,
        "aquarium" | "court" | "highschool" | "basketballCourt" | "reclaimedWater" => 14,
        "amuse" | "advancedSewage" => 24,
        "grandlib" | "edwardianLibrary" => 16,
        "convention" => 35,
        "institute" => 22,
        "megahosp" => 28,
        "grandStation" | "hsrStation" => 30,
        "sportsComplex" => 40,
        "unicampus" | "cultureComplex" => 70,
        "megaport" => 60,
        "substation" | "boosterStation" | "distSubstation" => 3,
        "switchingStation" => 2,
        "grandMedical" => 85,
        "adminCampus" => 120,
        "researchCampus" => 140,
        _ => 0,
    }
}

/// T495 (L103380–94). Public buildings offer fewer posts when they have
/// no street or damaged equipment. Covered area is a separate matter.
#[derive(Clone, Default)]
struct Workforce {
    /// Positions in the city's payroll table.
    listed: i32,
    /// Root, posts and the share that can work today.
    posts: Vec<(usize, i32, f64)>,
    /// Share of the seats and beds that a full staff could look after.
    places: BTreeMap<usize, f64>,
}
impl Workforce {
    fn add(&mut self, t: &Town, i: usize, id: &str, jobs: i32, equipment: f64) {
        self.listed += jobs;
        let n = public_posts(id);
        if n == 0 {
            return;
        }
        let open = equipment * t.street_share(i);
        self.posts.push((i, n, open * t.staff_appeal(id)));
        self.places.insert(i, open * t.service_places(id));
    }
    /// Positions open today by building, and those without an address.
    fn open(&self) -> (BTreeMap<usize, f64>, f64) {
        let raw = self.posts.iter().map(|q| q.1).sum::<i32>();
        let mapped = raw.min(self.listed);
        let scale = if raw > 0 {
            f64::from(mapped) / f64::from(raw)
        } else {
            0.
        };
        let active = self
            .posts
            .iter()
            .map(|&(i, n, share)| (i, f64::from(n) * scale * share))
            .collect();
        (active, f64::from(self.listed - mapped))
    }
}
impl Town {
    // L103387. An incident closes the building. One without a usable
    // street keeps only part of its staff.
    pub(crate) fn street_share(&self, i: usize) -> f64 {
        if self.tax_suspended(i) {
            return 0.;
        }
        let road = footprint(i, self.n, self.cells[i].kind.size())
            .flat_map(|j| adjacent(j, self.n))
            .any(|j| self.cells[j].kind.is_road() && !self.road_closed(j));
        if road { 1. } else { 0.42 }
    }
}
const LOGISTICS: [&str; 12] = [
    "warehouse",
    "freight",
    "containerLogistics",
    "intermodalHub",
    "distributionCenter",
    "coldStorage",
    "grainSilo",
    "fuelDepot",
    "gasDepot",
    "steelYard",
    "bulkTerminal",
    "containerPort",
];
const PROCESS: [&str; 9] = [
    "foodPlant",
    "brewery",
    "techpark",
    "datacenter",
    "fertplant",
    "kitchen",
    "refinery",
    "steelMill",
    "shipyard",
];
// L76443–69. Inputs to enterprises come from yesterday's closing ledger.
fn conditions(t: &Town, id: &str) -> [f64; 3] {
    let s = &t.market;
    let pp = s.purchase.clamp(0.45, 1.45);
    let flow = s.supply;
    let logistics = s.logistics.clamp(0.35, 1.12);
    let industrial = PROCESS.contains(&id) || id == "factory";
    let (input, access, market) = if LOGISTICS.contains(&id) {
        let usage = if s.trade_capacity > 0 {
            1. - s.remaining as f64 / s.trade_capacity as f64
        } else {
            0.
        };
        (
            1.,
            0.58 + 0.42 * logistics,
            0.45 + 0.35 * usage.max(s.goods_flow) + 0.20 * sat(f64::from(s.population) / 2200.),
        )
    } else if id == "factory" {
        (
            0.18 + 0.82 * flow[RAW],
            0.48 + 0.52 * logistics,
            (0.46 + 0.54 * s.multiplier - (s.goods_ratio - 0.82).max(0.) * 0.30).clamp(0.36, 1.),
        )
    } else if industrial {
        let (input, demand) = match id {
            "foodPlant" => (0.12 + 0.88 * flow[FOOD], 0.66 + 0.34 * (1. - flow[FOOD])),
            "brewery" => (
                0.12 + 0.88 * flow[FOOD],
                0.58 + 0.30 * pp + (s.visitors as f64 / 2000.).min(0.12),
            ),
            "techpark" => (1., 0.62 + 0.22 * pp + 0.16 * sat(t.high_rank as f64 / 20.)),
            "datacenter" => (
                1.,
                0.68 + 0.18 * pp + 0.14 * sat(f64::from(s.population) / 4000.),
            ),
            "fertplant" => (
                0.10 + 0.90 * flow[GAS],
                0.62 + 0.22 * (1. - flow[FOOD])
                    + 0.16 * sat(t.food as f64 / f64::from(s.population).max(1.)),
            ),
            "kitchen" => (
                0.08 + 0.50 * flow[FOOD] + 0.42 * flow[GAS],
                0.62 + 0.30 * pp + 0.08 * s.happiness,
            ),
            "refinery" => (
                0.15 + 0.85 * flow[RAW],
                0.62 + 0.38 * (1. - flow[FUEL]) + if s.exporting { 0.05 } else { 0. },
            ),
            "steelMill" => (0.15 + 0.85 * flow[RAW], 0.64 + 0.36 * (1. - flow[STEEL])),
            _ => (
                0.10 + 0.90 * flow[STEEL],
                0.58 + (s.ports * 0.05).min(0.28) + if s.exporting { 0.10 } else { 0. },
            ),
        };
        (input, 0.46 + 0.54 * logistics, sat(demand))
    } else {
        let sales = if !s.ready {
            1.
        } else if s.retail == 0. {
            0.72 / 0.82
        } else {
            (s.retail / 0.82).min(1.20)
        };
        (
            0.25 + 0.75 * flow[GOODS],
            0.54 + 0.46 * logistics,
            (0.36 + 0.36 * pp + 0.28 * sales).clamp(0.42, 1.),
        )
    };
    [input, sat(access), market]
}
fn positions(t: &Town, i: usize, id: &str, n: i32, water: f64) -> i32 {
    let s = &t.market;
    let damage = f64::from(t.availability(i));
    // L76448: an active fire stops the enterprise, not its power line.
    if damage <= 0.02 || t.tax_suspended(i) {
        return 0;
    }
    let shipping = LOGISTICS.contains(&id);
    let industrial = PROCESS.contains(&id) || id == "factory";
    let [input, access, market] = conditions(t, id);
    let mix = 0.30 * input + 0.28 * access + 0.28 * market + 0.14 * water;
    let weak = input.min(access).min(market).min(water);
    let mut opening = sat(damage
        * mix
        * (0.58 + 0.42 * weak)
        * [1., 1.025, 0.995, 0.975, 0.945, 1.03][s.cycle as usize]);
    if industrial && t.policy.relief {
        opening += 0.09 * (1. - opening)
    }
    if (industrial || shipping) && t.policy.stimulus {
        opening += 0.055 * (1. - opening)
    }
    let adjusted = s.firms.multiplier(i, t.cells[i].kind, fix(opening, 1e4));
    let target = (adjusted * n as f64).round() as i32;
    if s.grace > 0 {
        return target;
    }
    let Some(&(kind, current)) = s.hiring.get(&i) else {
        return target;
    };
    if t.cells[i].kind != kind {
        return target;
    }
    let up = target > current;
    let mut frac = [
        [0.055, 0.055],
        [0.085, 0.04],
        [0.035, 0.05],
        [0.025, 0.075],
        [0.015, 0.095],
        [0.075, 0.045],
    ][s.cycle as usize][usize::from(!up)];
    if up && (shipping || industrial) && t.policy.stimulus {
        frac += 0.025
    }
    if !up && industrial && t.policy.relief {
        frac *= 0.55
    }
    let step = (n as f64 * frac).ceil() as i32;
    target.clamp(current - step, current + step).min(n)
}

fn shop_location(t: &Town, root: usize) -> f64 {
    let road = road_class(t, root, 1) as f64;
    let transit = if around(root, t.n, 1, 3).any(|j| t.has(j, "bus")) {
        1.10
    } else {
        1.
    };
    (1. + road * 0.08) * transit
}
pub(super) fn road_class(t: &Town, i: usize, r: usize) -> u8 {
    around(i, t.n, 1, r)
        .filter_map(|j| {
            let k = t.cells[j].kind;
            k.is_road().then(|| match k.road_cap() {
                1 => 1,
                2 => 2,
                4 => 3,
                8 => 4,
                _ => 5,
            })
        })
        .max()
        .unwrap_or(0)
}
// L90687–96. Dynamic congestion follows the clamped static assessment.
pub(in crate::sim) fn land_at(
    t: &Town,
    i: usize,
    coverage: &HashMap<usize, u32>,
    fumes: &HashMap<usize, u8>,
) -> f64 {
    let incidents = if t.recovery.crime.is_empty() {
        0
    } else {
        around(i, t.n, 1, 4)
            .filter(|j| t.recovery.crime.contains(j))
            .count()
    };
    let air = t
        .recovery
        .assessed_pollution
        .get(&i)
        .or_else(|| fumes.get(&i))
        .copied()
        .unwrap_or_default();
    let mask = coverage.get(&i).copied().unwrap_or_default();
    land_value(mask, air, incidents, t.congestion(i))
}
/// Services around, pollution, crimes nearby and roads that jam.
pub(super) fn land_value(mask: u32, air: u8, crimes: usize, jams: u32) -> f64 {
    let services = f64::from(super::daily::land_services(mask));
    ((128. + 8. * services - 1.20 * f64::from(air) - 10. * crimes as f64)
        .clamp(0., 255.)
        .floor() // Uint8 static field
        - (12. * f64::from(jams)).min(50.))
    .max(0.)
}

// T488 (L76385–76412). The market includes unserviceable homes in the
// cost of housing, but only eligible homes contribute actual residents.
#[derive(Default)]
struct Housing {
    roots: Vec<(usize, i32, bool)>,
    bands: [HousingBand; 4],
    wealth: f64,
    social: i32,
    adjustment: f64,
    levy: f64,
    values: Vec<(usize, i32, f64)>,
    residents: BTreeMap<usize, i32>,
}
#[derive(Default)]
struct HousingBand {
    capacity: f64,
    effective: f64,
    cost: f64,
    land: f64,
    access: f64,
}
const DENSITY_SCALE: [f64; 5] = [0.70, 0.85, 1., 1.25, 1.60];
fn housing_profile(t: &Town, i: usize, cap: i32) -> (usize, i32, f64) {
    let k = t.cells[i].kind;
    if k == Home
        && !t.towers.contains_key(&i)
        && let Some(&(density, wealth)) = t.market.plots.get(&i)
    {
        let band = match density {
            1 | 2 => 0,
            3 => 1,
            _ => 2,
        };
        let scale = DENSITY_SCALE[density as usize - 1];
        return (
            band,
            (f64::from(cap) * scale).round() as i32,
            [0.72, 1., 1.28][wealth as usize],
        );
    }
    let (band, wealth) = match k.id() {
        "socialHousing" => (3, 0.72),
        "stoneCottagePair"
        | "brickCatslideCottage"
        | "courtyardCottages"
        | "thatchedLongCottage"
        | "victorianBayVilla"
        | "victorianGardenVilla"
        | "victorianGothicVilla" => (0, 1.),
        _ => match t.towers.get(&i) {
            Some(&2) => (2, 1.08),
            Some(_) => (2, 1.12),
            None => (1, 1.),
        },
    };
    (band, cap, wealth)
}
impl Town {
    /// How full the homes of this kind are. Other buildings count as full.
    pub(in crate::sim) fn lived_in(&self, i: usize) -> f64 {
        let k = self.cells[i].kind;
        if k == Home || k.id() == "socialHousing" {
            self.market.occ[housing_profile(self, i, 1).0]
        } else {
            1.
        }
    }
}
const HOUSING_COST: [f64; 4] = [1.30, 1., 0.74, 0.50];
impl Housing {
    fn assess(&mut self, t: &Town, coverage: &HashMap<usize, u32>, fumes: &HashMap<usize, u8>) {
        for &(i, raw, eligible) in &self.roots {
            let (band, cap, _) = housing_profile(t, i, raw);
            let n = f64::from(cap);
            let row = &mut self.bands[band];
            let land = match land_at(t, i, coverage, fumes) {
                0. => 128.,
                v => v,
            };
            let size = t.cells[i].kind.size();
            let bus = around(i, t.n, size, 3).any(|j| t.has(j, "bus"));
            let access = sat(0.78 * t.opportunity(i) + if bus { 0.22 * 0.18 } else { 0. });
            let bank = around(i, t.n, size, 5).any(|j| t.cells[j].kind.id() == "bank");
            let relief = if bank {
                [0.07, 0.06, 0.035, 0.][band]
            } else {
                0.
            } + if band == 3 { 0.24 } else { 0. };
            let cost = (HOUSING_COST[band]
                * (0.72 + 0.28 * (land / 128.).clamp(0., 2.))
                * (0.92 + 0.08 * f64::from(t.policy.tax_r))
                * (0.78 + 0.22 * t.market.prices.clamp(0.7, 1.5))
                + 1.65 * t.commute.get(&i).copied().unwrap_or(0.)
                - 0.07 * access
                - relief)
                .clamp(0.34, 2.25);
            row.land += land * n;
            row.access += access * n;
            row.cost += (cost * t.market.housing_adjustment_at(i)).clamp(0.34, 2.45) * n;
            row.capacity += n;
            if eligible {
                row.effective += n;
            }
        }
    }
    fn market(&self, prev: &MarketState, k: usize) -> (f64, f64, f64) {
        let b = &self.bands[k];
        let transit = b.access / b.capacity.max(1.);
        let base = if b.capacity > 0. {
            b.cost / b.capacity
        } else {
            HOUSING_COST[k]
        };
        let pay = prev.purchase;
        let aff = ([pay * 1.18, pay, pay * 0.88, pay * 0.68 + 0.28][k] / base).clamp(0.30, 1.65);
        if b.capacity == 0. {
            return (1., aff, 0.);
        }
        let high = sat((b.land / b.capacity - 128.) / 127.);
        let mut target = 0.58
            + sat((aff - 0.55) / 0.75) * 0.27
            + sat((prev.employment - 0.62) / 0.38) * 0.12
            + transit * 0.05;
        match k {
            0 => target += (1. - high) * 0.03 - high * 0.08,
            1 => target += transit * 0.04,
            2 => target += high * 0.08 + transit * 0.05,
            _ => target = 0.64 + (1. - prev.employment) * 0.22 + (1. - aff).clamp(0., 0.8) * 0.25,
        }
        target = target.clamp(0.45, 1.);
        let occ = (prev.occ[k] + (target - prev.occ[k]).clamp(-0.012, 0.012)).clamp(0.35, 1.);
        let demand = sample(signal(
            (target - occ) * 3.4 + if occ > 0.965 { 0.16 } else { 0. },
        ));
        (occ, aff, demand)
    }
    fn add(&mut self, t: &Town, i: usize, base: i32, occupancy: [f64; 4]) -> i32 {
        let (band, cap, w) = housing_profile(t, i, base);
        let residents = (f64::from(cap) * occupancy[band]).round() as i32;
        self.residents.insert(i, residents);
        if t.tax_suspended(i) {
            self.adjustment -= f64::from(residents) * if band == 3 { 0.4 } else { 1. };
        } else if t.cells[i].kind == Home && !t.towers.contains_key(&i) {
            let we = t.market.plots.get(&i).map_or(1, |p| p.1 as usize);
            self.values.push((i, residents, daily::WEALTH[we]));
        } else if t.cells[i].kind.id() == "britishTerrace" {
            self.values.push((i, residents, 1.));
        }
        self.wealth += f64::from(residents) * w;
        if band == 3 {
            self.social += residents;
        }
        residents
    }
    fn project(&self, t: &Town, next: &mut MarketState, r: &mut MarketReport, pop: i32) {
        let prev = &t.market;
        let mut score = [0.; 4];
        let (mut living, mut weight) = (0., 0.);
        for (k, b) in self.bands.iter().enumerate() {
            let (occ, aff, demand) = self.market(prev, k);
            next.occ[k] = occ;
            next.affordability[k] = sample(aff);
            score[k] = demand;
            living += aff * b.effective.max(1.);
            weight += b.effective.max(1.);
        }
        // L76408: the population counter still holds yesterday's population.
        let prior = f64::from(prev.population);
        let need = (prior
            * (0.10 + (1. - prev.employment) * 0.32)
            * (1. - next.affordability[2] * 0.45).clamp(0., 0.8))
        .round();
        let shortage = (need - self.bands[3].effective).max(0.);
        r.desk.social_need = shortage;
        score[3] = sample(signal(score[3] + shortage / prior.max(100.)));
        let total = self.bands.iter().map(|b| b.effective).sum::<f64>();
        let affordability = living / weight;
        r.affordability = sample(affordability);
        r.occupancy = rate(f64::from(pop), total);
        r.pressure = sample(sat(
            (1. - affordability) * 0.72 + shortage / prior.max(200.) * 0.28
        ));
        next.housing_demands = score;
        r.housing_signal = if self.roots.is_empty() {
            0.55
        } else {
            sample(signal(
                score[0] * 0.23 + score[1] * 0.31 + score[2] * 0.36 + score[3] * 0.10,
            ))
        };
    }
}

#[derive(Default)]
pub(super) struct Census {
    roads: i32,
    industry: i32,
    commerce: i32,
    staff: Workforce,
    firms: Vec<(&'static str, usize, i32, i32)>,
    /// Firms whose water falls short, with the share they get.
    parched: HashMap<usize, f64>,
    buildings: BTreeMap<&'static str, f64>,
    housing: Housing,
    residential_base: Vec<(usize, usize, f64)>,
    resources: Vec<(usize, u16)>,
    construction: Vec<usize>,
    /// What the gas turbines delivered over the day.
    pub(super) burned: f64,
}
impl Census {
    // L93254–56, L76484–86 and L93605–10. New zones enter the tax roll
    // after the labor and housing census. Unlisted firms start at full
    // utilization. Their jobs and resident journeys still begin tomorrow.
    pub(super) fn new_occupants(t: &Town, i: usize) -> (i32, i32) {
        let c = t.cells[i];
        match c.kind {
            Home => {
                let (band, cap, _) = housing_profile(t, i, 8);
                ((f64::from(cap) * t.market.occ[band]).round() as i32, 0)
            }
            Shop | Office => (0, positions(t, i, "shop", 5, 0.48)),
            Factory => (0, positions(t, i, "factory", 7, 0.48)),
            _ => (0, 0),
        }
    }

    pub(super) fn opening_tax(
        t: &Town,
        s: &Stats,
        lots: &[usize],
        ailing: &[usize],
        rates: [f64; 3],
    ) -> [f64; 3] {
        let mut sites = Self::default();
        let mut capacity = [0.; 3];
        let mut homes = s.market.taxes[0];
        for &i in lots {
            let c = t.cells[i];
            if c.level != 1 || t.tax_suspended(i) || t.towers.contains_key(&i) {
                continue;
            }
            match c.kind {
                Home => {
                    sites.housing.add(t, i, 8, t.market.occ);
                }
                Shop | Office => capacity[1] += 5. * shop_location(t, i),
                Factory => capacity[2] += 7.,
                _ => {}
            }
        }
        for &i in ailing {
            let c = t.cells[i];
            if c.kind == Home && !t.tax_suspended(i) && !t.towers.contains_key(&i) {
                let cap = [0, 8, 22, 54][usize::from(c.level)];
                sites.housing.add(t, i, cap, t.market.occ);
            }
        }
        for &(i, residents, wealth) in &sites.housing.values {
            let land = s
                .market
                .land_snapshot
                .get(&i)
                .copied()
                .unwrap_or_else(|| land_at(t, i, &s.coverage, &s.fumes));
            // L93607 appends each new home individually. A separately
            // rounded batch flips a half-unit at six-place precision.
            homes += f64::from(residents) * rates[0] * wealth * (1. + (land - 128.) / 128. * 0.15);
        }
        let mut delta = std::array::from_fn(|i| capacity[i] * rates[i]);
        delta[0] = homes - s.market.taxes[0];
        delta
    }
    pub(super) fn queue_home(&mut self, t: &Town, i: usize, cap: i32) {
        if cap > 0 {
            // L76387,92863: a sick household retains its capacity, but
            // residents are excluded from the day's census until recovery.
            self.housing.roots.push((
                i,
                cap,
                !t.ailments.contains(&i) && !t.deaths.contains_key(&i),
            ));
        }
    }
    // L92618,92633,92786. Set the occupancy of each band before anyone
    // counts workers or assesses taxes. Newly opened sites reuse this close.
    pub(super) fn populate(
        &mut self,
        t: &Town,
        coverage: &HashMap<usize, u32>,
        fumes: &HashMap<usize, u8>,
        closing: bool,
    ) -> i32 {
        let h = &mut self.housing;
        h.assess(t, coverage, fumes);
        let occupancy = if closing {
            std::array::from_fn(|k| h.market(&t.market, k).0)
        } else {
            t.market.occ
        };
        let mut total = 0;
        for j in 0..h.roots.len() {
            let (i, cap, eligible) = h.roots[j];
            if eligible {
                total += h.add(t, i, cap, occupancy);
            }
        }
        total
    }
    pub(super) fn record(&mut self, t: &Town, i: usize, powered: bool, watered: bool) {
        let c = t.cells[i];
        let k = c.kind;
        if k.is_road() {
            self.roads += 1;
            return;
        }
        if !powered && k == Home && c.level > 0 && !t.towers.contains_key(&i) {
            self.housing
                .roots
                .push((i, [0, 8, 22, 54][usize::from(c.level)], false));
        }
        if !watered
            && let Some(e) = k.entry()
            && e.class == Class::Housing
        {
            self.housing.roots.push((i, e.value, false));
        }
        if let Some(e) = k.entry()
            && !enterprise(e)
        {
            let activity = f64::from(t.availability(i));
            let jobs = public_jobs(e.id).max(if e.class == Class::Office { e.value } else { 0 });
            // L103387. A dark building keeps its emergency shift.
            let light = if powered { 1. } else { 0.3 };
            self.staff.add(t, i, e.id, jobs, activity * light);
        }
        if !powered {
            return;
        }
        if t.established
            .get(&i)
            .is_some_and(|&d| t.day.saturating_sub(d) < 9)
            && c.level > 0
        {
            self.construction.push(i);
        }
        let lv = c.level as usize;
        let mut water = 1.;
        let (id, n) = match k {
            Shop | Office if lv > 0 => {
                if !watered {
                    water = 0.70
                }
                if let Some(&size) = t.towers.get(&i) {
                    ("tower", if size == 2 { 175 } else { 462 })
                } else {
                    if lv >= 2 {
                        self.commerce += 1
                    }
                    (
                        "shop",
                        [0, 5, 14, 38][lv] * if k == Office { 3 } else { 2 } / 2,
                    )
                }
            }
            Factory if lv > 0 => {
                if lv >= 2 {
                    self.industry += 1
                }
                if !watered {
                    water = 0.48
                }
                ("factory", [0, 7, 20, 48][lv])
            }
            Project(_) => {
                let Some(e) = k.entry() else { return };
                let activity = f64::from(t.availability(i));
                *self.buildings.entry(e.id).or_default() += activity;
                let mut n = e.value;
                match e.id {
                    "oilwell" | "mine" => {
                        let oil = e.id == "oilwell";
                        if t.resources.get(i) == Some(&(if oil { 1 } else { 2 })) {
                            let old = t.market.extracted.get(&i).copied().unwrap_or(0);
                            self.resources
                                .push((i, (240 - old).min(if oil { 3 } else { 2 })));
                        }
                    }
                    "grandMall" => self.commerce += 3,
                    "workersCornerShop" => n = 4,
                    _ => {}
                }
                if !enterprise(e) {
                    return;
                }
                if !watered {
                    water = if retailer(e) { 0.70 } else { 0.34 }
                }
                (e.id, n)
            }
            _ => return,
        };
        if water < 1. {
            self.parched.insert(i, water);
        }
        self.firms.push((id, i, n, positions(t, i, id, n, water)));
    }
    pub(super) fn land_taxes(
        &mut self,
        t: &Town,
        coverage: &HashMap<usize, u32>,
        fumes: &HashMap<usize, u8>,
    ) {
        // L90687–93, L93607. Per-household taxable wealth and assessed land.
        for &(i, residents, tax) in &self.housing.values {
            let land = land_at(t, i, coverage, fumes);
            let base = residents as f64 * tax * (1. + 0.15 * (land - 128.) / 128.);
            // L93607 taxes individual homes in tile order. Multiplying
            // after the sum changes six-decimal half-cent boundaries.
            self.housing.adjustment -= residents as f64;
            self.housing.levy += residents as f64
                * 0.12
                * f64::from(t.policy.tax_r)
                * tax
                * (1. + (land - 128.) / 128. * 0.15);
            #[cfg(test)]
            if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
                println!("LEVY,{},{},{i},{residents},{land},{tax}", t.seed, t.day + 1);
            }
            self.residential_base.push((i, 0, base));
        }
    }
    pub(super) fn settle(
        &self,
        t: &Town,
        pop: i32,
        visitors: i32,
        after_collection: impl FnOnce(&MarketReport, f64) -> f64,
        (education, power_service, grid_reserve): (i32, f64, f64),
    ) -> Close {
        let prev = &t.market;
        let mut next = prev.clone();
        next.hiring.clear();
        let mut report = MarketReport::default();
        let r = &mut report;
        self.housing.project(t, &mut next, r, pop);
        r.residents = self.housing.residents.clone();
        let mut potential = self.firms.iter().map(|row| row.2).sum::<i32>();
        let mut utilization_weight = 0.;
        let active = self.firms.iter().map(|row| row.3).sum::<i32>();
        let (posts, elsewhere) = self.staff.open();
        let public = (posts.values().sum::<f64>() + elsewhere).round() as i32;
        let jobs = public + active;
        let workers = (pop as f64 * 0.60).round();
        let fill = rate(workers, jobs as f64);
        let mut staff = 0.;
        let mut tax_lots = self.residential_base.clone();
        let mut accounts = Vec::new();
        let mut totals: BTreeMap<&str, (i32, f64)> = BTreeMap::new();
        let (mut custom, mut tax_c, mut tax_i) = (0., 0., 0.);
        let mut large = 0.;
        let mut weakest = None;
        for &(id, root, n, open) in &self.firms {
            r.active_positions.insert(root, f64::from(open));
            let accessible = t.access_jobs.get(&root).copied().unwrap_or(1.);
            let employed = payroll(open as f64 * fill.min(accessible));
            #[cfg(test)]
            if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
                println!(
                    "PAY,{},{},{root},{open},{accessible},{employed}",
                    t.seed,
                    t.day + 1
                );
            }
            // L76480, L76486: round root utilization before tax.
            let utilization = fix(rate(employed, n as f64), 1e4);
            let taxable = n as f64 * utilization;
            utilization_weight += taxable;
            let idle = f64::from(n) - employed;
            weaker(&mut weakest, (utilization, idle, root, open == 0));
            if matches!(t.cells[root].kind, Factory | Shop | Office) {
                accounts.push((root, n, employed, utilization));
            }
            staff += employed;
            let group = totals.entry(id).or_default();
            group.0 += n;
            group.1 += employed;
            next.hiring.insert(root, (t.cells[root].kind, open));
            match id {
                "factory" => {
                    r.industry_jobs += open;
                    tax_i += taxable;
                    tax_lots.push((root, 2, taxable));
                }
                "tower" => tax_c += taxable,
                "grandMall" => large += 150. * utilization * shop_location(t, root),
                _ if LOGISTICS.contains(&id) || PROCESS.contains(&id) => {}
                _ => {
                    r.commerce_jobs += open;
                    let base = taxable * shop_location(t, root);
                    tax_c += base;
                    tax_lots.push((root, 1, base));
                    if id != "shop" {
                        custom += employed / 14.
                    }
                }
            }
        }
        // L76479–82: apportion active positions, then fill the public remainder.
        // L103397–404. Posts that nobody can reach stay empty once the
        // opening fortnight is over. The rounded plan caps the payroll.
        let reach = |i: &usize| {
            if t.mobility_grace > 0 {
                1.
            } else {
                t.access_jobs.get(i).copied().unwrap_or(1.)
            }
        };
        let wanted = posts.iter().map(|(i, &n)| n * reach(i)).sum::<f64>() + elsewhere;
        let share = rate((workers - staff).max(0.), wanted);
        r.civic_places.clone_from(&prev.civic_places);
        next.civic_places = self
            .staff
            .places
            .iter()
            .map(|(&i, &q)| (i, fix((q * reach(&i) * share).clamp(0., 1.14), 1e4)))
            .collect();
        let public_employed = wanted.min((workers - staff).max(0.)).min(f64::from(public));
        r.public_posts = posts;
        let employed = staff.min(workers) + public_employed;
        // L76482, L103411. An empty, settled public sector is fully staffed.
        r.public_staff_fill = Some(fix(
            rate(fix(public_employed, 100.), f64::from(public)),
            1e4,
        ));
        if let Some((_, _, root, works)) = &mut weakest
            && !*works
            && let Some(firm) = self.firms.iter().find(|q| q.1 == *root)
        {
            // L76478. The lowest factor, the first of equals.
            let [input, freight, market] = conditions(t, firm.0).map(sample);
            let water = self.parched.get(root).copied().unwrap_or(1.);
            let labor = fill.min(t.access_jobs.get(root).copied().unwrap_or(1.));
            let mut low = (water, true);
            for (v, is_work) in [
                (input, false),
                (freight, true),
                (market, false),
                (labor, false),
            ] {
                if v < low.0 {
                    low = (v, is_work);
                }
            }
            *works = low.1;
        }
        r.workers = (workers as i32).max(1);
        r.employed = fix(employed, 100.);
        r.vacancies = fix((jobs as f64 - employed).max(0.), 100.);
        // T495 (103409) publishes the rounded city payroll before T481
        // divides by the labour force. Root accumulation can be one ULP
        // below the 2-place amount, enough to affect the fourth decimal.
        r.employment = labor_rate(r.employed, r.workers);
        r.wage = fix((jobs as f64 / r.workers as f64).clamp(0.55, 1.55), 1e4);
        let util = |id: &str| {
            totals
                .get(id)
                .map_or(1., |&(n, e)| fix(rate(e, n as f64), 1e4))
        };
        let count = |id: &str| self.buildings.get(id).copied().unwrap_or(0.);
        let eff = |id: &str| count(id) * util(id);
        let [
            wh,
            freight,
            cl,
            hub,
            dc,
            cold,
            silo,
            depot,
            gas_depot,
            yard,
            bulk,
            container,
        ] = LOGISTICS.map(eff);
        let [
            plant,
            brew,
            tech,
            data,
            fert,
            kitchen,
            refinery,
            mill,
            shipyard,
        ] = PROCESS.map(eff);
        let post = count("tradepost");
        let ports = count("port") + bulk + 2. * container;
        let freight = freight + 2. * cl + 3. * hub + dc + 2. * bulk + 4. * container;
        let warehouses = wh + cl * 2. + dc * 1.5 + cold + (silo + depot + gas_depot) * 0.5 + yard;
        let fuel_cap = 120. + depot * 80.;
        let steel_cap = 120. + yard * 80.;
        let goods_cap = 60. + 120. * count("warehouse") + cl * 240. + dc * 180. + container * 300.;
        r.goods_cap = goods_cap.floor() as i32;
        let mut oil = 0.;
        let mut ore = 0.;
        for &(i, n) in &self.resources {
            *next.extracted.entry(i).or_default() += n;
            if t.cells[i].kind.id() == "oilwell" {
                oil += n as f64
            } else {
                ore += n as f64
            }
        }
        // L92916–67. Separate extraction, conversion, freight consumption and ships.
        let mut fuel = t.fuel as f64 + prev.fuel_fraction;
        let mut steel = t.steel as f64 + prev.steel_fraction;
        let made_fuel = oil.min(3. * refinery).min((fuel_cap - fuel).max(0.));
        let made_steel = ore.min(2. * mill).min((steel_cap - steel).max(0.));
        next.supplies += oil + ore - made_fuel - made_steel;
        fuel += made_fuel;
        steel += made_steel;
        let ship_steel = steel.min(shipyard);
        steel -= ship_steel;
        if ports > 0. {
            next.progress += ship_steel;
            next.ships += (next.progress / 30.).floor() as i32;
            next.progress %= 30.;
        }
        next.ships = next.ships.min((ports * 2.).floor() as i32);
        let fuel_need = 2. * freight;
        let fuel_used = fuel.min(fuel_need);
        fuel -= fuel_used;
        let fuel_bonus = if fuel_need > 0. {
            fuel_used / fuel_need * 0.08
        } else {
            0.
        };
        let fuel_tax = if fuel > 0. { 1.10 } else { 1. };
        let steel_tax = if steel > 0. { 1.12 } else { 1. };
        // L75138. Idle roads count in the denominator.
        let mut load = 0.;
        let mut overload = 0.;
        for (&i, &volume) in &t.road_load {
            let ratio = t.road_pressure(i, volume);
            load += ratio.min(2.);
            if ratio > 1. {
                overload += 1.;
            }
        }
        let n_roads = f64::from(self.roads.max(1));
        load /= n_roads;
        overload /= n_roads;
        let bonus =
            (freight * 0.035 + warehouses * 0.022 + ports * 0.025 + 2. * hub * 0.012).min(0.26);
        r.logistics = fix(
            (0.78 + bonus + fuel_bonus * 0.30 - (load - 0.65).max(0.) * 0.35 - overload * 0.22)
                .clamp(0.45, 1.12),
            1e4,
        );
        let roads = if self.roads > 0 {
            (1 + self.roads / 80).min(8)
        } else {
            0
        };
        let capacity = roads as f64
            + post * 4.
            + ports * 4.
            + freight * 3.
            + warehouses * 2.
            + cl * 8.
            + hub * 10.
            + dc * 4.
            + cold * 3.
            + silo * 3.
            + depot * 4.
            + gas_depot * 4.
            + yard * 3.
            + bulk * 12.
            + container * 18.
            + next.ships as f64;
        let partners = &prev.partners;
        let shipping = (1. - partners.delay * 0.26).clamp(0.58, 1.20);
        r.capacity =
            ((capacity * r.logistics * shipping).floor() as i32).max(if roads > 0 { 3 } else { 0 });
        let mut pool = Quota((r.capacity - prev.reserved).max(0));
        next.reserved = 0;
        // L92962 uses the closing day. Town::tick increments the clock after settlement.
        let closing_day = t.day.saturating_add(1);
        let ext = partners.quote(closing_day, t.season());
        let hold = t.policy.stockpile;
        let solvent = t.cash > 0 || (t.cash == 0 && prev.remainder >= 0.);
        let subsidy = if hold { 0.75 } else { 0. };
        let seasonal = [1., 1.15, 1.4, 0.4][t.season()];
        let harvest = if prev.fertilizer && fert > 0. {
            1.35
        } else {
            1.
        } * seasonal;
        let grain = (count("farm") * 3. + count("bigFarm") * 20.) * harvest;
        let grown = grain
            + count("ranch") * 2.
            + count("greenhouse") * 6.
            + count("fishpier") * 3.
            + count("cgarden")
            + count("fishfarm") * 4.;
        let food = (grown
            * (1. + (cold * 0.05 + silo * 0.035).min(0.20))
            * t.event_food()
            * if t.hazard_days[7] > 0 { 0.5 } else { 1. })
        .round()
            + prev.ordered_food as f64;
        r.desk.harvest = (food - f64::from(prev.ordered_food)) as i32;
        next.ordered_food = 0;
        let meals = ((pop + 9) / 10 + (visitors + 159) / 160) as f64;
        let mut surplus = (food - meals).max(0.);
        r.imports[FOOD] = partners.buy(&mut pool, FOOD, meals - food);
        let fed = rate(food + r.imports[FOOD] as f64, meals);
        let cook = consume(&mut surplus, kitchen * 10.);
        let stalls = consume(&mut surplus, count("market") * 4.);
        let processed = consume(&mut surplus, plant * 40.);
        let brewing = consume(&mut surplus, brew * 3.);
        let over = if meals > 0. { sat(surplus / meals) } else { 0. };
        let price_food = (ext[FOOD] * (1. + (1. - fed) * 0.32 - over * 0.08)).clamp(0.70, 1.80);
        let gas = count("gaswell") * 8.;
        let gas_need = fert * 3. + kitchen * 2. + plant + (self.burned * 0.035).ceil();
        r.imports[GAS] = partners.buy(&mut pool, GAS, gas_need - gas);
        let gas_ratio = rate(gas + r.imports[GAS] as f64, gas_need);
        next.fertilizer = (fert * 6. * gas_ratio).round() > 0.;
        let build = (self.construction.len() as f64).min(mill * 2.);
        // The live T793 type lookup returns full utilization when that
        // industry is absent. This also applies to the steel reserve target.
        let reserve = (12. * util("steelMill").max(util("shipyard"))).ceil();
        let target = (build + shipyard + reserve).min(steel_cap);
        let factories = self.industry as f64 * util("factory");
        let input = (factories / 2.).ceil();
        let optional = factories * 0.60;
        if solvent {
            r.imports[FUEL] = partners.buy(
                &mut pool,
                FUEL,
                (fuel_need - fuel_used).min(fuel_cap - fuel),
            );
            r.imports[STEEL] = partners.buy(&mut pool, STEEL, target - steel);
            r.imports[RAW] = partners.buy(
                &mut pool,
                RAW,
                input + (optional * 0.60).ceil() - next.supplies,
            );
        }
        fuel = (fuel + r.imports[FUEL] as f64).min(fuel_cap);
        steel = (steel + r.imports[STEEL] as f64).min(steel_cap);
        next.supplies += r.imports[RAW] as f64;
        let mut goods = t.goods as f64;
        let used = consume(
            &mut next.supplies,
            input.min(((goods_cap - goods) / 2.).floor()),
        );
        r.goods_made = (2. * used).floor() as i32;
        goods += r.goods_made as f64;
        let supply_extra = consume(&mut next.supplies, optional);
        let mut mega = 0.;
        if count("megaproject") > 0. && t.day.is_multiple_of(24) && next.supplies >= 180. {
            next.supplies -= 180.;
            mega = 3500. * count("megaproject");
        }

        // L75137–39 and L92961–93031. Use yesterday's living cost for the
        // shopping decision, then today's cleared prices for closing purchasing power.
        let wealth = if pop > 0 {
            (self.housing.wealth / pop as f64).clamp(0.65, 1.35)
        } else {
            1.
        };
        let happy = after_collection(r, totals.get("factory").map_or(0., |x| x.1));
        let purchase = |cost: f64| {
            let tax = t.tax as f64 * f64::from(t.policy.tax_r) / 100.;
            let spending = wealth
                * (0.55 + 0.45 * r.employment)
                * (0.82 + 0.18 * r.wage)
                * (0.92 + 0.08 * happy)
                * (1. - (tax - 1.).max(0.) * 0.18).clamp(0.82, 1.06)
                * (1.12 - cost * 0.12).clamp(0.82, 1.08);
            let cycle = [1., 1.015, 1.005, 0.982, 0.955, 1.018][prev.cycle as usize];
            (spending.clamp(0.45, 1.45)
                * prev.household.spending()
                * cycle
                * if t.policy.consumption { 1.06 } else { 1. })
            .clamp(0.40, 1.65)
        };
        let spending = purchase(if prev.ready {
            prev.prices
        } else {
            first_price(t.day, t.season())
        });
        let units = self.commerce as f64 * util("shop") + custom;
        let capacity = if units > 0. {
            (0.80 * units).max(1.)
        } else {
            0.
        };
        let wanted = if capacity > 0. {
            (pop as f64 / 180. * spending + visitors as f64 / 320.).max(0.12 * units)
        } else {
            0.
        };
        let pressure = if capacity > 0. { wanted / capacity } else { 0. };
        let need = wanted.min(capacity).ceil();
        r.goods_need = need as i32;
        let domestic = consume(&mut goods, (need * r.logistics.min(1.)).ceil());
        r.imports[GOODS] = partners.buy(&mut pool, GOODS, need - domestic);
        let supplied = domestic + r.imports[GOODS] as f64;
        let sale = rate(supplied, need);
        let imported = r.imports[GOODS] as f64 / supplied.max(1.);
        let ratio = goods / goods_cap;
        let reserve = (need * 2.).max(goods_cap * 0.28) * if hold { 1.35 } else { 1. };
        let excess = (goods - reserve).max(0.);
        let export_signal = if r.capacity > 0 {
            sat(excess / (r.capacity as f64 * 0.35).max(1.))
        } else {
            0.
        };
        r.exports[FOOD] = partners.sell(
            &mut pool,
            FOOD,
            (surplus - (meals * subsidy).ceil())
                .min(post * 15. + silo * 18. + cold * 8. + bulk * 24. + container * 35.),
        );
        surplus -= r.exports[FOOD] as f64;
        if r.imports[GAS] == 0 {
            r.exports[GAS] = partners.sell(
                &mut pool,
                GAS,
                (gas - gas_need - (gas_need * subsidy).ceil())
                    .min(post * 4. + gas_depot * 8. + bulk * 5. + container * 6.),
            )
        }
        if r.imports[GOODS] == 0 {
            r.exports[GOODS] = partners.sell(&mut pool, GOODS, excess);
            goods -= r.exports[GOODS] as f64;
        }
        let price_goods = (ext[GOODS]
            * (1. + (1. - sale) * 0.18 + imported * 0.05 - goods / goods_cap * 0.06))
            .clamp(0.82, 1.32);
        let living = price_food * 0.55 + price_goods * 0.45;
        let purchasing = purchase(living);
        #[cfg(test)]
        if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
            println!(
                "SPENDING,{},{},{purchasing},{pressure},{happy},{living},{}",
                t.seed,
                t.day + 1,
                prev.household.spending()
            );
        }
        let commerce =
            ((0.72 + 0.28 * purchasing) * (0.94 + pressure.min(1.25) * 0.08)).clamp(0.64, 1.18);
        let multiplier =
            (0.78 + (1. - sale) * 0.26 + export_signal * 0.20 + pressure.min(1.) * 0.08
                - (ratio - 0.70).max(0.) * 0.20)
                .clamp(0.70, 1.22);
        // L93297–93305, L93646–64. Spend steel on building age in a
        // deterministic rotation. Only the portion above reserves can be sold.
        let mut accelerated = Vec::new();
        let workers = (count("steelMill") * 2.).floor() as usize;
        for j in 0..workers
            .min(self.construction.len())
            .min(steel.floor() as usize)
        {
            let index = (t.day as usize + j) % self.construction.len();
            accelerated.push(self.construction[index]);
            steel -= 1.;
        }
        r.exports[FUEL] = partners.sell(
            &mut pool,
            FUEL,
            (fuel - (fuel_need * if hold { 2.5 } else { 1. }).ceil()).min(
                post * 4.
                    + count("fuelDepot") * 8.
                    + count("bulkTerminal") * 10.
                    + count("containerPort") * 12.,
            ),
        );
        fuel -= r.exports[FUEL] as f64;
        if r.imports[STEEL] == 0 {
            r.exports[STEEL] =
                partners.sell(&mut pool, STEEL, steel - (build + shipyard * 3.).max(18.));
            steel -= r.exports[STEEL] as f64;
        }
        for k in 0..6 {
            r.import_cost += (r.imports[k] as f64 * ext[k] * BUY[k]).round() as i32;
            let value = (r.exports[k] as f64 * ext[k] * SELL[k]).round();
            r.export_gold += if k == FOOD && ship_steel > 0. {
                (value * 1.15).round()
            } else {
                value
            } as i32;
        }
        let steel_use = ship_steel + accelerated.len() as f64;
        r.remaining = pool.0;
        r.supply = [
            fed,
            sale,
            rate(fuel_used, fuel_need),
            rate(steel_use, shipyard + build),
            gas_ratio,
            rate(used + supply_extra, input + optional),
        ]
        .map(sample);
        r.desk.wanted = [
            meals,
            need,
            fuel_need,
            shipyard + build,
            gas_need,
            input + optional,
        ];
        r.desk.made = [
            food,
            f64::from(r.goods_made),
            made_fuel,
            made_steel,
            gas,
            oil + ore - made_fuel - made_steel,
        ];
        r.local = [
            price_food,
            price_goods,
            (ext[FUEL] * (1. + (1. - r.supply[FUEL]) * 0.18 - fuel / fuel_cap * 0.04))
                .clamp(0.82, 1.35),
            (ext[STEEL] * (1. + (1. - r.supply[STEEL]) * 0.20 - steel / steel_cap * 0.04))
                .clamp(0.82, 1.40),
            (ext[GAS] * (1. + (1. - gas_ratio) * 0.22)).clamp(0.82, 1.40),
            (ext[RAW] * (1. + (1. - r.supply[RAW]) * 0.18)).clamp(0.82, 1.35),
        ]
        .map(sample);
        r.goods_stock = goods;
        r.utilization = sample(pressure);
        r.purchasing = sample(purchasing);
        r.living = sample(living);
        r.retail_capacity = fix(capacity, 100.);
        next.progress = fix(next.progress, 1e6);
        next.fuel_fraction = fix(fuel.fract(), 1e6).min(0.999999);
        next.steel_fraction = fix(steel.fract(), 1e6).min(0.999999);
        next.prices = r.living;
        next.purchase = r.purchasing;
        next.retail = r.utilization;
        next.capacity = r.retail_capacity;
        next.goods_ratio = sample(goods / goods_cap);
        next.goods_flow = sat(need / (goods_cap * 0.18));
        next.export_signal = sample(export_signal);
        next.multiplier = sample(multiplier);
        next.logistics = r.logistics;
        next.supply = r.supply;
        next.gas_flow = gas_ratio;
        next.employment = r.employment;
        next.ready = true;
        next.partners = Partners::close(closing_day, r, ports, 2. * hub);
        next.trade_capacity = r.capacity;
        next.remaining = r.remaining;
        next.visitors = visitors;
        next.population = pop;
        next.happiness = happy;
        next.ports = ports;
        next.exporting = r.export_gold > 0;
        next.supplies = fix(next.supplies, 1e6).clamp(0., 1e9);
        // L93599–93610, L93640–71. RCI taxes are collected on staffed firms;
        // logistics and processing sites receive separate operating revenues.
        let income_r = (((pop - self.housing.social) as f64 + self.housing.adjustment) * 0.12
            + self.housing.social as f64 * 0.048)
            * f64::from(t.policy.tax_r)
            + self.housing.levy;
        let tourist =
            1. + (visitors as f64 / 500.).min(0.20) * if t.policy.tour_promo { 1.1 } else { 1. };
        let income_c = (tax_c * 0.18 * tourist + large * (1. + (visitors as f64 / 400.).min(0.25)))
            * (0.75 + 0.50 * sale)
            * commerce;
        let input_bonus = if optional > 0. {
            1. + 0.30 * supply_extra / optional
        } else {
            1.
        };
        let income_i = 0.15 * tax_i * input_bonus * multiplier * steel_tax * fuel_tax;
        r.taxes = [
            income_r,
            income_c * f64::from(t.policy.tax_c),
            income_i * f64::from(t.policy.tax_i),
        ]
        .map(|x| x * t.tax as f64 / 100.);
        let taxes = r.taxes.iter().sum::<f64>();
        let cash = ((visitors as f64).min(
            count("guesthouse") * 8.
                + count("hotel") * 40.
                + count("resort") * 110.
                + count("hostel") * 14.
                + count("stationHotel009") * 40.,
        ) * 0.35
            * (1. + ([1., 1.30, 1.20, 0.85][t.season()] - 1.) * 0.5))
            .round() as i64
            * 100
            + (r.export_gold - r.import_cost) as i64 * 100;
        let earnings = [
            (count("farm") * 3. + count("bigFarm") * 12.) * harvest * price_food,
            count("ranch") * 2. * price_food,
            count("greenhouse") * 4. * price_food,
            processed * 1.5 * price_food,
            stalls * 2. * price_food,
            brewing * 2.2 * price_food,
            (cook * gas_ratio).round() * 0.6,
            tech * 60. * education as f64 / 100.,
            data * 40.,
            mega,
            ports * ship_steel * 5. * f64::from(t.policy.shipyard),
            next.ships as f64 * 6.,
        ];
        let revenue = (cash + earnings.iter().map(|q| q.round() as i64).sum::<i64>() * 100) as f64
            + taxes * 100.;
        // L107889. Disconnected firms continue to service their debt.
        for i in t.occupied() {
            let c = t.cells[i];
            if c.level == 0 || r.active_positions.contains_key(&i) {
                continue;
            }
            let n = match c.kind {
                Factory => [0, 7, 20, 48][c.level as usize],
                Shop | Office => {
                    [0, 5, 14, 38][c.level as usize] * if c.kind == Office { 3 } else { 2 } / 2
                }
                _ => continue,
            };
            // T489 L76478–82 includes offline roots in potential capacity.
            // They contribute neither employees nor weighted utilization.
            potential += n;
            next.hiring.insert(i, (c.kind, 0));
            accounts.push((i, n, 0., 0.));
            weaker(&mut weakest, (0., f64::from(n), i, true));
        }
        r.desk.firms = accounts.len()
            + self
                .firms
                .iter()
                .filter(|q| !matches!(t.cells[q.1].kind, Factory | Shop | Office))
                .count();
        r.desk.posts = potential;
        r.desk.staff = staff;
        r.desk.use_rate = fix(rate(utilization_weight, potential as f64), 1e4);
        r.desk.works_first = weakest.is_none_or(|w| w.3);
        accounts.sort_unstable_by_key(|a| a.0);
        Close {
            food_served_ratio: fed,
            accounts,
            tax_lots,
            opening_rates: [
                0.12 * f64::from(t.policy.tax_r),
                0.18 * tourist * (0.75 + 0.50 * sale) * commerce * f64::from(t.policy.tax_c),
                0.15 * input_bonus * multiplier * steel_tax * fuel_tax * f64::from(t.policy.tax_i),
            ]
            .map(|x| x * t.tax as f64 / 100.),
            jobs,
            revenue,
            report,
            state: next,
            goods: goods as i32,
            food: surplus.round() as i32,
            fuel: fuel.floor() as i32,
            steel: steel.floor() as i32,
            steel_used: ship_steel.round() as i32,
            accelerated,
            cycle: CycleInputs {
                util: fix(rate(utilization_weight, potential as f64), 1e4),
                fill: fix(fill, 1e4),
                power_service,
                reserve: grid_reserve,
                overload,
                taxes,
                stock: [goods / goods_cap, fuel / fuel_cap, steel / steel_cap],
            },
            industrial_employed: totals.get("factory").map_or(0., |x| x.1),
        }
    }
}
pub(super) struct Close {
    // T481 reports three decimals but applies the unrounded ratio to household mood.
    pub food_served_ratio: f64,
    pub accounts: Payroll,
    pub tax_lots: Vec<(usize, usize, f64)>,
    pub opening_rates: [f64; 3],
    pub jobs: i32,
    pub revenue: f64,
    pub report: MarketReport,
    pub state: MarketState,
    pub goods: i32,
    pub food: i32,
    pub fuel: i32,
    pub steel: i32,
    pub steel_used: i32,
    pub accelerated: Vec<usize>,
    pub(super) cycle: CycleInputs,
    pub industrial_employed: f64,
}
fn consume(stock: &mut f64, request: f64) -> f64 {
    let n = request.max(0.).min(*stock);
    *stock -= n;
    n
}
struct Quota(i32);
impl Quota {
    fn take(&mut self, units: f64) -> i32 {
        let n = (units.floor() as i32).clamp(0, self.0);
        self.0 -= n;
        n
    }
}
pub(super) struct CycleInputs {
    util: f64,
    fill: f64,
    power_service: f64,
    reserve: f64,
    overload: f64,
    taxes: f64,
    stock: [f64; 3],
}

impl Close {
    #[cfg(test)]
    pub(super) fn demand(&self, t: &Town, pop: i32, happy: i32, stores: i32) -> [i32; 3] {
        self.pressure(t, pop, happy as f64 / 100., stores).map(bar)
    }
    pub(super) fn pressure(&self, t: &Town, pop: i32, happy: f64, stores: i32) -> [f64; 3] {
        t.market.pressure(
            &self.report,
            pop,
            self.jobs,
            happy,
            stores,
            t.policy.industry_demand,
        )
    }
    // L76519–47, L76554–59. Use evening dispatch and the rolling road
    // histogram. T487 publishes commerce activity to three places.
    pub(super) fn cycle(&mut self, net: i32) {
        self.cycle
            .settle(&mut self.state, &mut self.report, self.jobs, net);
    }
}

impl CycleInputs {
    pub(super) fn redispatch(&mut self, service: f64, reserve: f64) {
        self.power_service = service;
        self.reserve = reserve;
    }
    pub(super) fn settle(&self, s: &mut MarketState, r: &mut MarketReport, jobs: i32, net: i32) {
        let c = self;
        let emp = r.employment;
        let supply = r.supply.iter().sum::<f64>() / 6.;
        let log = sat((r.logistics - 0.35) / 0.65);
        let demand = 0.24 * sat((r.purchasing - 0.45) / 0.85)
            + 0.20 * emp
            + 0.18 * sat(r.utilization / 1.05)
            + 0.14 * r.supply[GOODS]
            + 0.12 * r.supply[FOOD]
            + 0.08 * sat((r.affordability - 0.55) / 0.65)
            + 0.04 * sat(r.night_activity.unwrap_or(0.55));
        let production =
            c.util * 0.38 + c.fill * 0.20 + log * 0.18 + supply * 0.16 + c.power_service * 0.08;
        let stress = (1. - emp) * 0.34
            + r.pressure * 0.28
            + sat((r.living - 1.) / 0.38) * 0.20
            + (1. - supply) * 0.18;
        let inventory = c.stock.map(|x| sat((x - 0.72) / 0.60)).iter().sum::<f64>() / 3.;
        let supply_stress =
            (1. - supply) * 0.55 + (1. - log) * 0.25 + (1. - c.power_service) * 0.20;
        let capacity = 0.30 * sat(r.vacancies / jobs.max(1) as f64)
            + 0.28 * sat((r.occupancy - 0.92) / 0.08).max(r.pressure)
            + 0.22 * c.overload
            + 0.20 * sat((0.20 - c.reserve) / 0.20);
        let fiscal = 0.50 + net as f64 / (c.taxes.abs() + (net as f64).abs()).max(30.) * 0.50;
        let pulse = fix(
            0.28 * (demand + production)
                + emp * 0.20
                + (1. - stress) * 0.12
                + (1. - supply_stress) * 0.07
                + fiscal * 0.05,
            1e4,
        );
        let now = (demand + production + emp) / 3.;
        let momentum = if s.history.is_empty() {
            0.
        } else {
            fix(
                now - s.history.iter().sum::<f64>() / s.history.len() as f64,
                1e4,
            )
        };
        if s.history.len() == 7 {
            s.history.remove(0);
        }
        // T490 L76529–30 uses the unrounded current observation against
        // seven previously published (four decimal place) components.
        let demand = fix(demand, 1e4);
        let production = fix(production, 1e4);
        s.history.push((demand + production + fix(emp, 1e4)) / 3.);
        let emergency = c.power_service < 0.45 || emp < 0.45 || pulse < 0.25;
        let weak = matches!(s.cycle, 3 | 4);
        let want = if emergency {
            4
        } else if weak
            && pulse > 0.48
            && demand > 0.46
            && production > 0.46
            && emp > 0.70
            && (momentum > 0.008 || pulse > 0.62)
        {
            5
        } else if s.cycle == 5 && momentum > 0.008 && pulse > 0.66 && emp > 0.82 {
            1
        } else if demand > 0.76
            && production > 0.68
            && emp > 0.88
            && (capacity > 0.56 || stress > 0.48)
        {
            2
        } else if pulse < 0.42 || (demand < 0.42 && production < 0.50) || emp < 0.68 {
            4
        } else if pulse < 0.56 || momentum < -0.035 || inventory > 0.67 || supply_stress > 0.62 {
            3
        } else if !weak
            && demand > 0.66
            && production > 0.62
            && emp > 0.82
            && momentum >= -0.020
            && stress < 0.58
        {
            1
        } else {
            0
        };
        if s.grace > 0 || s.cycle == want {
            s.grace = s.grace.saturating_sub(1);
            s.count = 0;
            s.candidate = s.cycle;
        } else {
            s.count = if s.candidate == want { s.count + 1 } else { 1 };
            s.candidate = want;
            let confirm = if emergency {
                3
            } else {
                [6, 7, 7, 5, 7, 6][want as usize]
            };
            if s.count >= confirm {
                s.cycle = want;
                s.count = 0;
            }
        }
        r.desk.pulse = pulse;
        r.desk.strain = fix(stress, 1e4);
        r.indicators = Some([
            demand,
            production,
            fix(supply_stress, 1e4),
            fix(capacity, 1e4),
        ]);
        r.cycle = s.cycle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t793_milestones_and_star_rewards_settle_once() {
        let mut s = MarketState::default();
        assert_eq!(s.awards(49, 2), (0, 0));
        assert_eq!(s.awards(50, 1), (300, 500));
        assert_eq!(s.awards(120, 1), (0, 0));
        let mut loaded: MarketState =
            serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(loaded.valid());
        assert_eq!(loaded.awards(50, 1), (0, 0));
        assert_eq!(loaded.awards(900, 3), (600, 1500));
        assert_eq!(loaded.awards(900, 2), (1000, 0));
        assert_eq!(loaded.awards(900, 3), (1600, 0));
        assert_eq!(loaded.awards(900, 2), (0, 0));
    }
    #[test]
    fn a_home_that_recovers_pays_tax_again_the_same_day() {
        let mut t = Town::blank();
        let i = 5 * t.n + 5;
        t.cells[i] = Cell {
            kind: Home,
            level: 1,
        };
        t.sites.insert(i);
        let s = t.stats();
        let tax = |t: &Town| Census::opening_tax(t, &s, &[], &[i], [0.5, 1., 1.]);
        assert_eq!(
            Census::opening_tax(&t, &s, &[], &[], [0.5, 1., 1.]),
            [0.; 3]
        );
        let [home, shop, works] = tax(&t);
        assert!(home > 0. && shop == 0. && works == 0.);
        // Still ill: nothing to pay.
        t.ailments.insert(i);
        assert_eq!(tax(&t), [0.; 3]);
    }
    #[test]
    fn t482_price_waves_and_trade_quota() {
        assert_eq!(prices(1, 0), [1.063, 1.111, 1.022, 0.969, 0.938, 0.969]);
        assert_eq!(prices(301, 3), [1.144, 1.004, 1.043, 0.883, 1.088, 1.05]);
        let mut q = Quota(4);
        assert_eq!(
            (q.take(-3.), q.take(2.9), q.take(7.), q.take(1.)),
            (0, 2, 2, 0)
        );
    }
    // T508 reprices tomorrow's imports using today's actual supplier mix.
    // T793 H02, ordinary road-only settlement: three steel on the first
    // close, then a meal and two steel. No dependence on map RNG.
    #[test]
    fn t508_actual_imports_reprice_the_next_day_across_a_reload() {
        let mut t = Town::blank();
        t.day = 1;
        t.cash = 1000;
        t.steel = 0;
        let c = Census {
            roads: 24,
            ..Default::default()
        };
        let first = c.settle(&t, 0, 0, |_, _| 0.60, (0, 1., 0.25));
        assert_eq!(first.report.imports, [0, 0, 0, 3, 0, 0]);
        assert_eq!(first.report.import_cost, 9);
        assert_eq!(first.report.local[FOOD], 1.068);
        assert_eq!(first.state.partners.quote(3, 0)[STEEL], 0.859);
        let saved = serde_json::to_string(&first.state).unwrap();
        t.market = serde_json::from_str(&saved).unwrap();
        assert!(t.market.valid());
        t.day += 1;
        t.steel = first.steel;
        let second = c.settle(&t, 8, 0, |_, _| 0.05, (0, 1., 0.25));
        assert_eq!(second.report.imports, [1, 0, 0, 2, 0, 0]);
        assert_eq!(second.report.import_cost, 6);
        assert_eq!(second.steel, 5);
        let quotes = second.state.partners.quote(4, 0);
        assert_eq!((quotes[FOOD], quotes[STEEL]), (1., 0.875));
        // At the same base price, idle partners have no effect.
        t.market.partners = Partners::default();
        let neutral = c.settle(&t, 8, 0, |_, _| 0.05, (0, 1., 0.25));
        assert_eq!(neutral.report.imports, second.report.imports);
        assert_eq!(neutral.report.import_cost, 7);
    }
    #[test]
    fn t512_next_day_rent_uses_local_capacity_gap_and_expires_on_rescan() {
        let mut town = Town::blank();
        let mut stats = town.stats();
        let mut state = MarketState {
            housing_demands: [0.063, 0.068, 0., 0.],
            ..Default::default()
        };
        for (i, density, access) in [(1, 2, 54), (2, 3, 54), (3, 3, 51)] {
            town.cells[i] = Cell {
                kind: Home,
                level: 1,
            };
            town.opportunity_scores.insert(i, access);
            state.plots.insert(i, (density, 0));
            stats.market.land_snapshot.insert(i, 128.);
        }
        assert_eq!(state.housing_adjustment_at(1), 1.);
        state.scan_sites(&town, &stats);
        assert_eq!(state.site_options, BTreeMap::from([(1, 770), (2, 1234)]));
        assert_eq!(state.housing_adjustment_at(3), 1.);
        let mut loaded: MarketState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert!(loaded.valid());
        let cost = loaded.housing_adjustment_at(2) * 1.010447843492019;
        assert!((cost - 1.0235402162001452).abs() < 1e-12);
        loaded.housing_demands = [0.033, 0.038, 0., 0.];
        loaded.scan_sites(&town, &stats);
        assert!(loaded.site_options.is_empty());
        loaded.site_options.insert(1, 10_001);
        assert!(!loaded.valid());
    }
    #[test]
    fn t488_homes_use_current_occupancy_once_for_residents_and_tax() {
        let mut t = Town::blank();
        t.market.occ[0] = 0.94;
        t.market.purchase = 0.68;
        let mut c = Census::default();
        for i in 1..=5 {
            t.cells[i] = Cell {
                kind: Home,
                level: 1,
            };
            t.market.plots.insert(i, (2, 0));
            c.queue_home(&t, i, 8);
        }
        let (service, fumes) = (HashMap::new(), HashMap::new());
        let pop = c.populate(&t, &service, &fumes, true);
        c.land_taxes(&t, &service, &fumes);
        assert_eq!(pop, 30); // 7 * .928 rounds to 6 per home.
        let close = c.settle(&t, pop, 0, |_, _| 0.60, (0, 1., 0.25));
        assert!((close.state.occ[0] - 0.928).abs() < 1e-9);
        assert!((close.report.taxes[0] - 30. * 0.12 * 0.6).abs() < 1e-9);
        assert_eq!(close.report.residents.len(), 5);
    }
    #[test]
    fn t488_local_commute_changes_relative_demand_in_the_same_close() {
        let mut t = Town::blank();
        t.market.occ = [0.976, 0.964, 1., 1.];
        t.market.prices = 1.12;
        t.market.purchase = 0.710;
        let run = |t: &Town| {
            let mut c = Census::default();
            for i in 1..=3 {
                c.queue_home(t, i, 8);
            }
            let pop = c.populate(t, &HashMap::new(), &HashMap::new(), true);
            let close = c.settle(t, pop, 0, |_, _| 0.60, (0, 1., 0.25));
            close.state.housing_demands
        };
        for i in 1..=3 {
            t.cells[i] = Cell {
                kind: Home,
                level: 1,
            };
            t.market.plots.insert(i, (if i == 3 { 3 } else { 2 }, 0));
            t.opportunity_scores.insert(i, 29);
        }
        let baseline = run(&t);
        assert!(baseline[1] > baseline[0]);
        t.commute.insert(1, 0.16);
        t.commute.insert(3, 0.16);
        let local = run(&t);
        assert!(local[0] > local[1]);
    }
    #[test]
    fn t508_trade_availability_keeps_a_meal_and_caps_exports() {
        let mut p = Partners::default();
        p.available[FOOD] = 0.65;
        p.demand[STEEL] = 0.80;
        let mut q = Quota(10);
        assert_eq!(p.buy(&mut q, FOOD, 0.99), 0);
        assert_eq!(p.buy(&mut q, FOOD, 1.), 1);
        assert_eq!(p.buy(&mut q, FOOD, 3.), 1);
        assert_eq!(p.sell(&mut q, STEEL, 3.), 2);
        assert_eq!(q.0, 6);
        assert_eq!(Partners::allocate(2, [1.; 6]), [0, 1, 0, 1, 0, 0]);
        p.available[FOOD] = -1.;
        assert!(!p.valid());
    }
    #[test]
    fn t489_root_payroll_keeps_the_side_of_the_half_cent() {
        assert_eq!(payroll(5. * 0.299), 1.49);
        assert_eq!(payroll(0.125), 0.13);
        assert_eq!(labor_rate(payroll(36.66999999999999), 40), 0.9168);
    }
    #[test]
    fn t489_public_jobs_use_remaining_staff_and_an_empty_sector_is_ready() {
        let t = Town::blank();
        let mut c = Census::default();
        let empty = c.settle(&t, 0, 0, |_, _| 0.60, (0, 1., 0.25));
        assert_eq!(empty.report.public_staff_fill, Some(1.));
        c.staff.listed = 8;
        c.firms.push(("factory", 0, 7, 4));
        // 10 residents -> 6 workers, two private employees, four public.
        let mut s = c.settle(&t, 10, 0, |_, _| 0.60, (0, 1., 0.25));
        assert_eq!(s.report.public_staff_fill, Some(0.5));
        s.cycle(0);
        assert!(s.report.indicators.unwrap().iter().all(|v| v.is_finite()));
    }

    #[test]
    fn t481_empty_market_matches_both_h02_first_closes() {
        // Local reference capture of 24 roads and 88 empty zones for seeds
        // 777 and 22. Day 2: signed R=.18775, C=-.5, I=0, no opening staff.
        for seed in [777, 22] {
            let t = Town::generate(72, seed, 1);
            let c = Census {
                roads: 24,
                ..Census::default()
            };
            let close = c.settle(&t, 0, 0, |_, _| 0.60, (0, 1., 0.25));
            let r = &close.report;
            assert_eq!((r.workers, r.employed, r.wage), (1, 0., 0.55));
            assert_eq!((r.goods_cap, r.capacity, r.retail_capacity), (60, 3, 0.));
            assert_eq!(close.demand(&t, 0, 60, 20), [59, 25, 50]);
            assert_eq!(r.imports[STEEL], 3);
            assert_eq!(r.import_cost, 9);
        }
    }
    #[test]
    fn t482_imports_prioritize_meals_and_respect_insolvency() {
        let mut t = Town::generate(72, 777, 1);
        t.steel = 12; // prefill the safety stock so surplus capacity can feed factories
        let c = Census {
            roads: 16,
            industry: 2,
            commerce: 2,
            ..Census::default()
        };
        let a = c.settle(&t, 20, 0, |_, _| 0.60, (0, 1., 0.25));
        assert_eq!(a.report.imports, [2, 0, 0, 0, 0, 1]);
        assert_eq!(
            (a.report.goods_made, a.goods, a.report.remaining),
            (2, 1, 0)
        );
        assert_eq!(a.report.import_cost, 5);
        t.cash = -1;
        let b = c.settle(&t, 20, 0, |_, _| 0.60, (0, 1., 0.25));
        assert_eq!(b.report.imports, [2, 1, 0, 0, 0, 0]);
        assert_eq!(
            (b.report.goods_made, b.goods, b.report.remaining),
            (0, 0, 0)
        );
        assert_eq!(b.report.import_cost, 6);
        t.market.ordered_food = 2;
        let next = c.settle(&t, 20, 0, |_, _| 0.60, (0, 1., 0.25));
        assert_eq!(next.report.imports[FOOD], 0);
        assert_eq!(next.state.ordered_food, 0);
    }
    #[test]
    fn t481_warehouse_saturation_and_last_day_signal() {
        let mut state = MarketState {
            ready: true,
            capacity: 1.,
            purchase: 0.8,
            retail: 0.9,
            goods_ratio: 1.,
            multiplier: 0.7,
            ..Default::default()
        };
        state.supply[GOODS] = 0.9;
        let r = MarketReport {
            employment: 0.95,
            wage: 1.1,
            ..Default::default()
        };
        assert_eq!(state.demand(&r, 6, 2, 60, 1, 0)[1..], [56, 29]);
        state.capacity = 0.;
        assert_eq!(state.demand(&r, 6, 2, 60, 1, 0)[1..], [75, 29]);
    }
    #[test]
    fn t490_recession_confirmed_only_after_grace_and_replays() {
        let mut t = Town::generate(72, 777, 1);
        t.disasters = false;
        for _ in 0..23 {
            t.tick();
        }
        assert_eq!((t.market.cycle, t.market.count), (0, 2));
        let mut loaded: Town = serde_json::from_slice(&serde_json::to_vec(&t).unwrap()).unwrap();
        assert!(loaded.validate());
        loaded.tick();
        t.tick();
        assert_eq!(loaded.market.cycle, 4);
        assert_eq!(
            serde_json::to_vec(&loaded).unwrap(),
            serde_json::to_vec(&t).unwrap()
        );
        loaded.market.occ[0] = 1.5;
        assert!(!loaded.validate());
    }
}
