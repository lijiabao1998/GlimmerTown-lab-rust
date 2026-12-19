//! T470. Where a work of the whole town fits best.
use super::{desk::*, *};

/// What lies within three cells of a site.
#[derive(Clone, Copy, Default)]
pub(super) struct Near {
    pub road: f64,
    rail: f64,
    water: f64,
    homes: f64,
    works: f64,
    /// Mean land value.
    land: f64,
}
/// Road, rail, water, home, industry and land value of one cell.
fn marks(t: &Town, land: &[f64], i: usize) -> [f64; 6] {
    let k = t.cells[i].kind;
    let flag = |v: bool| f64::from(u8::from(v));
    let here = built(t, i) && t.anchor(i) == i;
    [
        flag(k.is_road()),
        flag(t.has(i, "rail")),
        flag(t.under(i).kind == Water),
        flag(here && dwelling(t, i)),
        flag(
            here && (k == Factory
                || matches!(
                    k.id(),
                    "oilwell"
                        | "mine"
                        | "foodPlant"
                        | "warehouse"
                        | "brewery"
                        | "techpark"
                        | "freight"
                        | "datacenter"
                        | "gaswell"
                        | "fertplant"
                        | "refinery"
                        | "steelMill"
                        | "shipyard"
                )),
        ),
        land[i],
    ]
}

/// Running sums over the map, so that every site costs the same to judge.
pub(super) struct Atlas {
    n: usize,
    sums: Vec<[f64; 6]>,
}
impl Atlas {
    pub fn new(t: &Town) -> Self {
        let n = t.n;
        let w = n + 1;
        let land = t.land_map();
        let mut sums = vec![[0.; 6]; w * w];
        for y in 0..n {
            let mut row = [0.; 6];
            for x in 0..n {
                let here = marks(t, &land, y * n + x);
                for k in 0..6 {
                    row[k] += here[k];
                    sums[(y + 1) * w + x + 1][k] = sums[y * w + x + 1][k] + row[k];
                }
            }
        }
        Self { n, sums }
    }
    pub(super) fn near(&self, i: usize, size: usize) -> Near {
        let (n, w) = (self.n, self.n + 1);
        let (x, y) = (i % n, i / n);
        let (x0, x1) = (x.saturating_sub(3), (x + size + 3).min(n));
        let (y0, y1) = (y.saturating_sub(3), (y + size + 3).min(n));
        let at = |x: usize, y: usize, k: usize| self.sums[y * w + x][k];
        let [road, rail, water, homes, works, land] =
            std::array::from_fn(|k| at(x1, y1, k) - at(x0, y1, k) - at(x1, y0, k) + at(x0, y0, k));
        Near {
            road,
            rail,
            water,
            homes,
            works,
            land: land / ((x1 - x0) * (y1 - y0)).max(1) as f64,
        }
    }
}

impl Town {
    /// How well a site suits a city-scale work, 0..100.
    pub(super) fn mayor_prospect(&self, id: &str, i: usize, size: usize) -> f64 {
        self.prospect(id, i, size, &Atlas::new(self).near(i, size))
    }
    fn prospect(&self, id: &str, i: usize, size: usize, near: &Near) -> f64 {
        let (x, y) = ((i % self.n) as f64, (i / self.n) as f64);
        let half = (size as f64 - 1.) / 2.;
        let (cx, cy) = self.mayor.center;
        let far = (x + half - cx as f64).hypot(y + half - cy as f64);
        let central = 1. - clamp(far / (self.mayor.radius as f64 + 18.).max(12.));
        let mut v = near.road * 2.
            + near.rail * 3.
            + near.water * 0.5
            + clamp(near.land / 255.) * 12.
            + central * 12.;
        match id {
            "hsrStation" => v += near.rail * 5. + near.road * 2.,
            "grandMedical" => v += 18.,
            "cultureComplex" | "grandPark" => v += near.water * 1.4,
            "adminCampus" | "civiccenter" => v += central * 20.,
            _ => {}
        }
        v.clamp(0., 100.)
    }

