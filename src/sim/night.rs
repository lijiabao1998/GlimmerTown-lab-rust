//! Overnight quality of life. T487 takes power from the night dispatch
//! and households consume the resulting four-place change the next day.
use super::*;

#[derive(Default)]
struct Inputs {
    shops: f64,
    industry: f64,
    civic: f64,
    entertainment: f64,
    nodes: f64,
}
impl Inputs {
    fn delta(&self, r: &mut daily::MarketReport, lighting: f64, tourists: i32, police: f64) -> f64 {
        // L74129–41. Reproduce the original zero-value fallbacks. Transit
        // demand uses stop capacity; actual passenger totals live in Life.
        let pp = if r.purchasing > 0. {
            r.purchasing.clamp(0.45, 1.45)
        } else {
            1.
        };
        let goods = if r.supply[1] > 0. {
            r.supply[1].min(1.)
        } else {
            1.
        };
        let unemployment = (1. - r.employment).clamp(0., 1.);
        let demand = (self.shops * 1.8
            + self.entertainment * 3.8
            + self.industry * 0.75
            + self.civic * 0.55
            + f64::from(tourists) * 0.025)
            .round();
        let capacity = (self.nodes * 5.).round();
        let service = if demand > 0. {
            (capacity / demand).clamp(0., 1.)
        } else {
            1.
        };
        let safety = (0.18 + lighting * 0.37 + police * 0.31 + service * 0.10
            - unemployment * 0.06)
            .clamp(0., 1.);
        // L74141 publishes the rounded score; the night itself still
        // computes commerce and happiness from full precision.
        r.night_safety = Some((safety * 1e3).round() / 1e3);
        let activity = ((0.20
            + lighting * 0.31
            + service * 0.20
            + safety * 0.16
            + ((pp - 0.55) / 0.9).clamp(0., 1.) * 0.13)
            * 0.72
            * goods
            * (1. - unemployment * 0.22))
            .clamp(0., 1.25);
        r.night_activity = Some((activity * 1e3).round() / 1e3);
        let change = ((safety - 0.55) * 0.016 + (activity - 0.45) * 0.005).clamp(-0.012, 0.014);
        (change * 1e4).round() / 1e4
    }
}
/// The shops, works, sights and stops of the morning, and the homes and
/// shops that want a patrol.
fn read(t: &Town) -> (Inputs, Vec<usize>) {
    let mut inputs = Inputs::default();
    let mut targets = Vec::new();
    for i in t.occupied() {
        let c = t.cells[i];
        let k = c.kind;
        if k.is_road() {
            if t.has(i, "bus") {
                inputs.nodes += 1.;
            }
            if t.has(i, "rail") || t.has(i, "tram") {
                inputs.nodes += 0.35;
            }
            continue;
        }
        if c.level == 0 && k.zone().is_some() {
            continue;
        }
        let size = t.towers.get(&i).copied().unwrap_or_else(|| k.size());
        let area = (size * size).min(9) as f64;
        let mut target = matches!(k, Home | Shop | Office);
        match k {
            Power | Factory => inputs.industry += area,
            Shop | Office => inputs.shops += area,
            Project(_) => {
                let Some(e) = k.entry() else {
                    continue;
                };
                match e.class {
                    Class::Commerce | Class::Office => {
                        inputs.shops += area;
                        target = true;
                    }
                    Class::Industry | Class::Power => inputs.industry += area,
                    Class::Housing => target = true,
                    Class::Health
                    | Class::Education
                    | Class::Transit
                    | Class::Safety
                    | Class::Culture
                    | Class::Tourism => inputs.civic += area,
                    _ => {}
                }
                if matches!(
                    e.id,
                    "stad"
                        | "museum"
                        | "theater"
                        | "aquarium"
                        | "zoo"
                        | "amuse"
                        | "cinema"
                        | "convention"
                        | "sportsComplex"
                        | "grandMall"
                        | "faithCenter"
                        | "ferriswheel"
                        | "guesthouse"
                        | "hotel"
                        | "resort"
                        | "market"
                        | "marina"
                        | "icerink"
                        | "skatepark"
                        | "pool"
                        | "hostel"
                        | "chapel"
                        | "waterpark"
                        | "skyrest"
                        | "cultureComplex"
                ) {
                    inputs.entertainment += area;
                    target = true;
                }
                if matches!(
                    e.id,
                    "station"
                        | "port"
                        | "airport"
                        | "tramStation"
                        | "grandStation"
                        | "marina"
                        | "freight"
                        | "megaport"
                        | "hsrStation"
                        | "intermodalHub"
                        | "bulkTerminal"
                        | "containerPort"
                ) {
                    inputs.nodes += size as f64;
                }
            }
            _ => {}
        }
        if target {
            targets.push(i);
        }
    }
    (inputs, targets)
}
fn patrolled(t: &Town) -> HashSet<usize> {
    t.occupied()
        .filter_map(|i| Some((i, t.service_reach(t.cells[i].kind)?)))
        .filter(|(_, (mask, _))| mask & daily::POLICE != 0)
        .flat_map(|(i, (_, radius))| around(i, t.n, 1, radius))
        .collect()
}

