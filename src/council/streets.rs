//! Junction experiments. T793 L106839–54, L107020–30.
//! The simulation supplies road loads and the latest address census. This
//! snapshot uses the daytime interval, since Council has no subday clock.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Control {
    Yield,
    Stop,
    Adaptive,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Settings {
    control: Control,
    plan: u8,
    bus: bool,
    foot: bool,
    cycle: bool,
    freight_ban: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Site {
    i: usize,
    before: Option<Settings>,
    control: Control,
    bike: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Rollout {
    targets: Vec<Site>,
    controls: Vec<usize>,
    initial: [f64; 6],
    logistics: f64,
    applied: usize,
}

fn project(k: Kind) -> Option<&'static catalog::Entry> {
    if let Kind::Project(a) = k {
        catalog::ITEMS.get(usize::from(a))
    } else {
        None
    }
}
fn has(t: &Town, i: usize, name: &str) -> bool {
    t.layers(i).iter().any(|&k| catalog::get(k).id == name)
}
fn box_at(t: &Town, i: usize, r: usize) -> impl Iterator<Item = usize> + '_ {
    let n = t.n;
    let (x, y) = (i % n, i / n);
    (y.saturating_sub(r)..=(y + r).min(n - 1))
        .flat_map(move |v| (x.saturating_sub(r)..=(x + r).min(n - 1)).map(move |u| v * n + u))
}

