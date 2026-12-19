//! Closing-day policy observations. Monetary, demand, population, coverage
//! and service counters come from the same simulation tick. The traffic
//! share, availability, business output and incident ratios below are
//! proxies where T793 has separate, more detailed simulation subsystems.
use super::*;

pub(super) fn family(key: u8) -> usize {
    // Keys with the same family can confound one another's assessment.
    const FAMILIES: [u8; 108] = [
        5, 5, 5, 19, 3, 1, 3, 16, 23, 19, 1, 1, 23, 18, 16, 10, 10, 10, 22, 22, 22, 22, 1, 1, 1,
        16, 16, 18, 18, 21, 16, 21, 16, 19, 21, 10, 16, 23, 23, 10, 1, 23, 23, 1, 9, 1, 10, 23, 9,
        16, 1, 1, 1, 1, 14, 1, 1, 23, 1, 1, 1, 1, 1, 11, 18, 1, 1, 1, 23, 14, 2, 13, 10, 20, 11,
        23, 12, 12, 13, 7, 4, 10, 10, 1, 1, 4, 5, 4, 18, 4, 10, 10, 4, 10, 23, 10, 7, 7, 7, 7, 7,
        7, 6, 8, 15, 0, 6, 17,
    ];
    usize::from(FAMILIES[usize::from(key)])
}

pub(super) fn shock_observed(id: &str, t: &Town, s: &Stats) -> bool {
    // L75113, L91156, L93068 and L106994. T504 reads the legacy
    // floodTiles event list. Physical water marks and DRAIN_URBAN454
    // do not populate it. Keep a legacy standalone flood countdown.
    let legacy_flood = t.hazard_days[1] > 0 && t.recovery.flood.is_empty();
    let hazard = |i: usize| t.hazard_days[i] > 0;
    match id {
        // Earthquake, flood, tornado, unrest, plague, drought, blizzard.
        // Routine fires, meteor strikes and leaks are not T793 review gates.
        "insurance" => legacy_flood || [0, 3, 5, 6, 7, 8].into_iter().any(hazard),
        "spongeCity" => t.weather_code() == 2 || t.recovery.rain >= 3 || legacy_flood,
        // L106994: exactly 12% unmet demand does not open the review.
        // A zero stock balance can coexist with fully satisfied demand.
        "emergencyStockpile492" if s.market.indicators.is_some() => {
            s.market.supply.iter().any(|&ratio| ratio < 0.88)
        }
        "emergencyStockpile492" => t.food <= 0 || t.fuel <= 0,
        _ => true,
    }
}

// T793 L107002–06: sample the actual economic indicators used by the
// market at approval. Older saves have no such sample and use legacy proxies.
#[derive(Clone, Serialize, Deserialize)]
struct MarketMetrics {
    employment: f64,
    affordability: f64,
    pressure: f64,
    occupancy: f64,
    demand: f64,
    production: f64,
    supply_stress: f64,
    capacity_stress: f64,
    shortage: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Baseline {
    #[serde(default)]
    market: Option<MarketMetrics>,
    /// Unmet demand, spare water, reuse, dirty water and storm water.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cycle: Option<[f64; 5]>,
    income: i32,
    demand: [i32; 3],
    pop: i32,
    jobs: i32,
    happy: i32,
    pollution: i32,
    tourists: i32,
    riders: i32,
    safety: i32,
    traffic: i32,
    waste: i32,
    water: i32,
    fire_cover: i32,
    school_cover: i32,
    reserves: i32,
    buildings: i32,
    incidents: i32,
}

impl Baseline {
    pub fn capture(t: &Town, s: &Stats, riders: i32) -> Self {
        let mut homes = 0;
        let mut schools = 0;
        let mut fire = 0;
        let mut buildings = 0;
        let mut incidents = 0;
        for i in t.occupied() {
            let cell = t.cells[i];
            if cell.level == 0 || !matches!(cell.kind, Kind::Home | Kind::Shop | Kind::Factory) {
                continue;
            }
            buildings += 1;
            incidents += i32::from(t.incidents.contains_key(&i));
            if cell.kind == Kind::Home {
                homes += 1;
                let mask = s.coverage.get(&i).copied().unwrap_or(0);
                fire += i32::from(mask & 2 != 0);
                schools += i32::from(mask & 4 != 0);
            }
        }
        let coverage = |served: i32| {
            if homes == 0 {
                10_000
            } else {
                (i64::from(served) * 10_000 / i64::from(homes)) as i32
            }
        };
        let m = &s.market;
        let market = m
            .indicators
            .map(
                |[demand, production, supply_stress, capacity_stress]| MarketMetrics {
                    employment: m.employment,
                    affordability: m.affordability,
                    pressure: m.pressure,
                    occupancy: m.occupancy,
                    demand,
                    production,
                    supply_stress,
                    capacity_stress,
                    shortage: 1. - m.supply.into_iter().fold(1., f64::min),
                },
            );
        Self {
            market,
            cycle: (t.n != 20).then(|| crate::sim::mayor::water_shares(t)),
            income: s.income,
            demand: s.demand,
            pop: s.pop,
            jobs: s.jobs,
            happy: s.happy,
            pollution: s.pollution,
            tourists: s.tourists,
            riders,
            safety: s.safety,
            traffic: s.traffic,
            waste: t.waste,
            water: s.water,
            fire_cover: coverage(fire),
            school_cover: coverage(schools),
            reserves: t.food.min(t.fuel),
            buildings,
            incidents,
        }
    }

