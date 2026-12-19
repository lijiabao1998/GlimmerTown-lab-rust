//! District household credit, T505/T509/T510. Social snapshots update
//! less often than interest or payroll. All feedback takes effect tomorrow.
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub(super) struct Households {
    finance: Option<[f64; 3]>,
    mobility: Option<[f64; 5]>,
    migration_day: u32,
    ledger_day: u32,
    // L106419, 106450: path weather belongs to a version of the active
    // network. Keep the snapshot over a native save, never the paths.
    #[serde(skip_serializing_if = "Option::is_none")]
    path_weather: Option<(u64, u8)>,
    talent: f64,
    diaspora: f64,
    blocks: BTreeMap<u32, District>,
    #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    workplaces: std::collections::BTreeSet<usize>,
    #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    weekly_workplaces: std::collections::BTreeSet<usize>,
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
    // Social stocks change on each T505 survey. T509 alone advances the
    // integration stocks and takes a snapshot of weekly migration.
    bond: f64,
    connected: f64,
    civic: f64,
    incumbent: f64,
    safety: f64,
    service: f64,
    opportunity: f64,
    opportunity_gap: f64,
    migration_labor: Option<f64>,
    affordability: f64,
    displacement: f64,
    jobs: f64,
    shopping: f64,
    absorption: f64,
    credential: f64,
    belonging: f64,
    high: Option<f64>,
    time_poverty: f64,
    care: f64,
    functional: f64,
    schedule_quality: f64,
    physical: f64,
    mental: f64,
    recovery: f64,
    shock: f64,
    autonomy: f64,
    service_use: f64,
    night_shift: f64,
    variability: f64,
    heat: f64,
    air: f64,
    cluster: f64,
    spillover: f64,
    innovation_pull: f64,
    global_pull: f64,
    diaspora: f64,
    diaspora_stock: f64,
    weekly_bridge: f64,
    weekly_complement: f64,
    education: f64,
    cohorts: [f64; 7],
    established: f64,
    integrated: f64,
    departures: f64,
}

// T507 L107499–504, L107532–39 and T508 L107664. Use the
// citywide closing statements for the next migration survey.
#[derive(Default)]
struct LocalWork {
    positions: f64,
    /// Posts in public buildings, and places in the schools and services.
    public: f64,
    places: [f64; 2],
    /// L107249. 0.1 in a district without public buildings.
    cohesion: f64,
    /// Services that reach the middle of the district.
    cover: u32,
    count: f64,
    night: f64,
    variability: f64,
    retail: f64,
    weight: f64,
    output: f64,
}

fn global_pull(m: &MarketState, skills: f64, firms: [f64; 6]) -> f64 {
    let [weight, output, management, absorption, digital, finance] = firms;
    let total = weight.max(1.);
    let prod = if weight > 0. {
        rounded(output / total)
    } else {
        1.
    };
    let management = rounded(management / total);
    let supply = (m.supply[RAW] + m.supply[STEEL] + m.supply[GOODS]) / 3.;
    let market = sat(m.purchase / 1.25);
    // No research or special innovation policy. The six industries
    // each require research, so the weakest skill contributes zero.
    let capabilities = [
        management,
        digital / total,
        skills,
        finance / total,
        supply,
        1.,
        market,
    ];
    let complexity = [
        [14., 11., 15., 8., 17., 12., 0.],
        [14., 24., 18., 10., 0., 0., 10.],
        [10., 10., 20., 12., 0., 0., 9.],
        [12., 10., 12., 9., 15., 12., 0.],
        [16., 20., 10., 8., 10., 20., 6.],
        [13., 16., 15., 10., 0., 0., 16.],
    ]
    .map(|row| {
        rounded(
            row.into_iter()
                .zip(capabilities)
                .map(|(w, c)| w * c)
                .sum::<f64>()
                * 0.0054,
        )
    })
    .iter()
    .sum::<f64>()
        / 6.;
    let p = &m.partners;
    let readiness = rounded(sat(prod / 1.18 * 0.25
        + management * 0.18
        + rounded(complexity) * 0.20
        + p.delivery * 0.18));
    let fdi = rounded(sat(p.knowledge * 0.18 + rounded(absorption / total) * 0.15));
    sat(readiness * 0.28
        + fdi * 0.27
        + p.knowledge * 0.22
        + if p.delivery > 0. { p.delivery } else { 1. } * 0.13)
}

fn rounded(x: f64) -> f64 {
    banks::fixed(x, 1e4)
}
fn milli(x: f64) -> f64 {
    banks::fixed(x, 1e3)
}
fn admin_capacity(t: &Town, s: &Stats) -> f64 {
    // L106993, without the optional administrative building bonus.
    milli(
        0.34 + 0.42 * s.market.public_staff_fill.unwrap_or(0.78)
            + 0.06
                * if t.cash < 0 {
                    0.55
                } else if f64::from(s.income) + s.market.transport_balance < 0. {
                    0.82
                } else {
                    1.
                },
    )
}
// L107774/780. The weekly report fixes each input to four decimals
// before the workplace multiplier is computed, even on later survey days.
fn mobility_labor(share: f64, complement: f64, credential: f64, loss: f64, pressure: f64) -> f64 {
    let delta = rounded(share)
        * (rounded(complement) * 0.045 + rounded(credential) * 0.025
            - rounded(loss) * 0.04
            - rounded(pressure) * 0.02);
    (1. + delta).clamp(0.96, 1.055)
}

impl Town {
    pub(crate) fn mobility_weather(&self) -> u8 {
        match self.market.household.path_weather {
            Some((key, weather)) if weather == self.weather || key == self.active_route_key() => {
                weather
            }
            _ => self.weather,
        }
    }

    pub(crate) fn survey_labor(&self) -> impl Iterator<Item = (usize, [f64; 3])> + '_ {
        let h = &self.market.household;
        let width = Town::mobility_width(self.n);
        h.workplaces.iter().filter_map(move |&i| {
            if i >= self.cells.len()
                || !matches!(self.cells[i].kind, Shop | Factory | Office | Project(_))
            {
                return None;
            }
            let key = (i / self.n / width * 10000 + i % self.n / width) as u32;
            let q = h.blocks.get(&key)?;
            if q.residents <= 0. {
                return None;
            }
            let mobility = if h.weekly_workplaces.contains(&i) {
                q.migration_labor.unwrap_or(1.)
            } else {
                1.
            };
            Some((i, [q.referral(), q.capacity_multiplier(), mobility]))
        })
    }
}

impl District {
    // L107273 and L107416 use the published stock and availability.
    fn referral(&self) -> f64 {
        (1. + milli(self.connected) * 0.08 - self.opportunity_gap * 0.025).clamp(1., 1.18)
    }
    fn capacity_multiplier(&self) -> f64 {
        (0.92 + (self.work_availability() - 0.72) * 0.28).clamp(0.90, 1.055)
    }
    fn work_availability(&self) -> f64 {
        // T506 closing health, autonomy and workforce availability.
        let quality = if self.schedule_quality > 0. {
            self.schedule_quality
        } else {
            0.66
        };
        rounded(sat(self.functional
            * (1. - (1. - self.care) * 0.22)
            * (1. - self.time_poverty * 0.08)
            * (0.88 + 0.12 * quality)))
    }
    fn work_capacity(&self) -> f64 {
        rounded((self.functional + self.autonomy + self.work_availability()) / 3.)
    }