struct Probe {
    values: [f64; 6],
    walk: f64,
    bike: f64,
    bus: f64,
    freight: f64,
    load: f64,
    industrial: f64,
    residents: f64,
    four: bool,
    powered: bool,
    /// Share of the road's capacity that gets through the junction.
    flow: f64,
}
fn rounded(n: f64, p: f64) -> f64 {
    (n * p).round() / p
}
fn probe(t: &Town, s: &Stats, i: usize, setting: Option<Settings>) -> Option<Probe> {
    if !t.cells.get(i)?.kind.is_road() {
        return None;
    }
    let n = t.n;
    let (x, y) = (i % n, i / n);
    let neighbours = [
        (x > 0).then(|| i - 1),
        (x + 1 < n).then_some(i + 1),
        (y > 0).then(|| i - n),
        (y + 1 < n).then_some(i + n),
    ];
    let mut arms = [0; 4];
    let mut count = 0;
    for j in neighbours
        .into_iter()
        .flatten()
        .filter(|&j| t.cells[j].kind.is_road())
    {
        arms[count] = j;
        count += 1;
    }
    let signal = has(t, i, "light");
    let raised = has(t, i, "interchange");
    if count < 3 && setting.is_none() && !signal && !raised && !has(t, i, "crossing502") {
        return None;
    }
    let mut roots = Vec::new();
    let (mut residents, mut jobs, mut industrial, mut commercial, mut civic) = (0., 0., 0., 0., 0.);
    for j in box_at(t, i, 2) {
        let k = t.cells[j].kind;
        if k.is_road() || matches!(k, Kind::Grass | Kind::Hill | Kind::Water | Kind::Tree) {
            continue;
        }
        let root = t.anchor(j);
        if roots.contains(&root) {
            continue;
        }
        roots.push(root);
        if t.cells[root].level == 0
            && matches!(k, Kind::Home | Kind::Factory | Kind::Office | Kind::Shop)
        {
            continue;
        }
        residents += f64::from(s.market.residents.get(&root).copied().unwrap_or(0));
        jobs += s.market.active_positions.get(&root).copied().unwrap_or(0.);
        use catalog::Class;
        match k {
            Kind::Factory | Kind::Power | Kind::Tower => industrial += 1.,
            Kind::Shop | Kind::Office => commercial += 1.,
            Kind::Project(_) => match project(k)?.class {
                Class::Power | Class::Industry | Class::Water | Class::Waste => industrial += 1.,
                Class::Commerce | Class::Office => commercial += 1.,
                Class::Education
                | Class::Transit
                | Class::Culture
                | Class::Safety
                | Class::Health => civic += 1.,
                _ => {}
            },
            _ => {}
        }
    }
    let activity = (residents * 0.020 + jobs * 0.018 + commercial * 0.55 + civic * 0.42) * 0.82;
    // Walk/cycle mode shares and instantaneous traffic are unavailable.
    let walk = rounded(
        activity * 0.18 * if has(t, i, "crossing502") { 1.35 } else { 1. },
        100.,
    );
    let bike = rounded(
        activity * 0.08 * if has(t, i, "bikeLane502") { 1.25 } else { 1. },
        100.,
    );
    let mut total = 0.;
    let mut bus = 0.;
    let mut freight = 0.;
    let mut capacity = 0.;
    let mut classes = 0.;
    let mut arterial = false;
    for &j in &arms[..count] {
        let base = t.junction_load(j) * 0.72
            + 0.18
            + (residents + jobs) / 240_f64.max(count as f64 * 180.);
        let k = project(t.cells[j].kind).map_or(2, |e| e.value.clamp(1, 16));
        let grade = match k {
            1 => 1.,
            2 => 2.,
            4 => 3.,
            8 => 4.,
            _ => 5.,
        };
        arterial |= grade >= 4.;
        classes += grade;
        let cap = f64::from(k)
            * if has(t, j, "flyover") { 1.28 } else { 1. }
            * if has(t, j, "interchange") { 1.55 } else { 1. };
        capacity += rounded(cap, 100.);
        total += (base * 0.82).max(0.05);
        if has(t, j, "bus")
            || has(t, j, "busLane")
            || has(t, j, "tram")
            || has(t, i, "bus")
            || has(t, i, "tram")
        {
            bus += base * 0.18 * 0.82;
        }
        if grade >= 4. || industrial > 0. {
            freight += base * (0.10 + (industrial * 0.025_f64).min(0.22)) * 0.5;
        }
    }
    let powered = s.served.get(i).copied().unwrap_or(false);
    let four = count == 4;
    let cfg = setting.map(|q| q.control);
    let (mut factor, wait, shield, lights) = if raised {
        (1.36, 0.8, 0.31, false)
    } else if cfg.is_some_and(|c| matches!(c, Control::Adaptive)) && powered {
        (1.08, 5.5, 0.23, true)
    } else if cfg.is_some_and(|c| matches!(c, Control::Stop)) {
        (0.60, 7.5, 0.16, false)
    } else if cfg.is_none()
        && (signal || (four && (arterial || t.junction_load(i) > 3.5)))
        && powered
    {
        (0.94, 8.5, 0.23, true)
    } else if cfg.is_some() || four || signal || (count >= 3 && has(t, i, "crossing502")) {
        (0.78, 4.5, 0.08, false)
    } else {
        (0.64, 3., 0., false)
    };
    let pedestrian = setting.is_some_and(|q| matches!(q.plan, 29 | 31 | 34));
    let foot = setting.is_some_and(|q| q.foot);
    let cycle = setting.is_some_and(|q| q.cycle);
    let priority = setting.is_some_and(|q| q.bus);
    if let Some(q) = setting {
        factor *= match q.plan {
            30 => 0.99,
            33 => 1.06,
            _ if pedestrian => 0.88,
            _ => 1.,
        };
    }
    if foot {
        factor *= 0.91;
    }
    if cycle {
        factor *= 0.96;
    }
    let cap = (capacity * 0.62).max(1.);
    let conflict = (walk * if foot { 0.12 } else { 0.44 } + bike * if cycle { 0.12 } else { 0.48 })
        / (cap + 5.);
    let flow = factor * (1. - (conflict * 0.10).clamp(0., 0.18));
    let load = total / (cap * flow).max(0.5);
    let delay = (wait + (load - 0.58).max(0.) * 24. + conflict * 7.
        - if priority { (bus * 0.14).min(2.2) } else { 0. })
    .clamp(0.4, 58.);
    let ped_wait = ((if foot {
        3.5
    } else if lights {
        7.5
    } else {
        5.
    }) + (load - 0.7).max(0.) * 8.
        - if pedestrian { 2. } else { 0. })
    .clamp(1., 35.);
    let (wet, snow) = t.ground_weather();
    let weather = wet * 0.10 + snow * 0.12;
    let protection = shield + if foot { 0.13 } else { 0. } + if cycle { 0.10 } else { 0. };
    let risk =
        (0.18 + load * 0.22 + classes / count.max(1) as f64 * 0.035 + conflict * 0.30 + weather
            - protection)
            .clamp(0., 1.);
    let transit = (delay * if priority { 0.62 } else { 1. }).clamp(0.3, 60.);
    Some(Probe {
        values: [
            rounded(1. - risk, 1000.),
            rounded(risk, 1000.),
            rounded(delay, 100.),
            rounded(transit, 100.),
            rounded(ped_wait, 100.),
            rounded((delay * 0.38).clamp(0.2, 60.), 100.),
        ],
        walk,
        bike,
        bus: rounded(bus, 100.),
        freight: rounded(freight, 100.),
        load: rounded(load, 1000.),
        industrial,
        residents,
        four,
        powered,
        flow: flow.clamp(0.38, 1.45),
    })
}

