use super::*;

pub(super) const POLICE: u8 = 1;
pub(super) const FIRE: u8 = 2;
const SCHOOL: u8 = 4;
pub(super) const CLINIC: u8 = 8;
const GREEN: u8 = 16;

fn pollution_source(k: Kind, level: u8) -> Option<(usize, f64)> {
    match k {
        Factory if level > 0 => Some((5, 30.)),
        Power => Some((6, 40.)),
        _ => match k.id() {
            "dump" => Some((5, 26.)),
            "airport" => Some((6, 34.)),
            "wasteIncinerator" => Some((7, 44.)),
            "crematorium" => Some((2, 8.)),
            "megaport" => Some((8, 40.)),
            "gaswell" => Some((4, 22.)),
            "fertplant" => Some((3, 14.)),
            "fuelDepot" => Some((4, 18.)),
            "gasDepot" => Some((4, 14.)),
            "bulkTerminal" => Some((5, 18.)),
            "containerPort" => Some((6, 20.)),
            "brewery" => Some((3, 12.)),
            "wind" => Some((3, 12.)),
            "gasPlant" => Some((6, 22.)),
            "biomass" => Some((4, 15.)),
            _ => None,
        },
    }
}

// L90591–90612, L93257, L107397. A review samples its centre even if
// the tile is not zoned. It also sees emitters built after the morning
// appraisal. Query just these centres instead of allocating another grid.
fn survey_pollution(t: &Town, center: usize) -> u8 {
    let mut total = 0_u8;
    let mut trees = 0_u8;
    for j in around(center, t.n, 1, 8) {
        let c = t.cells[j];
        let d = (center % t.n)
            .abs_diff(j % t.n)
            .max((center / t.n).abs_diff(j / t.n));
        if d <= 2 && c.kind == Tree {
            trees += 1;
        }
        if let Some((radius, strength)) = pollution_source(c.kind, c.level)
            && d <= radius
        {
            let value = (strength * (1. - d as f64 / (radius + 1) as f64)).round() as u8;
            total = total.saturating_add(value);
        }
    }
    let clean = (f32::from(total.saturating_sub(trees * 2)) * t.policy.pollution).round() as u8;
    if t.recovery.leaks.contains_key(&center) {
        clean.saturating_add(60)
    } else {
        clean
    }
}

// L92863 and L93229: the HUD reports the census taken before new
// construction. Keep that report through a native save and reload. The
// utility maps and job sites used by the next simulation step remain live.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct CensusClose {
    day: u32,
    pop: i32,
    jobs: i32,
    shops: i32,
    happy: i32,
    demand: [i32; 3],
    workers: i32,
    employed: f64,
    vacancies: f64,
    employment: f64,
    wage: f64,
    retail: f64,
    purchasing: f64,
    rating: Option<u8>,
    #[serde(default)]
    finance: Option<(i32, [f64; 3])>,
    #[serde(default)]
    staffing: Option<f64>,
    #[serde(default)]
    indicators: Option<[f64; 4]>,
    #[serde(default)]
    active_positions: BTreeMap<usize, f64>,
    #[serde(default)]
    residents: BTreeMap<usize, i32>,
}
impl CensusClose {
    pub(super) fn valid(&self, day: u32, area: usize) -> bool {
        self.staffing.is_none_or(|q| (0.0..=1.).contains(&q))
            && self
                .indicators
                .is_none_or(|scores| scores.iter().all(|v| v.is_finite() && v.abs() <= 1e6))
            && self
                .finance
                .is_none_or(|(_, tax)| tax.iter().all(|v| v.abs() <= 1e12))
            && self
                .active_positions
                .iter()
                .all(|(&i, &n)| i < area && (0.0..=1e7).contains(&n))
            && self
                .residents
                .iter()
                .all(|(&i, &n)| i < area && (0..=1_000_000).contains(&n))
            && self.day <= day
            && [self.pop, self.jobs, self.shops, self.workers]
                .iter()
                .all(|i| (0..=1_000_000_000).contains(i))
            && self
                .demand
                .iter()
                .chain([&self.happy])
                .all(|i| (0..=100).contains(i))
            && self.rating.is_none_or(|v| v <= 5)
            && [self.employed, self.vacancies, self.retail]
                .iter()
                .all(|v| (0.0..=1e10).contains(v))
            && [self.employment, self.wage, self.purchasing]
                .iter()
                .all(|v| (0.0..=10.).contains(v))
    }
    fn new(day: u32, s: &Stats) -> Self {
        let m = &s.market;
        Self {
            day,
            pop: s.pop,
            jobs: s.jobs,
            shops: s.shops,
            happy: s.happy,
            demand: s.demand,
            workers: m.workers,
            employed: m.employed,
            vacancies: m.vacancies,
            employment: m.employment,
            wage: m.wage,
            retail: m.retail_capacity,
            purchasing: m.purchasing,
            rating: m.rating,
            finance: Some((s.income, m.taxes)),
            staffing: m.public_staff_fill,
            indicators: m.indicators,
            active_positions: m.active_positions.clone(),
            residents: m.residents.clone(),
        }
    }
}
struct Day {
    cycle: market::CycleInputs,
    accounts: market::Payroll,
    city_happy: f64,
    home_happy: HashMap<usize, f64>,
    pressure: [f64; 3],
    opening_rates: [f64; 3],
    tax_lots: Vec<(usize, usize, f64)>,
    gross: f64,
    operating: i64,
    stats: Stats,
    food: i32,
    goods: i32,
    waste: i32,
    fuel: i32,
    steel: i32,
    market: MarketState,
    accelerated: Vec<usize>,
}

fn percent(x: i32, y: i32) -> i32 {
    if y <= 0 {
        0
    } else {
        ((x as i64 * 100) / y as i64).clamp(0, 100) as i32
    }
}
fn scale(value: i32, pct: i32) -> i32 {
    (value as i64 * pct as i64 / 100).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}
pub(super) fn roll(seed: u32, day: u32, i: usize) -> u32 {
    let mut h = seed
        .wrapping_add(day.wrapping_mul(0x9e3779b9))
        .wrapping_add(i as u32);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    h ^ (h >> 16)
}

#[path = "comfort.rs"]
mod comfort;
#[path = "market.rs"]
mod market;
#[cfg(test)]
use market::active_commerce;
pub use market::{MarketReport, MarketState};

// L93700. Carry fractional cents between settlements. The displayed balance
// uses Math.round, including its tie toward positive infinity for a loss.
fn cash_carry(cents: f64) -> (i32, f64) {
    let whole = ((cents + 50.) / 100.).floor();
    (whole as i32, cents - whole * 100.)
}