    // L107888: the city's first balance sheet is a baseline. A new
    // district in an established city already reinvests at its first
    // close, though its credit history has accrued zero days then.
    fn close_cash(&mut self, day: u32, evolve: bool, income: f64, newcomer: f64) -> f64 {
        let balance = self.residents * (self.liquid * (0.78 + 0.35 * income));
        if evolve {
            self.liquid = (self.liquid + 0.045 * (balance / self.residents.max(1.) - self.liquid))
                .clamp(35., 620.);
            let elapsed = f64::from(day.saturating_sub(self.last_day));
            self.history = (self.history + (0.004 * (1. - newcomer) - 0.002 * newcomer) * elapsed)
                .clamp(0.10, 0.98);
            self.last_day = day;
        }
        banks::fixed(balance, 100.)
    }

    // L107250–52 and L107271. Use the district centre for coverage.
    // Composite accessibility stands in for purpose-specific T491 scores.
    fn observe(&mut self, t: &Town, s: &Stats, center: usize, passes: usize, work: &LocalWork) {
        let scores = s
            .market
            .access_snapshot
            .get(&center)
            .copied()
            .unwrap_or_default()
            .map(|v| f64::from(v) / 100.);
        let [job, _, school, local, _] = scores;
        if s.market.access_snapshot.contains_key(&center) {
            self.access = (scores
                .into_iter()
                .zip([35., 20., 15., 15., 15.])
                .map(|(a, b)| a * b)
                .sum::<f64>())
            .round()
                / 100.;
        }
        let covered = |bits: u32| if work.cover & bits != 0 { 1. } else { 0. };
        let edu = covered(TAUGHT);
        let health = covered(NURSED);
        self.safety = covered(POLICE);
        let services = (edu + health + self.safety + covered(STROLL)) * 0.25;
        self.service = (services + edu + health) / 4.;
        let diversity = sat(1.5
            * (1.
                - self.low.powi(2)
                - self.middle.powi(2)
                - self.high.unwrap_or_default().powi(2)));
        let inst = work.cohesion;
        let [pupils, visitors] = work.places;
        let activity = sat((self.jobs.min(self.residents * 0.8)
            + self.shopping.min(self.residents * 0.6)
            + pupils.min(self.residents * 0.5)
            + visitors.min(self.residents * 0.4))
            / (self.residents * 1.5).max(1.));
        let exposure = sat(diversity * 0.48 + activity * 0.22 + self.access * 0.20 + inst * 0.10);
        let crowded = self.residents > (pupils + visitors).max(1.) * 18.;
        let bias = (0.64 - inst * 0.25 - diversity * 0.13 + if crowded { 0.07 } else { 0. })
            .clamp(0.08, 0.88);
        let connected = exposure * (1. - bias);
        let civic = milli(sat(0.22
            + inst * 0.34
            + services * 0.22
            + admin_capacity(t, s) * 0.1
            + connected * 0.08));
        let night = s.market.night_safety.filter(|v| *v > 0.).unwrap_or(0.7);
        let safety = 0.42 + self.safety * 0.42 + night * 0.16;
        let edu = school * 0.68 + edu * 0.32;
        let service = local * 0.65 + services * 0.35;
        let health = health * 0.6 + service * 0.4;
        let parking =
            f64::from(s.market.parking_snapshot.get(&center).copied().unwrap_or(0)) / 255.;
        let environment = sat(1.
            - sat(work.positions / (self.jobs + self.residents * 0.25).max(1.)) * 0.28
            - parking * 0.12);
        let aff = self.affordability;
        let common = connected * 0.08;
        let low = job * 0.22
            + edu * 0.20
            + service * 0.13
            + safety * 0.11
            + health * 0.09
            + environment * 0.07
            + sat(aff * 0.78 / 1.1) * 0.1
            + common;
        let mid = job * 0.24
            + edu * 0.19
            + service * 0.13
            + safety * 0.10
            + health * 0.08
            + environment * 0.08
            + sat(aff / 1.1) * 0.1
            + common;
        let high = job * 0.25
            + edu * 0.20
            + service * 0.12
            + safety * 0.10
            + health * 0.08
            + environment * 0.10
            + sat((aff * 0.92 + 0.08) / 1.1) * 0.07
            + common;
        self.opportunity_gap = sat(milli(sat(high)) - milli(sat(low)));
        self.opportunity = milli(sat(low * self.low
            + mid * self.middle
            + high * self.high.unwrap_or_default()));
        let gentrification = sat((self.opportunity - 0.62) * 0.9
            + (self.cost - 1.).max(0.) * 0.45
            + self.access * 0.12);
        self.displacement =
            milli(sat(gentrification * self.low * (1. - sat(aff * 0.78))
                + (self.cost - 1.15).max(0.) * 0.12));
        if self.incumbent == 0. {
            self.incumbent = 1.;
            self.connected = milli(connected);
            self.civic = civic;
            self.bond = milli(0.68 + inst * 0.14 - diversity * 0.06);
        }
        for _ in 0..passes.max(1) {
            self.bond = self.bond * 0.94
                + milli(0.40 + inst * 0.14 + self.incumbent * 0.28 - diversity * 0.06) * 0.06;
            self.connected = self.connected * 0.94 + milli(connected) * 0.06;
            self.civic = self.civic * 0.94 + civic * 0.06;
            self.incumbent = milli(
                (self.incumbent - self.displacement * 0.008 + 0.0015 * (1. - self.displacement))
                    .clamp(0.25, 1.),
            );
        }
        // L107397: districts use the centre cell for air exposure.
        let industrial = sat(work.positions / (self.jobs + self.residents * 0.2).max(1.));
        self.heat = sat(0.08
            + if t.season() == 1 { 0.38 } else { 0. }
            + if t.weather == 4 { 0.22 } else { 0. }
            + industrial * 0.15
            - covered(STROLL) * 0.13);
        self.air = sat(f64::from(survey_pollution(t, center)) / 255. * 0.72 + industrial * 0.25);
        self.education = sat(school * 0.55 + covered(TAUGHT) * 0.25);
        // Each T506 review calls one additional social survey. The
        // startup sequence runs both T507 and T509 before the first close.
        let reviews = if !self.mobility_ready && t.day <= 2 {
            2
        } else {
            (passes / 2).max(1)
        };
        for _ in 0..reviews {
            self.care_budget(job, local);
        }
        self.service_use = rounded(sat((local * 0.55 + services * 0.45)
            * (0.45 + 0.30 * self.autonomy + 0.15 * self.care + 0.10 * milli(self.civic))
            * (0.84 + 0.16 * admin_capacity(t, s))));
        self.service += self.service_use * 0.25;
    }

