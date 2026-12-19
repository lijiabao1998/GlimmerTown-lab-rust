//! The water cycle at the evening peak (T472). The mains decide who has
//! water. These figures only tell the mayor how much the town asks for, how
//! much of it comes back, and what the sewage works can clean.
use super::{pipes::*, *};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Cycle {
    /// Everything that the town asks for.
    pub demand: f64,
    /// What has to be drinking water.
    fresh: f64,
    /// Demand that no works can meet.
    pub missed: f64,
    /// Demand without a main, on one that runs thin, or beyond the reach of
    /// the pumps.
    pub low: f64,
    /// Spare drinking water for each unit of demand.
    pub margin: f64,
    /// Treated sewage used once more.
    pub reused: f64,
    pub sewage: f64,
    pub pollution: f64,
    /// Pollution that the works can take, and what they cannot.
    pub cleaning: f64,
    pub dirty: f64,
    /// Storm water, and what neither pumps nor basins catch of it.
    runoff: f64,
    pub storm: f64,
}

/// What a building does with its water.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Home,
    Shop,
    /// Industry, by how much it pollutes.
    Works(f64),
    Green,
    Other,
}
impl Use {
    fn of(t: &Town, i: usize) -> Self {
        if t.towers.contains_key(&i) {
            return Self::Other;
        }
        let k = t.cells[i].kind;
        match k {
            Home => Self::Home,
            Shop => Self::Shop,
            Factory => Self::Works(1.65),
            Park => Self::Green,
            _ => match k.id() {
                "foodPlant" | "warehouse" | "fertplant" | "refinery" | "steelMill" | "shipyard"
                | "fuelDepot" | "gasDepot" | "bulkTerminal" | "containerPort" => Self::Works(2.35),
                "containerLogistics" | "intermodalHub" | "distributionCenter" | "coldStorage"
                | "grainSilo" | "steelYard" => Self::Works(1.35),
                "centralpark" | "grandPark" => Self::Green,
                "foxFinchPub" => Self::Shop,
                _ if k.entry().is_some_and(|e| e.class == Class::Housing) => Self::Home,
                _ => Self::Other,
            },
        }
    }
    /// The evening share of the daily load.
    fn evening(self) -> f64 {
        match self {
            Self::Home => 1.35,
            Self::Shop => 0.75,
            Self::Green => 0.55,
            Self::Works(_) | Self::Other => 0.95,
        }
    }
    /// The part that leaves as sewage, and its pollution.
    fn sewage(self) -> (f64, f64) {
        match self {
            Self::Home => (0.80, 0.55),
            Self::Shop => (0.75, 0.70),
            Self::Works(dirt) => (0.64, dirt),
            Self::Green => (0.10, 0.65),
            Self::Other => (0.68, 0.65),
        }
    }
}
/// Daily load of one building.
fn load(t: &Town, i: usize) -> f64 {
    let c = t.cells[i];
    let level = usize::from(c.level.clamp(1, 3)) - 1;
    let size = t.towers.get(&i).copied().unwrap_or_else(|| c.kind.size());
    let full = match (c.kind, size) {
        (Home, 1) => [1., 1.7, 2.8][level],
        (Shop, 1) => [1.4, 3., 6.][level],
        (Factory, _) => [2.5, 6., 10.][level],
        (Home, 3) => 8.,
        (Shop, 3) => 7.,
        (Park, _) => 4.,
        _ => match c.kind.id() {
            "britishTerrace" | "socialHousing" => 1.7,
            "edwardianLibrary" => 1.8,
            "foxFinchPub" | "pool" | "grainSilo" => 3.,
            "grandPark" | "steelYard" => 4.,
            "datacenter" | "fuelDepot" => 5.,
            "hospital" | "warehouse" | "hsrStation" | "distributionCenter" | "gasDepot" => 6.,
            "foodPlant" | "containerLogistics" | "coldStorage" => 7.,
            "airport" | "grandMall" | "fertplant" | "intermodalHub" => 8.,
            "shipyard" | "bulkTerminal" => 9.,
            "resort" | "refinery" => 10.,
            "steelMill" | "containerPort" => 12.,
            "unicampus" | "megaport" | "researchCampus" => 14.,
            "megahosp" | "grandMedical" => 16.,
            _ => (size as f64 * 0.6).max(0.35),
        },
    };
    full * t.lived_in(i)
}
/// Works and stations make their own arrangements.
fn consumer(k: Kind) -> bool {
    !matches!(k, Power | Tower)
        && k.entry().is_none_or(|e| {
            e.class != Class::Power
                && !matches!(
                    e.id,
                    "wasteIncinerator"
                        | "sewage"
                        | "desalination"
                        | "pumpStation"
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
                        | "valveStation"
                )
        })
}