    fn site_score(&self, v: &View, id: &str, i: usize, size: usize, near: &Near) -> f64 {
        let heavy = industry(id)
            || matches!(
                id,
                "plant"
                    | "nuclear"
                    | "sewage"
                    | "dump"
                    | "wasteIncinerator"
                    | "desalination"
                    | "airport"
                    | "megaport"
            );
        let mut score = self.prospect(id, i, size, near) + near.road * 2.;
        if heavy {
            score += near.works * 5. - near.homes * 6.;
        } else if matches!(fund(id), Fund::Services | Fund::Culture) || expansion(id) {
            score += near.homes * 5.;
        }
        let around = |r: usize, ok: &dyn Fn(usize) -> bool| {
            around(i, self.n, 1, r).filter(|&j| ok(j)).count() as f64
        };
        let live = |j: usize| self.cells[j].kind.is_road() && v.supply.feeders.lit(j);
        let has = |j: usize, ids: &[&str]| ids.iter().any(|id| self.has(j, id));
        match id {
            "hydro" | "desalination" | "shipyard" | "port" | "marina" | "fishpier" | "fishfarm"
            | "levee" => score += near.water * 5.,
            _ => {}
        }
        match id {
            "socialHousing" => score += near.homes * 2. - near.land * 0.04,
            "basketballCourt" | "tennisCourt" | "playground" | "shelterPark" => {
                score += near.homes * 7.
            }
            "disasterCenter" | "disasterRadar" => score += near.road * 3.,
            "refinery" | "gaswell" | "oilwell" | "steelMill" | "mine" => score += near.works * 5.,
            "ccgt" | "peaker" | "biomass" | "smr" | "bess" | "pumpedStorage" | "hvSubstation"
            | "distSubstation" | "switchingStation" | "gridControl" | "microgrid" | "solarFarm" => {
                score += near.road * 4. + near.works * 2. - near.homes * 2.
            }
            "offshoreWind" => score += near.water * 8.,
            _ => {}
        }
        score
            + match id {
                "distSubstation" | "switchingStation" => {
                    around(4, &|j| has(j, &["lvline", "udline"]) || live(j)) * 6.
                }
                "valveStation" => around(4, &|j| has(j, &["wpipe", "waterMain"])) * 7.,
                "utilityPortal" => {
                    around(5, &|j| {
                        has(j, &["wpipe", "waterMain", "sewerMain", "udline", "ugcable"])
                    }) * 3.
                }
                "hvSubstation" => {
                    around(4, &|j| has(j, &["hvline", "ugcable"])) * 8. + around(3, &live) * 5.
                }
                "bess" | "gridControl" => {
                    around(5, &|j| {
                        built(self, j) && self.anchor(j) == j && generates(self.cells[j].kind)
                    }) * 5.
                }
                _ => 0.,
            }
    }

    /// The best free site for a work of the whole town.
    fn mayor_site(&self, v: &View, atlas: &Atlas, k: Kind) -> Option<usize> {
        let (size, id) = (k.size(), tool(k));
        let score = |i: usize| self.site_score(v, id, i, size, &atlas.near(i, size));
        if capital::upkeep(id).is_some() {
            return self.roadside_site(k, score);
        }
        let r = (self.mayor.radius + 14).clamp(20, 52);
        let step = if size >= 4 { 2 } else { 1 };
        self.window(v.now.center, k, r, step, score)
    }
    /// A gateway of the whole region only asks for a good address. Fields stay
    /// five cells away from the town's quarters (T528).
    pub(super) fn gateway_site(
        &self,
        center: (usize, usize),
        atlas: &Atlas,
        k: Kind,
    ) -> Option<usize> {
        let r = (self.mayor.radius + 16).clamp(24, 50);
        let (size, id) = (k.size(), tool(k));
        let field = matches!(id, "farm" | "bigFarm" | "ranch");
        let town = |j: usize| self.cells[j].kind.zone().is_some();
        self.window(center, k, r, 2, |i| {
            let crowded = field && around(i, self.n, size, 5).any(town);
            self.prospect(id, i, size, &atlas.near(i, size)) - if crowded { 1000. } else { 0. }
        })
    }
    fn window(
        &self,
        (cx, cy): (usize, usize),
        k: Kind,
        r: usize,
        step: usize,
        score: impl Fn(usize) -> f64,
    ) -> Option<usize> {
        let (n, size) = (self.n, k.size());
        let mut best: Option<(f64, usize)> = None;
        for y in (cy.saturating_sub(r).max(1)..=(cy + r).min(n - size - 1)).step_by(step) {
            for x in (cx.saturating_sub(r).max(1)..=(cx + r).min(n - size - 1)).step_by(step) {
                let i = y * n + x;
                if self.check_site(i, k, false).is_err() {
                    continue;
                }
                let score = score(i);
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, i));
                }
            }
        }
        best.map(|b| b.1)
    }
    /// Whether the purse would hold the price on a plain plot. The search for
    /// a site is long, so this comes first.
    pub(super) fn mayor_affords(&self, id: &str) -> bool {
        let list = if self.sandbox {
            0.
        } else {
            kind_of(id).cost() as f32 * self.policy.build
        };
        let spare = f64::from(self.mayor.budget.reserve).max(150.);
        self.purse() >= f64::from(list.round()) + spare
    }
    /// Find a site and build there, if budget and permission allow it.
    pub(super) fn mayor_attempt(
        &mut self,
        s: &ClosingSurvey,
        v: &View,
        atlas: &Atlas,
        id: &'static str,
        urgent: bool,
    ) -> bool {
        let k = kind_of(id);
        let spare = f64::from(self.mayor.budget.reserve).max(150.);
        let Some(i) = self.mayor_site(v, atlas, k) else {
            return false;
        };
        let cost = f64::from(self.cost_at(i, k));
        if self.purse() < cost + spare || !self.mayor_allows(s, i, k, cost, urgent) {
            return false;
        }
        if self.mayor_place(i, k).is_err() {
            return false;
        }
        self.mayor_record(k, cost);
        true
    }
}
/// Plants and storage, which other electric works like to stand beside.
fn generates(k: Kind) -> bool {
    k == Power
        || matches!(
            k.id(),
            "wasteIncinerator" | "bess" | "pumpedStorage" | "microgrid"
        )
        || k.entry()
            .is_some_and(|e| e.class == catalog::Class::Power && e.value > 0)
}