/// L74091 reads the town in the morning. L93501 closes the night after the
/// openings, fires and illnesses of the day.
#[derive(Default)]
pub(super) struct Evening {
    inputs: Inputs,
    lighting: f64,
    tourists: i32,
}
impl Evening {
    pub(super) fn new(t: &Town, lighting: f64, tourists: i32) -> Self {
        Self {
            inputs: read(t).0,
            lighting: lighting.clamp(0., 1.),
            tourists,
        }
    }
    pub(super) fn close(&self, t: &Town, report: &mut daily::MarketReport) -> f64 {
        let targets = read(t).1;
        let police = if targets.is_empty() {
            1.
        } else {
            let patrol = patrolled(t);
            targets.iter().filter(|i| patrol.contains(*i)).count() as f64 / targets.len() as f64
        };
        self.inputs
            .delta(report, self.lighting, self.tourists, police)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t487_measured_opening_and_power_limited_nights() {
        let input = Inputs {
            industry: 1.,
            ..Default::default()
        };
        // H02 D2, D3 (both towns), then the first and last shortfall.
        for (pp, emp, served, expected) in [
            (0.484, 0., 393., -0.0016),
            (0.577, 0.8, 393., -0.0004),
            (0.469, 0.5, 393., -0.0008),
            (0.628, 0.7728, 384., -0.0006),
            (0.619, 0.8241, 342., -0.0013),
            (0.678, 0.8887, 393., -0.0002),
        ] {
            let mut report = daily::MarketReport::default();
            report.purchasing = pp;
            report.employment = emp;
            report.supply = [1.; 6];
            assert_eq!(input.delta(&mut report, served / 393., 0, 0.), expected);
        }
    }
    #[test]
    fn t487_empty_town_and_first_homes_do_not_share_police_coverage() {
        let mut t = Town::blank();
        let mut report = daily::MarketReport::default();
        report.purchasing = 0.484;
        let empty = Evening::new(&t, 1., 0).close(&t, &mut report);
        t.cells[10] = Cell::flat(Power);
        t.cells[11] = Cell::flat(Home);
        // The first home opens after the morning's count.
        let light = Evening::new(&t, 1., 0);
        let dark = Evening::new(&t, 0., 0);
        light.close(&t, &mut report);
        assert_eq!(report.night_safety, Some(0.8));
        t.cells[11].level = 1;
        assert_eq!(light.close(&t, &mut report), -0.0016);
        assert_eq!(report.night_safety, Some(0.49));
        assert!(empty > dark.close(&t, &mut report));
        assert_eq!(report.night_safety, Some(0.12));
    }
}