    // L107398–405. Default age mix and informal care. Dedicated facility
    // seats and special care programs are not included in this estimate.
    fn care_budget(&mut self, job: f64, local: f64) {
        let n = self.residents;
        let child = banks::fixed(n * 0.18, 100.) * 0.58 + banks::fixed(n * 0.12, 100.) * 0.12;
        let elder = banks::fixed(n * 0.14, 100.) * 0.48;
        let informal = ((child + elder) * 0.36)
            .min(banks::fixed(n * 0.56, 100.) * (0.035 + 0.075 * milli(self.bond)));
        let functional = if self.functional == 0. {
            0.68
        } else {
            self.functional
        };
        let health = n * (0.025 + (1. - functional) * 0.075);
        let care = sat(informal / (child + elder + health));
        self.care = rounded(care);
        let child_def = 1. - sat(informal * 0.46 / child.max(0.01));
        let elder_def = 1. - sat(informal * 0.54 / elder.max(0.01));
        let var = sat(0.22 + self.variability + self.low * 0.08);
        let timing = 0.78 - self.night_shift * 0.27;
        let sleep = 7.65 - var * 0.55 - self.heat * 0.32 - (1. - care) * 0.28;
        let commute = 1.55 - job * 0.72 + (1. - timing) * 0.45;
        let base = sleep + commute + 0.354 + 0.22 + (1. - local) * 0.52 + 0.35;
        let poverty = |work: f64, ch: f64, el: f64, chores: f64| {
            let free = (24. - base - work - ch * child_def - el * elder_def - chores).max(0.);
            sat((2.4 - free) / 2.4 + (7. - sleep) * 0.18)
        };
        self.time_poverty = rounded(sat(self.low * poverty(8.15, 1.75, 1.20, 1.72)
            + self.middle * poverty(7.75, 1.35, 0.95, 1.48)
            + self.high.unwrap_or_default() * poverty(7.45, 1.05, 0.72, 1.28)));
        let predict = 0.72 - var * 0.48 + 0.78 * 0.08;
        let control = 0.56 - self.low * 0.08;
        let quality = (0.72 - self.low * 0.08 - self.night_shift * 0.06) * 0.18
            + timing * 0.18
            + (1. - var) * 0.22
            + predict * 0.24
            + control * 0.18;
        let autonomy = control * 0.36 + predict * 0.30 + (1. - var) * 0.18 + care * 0.16
            - self.low * 0.04
            + self.high.unwrap_or_default() * 0.03;
        self.autonomy = rounded(sat(autonomy));
        self.schedule_quality = rounded(sat(quality));
        let slow = |old: f64, target: f64| {
            if old == 0. {
                sat(target)
            } else {
                sat(old * 0.92 + target * 0.08)
            }
        };
        let physical = slow(
            self.physical,
            0.46 - self.heat * 0.15 - self.air * 0.16 - (1. - care) * 0.08,
        );
        let mental = slow(
            self.mental,
            0.42 + autonomy * 0.16 + milli(self.bond) * 0.12 + self.incumbent * 0.10
                - self.time_poverty * 0.20
                - var * 0.08,
        );
        let recovery = slow(
            self.recovery,
            sleep / 8. * 0.55 + quality * 0.18 - self.heat * 0.13 - (1. - care) * 0.08,
        );
        self.physical = rounded(physical);
        self.mental = rounded(mental);
        self.recovery = rounded(recovery);
        self.functional = rounded(slow(
            self.functional,
            physical * 0.38 + mental * 0.25 + recovery * 0.37,
        ));
        self.shock = rounded(sat(self.heat * 0.35
            + self.air * 0.20
            + (1. - care) * 0.22
            + var * 0.13
            + self.time_poverty * 0.10));
    }