type Map = BTreeMap<usize, Settings>;

/// All junctions of the town under the settings now in force (T503), and how
/// much of its capacity each of them lets through.
pub(crate) fn survey(
    t: &Town,
    s: &Stats,
) -> (
    crate::sim::mayor::Junctions,
    std::collections::HashMap<usize, f64>,
) {
    let set: Map = t.policy.street_settings.iter().copied().flatten().collect();
    let mut sum = crate::sim::mayor::Junctions::default();
    let mut flows = std::collections::HashMap::new();
    for i in t.occupied() {
        let Some(p) = probe(t, s, i, set.get(&i).copied()) else {
            continue;
        };
        let [safe, _, delay, transit, _, emergency] = p.values;
        flows.insert(i, p.flow);
        sum.count += 1.;
        sum.safety += safe;
        sum.delay += delay;
        sum.transit += transit;
        sum.emergency += emergency;
        sum.saturated += f64::from(u8::from(p.load > 1.));
        sum.late_bus |= transit > 8. && p.bus > 0.;
        sum.late_rescue |= emergency > 10.;
    }
    if sum.count > 0. {
        sum.safety = rounded(sum.safety / sum.count, 1000.);
        for v in [&mut sum.delay, &mut sum.transit, &mut sum.emergency] {
            *v = rounded(*v / sum.count, 100.);
        }
    }
    (sum, flows)
}

impl Effects {
    pub(crate) fn junction_factor(&self, t: &Town, s: &Stats, i: usize, mode: u8) -> f64 {
        let settings = self
            .street_settings
            .iter()
            .map_while(|x| *x)
            .find(|a| a.0 == i)
            .map(|a| a.1);
        let Some(p) = probe(t, s, i, settings) else {
            return 1.;
        };
        let delay = p.values[match mode {
            1 => 3,
            2 => 5,
            _ => 2,
        }];
        (1. / (1. + delay / 14.)).clamp(if mode == 2 { 0.48 } else { 0.28 }, 1.)
    }
}