#[test]
fn closing_tax_preserves_subcent_carry_and_negative_ties() {
    assert_eq!(cash_carry(-50.), (0, -50.));
    assert_eq!(cash_carry(150.), (2, -50.));
    let (mut total, mut residual) = (0, 0.);
    for _ in 0..100 {
        let (change, next) = cash_carry(residual + 0.501);
        total += change;
        residual = next;
    }
    assert_eq!(total, 1);
    assert!((residual + 49.9).abs() < 1e-10);
}

pub(crate) struct ClosingSurvey {
    openings: Vec<usize>,
    accounts: market::Payroll,
    census: Stats,
    previous: MarketState,
    redispatched: bool,
}

impl Town {
    pub(crate) fn book_transport(&mut self, amount: f64) -> i32 {
        if self.sandbox || amount == 0. {
            return 0;
        }
        let (delta, remainder) = cash_carry(self.market.remainder + amount * 100.);
        self.market.remainder = remainder;
        self.cash = self.cash.saturating_add(delta);
        if self.n == N {
            self.cash = self.cash.max(0);
        }
        delta
    }
    pub(crate) fn opportunity(&self, i: usize) -> f64 {
        f64::from(self.opportunity_scores.get(&i).copied().unwrap_or_default()) / 100.
    }
    pub(crate) fn born_today(&self, i: usize) -> bool {
        self.established.get(&i) == Some(&self.day)
    }
    pub fn season(&self) -> usize {
        match (self.day.saturating_sub(1)) % 360 {
            0..=99 => 0,
            100..=199 => 1,
            200..=299 => 2,
            _ => 3,
        }
    }

    pub(crate) fn reported_stats(&self) -> Stats {
        let mut s = self.stats();
        if let Some(c) = self.close.as_ref().filter(|c| c.day == self.day) {
            s.pop = c.pop;
            s.jobs = c.jobs;
            s.shops = c.shops;
            s.happy = c.happy;
            s.demand = c.demand;
            let m = &mut s.market;
            m.workers = c.workers;
            m.employed = c.employed;
            m.vacancies = c.vacancies;
            m.employment = c.employment;
            m.wage = c.wage;
            m.retail_capacity = c.retail;
            m.purchasing = c.purchasing;
            m.rating = c.rating;
            if let Some((income, taxes)) = c.finance {
                s.income = income;
                m.taxes = taxes;
            }
            m.public_staff_fill = c.staffing;
            m.indicators = c.indicators;
            m.active_positions.clone_from(&c.active_positions);
            m.residents.clone_from(&c.residents);
        }
        s
    }

    pub fn stats(&self) -> Stats {
        let mut view = self.evaluate(false).stats;
        // L75131–35: the untouched market is neutral before the first
        // settlement. Do not leak the next payroll into this preview.
        if self.n != N && self.day == 1 && !self.market.ready && view.pop == 0 && view.jobs == 0 {
            view.market.public_staff_fill = None;
            view.market.workers = 0;
            view.market.employment = 1.;
            view.market.wage = 1.;
            view.market.purchasing = 1.;
            view.market.living = 1.;
        }
        view
    }