    // L107730–37, 107759–74. Attrition applies to recent arrivals
    // before established and integrated residents leave. Integration
    // changes the skill mix without changing total immigrant origin.
    fn resettle(
        &mut self,
        arrivals: f64,
        departures: f64,
        weights: [f64; 7],
        capital: f64,
        weeks: f64,
    ) {
        // Migration from a save predating the channel breakdown.
        if self.newcomers > 0.
            && self.established + self.integrated + self.cohorts.iter().sum::<f64>() == 0.
        {
            self.established = self.newcomers;
        }
        let attrition = [1., 0.72, 1.38, 0.58, 1.85, 0.64, 0.48];
        let scores = std::array::from_fn::<_, 7, _>(|j| self.cohorts[j] * attrition[j]);
        let score = scores.iter().sum::<f64>();
        let mut left = departures;
        if score > 0. {
            for (have, risk) in self.cohorts.iter_mut().zip(scores) {
                let take = have.min(departures * risk / score);
                *have -= take;
                left -= take;
            }
        }
        left = left.max(0.);
        let take = self.established.min(left * 0.75);
        self.established -= take;
        left -= take;
        let take = self.integrated.min(left * 0.45);
        self.integrated -= take;
        self.departures += (departures - left + take).max(0.);
        let total = weights.iter().sum::<f64>();
        let integration = [0.065, 0.085, 0.040, 0.075, 0.018, 0.045, 0.105];
        for ((have, weight), rate) in self.cohorts.iter_mut().zip(weights).zip(integration) {
            *have += arrivals * weight / total;
            let moved = have.min(*have * rate * (0.45 + capital * 0.75) * weeks);
            *have -= moved;
            self.established += moved;
        }
        let settled = self
            .established
            .min(self.established * 0.035 * (0.45 + capital) * weeks);
        self.established -= settled;
        self.integrated += settled;
        let origin = self.cohorts.iter().sum::<f64>() + self.established + self.integrated;
        if origin > self.residents {
            let scale = self.residents / origin;
            self.cohorts = self.cohorts.map(|n| n * scale);
            self.established *= scale;
            self.integrated *= scale;
        }
        self.newcomers = origin.min(self.residents);
    }
    // Ordinary weekly migration, without additional policy programs.
    fn update_mobility(&mut self, t: &Town, s: &Stats, evolve: bool, days: f64) -> [f64; 4] {
        let count = self.residents;
        let gain = if self.mobility_ready {
            count - self.start
        } else {
            0.
        };
        let admin = admin_capacity(t, s);
        let service = self.service;
        let safety = sat(0.30 * (1. - self.shock) + 0.35 * self.opportunity + 0.35 * self.safety);
        let housing =
            sat(self.affordability / 1.15 * 0.62 + sat((1. - s.market.occupancy) / 0.12) * 0.38);
        let absorption = sat(housing * 0.34
            + service * 0.24
            + self.care * 0.16
            + self.access * 0.12
            + admin * 0.14);
        self.absorption = rounded(absorption);
        let housing_pressure =
            sat(self.displacement * 0.48 + (1. - housing) * 0.32 + s.market.pressure * 0.20);
        let pressure = sat((1. - absorption) * 0.48
            + housing_pressure * 0.32
            + self.time_poverty * 0.10
            + (1. - self.care) * 0.10);
        let connected = milli(self.connected);
        let civic = milli(self.civic);
        let network = sat(milli(self.bond) * 0.35 + connected * 0.35 + civic * 0.30);
        let positions = f64::from(s.jobs.max(1));
        // T495 (103409) revises vacancies after spatial hiring. T509
        // still uses the pre-assignment labour ratio for its shortage flag.
        let vacancy = sat(s.market.vacancies / positions);
        let fill = if s.jobs > 0 {
            rounded(sat(f64::from(s.market.workers) / positions))
        } else {
            1.
        };
        let jobs = sat(vacancy * 0.45
            + sat(self.jobs / (count * 0.72).max(8.)) * 0.38
            + if fill < 0.9 { 0.17 } else { 0. });
        let pull = sat(self.opportunity * 0.18
            + jobs * 0.20
            + 0.16 * self.innovation_pull
            + 0.12 * self.global_pull
            + safety * 0.1
            + absorption * 0.18
            + network * 0.06
            - housing_pressure * 0.16);
        let weeks = (days / 7.).max(1.);
        if evolve {
            let turnover = (count * 0.018).min(count * 0.0025 * weeks * (0.65 + pull * 0.75));
            let share = if t.immigration > 0 { 0.82 } else { 0.52 };
            let inn = self.innovation_pull;
            let global = self.global_pull;
            let weights = [
                0.22 + jobs * 0.18 + absorption * 0.15 + network * 0.08,
                0.11 + inn * 0.27 + jobs * 0.18 + global * 0.15,
                0.08 + self.education * 0.34 + inn * 0.12,
                0.14 + absorption * 0.22 + self.care * 0.16 + safety * 0.10 + network * 0.10,
                0.10 + jobs * 0.25 + global * 0.17 + (1. - absorption) * 0.05,
                0.05 + safety * 0.22 + absorption * 0.12,
                0.05 + self.diaspora * 0.28 + inn * 0.12 + global * 0.10,
            ];
            self.resettle(
                gain.max(0.) * share + turnover,
                (-gain).max(0.) + turnover,
                weights,
                network * 0.35 + absorption * 0.23,
                weeks,
            );
        }
        if !self.mobility_ready {
            self.status = 0.65;
            self.credential = 0.42;
            self.belonging = 0.45;
        }
        let target = sat(0.48 + 0.08 * (safety + admin - pressure));
        self.status += (target - self.status) * if evolve { 0.14 } else { 0.28 };
        let credential = sat(0.34 + admin * 0.07 + network * 0.05);
        self.credential += (credential - self.credential) * if evolve { 0.16 } else { 0.28 };
        let avoidance =
            sat((1. - self.status) * 0.46 + (1. - network) * 0.20 + (1. - service) * 0.12);
        let bridging = sat(connected * 0.62 + network * 0.08 - avoidance * 0.08);
        let participation = sat(civic * 0.68 + (1. - avoidance) * 0.04);
        self.trust = rounded(sat(participation * 0.52 + self.status * 0.48));
        let matched =
            sat(jobs * 0.31 + self.credential * 0.31 + bridging * 0.14 + self.access * 0.10);
        let outcome = housing * (1. - housing_pressure * 0.20);
        let belonging = bridging * 0.26
            + participation * 0.22
            + outcome * 0.18
            + matched * 0.16
            + self.status * 0.18;
        self.belonging += (belonging - self.belonging) * if evolve { 0.15 } else { 0.28 };
        let use_rate = if self.service_use > 0. {
            self.service_use
        } else {
            service
        } * (0.82 + 0.18 * (1. - avoidance));
        let share = self.newcomers / count;
        let skills = self
            .cohorts
            .iter()
            .zip([0.42, 0.92, 0.70, 0.46, 0.38, 0.44, 0.82])
            .map(|(&n, w)| n * w)
            .sum::<f64>()
            + self.established * 0.58
            + self.integrated * 0.64;
        let loss =
            sat(skills / self.newcomers.max(1.) * (1. - self.credential) * (1. - jobs * 0.28));
        let complement = sat(bridging * 0.26
            + self.credential * 0.18
            + self.innovation_pull * 0.2
            + self.global_pull * 0.12
            + (share * 0.18).min(0.06)
            - loss * 0.08);
        self.weekly_bridge = rounded(bridging);
        self.weekly_complement = rounded(complement);
        self.migration_labor = Some(mobility_labor(
            share,
            complement,
            self.credential,
            loss,
            pressure,
        ));
        let labor =
            sat(if fill > 0. { fill } else { 1. } + complement * share * 0.04 - pressure * 0.03);
        let old = sat(self.opportunity * 0.31
            + self.incumbent * 0.21
            + use_rate * 0.13
            + outcome * 0.14
            + labor * 0.13
            + (1. - pressure) * 0.08);
        let incoming = sat(matched * 0.24
            + outcome * 0.17
            + use_rate * 0.14
            + self.belonging * 0.18
            + self.status * 0.12
            + self.credential * 0.10
            + (1. - loss) * 0.05);
        let shared = sat((old + incoming) * 0.5 - (old - incoming).abs() * 0.20);
        #[cfg(test)]
        if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
            println!(
                "ABSORPTION,{},{},{count},{absorption},{housing},{},{},{admin},{pressure},{},{cost},{},{},{}",
                t.seed,
                t.day,
                self.care,
                self.access,
                self.affordability,
                self.heat,
                self.air,
                self.functional,
                cost = self.cost
            );
            println!(
                "DISTRICT,{},{},{count},{pull},{jobs},{},{},{safety},{network},{matched},{old},{incoming},{shared},{},{},{},{},{},{},{},{},{}",
                t.seed,
                t.day,
                self.innovation_pull,
                self.global_pull,
                self.opportunity,
                self.incumbent,
                self.status,
                self.credential,
                bridging,
                participation,
                self.belonging,
                self.cluster,
                self.spillover
            );
        }
        self.start = count;
        self.mobility_ready = true;
        [
            milli(count * (0.0025 + pull * 0.0075) * weeks),
            self.absorption,
            rounded(shared),
            rounded(pressure),
        ]
    }
}
fn noise(seed: u32, k: u32) -> f64 {
    firm::financial_hash(k as usize, 51001, 0, seed)
}