    fn job_ratio(&self) -> f64 {
        if self.pop == 0 {
            1.
        } else {
            f64::from(self.jobs) / f64::from(self.pop.max(1))
        }
    }
    fn transit(&self) -> f64 {
        f64::from(self.riders) / f64::from(self.pop.max(self.riders).max(1))
    }
    fn incident_rate(&self) -> f64 {
        f64::from(self.incidents) / f64::from(self.buildings.max(1))
    }

    fn compare(&self, old: &Self, key: u8, raising: bool, fallback: f64) -> (f64, bool) {
        let change = |now: i32, before: i32| f64::from(now) - f64::from(before);
        let net = change(self.income, old.income);
        let joy = change(self.happy, old.happy);
        let jobs = self.job_ratio() - old.job_ratio();
        let market = self.market.as_ref().zip(old.market.as_ref());
        let diff =
            |f: fn(&MarketMetrics) -> f64, legacy: f64| market.map_or(legacy, |(a, b)| f(a) - f(b));
        let production = diff(|m| m.production, jobs);
        let employment = diff(|m| m.employment, jobs);
        let trips = self.transit() - old.transit();
        let air = -change(self.pollution, old.pollution);
        let safety = change(self.safety, old.safety);
        let congestion = -change(self.traffic, old.traffic);
        // The HUD spans 0..100, T793 demand spans -1..1, so the
        // 0.12 review scale represents six display points, not twelve.
        let demand = |i: usize| change(self.demand[i], old.demand[i]) / 6.;
        let business = diff(|m| m.demand, change(self.demand[1], old.demand[1]) / 50.);
        // L106939–42 and L106927. The water policies answer for the water
        // cycle. Less is better, except for spare and reused water.
        let cycle = self.cycle.zip(old.cycle);
        let water = |k: usize, scale: f64, legacy: f64| {
            cycle.map_or(legacy, |(a, b)| {
                (a[k] - b[k]) / if matches!(k, 1 | 2) { scale } else { -scale }
            })
        };
        let supply =
            change(self.water, old.water) / (f64::from(old.water.saturating_abs().max(10)) * 0.10);
        let normalized = |v: f64| v.clamp(-2., 2.);
        let weighted = |a, weight_a, b, weight_b| {
            (normalized(a) * weight_a + normalized(b) * weight_b) / (weight_a + weight_b)
        };
        // T793 guardrails constrain the verdict independently of primary weights.
        let (score, guard) = match key {
            0..=2 if raising => (net / 18., demand(usize::from(key))),
            0..=2 => (demand(usize::from(key)), net / 18.),
            3 => (safety / 2., joy / 3.5),
            4 => (
                -change(self.waste, old.waste) / (f64::from(old.waste.max(10)) * 0.15),
                net / 18.,
            ),
            5 => (change(self.tourists, old.tourists) / 120., 0.),
            6 => (
                weighted(water(3, 0.15, air / 15.), 1., joy / 3., 0.5),
                production / 0.1,
            ),
            7 => (weighted(trips / 0.07, 1., congestion / 7., 0.8), net / 24.),
            8 => (
                weighted(
                    change(self.school_cover, old.school_cover) / 800.,
                    1.,
                    joy / 2.5,
                    0.6,
                ),
                0.,
            ),
            9 => (
                weighted(
                    (old.incident_rate() - self.incident_rate()) / 0.015,
                    1.,
                    change(self.fire_cover, old.fire_cover) / 800.,
                    0.7,
                ),
                0.,
            ),
            10 => (weighted(jobs / 0.08, 0.8, production / 0.10, 1.), net / 22.),
            11 => (business / 0.12, (safety / 2.).min(congestion / 5.)),
            12 => (joy / 2.5, safety / 8.),
            13 => (safety / 10., net / 20.),
            14 => (trips / 0.06, congestion / 12.),
            15 => (
                diff(|m| m.affordability, fallback * 0.12) / 0.12,
                (net / 18.).min(-diff(|m| m.pressure, 0.) / 0.12),
            ),
            17 => (
                weighted(
                    trips / 0.1,
                    1.,
                    diff(|m| m.occupancy, trips * 0.6) / 0.06,
                    0.7,
                ),
                diff(|m| m.affordability, 0.) / 0.08,
            ),
            18 => (
                weighted(water(0, 0.08, supply), 1., water(1, 0.10, supply), 0.8),
                0.,
            ),
            19 => (
                weighted(water(2, 0.12, supply), 1., water(0, 0.06, supply), 0.6),
                0.,
            ),
            20 => (water(3, 0.12, air / 12.), production / 0.08),
            21 => {
                let incidents = old.incident_rate() - self.incident_rate();
                (water(4, 0.12, incidents / 0.12), 0.)
            }
            22 => (
                weighted(
                    -diff(|m| m.supply_stress, -fallback * 0.12) / 0.12,
                    0.9,
                    -diff(|m| m.capacity_stress, -fallback * 0.12) / 0.12,
                    1.,
                ),
                net / 24.,
            ),
            23 => (business / 0.12, net / 20.),
            24 => (
                weighted(production / 0.10, 1., employment / 0.08, 0.8),
                net / 20.,
            ),
            25 => (congestion / 8., 0.),
            26 => (congestion / 6., business / 0.08),
            27 => (fallback, net / 18.),
            28 => {
                let reserves = change(self.reserves, old.reserves) / 2.5;
                (
                    weighted(
                        reserves,
                        1.,
                        -diff(|m| m.shortage, -reserves * 0.12) / 0.12,
                        0.9,
                    ),
                    net / 18.,
                )
            }
            _ => (fallback, 0.),
        };
        (normalized(score), guard < -0.45)
    }
}

impl Plan {
    pub(super) fn review(
        &mut self,
        key: u8,
        now: &Baseline,
        day: u32,
        capacity: u32,
        peers: u8,
        junction: Option<(f64, bool)>,
    ) {
        // Use a single observed proxy for specialist programmes, or for a
        // pre-migration save that lacks the multi-indicator baseline.
        let scale = (f64::from(self.baseline).abs() * 0.1).max(1.);
        let fallback = (f64::from(self.delta) / scale).clamp(-2., 2.);
        let (score, breached) = junction.unwrap_or_else(|| {
            self.sample.as_ref().map_or((fallback, false), |old| {
                now.compare(old, key, self.target > self.old, fallback)
            })
        });
        let days = f64::from(day.saturating_sub(self.live).max(1));
        let (coverage, control) = if let Some(q) = &self.road {
            let (applied, n, controls) = q.counts();
            (
                applied as f64 / n.max(1) as f64,
                if controls >= n.min(3) { 0.1 } else { 0. },
            )
        } else {
            (1., if (29..35).contains(&key) { 0. } else { 0.1 })
        };
        let confidence = (0.25
            + (days / 60.).min(0.25)
            + 0.20 * coverage
            + f64::from(capacity) * 0.00015
            + control
            - f64::from(peers) * 0.08)
            .clamp(0., if self.shock { 1. } else { 0.38 });
        self.verdict = if confidence < 0.45 {
            4
        } else if breached || score < -0.2 {
            3
        } else if score >= 0.18 {
            1
        } else {
            2
        };
        self.confidence = (confidence * 100.).round() as u8;
        self.score = (score * 100.).round() as i16;
        // Verdict and HUD both use the raw value, not the rounded record.
        self.review_milli = Some([score, confidence].map(|v| {
            let magnitude = crate::sim::fixed(v.abs(), 1000.);
            (magnitude.copysign(v) * 1000.).round() as i16
        }));
        self.breached = breached;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_water_policy_answers_for_the_water_cycle_and_not_for_growth() {
        let t = Town::generate(72, 777, 1);
        let old = Baseline::capture(&t, &t.stats(), 0);
        let mut now = old.clone();
        // More people drink, but everyone still gets enough.
        now.water -= 40;
        assert_eq!(now.compare(&old, 18, true, 0.), (0., false));
        // Eight points more of the demand goes unmet.
        now.cycle.as_mut().unwrap()[0] += 0.08;
        let (score, _) = now.compare(&old, 18, true, 0.);
        assert!((score + 1. / 1.8).abs() < 1e-9, "{score}");
        // A sample taken by an older version only knows the balance.
        now.cycle = None;
        assert_eq!(now.compare(&old, 18, true, 0.), (-2., false));
    }
}