    fn evaluate(&self, closing: bool) -> Day {
        let classic = self.n == N;
        let season = self.season();
        let grid = self.supply();
        let (mut pop, mut retail, mut industry, mut shops, mut stores, mut parks, mut outages) =
            (0, 0, 0, 0, 0, 0, 0);
        let (mut health, mut safety, mut schooling, mut covered, mut homes, mut seats) =
            (0, 0, 0, 0, 0, 0);
        let (mut tourists, mut beds, mut disposal, mut mobility) = (0, 0, 0, grid.transport);
        let policy = &self.policy;
        let mut census = market::Census::default();
        let mut cost = 0_i64; // hundredths of a coin
        let mut coverage: HashMap<usize, u8> = HashMap::new();
        let mut fumes: HashMap<usize, u8> = HashMap::new();
        let mut residential = Vec::new();
        for i in self.occupied() {
            let Cell { kind: k, level } = self.cells[i];
            let lv = level as usize;
            if !classic {
                census.record(self, i, grid.powered.contains(&i), grid.served[i]);
            }
            if k.is_road() {
                cost += if classic {
                    100
                } else {
                    match k.road_cap() {
                        1 => 1,
                        2 => 2,
                        4 => 5,
                        8 => 12,
                        _ => 35,
                    }
                };
                continue;
            }
            if matches!(k, Shop | Office) {
                stores += 1;
            }
            if k == Home {
                residential.push(i);
            }
            if k.zone().is_some() && (classic || level > 0) && !grid.served[i] {
                outages += 1;
            }
            // L90591–90612. Polluting sites keep their footprint even
            // when a shortage disconnects them. Distance is Chebyshev.
            if !classic {
                let src = pollution_source(k, level);
                if let Some((radius, strength)) = src {
                    for j in around(i, self.n, 1, radius)
                        .filter(|&j| self.cells[j].kind.zone().is_some())
                    {
                        let d = (i % self.n)
                            .abs_diff(j % self.n)
                            .max((i / self.n).abs_diff(j / self.n));
                        let value =
                            (strength * (1. - d as f64 / (radius + 1) as f64)).round() as u8;
                        let f = fumes.entry(j).or_default();
                        *f = f.saturating_add(value);
                    }
                }
            }
            if k.zone().is_some() && !grid.powered.contains(&i) {
                continue;
            }
            let mut mask = 0;
            let mut radius = 0;
            let mut pollution = 0;
            match k {
                Home => {
                    let cap = if let Some(&size) = self.towers.get(&i) {
                        if !grid.served[i] {
                            0
                        } else if size == 2 {
                            248
                        } else {
                            656
                        }
                    } else if classic {
                        level as i32 * 4
                    } else {
                        // L76386–89, L92863: a basic home only requires power for occupancy.
                        [0, 8, 22, 54][lv]
                    };
                    if classic {
                        pop += cap;
                    } else {
                        census.queue_home(self, i, cap);
                    }
                }
                Shop | Office if level > 0 => {
                    let jobs = if let Some(&size) = self.towers.get(&i) {
                        if !grid.served[i] {
                            0
                        } else if size == 2 {
                            175
                        } else {
                            462
                        }
                    } else if classic {
                        level as i32 * 4
                    } else {
                        [0, 5, 14, 38][lv]
                    };
                    retail += if k == Office { jobs * 3 / 2 } else { jobs };
                    if k == Shop && jobs > 0 {
                        shops += 1;
                    }
                }
                Factory if level > 0 => {
                    industry += if classic {
                        level as i32 * 7
                    } else {
                        [0, 7, 20, 48][lv]
                    };
                    pollution = level * 8;
                }
                Power => {
                    cost += if classic { 600 } else { 400 };
                    pollution = 18;
                }
                Tower => cost += if classic { 400 } else { 300 },
                Park => {
                    cost += if classic { 200 } else { 50 };
                    if grid.served[i] {
                        parks += 1;
                        mask = GREEN;
                        radius = 5;
                    }
                }
                Project(_) => {
                    let Some(e) = k.entry() else { continue };
                    cost += e.upkeep as i64 * 100;
                    if !grid.served[i] {
                        continue;
                    }
                    let v = e.value.max(0);
                    match e.class {
                        Class::Health => {
                            mask = CLINIC;
                            radius = v;
                        }
                        Class::Safety => {
                            mask = match e.id {
                                "fire"
                                | "fireHQ"
                                | "fireStation2"
                                | "edwardianFireStation"
                                | "centralBrigadeHQ014"
                                | "fireApplianceGarage014"
                                | "firewatch" => FIRE,
                                "police" | "policeBox" | "boroughPolice" => POLICE,
                                "disasterCenter" | "shelterPark" | "disasterRadar" => FIRE | POLICE,
                                _ => 0,
                            };
                            radius = v;
                        }
                        Class::Education => {
                            seats += if policy.school_lunch && e.id == "school" {
                                v * 5 / 4
                            } else {
                                v
                            };
                            radius = if e.id == "library" { 6 } else { 8 };
                            mask = SCHOOL;
                        }
                        Class::Waste if !matches!(e.id, "sewage" | "advancedSewage") => {
                            disposal += v
                        }
                        Class::Housing => {
                            if classic {
                                pop += v;
                            } else {
                                census.queue_home(self, i, v);
                            }
                            residential.push(i);
                        }
                        Class::Office => retail += v,
                        Class::Commerce => {
                            retail += v;
                            shops += 1;
                        }
                        Class::Industry => {
                            industry += v;
                            pollution = 12;
                        }
                        Class::Park => {
                            parks += 1;
                            mask = GREEN;
                            radius = v;
                        }
                        Class::Transit => mobility += v,
                        Class::Culture | Class::Tourism => {
                            if matches!(
                                e.id,
                                "guesthouse" | "hotel" | "resort" | "hostel" | "stationHotel009"
                            ) {
                                beds += v;
                            } else {
                                tourists += v;
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            if mask != 0 {
                let r = radius.clamp(1, 20) as usize;
                for j in around(i, self.n, k.size(), r) {
                    if self.cells[j].kind.zone().is_some()
                        || self.cells[j]
                            .kind
                            .entry()
                            .is_some_and(|e| e.class == Class::Housing)
                    {
                        *coverage.entry(j).or_default() |= mask;
                    }
                }
            }
            if pollution > 0 && classic {
                pollution = (pollution as f32 * policy.pollution).round() as u8;
                for j in around(i, self.n, k.size(), 4) {
                    if self.cells[j].kind.zone().is_none() {
                        continue;
                    }
                    let dist =
                        (i % self.n).abs_diff(j % self.n) + (i / self.n).abs_diff(j / self.n);
                    let f = fumes.entry(j).or_default();
                    *f = f.saturating_add(pollution.saturating_sub((dist * 3) as u8));
                }
            }
        }
        if !classic {
            for (&i, f) in &mut fumes {
                let trees = around(i, self.n, 1, 2)
                    .filter(|&j| self.cells[j].kind == Tree)
                    .count();
                *f = (f32::from(f.saturating_sub((trees * 2) as u8)) * policy.pollution).round()
                    as u8;
            }
        }
        for i in self.recovery.leaks.keys() {
            let entry = fumes.entry(*i).or_default();
            *entry = entry.saturating_add(60);
        }
        let mut exposure = 0;
        for &i in &residential {
            homes += 1;
            let mask = coverage.get(&i).copied().unwrap_or(0);
            covered += mask.count_ones() as i32;
            safety += (mask & (POLICE | FIRE)).count_ones() as i32;
            health += i32::from(mask & CLINIC != 0);
            schooling += i32::from(mask & SCHOOL != 0);
            exposure += fumes.get(&i).copied().unwrap_or(0) as i32;
        }
        let health = percent(health, homes);
        let base_safety = percent(safety, homes * 2);
        let safety =
            (100 - ((100 - base_safety) as f32 * policy.crime).round() as i32).clamp(0, 100);
        let seats = (seats as f32 * policy.education).round() as i32;
        mobility = (mobility as f32 * policy.transit).round() as i32;
        if self.hazard_days[8] > 0 {
            mobility /= 2;
        }
        if !classic {
            pop = census.populate(self, &coverage, &fumes, closing);
        }
        let education = percent(schooling, homes).min(percent(seats, pop / 5 + 1));
        let jobs = retail + industry;
        let traffic = percent(pop.min(jobs) + tourists / 4, (grid.roads + mobility) * 8);
        tourists =
            scale(tourists + parks * 2, [100, 130, 120, 85][season]).min(beds + pop / 4 + mobility);
        tourists = (tourists as f32 * policy.tourism).round() as i32;
        if self.weather == 3 {
            tourists /= 2;
        }

        census.land_taxes(self, &coverage, &fumes);
        let coverage_score = percent(covered, homes * 5);
        let mut moods = comfort::Moods::new(self, pop, disposal, season);
        let mut occupied = 0;
        let mut school_homes = 0;
        let mut fire_cover = 0;
        let mut developed = 0;
        if !classic {
            for i in self.occupied() {
                let c = self.cells[i];
                let mask = coverage.get(&i).copied().unwrap_or_default();
                if c.kind.zone().is_some() && c.level > 0 {
                    developed += 1;
                    if mask & FIRE != 0 {
                        fire_cover += 1;
                    }
                }
                if c.kind != Home || c.level == 0 || self.towers.contains_key(&i) {
                    continue;
                }
                occupied += 1;
                school_homes += i32::from(mask & SCHOOL != 0);
                moods.add(
                    i,
                    comfort::HomeInput {
                        land: market::land_at(self, i, &coverage, &fumes),
                        pollution: fumes.get(&i).copied().unwrap_or_default(),
                        powered: grid.powered.contains(&i),
                        served: grid.served[i],
                        sewer: grid.sewer.contains(&i),
                    },
                );
            }
            cost += grid.operating_cents;
        }
        let mut garbage_ratio = 0.;
        let mut close = census.settle(
            self,
            pop,
            tourists,
            |report, staff| {
                moods.loads(&report.residents, &report.active_positions);
                garbage_ratio = moods.collect_waste(staff);
                moods.before_meals()
            },
            (education, grid.power_service, grid.reserve_margin),
        );
        if closing && !classic {
            close.state.night_mood =
                night::feedback(self, &mut close.report, grid.night_coverage, tourists);
            close.state.safety_last_night = close.report.night_safety;
        }
        let jobs = if classic { jobs } else { close.jobs };
        let (food, goods, steel, fuel, steel_used) = if classic {
            let food = (self.food - (pop + 9) / 10 + 3).min(self.food).max(0);
            let goods = (self.goods + industry / 5 - (retail + 9) / 10).clamp(0, 100);
            (food, goods, self.steel, self.fuel, 0)
        } else {
            (
                close.food,
                close.goods,
                close.steel,
                close.fuel,
                close.steel_used,
            )
        };
        let sales = close.report.exports.iter().sum();
        let food_sales = close.report.exports[0];
        let generated = if classic {
            (pop + 49) / 50 + industry / 20
        } else {
            ((pop as f64 * 0.05 + close.industrial_employed * 0.08) * f64::from(policy.garbage))
                .round() as i32
        };
        let waste = (self.waste + generated - disposal).clamp(0, 100_000_000);
        let pollution = (exposure / homes.max(1) + waste / 15 - parks).clamp(0, 100);
        let (city_happy, home_happy) = moods.meals(close.food_served_ratio, tourists);
        let happy = if classic {
            (60 + (parks * 5).min(20) + (shops * 3).min(12) - (pop - jobs).max(0) - outages * 4
                + policy.happy)
                .clamp(0, 100)
        } else {
            (city_happy * 100.).round() as i32
        };
        if !classic {
            // L93747–76. The grade is shared with goals and the HUD.
            let fire = if developed == 0 {
                1.
            } else {
                fire_cover as f64 / developed as f64
            };
            let school = if occupied == 0 {
                1.
            } else {
                school_homes as f64 / occupied as f64
            };
            let employment = (jobs as f64 / (pop as f64 * 0.60).max(1.)).min(1.);
            let sanitation = (10. - (garbage_ratio - 1.).max(0.) * 20.).max(0.);
            let score =
                happy as f64 * 0.4 + employment * 25. + fire * 15. + sanitation + school * 10.;
            close.report.rating = Some(if pop < 50 {
                0
            } else {
                ((score / 18.).floor() as u8).min(5)
            });
        }
        let points =
            ((pop + (happy - 60) * 4 + coverage_score * 8) as f32 * policy.points).round() as i32;
        let rank = self
            .high_rank
            .max(RANKS.partition_point(|&r| r <= points) as i32);
        // L93671–74. The event multiplies gross receipts before maintenance.
        // Market revenue is in cents and already nets out the import bill.
        let gross = close.revenue / 100. + f64::from(close.report.import_cost);
        let income = if classic {
            scale(pop + 2 * pop.min(jobs) + 2 * shops, self.tax) - (cost / 100) as i32
        } else {
            // L93700: carry fractions across days; round the displayed balance.
            let cents = close.revenue + (self.event_income(gross) - gross) * 100. - cost as f64
                + self.market.remainder;
            let (whole, balance) = cash_carry(cents);
            close.state.remainder = balance;
            whole.clamp(-1_000_000_000, 1_000_000_000)
        } - self.installment.min(self.debt)
            - policy.daily_cost;
        // Display range 0..100 represents -1..1 in the demand model.
        let pressure = close.pressure(self, pop, city_happy, stores);
        let demand = if classic {
            [
                (32 + jobs * 3 - pop * 2 + parks * 2).clamp(0, 100),
                (pop * 5 - shops * 15).clamp(0, 100),
                (15 + pop * 3 - jobs * 2).clamp(0, 100),
            ]
        } else {
            pressure.map(market::bar)
        };
        if !closing {
            close.cycle(income);
        }
        Day {
            cycle: close.cycle,
            accounts: close.accounts,
            city_happy,
            home_happy,
            pressure,
            opening_rates: close.opening_rates,
            tax_lots: close.tax_lots,
            gross,
            operating: grid.operating_cents,
            market: close.state,
            accelerated: close.accelerated,
            stats: Stats {
                market: close.report,
                export: sales,
                food_sales,
                steel_used,
                pop,
                jobs,
                happy,
                income,
                power: grid.power,
                water: grid.water,
                demand,
                served: grid.served,
                shops,
                rank,
                pollution,
                health,
                education,
                safety,
                traffic,
                tourists,
                coverage,
                fumes,
                powered: grid.powered,
                sewer: grid.sewer,
            },
            food,
            goods,
            waste,
            steel,
            fuel,
        }
    }

    pub(super) fn note(&mut self, text: &str) {
        if self.events.len() >= 24 {
            self.events.remove(0);
        }
        self.events.push(format!("第 {} 天　{}", self.day, text));
    }

    pub fn borrow(&mut self) -> bool {
        if self.debt != 0 || self.sandbox {
            return false;
        }
        let bank = self.occupied().any(|i| self.cells[i].kind.id() == "bank");
        let (principal, days, daily) = if bank {
            (5000, 40, 150)
        } else {
            (2000, 20, 120)
        };
        self.cash = self.cash.saturating_add(principal);
        self.debt = days * daily;
        self.installment = daily;
        self.note(&format!("貸款入帳 {principal}，分 {days} 天償還"));
        true
    }
    pub fn repay(&mut self) -> bool {
        if self.debt <= 0 || self.cash < self.debt {
            return false;
        }
        self.cash -= self.debt;
        self.debt = 0;
        self.installment = 0;
        self.note("已提前清償貸款");
        true
    }
    fn growth(&mut self, d: &Day) -> Vec<usize> {
        let classic = self.n == N;
        let s = &d.stats;
        let mut zones: Vec<_> = self
            .occupied()
            .filter(|&i| self.cells[i].kind.zone().is_some())
            .collect();
        if !classic {
            let mut developed = Vec::new();
            zones.retain(|&i| {
                if self.cells[i].level > 0 {
                    developed.push(i);
                    return false;
                }
                !self.recovery.ruins.contains(&i)
                    && !self.recovery.craters.contains(&i)
                    && around(i, self.n, 1, 2).any(|j| {
                        s.served[j]
                            && self.cells[j].kind.is_road()
                            && self.cells[j].kind.id() != "hwy"
                    })
            });
            // Empty sites shuffle independently of the row-ordered upgrade pass.
            for i in (1..zones.len()).rev() {
                let j = (self.sequence.unit() * (i + 1) as f64) as usize;
                zones.swap(i, j);
            }
            zones.extend(developed);
        }
        #[cfg(test)]
        let trace = std::env::var_os("GLIMMER_H02_STAGES").is_some();
        // T326 tests a normalized hash modulo 100 against 70. This
        // comparison is always true and does not consume a simulation draw.
        if !classic {
            if self.immigration > 0 {
                self.immigration -= 1;
            } else if s.pop > 150
                && self.day.is_multiple_of(45)
                && d.city_happy > 0.68
                && d.pressure[0] > 0.2
            {
                self.immigration = 6;
            }
        }
        let growth = self.market.growth_modifier();
        #[cfg(test)]
        if trace {
            println!(
                "GROWTH,{},{},{growth},{},{},{}",
                self.seed, self.day, d.pressure[0], d.pressure[1], d.pressure[2]
            );
        }
        let mut new = Vec::with_capacity(3);
        for i in zones {
            let land = market::land_at(self, i, &s.coverage, &s.fumes);
            let c = &mut self.cells[i];
            let z = c.kind.zone().unwrap_or(0);
            let demand = s.demand[if z == 3 { 1 } else { z }];
            if classic {
                if s.served[i]
                    && c.level < 3
                    && demand > 0
                    && (self.day % 3 + (i % 3) as u32).is_multiple_of(3)
                {
                    c.level += 1;
                }
                continue;
            }
            let pressure = d.pressure[if z == 3 { 1 } else { z }];
            if c.level >= 3
                || self.recovery.fires.contains_key(&i)
                || (c.level > 0 && !s.powered.contains(&i))
            {
                continue;
            }

            let flags = d.stats.coverage.get(&i).copied().unwrap_or(0);
            if c.level == 0 {
                if new.len() >= 3 {
                    continue;
                }
                let chance = self.sequence.unit();
                // L93228–49. Apply the housing demographic and happiness
                // modifiers before the low-happiness threshold.
                let mood = d.city_happy;
                let home = c.kind == Home;
                let office = c.kind == Office;
                let hf = if home {
                    (mood + 0.25).clamp(0.30, 1.)
                } else {
                    1.
                };
                let mut p = 0.10 * (1. + 0.60 * pressure * hf) * (1. + (land - 128.) / 128. * 0.40);
                if home {
                    p *= (1.
                        + (mood - 0.62) * 0.55
                        + if self.immigration > 0 { 0.4 } else { 0. }
                        + growth)
                        .clamp(0.60, 1.60);
                    if mood < 0.40 {
                        p *= 0.50;
                    }
                }
                if office {
                    p *= 1.35;
                }
                if pressure < -0.5 {
                    p = 0.;
                }
                #[cfg(test)]
                if trace {
                    println!(
                        "TRIAL,{},{},{},{},{land},{mood},{},{},{}",
                        self.seed,
                        self.day,
                        i,
                        z + 1,
                        p,
                        chance,
                        self.sequence.state
                    );
                }
                if chance >= p {
                    continue;
                }
                new.push(i);
            } else {
                let old = self.established.get(&i).copied().unwrap_or(0);
                if self.day.saturating_sub(old) + u32::from(c.level == 1) <= 14
                    || pressure <= 0.15
                    || (c.kind == Home
                        && d.home_happy.get(&i).copied().unwrap_or(d.city_happy) <= 0.45)
                {
                    continue;
                }
                if c.level == 1 && flags & POLICE == 0 {
                    continue;
                }
                if c.level == 2
                    && (!s.served[i]
                        || flags & SCHOOL == 0
                        || s.fumes.get(&i).is_some_and(|&v| v >= 15)
                        || (s.pop >= 500 && !s.sewer.contains(&i)))
                {
                    continue;
                }
                let p = if flags & SCHOOL != 0 && c.kind == Home {
                    560
                } else {
                    350
                };
                let land_boost = 1. + (land - 128.) / 128. * if c.level == 2 { 0.8 } else { 0.4 };
                if self.sequence.unit() * 10000.
                    >= f64::from(p as f32 * self.policy.growth) * land_boost.clamp(0.2, 1.8)
                {
                    continue;
                }
            }
            self.styles.insert(i, (self.sequence.unit() * 12.) as u8);
            c.level += 1;
            self.established.insert(i, self.day);
        }
        new
    }

    pub fn tick(&mut self) {
        if let Some(survey) = self.tick_before_survey() {
            self.finish_survey(survey, BTreeMap::new(), BTreeMap::new());
        }
    }

    // L92909 precedes T505–510. Use the latest T491 map and today's
    // payroll, but keep the pay bands that were set at the start of the day.
    pub(crate) fn finish_survey(
        &mut self,
        mut survey: ClosingSurvey,
        access: BTreeMap<usize, [u8; 5]>,
        parking: BTreeMap<usize, u8>,
    ) {
        survey.census.market.access_snapshot = access;
        survey.census.market.parking_snapshot = parking;
        let mut next = std::mem::replace(&mut self.market, survey.previous);
        if survey.redispatched {
            let view = &mut survey.census;
            // The live census is recomputed only for the financial survey.
            // T489 already published the morning totals in CensusClose.
            let pay = &mut view.market;
            pay.workers = (f64::from(view.pop) * 0.60).round() as i32;
            pay.employed = survey.accounts.iter().map(|q| q.2).sum();
            pay.vacancies = (f64::from(view.jobs) - pay.employed).max(0.);
            view.market
                .residents
                .retain(|i, _| view.powered.contains(i));
            view.market
                .active_positions
                .retain(|i, _| view.powered.contains(i));
            for &(i, _, employed, _) in &survey.accounts {
                if survey.openings.contains(&i) && employed > 0. {
                    view.market.active_positions.insert(i, employed);
                }
            }
        }
        next.balance(self, &survey.census, &survey.openings, &survey.accounts);
        self.market = next;
    }

    pub(crate) fn tick_before_survey(&mut self) -> Option<ClosingSurvey> {
        // T493 advances work on the incoming day before dispatch.
        self.repair_for_day(self.day.saturating_add(1));
        if self.n != N {
            self.step_event(self.close.as_ref().map_or(0, |last| last.pop));
        }
        #[cfg(test)]
        self.trace_draws(0);
        self.forecast();
        #[cfg(test)]
        self.trace_draws(10);
        self.roll_commute();
        self.age_deaths();
        let mut d = self.evaluate(true);
        let s = &d.stats;
        // The morning inspection must still show zero tax for a suspended
        // home. Keep its assessed value separately if it can reopen today.
        let suspended: Vec<_> = s
            .market
            .residents
            .iter()
            .filter_map(|(&i, &people)| {
                if !self.tax_suspended(i)
                    || self.cells[i].kind != Home
                    || self.towers.contains_key(&i)
                {
                    return None;
                }
                let wealth = self.market.plots.get(&i).map_or(1, |p| p.1 as usize);
                let land = market::land_at(self, i, &s.coverage, &s.fumes);
                Some((
                    i,
                    f64::from(people)
                        * [0.60, 1., 1.50][wealth]
                        * (1. + (land - 128.) / 128. * 0.15),
                ))
            })
            .collect();
        self.cash = self.cash.saturating_add(s.income);
        if self.n == N {
            self.cash = self.cash.max(0);
        }
        if self.debt > 0 {
            self.debt = (self.debt - self.installment).max(0);
            if self.debt == 0 {
                self.installment = 0;
                self.note("貸款已還清");
            }
        }
        if self.n != N && !self.sandbox {
            let rating = s.market.rating.unwrap_or_default();
            let (milestone, stars) = d.market.awards(s.pop, rating);
            if milestone > 0 {
                self.note(&format!("人口里程碑獎勵 ${milestone}"));
            }
            if stars > 0 {
                self.note(&format!("城市評鑑升至 {rating} 星，獎勵 ${stars}"));
            }
            self.cash = self.cash.saturating_add(milestone + stars);
        }
        if self.cash < 20 && s.income <= 0 && self.day.saturating_sub(self.relief) > 60 {
            self.cash += 250;
            self.relief = self.day;
            self.note("銀行提供 250 紓困金");
        }
        self.food = d.food;
        if self.n != N {
            for i in &d.accelerated {
                if let Some(age) = self.established.get_mut(i) {
                    *age = age.saturating_sub(1);
                }
            }
        }
        self.goods = d.goods;
        self.waste = d.waste;
        self.fuel = d.fuel;
        self.steel = d.steel;
        if s.rank > self.high_rank {
            self.high_rank = s.rank;
            self.note(&format!("城市升至 Lv.{}", s.rank));
        }
        for (met, name) in [
            (s.pop > 0, "第一戶人家"),
            (s.shops > 0, "開張大吉"),
            (s.pop >= 100 && s.income > 0, "百人小鎮"),
            (s.tourists >= 100, "觀光熱點"),
            (
                s.pop >= 500 && s.education >= 80 && s.health >= 80,
                "宜居新城",
            ),
            (s.rank >= 26, "微光之巔"),
        ] {
            if met && !self.achievements.iter().any(|a| a == name) && self.achievements.len() < 32 {
                self.achievements.push(name.to_owned());
                self.note(&format!("達成成就　{name}"));
            }
        }
        self.day = self.day.saturating_add(1);

        #[cfg(test)]
        self.trace_draws(11);
        self.weather_step(s);
        #[cfg(test)]
        self.trace_draws(1);
        // T137 L93168 follows the city aggregates and food purchases.
        // Only infected homes carry this deduction into today's upgrades.
        for i in &self.recovery.sick {
            if let Some(h) = d.home_happy.get_mut(i) {
                *h = (*h - 0.02).max(0.05);
            }
        }
        let opened = self.growth(&d);
        #[cfg(test)]
        self.trace_draws(2);
        if self.n != N {
            let mut snapshot = BTreeMap::new();
            let survey_day = self.day == 2
                || self.day.is_multiple_of(5)
                || self.day.is_multiple_of(7)
                || self.day.saturating_sub(2).is_multiple_of(7);
            for &i in opened
                .iter()
                .chain(s.market.residents.keys().filter(|_| survey_day))
            {
                if self.cells[i].kind == Home {
                    snapshot.insert(i, market::land_at(self, i, &s.coverage, &s.fumes));
                }
            }
            d.stats.market.land_snapshot = snapshot;
        }
        let s = &d.stats;
        self.redevelop(s);
        self.daily_risks(s, &opened);
        #[cfg(test)]
        self.trace_draws(9);
        if self.n != N {
            // L76413, L90805–16 and L93311–20. Wealth changes at birth,
            // on upgrade and by at most one band on the monthly review.
            let m = &mut d.market;
            m.plots.retain(|&i, _| {
                self.cells
                    .get(i)
                    .is_some_and(|c| c.kind == Home && c.level > 0)
                    && !self.towers.contains_key(&i)
            });
            for i in self.occupied() {
                if self.cells[i].kind != Home
                    || self.cells[i].level == 0
                    || self.towers.contains_key(&i)
                {
                    continue;
                }
                let born = self.established.get(&i) == Some(&self.day);
                if !born && !self.day.is_multiple_of(30) && m.plots.contains_key(&i) {
                    continue;
                }
                let mask = s.coverage.get(&i).copied().unwrap_or_default();
                let level = market::land_at(self, i, &s.coverage, &s.fumes);
                let score = f64::from((mask & (GREEN | POLICE | SCHOOL | CLINIC)).count_ones())
                    - 0.05 * f64::from(s.fumes.get(&i).copied().unwrap_or_default())
                    + (level - 128.) / 256.
                    - 3. * self.commute.get(&i).copied().unwrap_or_default()
                    - 0.4
                        * around(i, self.n, 1, 4)
                            .filter(|j| self.recovery.crime.contains(j))
                            .count() as f64;
                let target = if score >= 2. {
                    2
                } else if score > 0. {
                    1
                } else {
                    0
                };
                let [low, mid, high, _] = m.housing_demands;
                let road = market::road_class(self, i, 3).max(1);
                let density =
                    if high + if level > 170. { 0.12 } else { 0. } >= low.max(mid) && road >= 3 {
                        if road == 5 { 5 } else { 4 }
                    } else if mid >= low && road >= 2 {
                        3
                    } else {
                        road.min(2)
                    };
                let profile = m
                    .plots
                    .entry(i)
                    .or_insert((if born { density } else { 3 }, target));
                if born {
                    if self.cells[i].level == 1 {
                        profile.0 = density;
                    }
                    profile.1 = target;
                } else {
                    profile.1 = target.clamp(profile.1.saturating_sub(1), profile.1 + 1);
                }
            }
            // L103632–33, L103652. A new power incident invalidates dispatch
            // immediately. Payroll is already fixed, but newly unpowered
            // sites lose their taxes and the plant's operating bill changes.
            let revised = self.lost_generation_today().then(|| self.supply());
            let op_delta = revised
                .as_ref()
                .map_or(0, |g| d.operating - g.operating_cents);
            // L76523–47: use the last dispatch, even if an incident
            // occurred after payroll. Count this day exactly once.
            if let Some(g) = &revised {
                d.cycle.redispatch(g.power_service, g.reserve_margin);
            }
            let previous = std::mem::replace(&mut self.market, d.market);
            // L93605–10 assesses existing and new sites *after* fires and
            // outbreaks. Keep the staffing and land values used this morning.
            let mut tax = market::Census::opening_tax(self, s, &opened, d.opening_rates);
            for (i, base) in suspended {
                if !self.tax_suspended(i) && !self.recovery.ruins.contains(&i) {
                    tax[0] += base * d.opening_rates[0];
                }
            }
            for (i, sector, base) in d.tax_lots {
                if self.tax_suspended(i)
                    || self.recovery.ruins.contains(&i)
                    || revised.as_ref().is_some_and(|g| !g.powered.contains(&i))
                {
                    tax[sector] -= base * d.opening_rates[sector];
                }
            }
            if op_delta != 0 || tax.iter().any(|&q| q != 0.) {
                let ledger = &mut d.stats;
                let before = ledger.market.taxes.iter().sum::<f64>();
                for (total, added) in ledger.market.taxes.iter_mut().zip(tax) {
                    *total += added;
                }
                let after = ledger.market.taxes.iter().sum::<f64>();
                let delta = after - before;
                let correction = |x: f64| self.event_income(x) - x;
                let receipts = delta + (correction(d.gross + delta) - correction(d.gross));
                let (extra, balance) =
                    cash_carry(self.market.remainder + receipts * 100. + op_delta as f64);
                self.market.remainder = balance;
                self.cash = self.cash.saturating_add(extra);
                ledger.income = ledger.income.saturating_add(extra);
            }
            d.cycle.settle(
                &mut self.market,
                &mut d.stats.market,
                d.stats.jobs,
                d.stats.income,
            );
            #[cfg(test)]
            if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
                let [r, c, f] = d.stats.market.taxes;
                println!(
                    "NIGHT,{},{},{}",
                    self.seed, self.day, self.market.night_mood
                );
                for (&i, &v) in &d.home_happy {
                    println!(
                        "HOME,{},{},{i},{},{},{}",
                        self.seed,
                        self.day,
                        v,
                        self.commute.get(&i).copied().unwrap_or_default(),
                        self.opportunity(i)
                    );
                }
                println!(
                    "BUY,{},{},{},{},{}",
                    self.seed,
                    self.day,
                    d.stats.market.purchasing,
                    d.stats.market.living,
                    d.stats.market.employment
                );
                for i in self
                    .occupied()
                    .filter(|&i| self.cells[i].level > 0 && self.cells[i].kind.zone().is_some())
                {
                    let m = &d.stats.market;
                    println!(
                        "SITE,{},{},{},{},{},{},{},{},{},{},{},{},{}",
                        self.seed,
                        self.day,
                        i,
                        self.cells[i].level,
                        self.market.plots.get(&i).map_or(0, |w| w.0),
                        self.market.plots.get(&i).map_or(0, |w| w.1),
                        m.residents.get(&i).unwrap_or(&0),
                        m.active_positions.get(&i).unwrap_or(&0.),
                        self.tax_suspended(i),
                        d.stats.powered.contains(&i),
                        d.stats.served[i],
                        self.ailments.contains(&i),
                        self.opportunity(i)
                    );
                }
                println!(
                    "LEDGER,{},{},{r},{c},{f},{},{},{}",
                    self.seed, self.day, d.stats.income, self.market.remainder, d.city_happy
                );
            }
            if revised.is_some() {
                // Retain the settled employment ledger alongside the refreshed
                // population and open positions visible on the city screen.
                let refresh = self.evaluate(false);
                let current = refresh.stats;
                // After a generation loss T510 must use the firms that
                // still operate. Preserve the earlier city payroll and
                // trip ledger in the HUD and the T491 survey.
                d.accounts = refresh.accounts;
                d.stats.pop = current.pop;
                d.stats.jobs = current.jobs;
                d.stats.powered = current.powered;
                d.stats.served = current.served;
                // Successful developments retain opening-day power. They
                // join normal priority shedding at the next dispatch.
                for &i in &opened {
                    if d.stats.powered.insert(i) {
                        let (people, jobs) = market::Census::new_occupants(self, i);
                        d.stats.pop += people;
                        d.stats.jobs += jobs;
                        if jobs > 0
                            && let Some(row) = d.accounts.iter_mut().find(|r| r.0 == i)
                        {
                            row.2 = f64::from(jobs);
                            row.3 = fixed(row.2 / f64::from(row.1), 1e4);
                        }
                    }
                }
            }
            self.close = Some(CensusClose::new(self.day, &d.stats));
            return Some(ClosingSurvey {
                openings: opened,
                accounts: d.accounts,
                census: d.stats,
                previous,
                redispatched: revised.is_some(),
            });
        }
        None
    }

    /// A single affordable action per call. Reinforce the main grid before
    /// adding more demand and leave a street end free for extensions.
    pub fn mayor(&mut self) -> Option<usize> {
        let n = self.n;
        let center = n / 2;
        let distance = |i: usize| (i % n).abs_diff(center) + (i / n).abs_diff(center);
        let mut streets: HashSet<_> = self
            .occupied()
            .filter(|&i| self.cells[i].kind.is_road())
            .collect();
        let mut main = Vec::new();
        for i in self.occupied() {
            if !streets.remove(&i) {
                continue;
            }
            let mut network = vec![i];
            let mut next = 0;
            while next < network.len() {
                for j in adjacent(network[next], n) {
                    if streets.remove(&j) {
                        network.push(j);
                    }
                }
                next += 1;
            }
            if network.len() > main.len() {
                main = network;
            }
        }
        if main.is_empty() {
            let i = (0..self.cells.len())
                .filter(|&i| {
                    self.cells[i].kind.open()
                        && self.layers(i).is_empty()
                        && adjacent(i, n)
                            .filter(|&j| self.cells[j].kind.open())
                            .count()
                            >= 3
                })
                .min_by_key(|&i| distance(i))?;
            self.place(i, Road).ok()?;
            return Some(i);
        }
        let mut lots = BTreeSet::new();
        let mut neighbors = BTreeSet::new();
        for &i in &main {
            for j in adjacent(i, n) {
                let k = self.cells[j].kind;
                if k.open() && self.layers(j).is_empty() {
                    lots.insert(j);
                } else if !k.is_road() {
                    neighbors.insert(j);
                }
            }
        }
        let mut site = *lots.iter().min_by_key(|&&j| distance(j))?;
        let (mut p, mut w, mut parks) = (0, 0, 0);
        let mut zones = [0; 4];
        let mut has_tower = false;
        for &i in &neighbors {
            let k = self.cells[i].kind;
            match k {
                Power => p += if n == N { POWER } else { 75 },
                Tower => {
                    w += if n == N { WATER } else { 80 };
                    has_tower = true;
                }
                Park => parks += 1,
                _ => {
                    if let Some(z) = k.zone() {
                        zones[z] += 1;
                        p -= LOAD[z].0;
                        w -= LOAD[z].1;
                    }
                }
            }
        }
        let s = self.stats();
        let k = if n != N
            && has_tower
            && main.iter().any(|&i| {
                !self.has(i, "wpipe")
                    && self.cells[i].kind != Water
                    && !self.ground.get(&i).is_some_and(|c| c.kind == Water)
            }) {
            site = *main.iter().find(|&&i| {
                !self.has(i, "wpipe") && !self.ground.get(&i).is_some_and(|c| c.kind == Water)
            })?;
            Project(catalog::find("wpipe")?)
        } else if lots.len() <= 3 {
            site = *lots.iter().max_by_key(|&&i| {
                adjacent(i, n)
                    .filter(|&j| self.cells[j].kind.open() && !lots.contains(&j))
                    .count()
            })?;
            Road
        } else if p < 3 {
            Power
        } else if w < 2 {
            Tower
        } else if zones[0] == 0 {
            Home
        } else if zones[1] == 0 && (s.pop > 0 || n != N) {
            Shop
        } else if zones[2] == 0 {
            Factory
        } else if zones.iter().sum::<i32>() > (parks + 1) * 6 {
            Park
        } else if n != N
            && s.pop >= 50
            && self.cash > 550
            && !neighbors
                .iter()
                .any(|&i| self.cells[i].kind.id() == "policeBox")
        {
            Project(catalog::find("policeBox")?)
        } else if n != N
            && s.pop >= 90
            && self.cash > 850
            && !neighbors
                .iter()
                .any(|&i| self.cells[i].kind.id() == "school")
        {
            Project(catalog::find("school")?)
        } else if n != N
            && self.waste >= 30
            && self.cash > 600
            && !neighbors.iter().any(|&i| self.cells[i].kind.id() == "dump")
        {
            Project(catalog::find("dump")?)
        } else {
            let z = (0..3).max_by_key(|&z| s.demand[z] - zones[z] * 2)?;
            [Home, Shop, Factory][z]
        };
        self.place(site, k).ok()?;
        Some(site)
    }
}

#[cfg(test)]
mod commercial_tests {
    use super::*;
    #[test]
    fn t793_settlement_uses_rating_and_keeps_rewards_out_of_operating_income() {
        let mut t = Town::generate(72, 777, 1);
        t.cells.fill(Cell {
            kind: Grass,
            level: 0,
        });
        let i = 36 * t.n + 36;
        t.place(i, Road).unwrap();
        t.place(i + 1, Power).unwrap();
        t.place(i - t.n, Home).unwrap();
        t.cells[i - t.n].level = 3;
        let s = t.stats();
        assert_eq!(s.pop, 54);
        assert_eq!(s.market.rating, Some(0));
        t.place(i + t.n, Factory).unwrap();
        t.cells[i + t.n].level = 3;
        let s = t.stats();
        assert!(s.jobs > 0);
        let rating = s.market.rating.unwrap();
        assert!(rating > 0);
        assert_eq!(crate::goals::stars(&s), rating);
        let cash = t.cash;
        t.tick();
        assert_eq!(t.cash - cash - s.income, 300 + 500 * i32::from(rating));
        assert_eq!((t.market.milestones, t.market.best_stars), (1, rating));
    }

    #[test]
    fn t481_opening_view_precedes_first_labor_settlement() {
        let mut t = Town::generate(72, 777, 1);
        let first = t.stats().market;
        assert_eq!((first.workers, first.employment, first.wage), (0, 1., 1.));
        let close = t.evaluate(true).stats.market;
        assert_eq!((close.workers, close.employment, close.wage), (1, 0., 0.55));
        t.tick();
        assert_eq!(t.stats().market.workers, 1);
    }

    #[test]
    fn d07_t481_weights_and_saturation() {
        // T793 reference inputs, with the commercial result mapped to 0..100.
        assert_eq!(active_commerce(0.5, 0.8, 0.9, 0.1), 56);
        assert_eq!(active_commerce(0., 1., 0.72, 0.), 50);
        assert_eq!(active_commerce(0., 1., 0.72, 1.), 39);
        assert_eq!(active_commerce(1., 1.5, 2., 0.), 100);
        assert_eq!(active_commerce(-1., 0.5, 0., 1.), 0);
    }

    #[test]
    fn d07_capacity_requires_level_two_power_and_staff() {
        let mut t = Town::generate(72, 777, 3);
        t.cells.fill(Cell {
            kind: Grass,
            level: 0,
        });
        let street = t.n * 36 + 36;
        let home = street - t.n;
        let store = street + t.n;
        // Set up enough lighting demand for both shop levels to be powered.
        for dx in 0..5 {
            t.place(street - dx, Road).unwrap();
        }
        t.place(street + 1, Power).unwrap();
        t.place(home, Home).unwrap();
        t.place(store, Shop).unwrap();
        t.cells[store].level = 2;
        assert_eq!(t.stats().demand[1], 25, "no workers");
        t.cells[home].level = 1;
        t.cells[store].level = 1;
        let boot = t.stats();
        assert_eq!(boot.pop, 8);
        assert_eq!(
            boot.demand[1], 92,
            "first tier has jobs but no retail capacity"
        );
        t.cells[store].level = 2;
        assert!(t.stats().market.retail_capacity > 0.);
        t.tick();
        let active = t.stats();
        assert_eq!(active.pop, boot.pop);
        assert!(
            active.demand[1] < boot.demand[1],
            "unused shelves lower commercial pressure"
        );
        t.place(street + 1, Clear).unwrap();
        assert_eq!(t.stats().market.retail_capacity, 0.);
        t.tick();
        assert_eq!(
            t.stats().demand[1],
            25,
            "power loss removes selling capacity"
        );
    }
}