/// What a building asks of its main in the evening. Works that make their
/// own arrangements ask for nothing.
pub(in crate::sim) fn evening_draw(t: &Town, i: usize) -> Option<f64> {
    if !built(t, i) || !consumer(t.cells[i].kind) {
        return None;
    }
    let q = Use::of(t, i);
    let saves = t.policy.water_conserve && matches!(q, Use::Home | Use::Shop);
    Some(load(t, i) * q.evening() * if saves { 0.9 } else { 1. })
}

#[derive(Clone, Default)]
struct Main {
    /// Drinking water, raw water and what the works can treat.
    direct: f64,
    raw: f64,
    treated: f64,
    stored: f64,
    users: Vec<(usize, f64)>,
    /// Plants that send water back, and the sewer that feeds them.
    links: Vec<(usize, f64)>,
}
#[derive(Clone, Default)]
struct Sewer {
    volume: f64,
    cleaning: f64,
    lifts: bool,
    users: Vec<usize>,
}

impl Cycle {
    pub fn new(t: &Town, supply: &grid::Supply, storm: &desk::Storm) -> Self {
        let (water, sewage) = (Pipes::new(t, "waterMain"), Pipes::new(t, "sewerMain"));
        let fed = Districts::water(t);
        let mut mains = vec![Main::default(); water.count];
        let mut sewers = vec![Sewer::default(); sewage.count];
        let drought = t.weather == 4;
        let mut out = Self::default();
        let (mut basins, mut loose) = (0., Vec::new());
        for i in t.occupied().filter(|&i| built(t, i)) {
            let k = t.cells[i].kind;
            let (a, b) = (water.at(t, i), sewage.at(t, i));
            if let Some(need) = evening_draw(t, i) {
                out.demand += need;
                match a {
                    Some(a) => mains[a].users.push((i, need)),
                    None => {
                        out.missed += need;
                        out.low += need;
                    }
                }
                match b {
                    Some(b) => sewers[b].users.push(i),
                    None => loose.push(i),
                }
                continue;
            }
            let full = f64::from(t.availability(i));
            let power = full
                * if supply.powered.contains(&i) {
                    1.
                } else {
                    0.18
                };
            match tool(k) {
                "detentionBasin" => basins += 140. * full,
                "constructedWetland" => basins += 80. * full,
                _ => {}
            }
            if let Some(a) = a {
                let m = &mut mains[a];
                match tool(k) {
                    "water" => m.direct += 80. * power,
                    "desalination" => m.direct += 180. * power,
                    "riverIntake" => m.raw += 240. * power * if drought { 0.65 } else { 1. },
                    "groundwater" => m.raw += 120. * power * if drought { 0.85 } else { 1. },
                    "waterTreatment" => m.treated += 220. * power,
                    "serviceReservoir" => m.stored += 110. * full,
                    "reclaimedWater" => m.links.extend(b.map(|b| (b, 190. * power))),
                    _ => {}
                }
            }
            if let Some(b) = b {
                let q = &mut sewers[b];
                let (volume, cleaning) = match tool(k) {
                    "sewage" => (180., 105.),
                    "advancedSewage" => (340., 330.),
                    "sewerLift" => {
                        q.lifts = true;
                        (0., 0.)
                    }
                    _ => (0., 0.),
                };
                q.volume += volume * power;
                q.cleaning += cleaning * power;
            }
        }
        // Water goes out, and a part of it comes back through the plants.
        let mut served = HashMap::new();
        let mut spare = 0.;
        for m in &mains {
            let need: f64 = m.users.iter().map(|q| q.1).sum();
            let flow = m.direct + m.raw.min(m.treated);
            let share = need.min(flow + m.stored) / need.max(0.001);
            let (mut fit, mut back) = (0., 0.);
            for &(i, v) in &m.users {
                let q = Use::of(t, i);
                fit += v * match q {
                    Use::Works(_) => 0.52,
                    Use::Green => 0.70,
                    _ => 0.,
                };
                back += v * share * q.sewage().0;
            }
            let plants: f64 = m
                .links
                .iter()
                .map(|&(b, v)| v.min(back.min(sewers[b].volume) * 0.72))
                .sum();
            let reused = fit.min(plants) * if t.policy.reclaim { 1. } else { 0.88 };
            let fresh = (need - reused).max(0.);
            let missed = (fresh - flow - m.stored).max(0.);
            spare += (flow + m.stored - fresh).max(0.);
            out.missed += missed;
            out.reused += reused;
            let met = 1. - missed / fresh.max(0.001);
            for &(i, v) in &m.users {
                served.insert(i, v * met + reused * v / need.max(0.001));
                if met < 0.9 || !around_lot(t, i).any(|j| fed.feeds(j)) {
                    out.low += v;
                }
            }
        }
        out.fresh = (out.demand - out.reused).max(0.);
        out.margin = if out.fresh > 0. {
            desk::thousandths(spare / out.fresh)
        } else {
            1.
        };
        let pretreat = if t.policy.pretreat { 0.7 } else { 1. };
        let waste = |i: usize| {
            let q = Use::of(t, i);
            let v = served.get(&i).copied().unwrap_or(0.);
            let (volume, dirt) = q.sewage();
            let cut = if matches!(q, Use::Works(_)) {
                pretreat
            } else {
                1.
            };
            (v, v * volume, v * dirt * cut, v * dirt)
        };
        for q in &sewers {
            let (mut volume, mut dirt) = (0., 0.);
            for &i in &q.users {
                let (v, a, b, raw) = waste(i);
                volume += a;
                dirt += b;
                // Pipes without any works only carry the trouble along.
                if q.volume <= 0. && !q.lifts {
                    volume += v * 0.25;
                    dirt += raw * 0.25;
                }
            }
            out.sewage += volume;
            out.pollution += dirt;
            out.cleaning += q.cleaning;
            out.dirty += (dirt - q.cleaning).max(0.);
        }
        for i in loose {
            let (_, a, b, _) = waste(i);
            out.sewage += a;
            out.pollution += b;
            out.dirty += b;
        }
        let sponge = if t.policy.sponge { 0.8 } else { 1. };
        out.runoff = storm.total * sponge;
        let caught = out.runoff.min(basins);
        out.storm = (storm.overflow * sponge - caught * 0.55).max(0.);
        out
    }
}

/// What the review of a water policy goes by (L107003): demand that nobody
/// meets, spare drinking water, reuse, and the dirty and the storm water that
/// get away.
pub(crate) fn shares(t: &Town) -> [f64; 5] {
    let w = Cycle::new(t, &t.supply(), &desk::Storm::new(t));
    let of = |part: f64, whole: f64| part / whole.max(1.);
    [
        of(w.missed, if w.fresh > 0. { w.fresh } else { w.demand }),
        w.margin,
        of(w.reused, w.demand),
        of(w.dirty, w.pollution),
        of(w.storm, w.runoff),
    ]
}