impl Households {
    // L107519. An enterprise-only block is a real survey block,
    // distinct from the missing-block fallback in L107536.
    fn work_region(talent: f64, district: Option<&District>, work: &LocalWork) -> firm::Region {
        let mut region = firm::Region::workplace();
        if talent > 0. {
            region.talent = talent;
        }
        if let Some(q) = district {
            region.residents = q.residents;
            region.trust = milli(q.civic);
            region.connected = milli(q.connected);
            region.capability = q.work_capacity();
            region.time = rounded(1. - q.time_poverty);
            let workers = banks::fixed(q.residents * 0.56, 100.);
            let advanced = banks::fixed(
                workers * (q.low * 0.05 + q.middle * 0.20 + q.high.unwrap_or_default() * 0.52),
                100.,
            );
            region.skills = rounded(sat(advanced / workers.max(1.) * 2.8));
        }
        region = region.with_jobs(
            work.count,
            work.positions + work.public + work.places.iter().sum::<f64>(),
        );
        if let Some(q) = district.filter(|q| q.mobility_ready) {
            let share = rounded(sat(q.newcomers / q.start.max(1.)));
            let link = rounded(sat(
                q.cohorts[6] / q.newcomers.max(1.) + q.diaspora_stock * 0.16
            ));
            region = region.with_migration(
                rounded(q.diaspora_stock) * 0.08 + link * 0.06,
                q.weekly_bridge * 0.05,
                rounded(q.credential) * share * 0.08,
                q.weekly_complement * share * 0.06,
            );
        }
        region
    }
    pub(super) fn finance_growth(&self) -> Option<[f64; 3]> {
        self.finance
    }
    pub(super) fn mobility_growth(&self) -> Option<[f64; 5]> {
        self.mobility
    }
    pub(super) fn valid(&self) -> bool {
        [
            self.risk,
            self.talent,
            self.diaspora,
            self.credit,
            self.burden,
            self.pressure,
            self.buyers,
        ]
        .into_iter()
        .all(|x| (0.0..=1.).contains(&x))
            && self
                .finance
                .is_none_or(|v| v.iter().all(|x| (0.0..=1.).contains(x)))
            && self.mobility.is_none_or(|v| {
                (1.0..=1e9).contains(&v[0])
                    && (0.0..=1e12).contains(&v[1])
                    && v[2..].iter().all(|x| (0.0..=1.).contains(x))
            })
            && self.path_weather.is_none_or(|(_, w)| w <= 4)
            && self
                .workplaces
                .iter()
                .chain(&self.weekly_workplaces)
                .all(|&i| i < 1_000_000)
            && self.blocks.iter().all(|(&k, q)| {
                k / 10000 < 125
                    && k % 10000 < 125
                    && (0.0..=1.).contains(&q.opportunity_gap)
                    && q.migration_labor
                        .is_none_or(|v| (0.96..=1.055).contains(&v))
                    && [
                        q.low,
                        q.middle,
                        q.history,
                        q.status,
                        q.trust,
                        q.access,
                        q.bond,
                        q.connected,
                        q.civic,
                        q.incumbent,
                        q.safety,
                        q.service,
                        q.opportunity,
                        q.displacement,
                        q.absorption,
                        q.credential,
                        q.belonging,
                        q.high.unwrap_or_default(),
                        q.care,
                        q.time_poverty,
                        q.functional,
                        q.schedule_quality,
                        q.physical,
                        q.mental,
                        q.recovery,
                        q.shock,
                        q.autonomy,
                        q.service_use,
                        q.night_shift,
                        q.variability,
                        q.heat,
                        q.air,
                        q.cluster,
                        q.spillover,
                        q.innovation_pull,
                        q.global_pull,
                        q.diaspora,
                        q.diaspora_stock,
                        q.weekly_bridge,
                        q.weekly_complement,
                        q.education,
                    ]
                    .into_iter()
                    .all(|x| (0.0..=1.).contains(&x))
                    && (0.0..=1e15).contains(&q.departures)
                    && q.cohorts.iter().all(|v| (0.0..=1e7).contains(v))
                    && [
                        q.residents,
                        q.start,
                        q.newcomers,
                        q.integrated,
                        q.established,
                    ]
                    .into_iter()
                    .all(|v| (0.0..=1e7).contains(&v))
                    && (0.0..=620.).contains(&q.liquid)
                    && (0.0..=1.61).contains(&q.affordability)
                    && (0.0..=1e9).contains(&q.jobs)
                    && (0.0..=1e9).contains(&q.shopping)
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
    fn survey(
        &mut self,
        t: &Town,
        market: &mut MarketState,
        s: &Stats,
        opened: &[usize],
        accounts: &[PayRow],
    ) -> (f64, f64, f64) {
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
            let land = s
                .market
                .land_snapshot
                .get(&i)
                .copied()
                .unwrap_or_else(|| land_at(t, i, &s.coverage, &s.fumes));
            let land = if land == 0. { 128. } else { land };
            let cost = (HOUSING_COST[band]
                * (0.72 + 0.28 * land / 128.)
                * (0.92 + 0.08 * f64::from(t.policy.tax_r))
                * (0.78 + 0.22 * market.prices.clamp(0.7, 1.5))
                + 1.65 * t.commute.get(&i).copied().unwrap_or(0.)
                - 0.07 * t.opportunity(i) * 0.78)
                .clamp(0.34, 2.25)
                // L110112: T505 also sees the previous site's option
                // premium. The new T512 scan runs after this close.
                * t.market.housing_adjustment_at(i);
            b.people += people;
            for (q, v) in b.incomes.iter_mut().zip([low, mid, 1. - low - mid]) {
                *q += v * people;
            }
            b.costs += cost * people;
            let pay = milli(t.market.purchase * [1.18, 1., 0.88][band]);
            b.buying += (pay / cost).clamp(0.3, 1.6) * people;
            b.access += t.opportunity(i) * people;
        }
        for q in self.blocks.values_mut() {
            q.residents = 0.;
        }
        totals.retain(|_, b| b.people > 0.);
        let mut jobs = BTreeMap::<usize, LocalWork>::new();
        // L93257, L103256, L76439–40. Growth follows payroll. New
        // level-one premises are powered and contribute legacy capacity
        // to the district survey until their first payroll is available.
        let starting = opened.iter().filter_map(|&i| {
            let cell = t.cells[i];
            if cell.level != 1 || s.market.active_positions.contains_key(&i) {
                return None;
            }
            let capacity = match cell.kind {
                Shop => 5.,
                Office => 7.5,
                Factory => 7.,
                _ => return None,
            };
            Some((i, capacity))
        });
        self.workplaces.clear();
        let existing = s.market.active_positions.iter().map(|(&i, &v)| (i, v));
        for (j, num) in existing.chain(starting) {
            if num <= 0. {
                continue;
            }
            let district = comfort::block(j, t.n);
            if totals.contains_key(&district) {
                self.workplaces.insert(j);
            }
            let block = jobs.entry(district).or_default();
            block.positions += num;
            block.count += 1.;
            let (night, var) = match t.cells[j].kind {
                Factory => (0.55, 0.45),
                Shop => {
                    // L103263: commercial shopping capacity per operating shop.
                    block.retail += (num * 2.15).max(8.);
                    (0.35, 0.32)
                }
                _ => (0., 0.18),
            };
            block.night += night;
            block.variability += var;
        }
        // L103261–62. Public buildings employ people too, and schools, clinics
        // and the like are places to go. The morning's posts and places count.
        for &i in totals.keys() {
            jobs.entry(i).or_default();
        }
        for (&i, &posts) in s.market.public_posts.iter().filter(|q| *q.1 > 0.) {
            let district = comfort::block(i, t.n);
            if let Some(b) = totals.get_mut(&district) {
                b.institution(t.cells[i].kind.id());
            }
            if let Some(work) = jobs.get_mut(&district) {
                work.public += posts;
            }
        }
        for (&i, work) in &mut jobs {
            let places = s.market.place_snapshot.get(&Town::mobility_center(i, t.n));
            work.places = places.copied().unwrap_or_default();
        }
        // T507 sees the active slots and sites opened today. Include
        // commercial districts without households in this same snapshot.
        let key = |i: usize| ((i / t.n / w) * 10000 + i % t.n / w) as u32;
        let mut regions = BTreeMap::new();
        for (&i, work) in &jobs {
            if !totals.contains_key(&i) {
                regions.insert(key(i), Self::work_region(self.talent, None, work));
            }
        }
        let cover = t.district_cover();
        let rebuild = t.lost_generation_today();
        let passes = 6 * usize::from(rebuild)
            + 2 * usize::from(t.day.is_multiple_of(5))
            + 4 * usize::from(t.day.is_multiple_of(7))
            + 2 * usize::from(t.day.saturating_sub(2).is_multiple_of(7));
        for (&i, b) in &mut totals {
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
            q.low = rounded(low / n);
            q.middle = rounded(mid / n);
            q.high = Some(rounded(b.incomes[2] / n));
            q.cost = milli(b.costs / n).max(0.45);
            q.affordability = milli(b.buying / n);
            let center = Town::mobility_center(i, t.n);
            let work = jobs.entry(i).or_default();
            work.cohesion = b.cohesion();
            work.cover = cover.get(&center).copied().unwrap_or_default();
            q.jobs = work.positions + work.public;
            q.shopping = work.retail;
            q.night_shift = work.night / work.count.max(1.);
            q.variability = work.variability / work.count.max(1.);
            q.access = t
                .opportunity_scores
                .get(&center)
                .map_or(sat(b.access / n), |&x| sat(f64::from(x) / 100.));
            if rebuild || t.day.is_multiple_of(7) {
                // L107536 precedes the two social passes inside T509.
                // Never advance the actual social stocks twice.
                let mut early = q.clone();
                early.observe(t, s, center, passes - 2, work);
                regions.insert(k, Self::work_region(self.talent, Some(&early), work));
            }
            q.observe(t, s, center, passes, work);
            regions
                .entry(k)
                .or_insert_with(|| Self::work_region(self.talent, Some(q), work));
        }
        // L107519, L107536. A district with enterprises but no active jobs
        // still has baseline connectivity and capability.
        for &(i, _, _, _) in accounts {
            regions
                .entry(key(i))
                .or_insert_with(|| Self::work_region(self.talent, None, &LocalWork::default()));
        }
        // L107519–39 and L107888–901. T507 consumes today's T506
        // capabilities. A newly populated job district is no longer vacant.
        let exposure = market.firms.close_after_survey(
            t,
            accounts,
            self.risk(),
            t.day,
            market.benchmark(),
            &regions,
        );
        let mut city_firms = [0.; 6];
        for (i, indicators) in market.firms.indicators() {
            let block = jobs.entry(comfort::block(i, t.n)).or_default();
            block.weight += indicators[0];
            block.output += indicators[1] * indicators[0];
            city_firms[0] += indicators[0];
            for j in 1..6 {
                city_firms[j] += indicators[j] * indicators[0];
            }
        }
        let mut skills = 0.;
        let mut pipeline = 0.;
        let mut total = 0_f64;
        for (&i, b) in &mut totals {
            let k = ((i / t.n / w) * 10000 + i % t.n / w) as u32;
            let q = self
                .blocks
                .get_mut(&k)
                .expect("observed residential district");
            let n = b.people;
            let work = &jobs[&i];
            // L107771 reads the T507 report, including the previous
            // migration survey and its links with the diaspora.
            let region = regions[&k];
            q.cluster = region.cluster;
            q.spillover = if work.weight > 0. {
                rounded(q.cluster * 0.62 + region.cross * 0.25)
            } else {
                0.
            };
            let productivity = if work.weight > 0. {
                rounded(work.output / work.weight)
            } else {
                1.
            };
            q.innovation_pull = q.cluster * 0.25 + productivity / 1.18 * 0.20 + q.spillover * 0.18;
            skills += region.skills;
            let child = 0.16 * 0.532 + 0.12 * q.incumbent + 0.12 * q.connected + 0.06;
            let stable = child * 0.28
                + q.incumbent * 0.18
                + q.care * 0.18
                + 0.72 * 0.13
                + 0.13 * 0.15
                + (1. - q.time_poverty) * 0.08;
            pipeline += n * (child * 0.30 + stable * 0.28 + q.connected * 0.18);
            total += n;
            b.opportunity = Some(q.opportunity);
        }
        if rebuild
            || !self.ready
            || t.day.is_multiple_of(7)
            || t.day.saturating_sub(2).is_multiple_of(7)
        {
            let forced =
                rebuild || !self.ready || !t.day.is_multiple_of(7) || t.day.is_multiple_of(28);
            let talent = if self.talent > 0. { self.talent } else { 0.18 };
            self.talent =
                talent + (pipeline / total.max(1.) - talent) * if forced { 0.018 } else { 0.006 };
            let global = global_pull(market, skills / jobs.len().max(1) as f64, city_firms);
            for q in self.blocks.values_mut().filter(|q| q.residents > 0.) {
                q.innovation_pull = sat(q.innovation_pull + rounded(self.talent) * 0.17);
                q.global_pull = global;
                q.diaspora = if self.diaspora > 0. {
                    self.diaspora
                } else {
                    0.1
                };
            }
        }
        comfort::update_neighbours(t, market, totals);
        exposure
    }

    pub(super) fn close(
        &mut self,
        t: &Town,
        market: &mut MarketState,
        s: &Stats,
        opened: &[usize],
        accounts: &[PayRow],
    ) {
        if self.ready && self.ledger_day >= t.day {
            return;
        }
        if s.pop > 0 || s.market.active_positions.values().any(|&q| q > 0.) {
            let key = t.active_route_key();
            if self.path_weather.is_none_or(|(old, _)| old != key) {
                self.path_weather = Some((key, t.weather));
            }
        }
        // L107910–24: invalidated enterprises trigger a full authority
        // refresh before the bank close, even between weekly reviews.
        let rebuild = t.lost_generation_today();
        let accounts = if rebuild
            || !self.ready
            || t.day.is_multiple_of(5)
            || t.day.is_multiple_of(7)
            || t.day.saturating_sub(2).is_multiple_of(7)
        {
            self.survey(t, market, s, opened, accounts)
        } else {
            market.firms.close_after_survey(
                t,
                accounts,
                self.risk(),
                t.day,
                market.benchmark(),
                &BTreeMap::new(),
            )
        };
        let benchmark = market.benchmark();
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
        let mut financial = [0.; 3];
        let weekly = rebuild || !self.ready || t.day.is_multiple_of(7);
        if weekly {
            self.weekly_workplaces.clone_from(&self.workplaces);
        }
        let mut city = [0_f64; 5];
        let mut diaspora = 0.;
        let employment = if s.market.workers <= 1 && s.pop == 0 {
            0.7
        } else {
            (s.market.employed / f64::from(s.market.workers.max(1))).clamp(0.3, 1.)
        };
        for (&key, q) in &mut self.blocks {
            let n = q.residents;
            if n <= 0. {
                continue;
            }
            let h = noise(t.seed, key);
            if weekly {
                let row = q.update_mobility(
                    t,
                    s,
                    self.ready,
                    // Older native saves lack the last weekly survey date.
                    if self.migration_day == 0 {
                        7.
                    } else {
                        f64::from(t.day.saturating_sub(self.migration_day))
                    },
                );
                // L107774, L107777. Cross-network policy bonuses are
                // not available here. The city mean affects the next week.
                let target = sat(market.partners.knowledge * 0.18
                    + q.cohorts[6] / q.newcomers.max(1.) * 0.12
                    + (q.departures / n * 0.1).min(0.1));
                let previous = if q.diaspora_stock > 0. {
                    q.diaspora_stock
                } else {
                    0.08
                };
                q.diaspora_stock =
                    previous + (target - previous) * if self.ready { 0.10 } else { 0.22 };
                diaspora += rounded(q.diaspora_stock) * n;
                city[0] += n;
                city[1] += row[0];
                for j in 1..4 {
                    city[j + 1] += n * row[j];
                }
            }
            // L107774/888: use the last reported weekly share until
            // migration is recounted, even if a social survey runs first.
            let new = rounded(sat(q.newcomers / q.start.max(1.)));
            let hi = q.high.unwrap_or_else(|| sat(1. - q.low - q.middle));
            let income = 0.64 * q.low + 1.03 * q.middle + 1.68 * hi;
            let own =
                (0.37 + 0.15 * q.middle + 0.22 * hi - 0.14 * new - 0.12 * (q.cost - 1.).max(0.))
                    .clamp(0.16, 0.82);
            let financed = own - own * (0.29 + 0.28 * hi);
            let fixed = financed * (0.70 + 0.08 * q.middle);
            let value = n * (760. + 1350. * income) * (0.88 + 0.20 * q.cost);
            let debt = value * (0.43 * fixed + 0.57 * (financed - fixed)) * (0.86 + 0.20 * h);
            let consumer = n * (28. + 56. * q.low + 22. * q.middle) * (0.08 + h * 0.08);
            let liquid = q.close_cash(t.day, self.ready, income, new);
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
            // L107888, 107901 and 107927. Each district reports its own
            // book to cents and its indicators to four decimal places.
            let delinquency = rounded(((pay - 0.24) * 1.6 + (1. - access) * 0.10).clamp(0., 0.55));
            let debt = banks::fixed(debt, 100.);
            let consumer = banks::fixed(consumer, 100.);

            losses += (debt + consumer) * delinquency;
            #[cfg(test)]
            if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
                println!(
                    "MORTGAGE,{},{},{key},{n},{debt},{consumer},{liquid},{delinquency},{},{},{new},{trust}",
                    t.seed,
                    t.day,
                    q.cost,
                    rounded(access)
                );
            }
            e.mortgage += debt;
            e.consumer += consumer;
            e.deposits += liquid;
            assets += banks::fixed(value, 100.) + liquid;
            people += n;
            credit += n * rounded(access);
            burden += n * rounded(pay);
            buyers += n * rounded(sat(access * 0.60 * (1. - q.cost * 0.12)));
            let lock = fixed * sat((benchmark + 0.017 - (0.027 + h * 0.018)) / 0.055);
            let absorption = if q.mobility_ready {
                q.absorption
            } else {
                // T510 L107888 uses ??, so an empty T509 census contributes
                // a measured zero until its next weekly update.
                self.mobility
                    .map_or(if self.migration_day == 0 { 0.5 } else { 0. }, |v| v[2])
            };
            financial[0] += n * rounded(sat((1. - lock) * 0.4 + access * 0.30 + absorption * 0.30));
            financial[1] += n * rounded(lock);
            financial[2] += n * rounded(sat(access + hi * 0.18) - sat(access - q.low * 0.18));
        }
        if weekly {
            self.migration_day = t.day;
            self.diaspora = rounded(diaspora / city[0].max(1.));
            self.mobility = (city[0] > 0.).then(|| {
                [
                    city[0],
                    milli(city[1]),
                    rounded(city[2] / city[0]),
                    rounded(city[3] / city[0]),
                    rounded(city[4] / city[0]),
                ]
            });
        }
        self.finance = Some(financial.map(|v| rounded(v / people.max(1.))));
        let household_debt = e.mortgage + e.consumer;
        e.household_default = if household_debt > 0. {
            losses / household_debt
        } else {
            0.
        };
        self.credit = rounded(credit / people.max(1.));
        self.burden = rounded(burden / people.max(1.));
        self.buyers = rounded(buyers / people.max(1.));
        self.pressure = banks::fixed(
            // The pinned city's housing snapshot has no nested city
            // demandPressure field. T510 falls back to zero for that term.
            sat(0.35 * e.mortgage / assets.max(1.) + (benchmark - 0.04) * 0.9),
            1e4,
        );
        self.risk = banks::systemic_risk(e);
        #[cfg(test)]
        if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
            println!(
                "RISK,{},{},{},{},{},{},{},{},{},{},{}",
                t.seed,
                t.day,
                e.mortgage,
                e.consumer,
                e.firm,
                e.deposits,
                e.household_default,
                e.firm_default,
                e.previous_risk,
                e.hidden_exposure,
                self.risk
            );
        }
        #[cfg(test)]
        if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
            println!(
                "CREDIT,{},{},{},{},{},{},{},{}",
                t.seed,
                t.day,
                self.credit,
                self.risk,
                self.burden,
                self.pressure,
                self.buyers,
                banks::nonperforming(e)
            );
            println!(
                "MOBILITY,{},{},{:?},{:?}",
                t.seed, t.day, self.finance, self.mobility
            );
        }
        self.ledger_day = t.day;
        self.ready = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t502_weather_survives_save_until_the_active_network_changes() {
        let mut t = Town::generate(20, 22, 3);
        let i = 10 * t.n + 10;
        t.cells[i] = Cell {
            kind: Road,
            level: 0,
        };
        let key = t.active_route_key();
        let old: Households = serde_json::from_str("{}").unwrap();
        t.market.household = old;
        t.weather = 1;
        assert_eq!(t.mobility_weather(), 1);
        t.market.household.path_weather = Some((key, 0));
        let saved = serde_json::to_string(&t.market.household).unwrap();
        t.market.household = serde_json::from_str(&saved).unwrap();
        assert_eq!(t.mobility_weather(), 0);
        t.cells[i] = Cell {
            kind: Home,
            level: 1,
        };
        assert_eq!(t.mobility_weather(), 1);
        t.market.household.path_weather = Some((key, 5));
        assert!(!t.market.household.valid());
    }