impl Rollout {
    pub(super) fn new(key: u8, t: &Town, s: &Stats, map: &Map) -> Option<Self> {
        let limit = if matches!(key, 29 | 34) { 10 } else { 8 };
        let mut rows = Vec::new();
        for i in t.occupied() {
            let before = map.get(&i).copied();
            let Some(p) = probe(t, s, i, before) else {
                continue;
            };
            let [safe, risk, delay, transit, wait, emergency] = p.values;
            let score = match key {
                29 => (1. - safe) * 2. + risk + p.walk * 0.03 + p.bike * 0.05,
                // In T793 even an unused transit arm has a non-zero delay.
                30 if p.bus > 0. || transit > 0. => transit + p.bus * 2. + p.load * 4.,
                31 if box_at(t, i, 4).any(|j| {
                    project(t.cells[j].kind).is_some_and(|e| {
                        matches!(
                            e.id,
                            "school" | "kindergarten" | "highschool" | "university" | "unicampus"
                        )
                    })
                }) =>
                {
                    (1. - safe) * 3. + p.walk * 0.08 + wait * 0.08
                }
                32 if p.industrial > 0. => p.industrial * 2. + p.freight * 2. + delay,
                33 => emergency + p.load * 3. + (1. - safe) * 2.,
                34 if p.residents > 0. => p.residents / 80. + (1. - safe) * 3. + p.walk * 0.05,
                _ => continue,
            };
            let control = match key {
                29 | 34 if !p.four => Control::Yield,
                34 => Control::Stop,
                31 if !p.four || !p.powered => Control::Stop,
                _ if p.powered => Control::Adaptive,
                29 => Control::Stop,
                _ => Control::Yield,
            };
            rows.push((
                score,
                Site {
                    i,
                    before,
                    control,
                    bike: key == 31 || p.bike > if key == 34 { 0.02 } else { 0.03 },
                },
            ));
        }
        if rows.is_empty() {
            return None;
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.i.cmp(&b.1.i)));
        let controls = rows.iter().skip(limit).take(limit).map(|q| q.1.i).collect();
        let targets = rows.into_iter().take(limit).map(|q| q.1).collect();
        let mut r = Self {
            targets,
            controls,
            applied: 0,
            initial: [0.; 6],
            logistics: s.market.logistics,
        };
        r.initial = r.measure(t, s, map);
        Some(r)
    }
    pub(super) fn valid(&self) -> bool {
        !self.targets.is_empty()
            && self.targets.len() <= 10
            && self.applied <= self.targets.len()
            && self.controls.len() <= 10
            && self.targets.iter().all(|q| q.i < 1_000_000)
    }
    pub(super) fn counts(&self) -> (usize, usize, usize) {
        (self.applied, self.targets.len(), self.controls.len())
    }
    pub(super) fn apply(&mut self, t: &Town, map: &mut Map, key: u8, work: u32, days: u32) {
        let count = self.targets.len() * work as usize / (days as usize * 1000);
        for q in self.targets.iter().take(count).skip(self.applied) {
            if !t.cells.get(q.i).is_some_and(|c| c.kind.is_road()) {
                continue;
            }
            let mut v = map.get(&q.i).copied().unwrap_or(Settings {
                control: q.control,
                plan: key,
                bus: false,
                foot: false,
                cycle: false,
                freight_ban: false,
            });
            v.control = q.control;
            v.plan = key;
            match key {
                29 | 31 | 34 => {
                    v.foot = true;
                    v.cycle = q.bike;
                    if key == 31 {
                        v.freight_ban = true;
                    }
                }
                30 => v.bus = true,
                32 => v.freight_ban = false,
                _ => {}
            }
            map.insert(q.i, v);
        }
        self.applied = self.applied.max(count);
    }
    pub(super) fn restore(&self, map: &mut Map) {
        // Revert the captured snapshot, even when a second plan also
        // touched this location between approval and cancellation.
        for q in self.targets.iter().take(self.applied).rev() {
            if let Some(old) = q.before {
                map.insert(q.i, old);
            } else {
                map.remove(&q.i);
            }
        }
    }
    fn measure(&self, t: &Town, s: &Stats, map: &Map) -> [f64; 6] {
        let mean = |ids: Vec<usize>| {
            let mut sum = [0.; 6];
            let mut n = 0.;
            for i in ids {
                if let Some(p) = probe(t, s, i, map.get(&i).copied()) {
                    for (v, a) in sum.iter_mut().zip(p.values) {
                        *v += a;
                    }
                    n += 1.;
                }
            }
            if n == 0. {
                sum[0] = 1.;
                sum
            } else {
                sum.map(|v| v / n)
            }
        };
        let a = mean(self.targets.iter().map(|q| q.i).collect());
        let b = mean(self.controls.clone());
        std::array::from_fn(|j| a[j] - b[j])
    }
    pub(super) fn outcome(&self, key: u8, t: &Town, s: &Stats, map: &Map) -> (f64, bool) {
        let a = self.measure(t, s, map);
        let metric = |j: usize, scale: f64| ((a[j] - self.initial[j]) / scale).clamp(-2., 2.);
        // Global reliability, walking share and night safety are not yet
        // separate Council inputs. They contribute a neutral delta.
        let (score, guard) = match key {
            29 => (
                (metric(0, 0.08) + 0.9 * metric(1, -0.10)) / 1.9,
                metric(2, -7.),
            ),
            30 => (metric(3, -5.) / 1.8, metric(2, -6.)),
            31 => (
                (metric(0, 0.08) + 0.9 * metric(4, -4.)) / 1.9,
                metric(5, -4.),
            ),
            32 => (
                (0.8 * metric(2, -6.)
                    + ((s.market.logistics - self.logistics) / 0.08).clamp(-2., 2.))
                    / 1.8,
                0.,
            ),
            33 => (metric(5, -5.), metric(2, -6.)),
            _ => (metric(0, 0.08) / 1.7, metric(5, -4.)),
        };
        (score, guard < -0.45)
    }
}