    #[test]
    fn t509_quarterly_payroll_uses_last_week_only_for_existing_workplaces() {
        // Exact T509 district inputs from quarter-detail, then D32/D26 pay.
        for (seed, root, connected, inputs, expected) in [
            (
                777,
                2843,
                0.275,
                [0.2624, 0.2546, 0.4197, 0.2588, 0.3898],
                1.0009975136,
            ),
            (
                87263,
                2928,
                0.283,
                [0.3203, 0.267, 0.4194, 0.2413, 0.3729],
                1.001726417,
            ),
        ] {
            let [share, complement, credential, loss, pressure] = inputs;
            let factor = mobility_labor(share, complement, credential, loss, pressure);
            assert!((factor - expected).abs() < 1e-12);
            let mut t = Town::generate(72, seed, 3);
            for i in [root, root + 1] {
                t.cells[i] = Cell {
                    kind: Shop,
                    level: 1,
                };
            }
            let h = &mut t.market.household;
            h.workplaces.extend([root, root + 1]);
            h.weekly_workplaces.insert(root);
            h.blocks.insert(
                (root / 576 * 10000 + root % 72 / 8) as u32,
                District {
                    residents: 24.,
                    connected,
                    opportunity_gap: 0.043,
                    migration_labor: Some(factor),
                    ..Default::default()
                },
            );
            {
                let mut rows = t.survey_labor();
                let (r, [social, cap, mobility]) = rows.next().unwrap();
                assert_eq!(r, root);
                assert!((social - (1. + connected * 0.08 - 0.043 * 0.025)).abs() < 1e-12);
                assert_eq!((cap, mobility), (0.9, factor));
                assert_eq!(rows.next().unwrap().1[2], 1.);
            }
            // Zero staffing yesterday means no sampled access. Survey
            // coverage still applies when the doors reopen this morning.
            let mut life = crate::life::Life::default();
            life.apply_work_access(&mut t);
            assert!((t.access_jobs[&root] - 0.90 * factor).abs() < 1e-10);
            assert_eq!(t.access_jobs[&(root + 1)], 0.90);
        }
    }

    #[test]
    fn t510_new_district_collects_cash_but_not_credit_history_on_arrival() {
        let h = noise(22, 50002);
        let income = 0.64 * 0.72 + 1.03 * 0.25 + 1.68 * 0.03;
        let mut q = District {
            residents: 7.,
            liquid: 165. + 145. * h,
            history: 0.36 + 0.28 * h,
            last_day: 5,
            ..Default::default()
        };
        let mut baseline = q.clone();
        let history = q.history;
        assert_eq!(q.close_cash(5, true, income, 0.), 1940.84);
        assert_eq!(q.history, history);
        assert_eq!(baseline.close_cash(5, false, income, 0.), 1940.84);
        assert_eq!(baseline.close_cash(6, true, income, 0.), 1940.84);
        let mut resumed: District =
            serde_json::from_slice(&serde_json::to_vec(&q).unwrap()).unwrap();
        assert_eq!(resumed.close_cash(6, true, income, 0.), 1945.13);
        assert!((resumed.history - history - 0.004).abs() < 1e-12);
        assert_eq!(resumed.close_cash(7, true, income, 0.), 1949.42);
    }

    #[test]
    fn t510_high_seed_uses_signed_number_before_imul() {
        // Reference output of balHash510(50032,51001) with the high bit set.
        assert_eq!(
            noise(0xabcd_ef12, 50032),
            2_775_622_922. / f64::from(u32::MAX)
        );
    }

    #[test]
    fn t509_first_migration_survey_includes_two_health_reviews_and_no_vacancy_bonus() {
        let mut t = Town::blank();
        t.cash = 100;
        let mut s = t.stats();
        s.jobs = 0;
        s.income = -1;
        s.market.public_staff_fill = Some(1.);
        s.market.occupancy = 1.;
        s.market.pressure = 0.;
        s.market.workers = 1;
        let mut q = District {
            residents: 8.,
            cost: 1.019,
            opportunity: 0.213,
            affordability: 0.981,
            low: 0.72,
            middle: 0.25,
            high: Some(0.03),
            bond: 0.656,
            incumbent: 1.,
            connected: 0.145,
            civic: 0.347,
            heat: 0.08,
            innovation_pull: 0.0685 * 0.25 + 0.20 / 1.18 + 0.1803 * 0.17,
            global_pull: 0.3373 * 0.28 + 0.0664 * 0.27 + 0.3687 * 0.22 + 0.5899 * 0.13,
            ..Default::default()
        };
        q.care_budget(0., 0.);
        assert_eq!(q.care, 0.2006);
        q.care_budget(0., 0.);
        assert_eq!((q.care, q.time_poverty, q.shock), (0.1898, 0.2034, 0.2627));
        let indicators = q.update_mobility(&t, &s, false, 0.);
        assert_eq!(indicators, [0.032, 0.3234, 0.408, 0.4743]);
        assert_eq!(q.trust, 0.4307);
    }

    #[test]
    fn t509_attrition_is_higher_for_temporary_workers_than_families() {
        let mut q = District {
            residents: 100.,
            newcomers: 14.,
            cohorts: [2.; 7],
            ..Default::default()
        };
        q.resettle(0., 4., [1.; 7], 0.5, 1.);
        assert!(q.cohorts[4] < q.cohorts[3]);
        assert!((q.newcomers - 10.).abs() < 1e-10);
        assert!(q.established > 0. && q.integrated > 0.);
        assert!((q.departures - 4.).abs() < 1e-10);
    }

    #[test]
    fn t506_job_access_frees_time_without_creating_care_seats() {
        let mut q = District {
            residents: 8.,
            low: 0.72,
            middle: 0.25,
            high: Some(0.03),
            bond: 0.656,
            incumbent: 1.,
            ..Default::default()
        };
        let mut other = q.clone();
        q.care_budget(0., 0.);
        other.care_budget(0.8, 0.);
        assert_eq!(q.care, other.care);
        assert!(q.time_poverty > other.time_poverty);
        assert!((0.18..0.21).contains(&q.care));
    }

    #[test]
    fn t509_weekly_origin_stock_and_snapshots_survive_reload() {
        let t = Town::blank();
        let s = t.stats();
        let mut q = District {
            residents: 8.,
            affordability: 1.,
            bond: 0.656,
            civic: 0.347,
            connected: 0.145,
            opportunity: 0.213,
            care: 0.19,
            ..Default::default()
        };
        q.update_mobility(&t, &s, false, 0.);
        assert_eq!(q.newcomers, 0.);
        q.residents = 29.;
        let result = q.update_mobility(&t, &s, true, 5.);
        let base = 21. * if t.immigration > 0 { 0.82 } else { 0.52 };
        assert!((base..base + 0.11).contains(&q.newcomers));
        assert!(result[1] > 0. && result[3] > 0.);
        let mut h = Households {
            ready: true,
            finance: Some([0.6, 0.1, 0.2]),
            mobility: Some([29., result[0], result[1], result[2], result[3]]),
            ..Default::default()
        };
        h.blocks.insert(1, q);
        let mut restored: Households =
            serde_json::from_str(&serde_json::to_string(&h).unwrap()).unwrap();
        assert!(restored.valid());
        assert_eq!(restored.finance_growth(), h.finance_growth());
        assert_eq!(restored.mobility_growth(), h.mobility_growth());
        let q = restored.blocks.get_mut(&1).unwrap();
        q.residents = 5.;
        q.update_mobility(&t, &s, true, 7.);
        assert!(q.newcomers > 0. && q.newcomers < 0.02);
        restored.mobility.as_mut().unwrap()[3] = 1.1;
        assert!(!restored.valid());
    }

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
