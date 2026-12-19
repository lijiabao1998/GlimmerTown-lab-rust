//! Service budgets and policies (T470A, T492, T504). Every tenth day the
//! mayor may move one budget by a tenth and order one policy. From then on
//! the reviews of the council decide. What they reject is taken back.
use super::{desk::Reading, water::Cycle, *};
use crate::council::{Council, policy_index};

/// The services with a budget of their own, in the order of `Roots::gaps`.
pub(crate) const SERVICES: [&str; 4] = ["消防", "警務", "醫療", "教育"];

pub(super) fn run(t: &mut Town, s: &ClosingSurvey, council: &mut Council, v: &View) {
    let day = v.now.day;
    if day < 30 || !day.is_multiple_of(10) {
        return;
    }
    if day >= 40 {
        fund(t, council, &v.now);
    }
    let Some(idea) = ideas(t, council, v).into_iter().reduce(|a, b| {
        let first = a.score > b.score || a.score == b.score && a.id < b.id;
        if first { a } else { b }
    }) else {
        return;
    };
    let name = council.order(idea.key, idea.change, t, &s.census);
    let text = match idea.change {
        10 => format!("調高{name}"),
        -10 => format!("調降{name}"),
        _ => format!("推行{name}"),
    };
    t.mayor.add(day, text, 1, 0.);
}

/// L91388. The service that most homes lack gets a tenth more. In the red, a
/// service that reaches nearly everybody gives up a tenth.
fn fund(t: &mut Town, council: &mut Council, now: &Reading) {
    let r = &now.roots;
    let mut best: Option<(f64, usize, i8)> = None;
    // Equal gaps rank by name in the Web version.
    for k in [3, 0, 2, 1] {
        let last = t.mayor.funded[k];
        if last > 0 && now.day < last + 35 {
            continue;
        }
        let gap = if r.homes > 0. {
            r.gaps[k] / r.homes
        } else {
            0.
        };
        let target = if gap > 0.12 {
            2
        } else if now.net < 0. && gap < 0.04 {
            -1
        } else {
            0
        };
        let step = (target - council.budget()[k]).signum();
        if step != 0 && best.is_none_or(|b| gap > b.0) {
            best = Some((gap, k, step));
        }
    }
    let Some((_, k, step)) = best else { return };
    council.fund(k, step, t);
    t.mayor.funded[k] = now.day;
    let level = 1. + f64::from(council.budget()[k]) / 10.;
    let text = format!("{}經費調為 {level:.1} 倍", SERVICES[k]);
    t.mayor.add(now.day, text, 1, 0.);
}

pub(super) struct Idea {
    pub id: &'static str,
    key: u8,
    /// Ten points of a tax, or one for a policy to switch on.
    pub change: i32,
    pub score: f64,
}

/// L91367–87. Every policy that the figures call for today.
pub(super) fn ideas(t: &Town, council: &Council, v: &View) -> Vec<Idea> {
    let now = &v.now;
    let mut list = Vec::new();
    let mut add = |id: &'static str, change: i32, ok: bool, score: f64| {
        if ok
            && let Some(key) = policy_index(id)
            && council.open_to(key, now.day)
        {
            list.push(Idea {
                id,
                key,
                change,
                score,
            });
        }
    };
    let (r, e, q) = (&now.roots, &now.economy, &now.traffic);
    let net = now.net;
    if now.day >= 60 {
        let bare = net < 0. && now.runway() < 70.;
        for (k, (id, base, slope)) in [("taxR", 56., 15.), ("taxC", 53., 14.), ("taxI", 52., 14.)]
            .into_iter()
            .enumerate()
        {
            let wish = now.demand[k];
            if bare {
                add(id, 10, wish > -0.25, 78. + (wish + 0.25) * 8.);
            } else {
                add(id, -10, wish > 0.45, base + wish * slope);
            }
        }
    }
    let share = |v: f64| if q.trips > 0. { v / q.trips } else { 0. };
    let rate = |v: f64| if r.blocks > 0. { v / r.blocks } else { 0. };
    let (car, walk) = (share(q.car), share(q.walk));
    let (crime, fire) = (rate(r.crimes), rate(r.fires));
    let many = (r.homes * 0.08).max(3.);
    let green = t.mayor.profile == Profile::Livability;
    add("curfew", 1, crime > 0.055 && now.happy > 0.54, 74.);
    let full = now.refuse.load() > 0.72;
    add("recycle", 1, full || green, if full { 79. } else { 48. });
    let room = e.tourists < (r.beds() * 0.8).max(80.);
    add(
        "tourPromo",
        1,
        t.mayor.mode == Mode::Prosperity && room && net > 8.,
        55.,
    );
    let smoke = r.of("zi") > 18. && now.happy < 0.70;
    add("ecoReg", 1, (smoke || green) && net > 5., 60.);
    let peak = q.peak.max(q.station);
    add(
        "freeTransit",
        1,
        car > 0.60 && peak < 0.92 && net > 18.,
        72.,
    );
    add(
        "schoolLunch",
        1,
        now.pop > 500. && r.gaps[3] > many && net > 10.,
        62.,
    );
    add(
        "smokeDetect",
        1,
        (fire > 0.015 || r.gaps[0] > many) && net > 3.,
        67.,
    );
    let idle = now.job_ratio() < 0.82 && now.demand[2] > 0.12;
    add("indSubsidy", 1, idle && net > 3., 65.);
    let trade = now.demand[1] > 0.20 && e.tourists > 50. && crime < 0.035;
    add("nightMarket", 1, trade && net > 6., 51.);
    let parks = r.of("park") + r.of("centralpark") + r.of("grandPark") > 0.;
    let calm = crime < 0.03 && now.happy < 0.76;
    add("parkNight", 1, parks && calm && net > 4., 49.);
    let worth = now.pop > 1200. && now.money > 3500.;
    add("insurance", 1, now.disasters && worth && net > 10., 58.);
    let change = q.modes >= 2 && (q.transfers || car > 0.52);
    add("integratedTransit", 1, change && net > 2., 70.);
    add(
        "completeStreets",
        1,
        car > 0.48 && walk < 0.18 && net > 6.,
        64.,
    );
    add("parkingManagement", 1, q.parking > 0.92 && net > 1., 72.);

    let w = Cycle::new(t, &v.supply, &now.storm);
    let dry = w.missed > 0.;
    add(
        "waterConserve",
        1,
        dry || w.margin < 0.12,
        if dry { 86. } else { 67. },
    );
    let wasted = w.reused < (w.demand * 0.18).max(20.) && w.sewage > 60.;
    add("reclaimPriority", 1, wasted, 72.);
    let dirty = w.dirty > 0.;
    add(
        "industrialPretreat",
        1,
        dirty || w.pollution > w.cleaning * 0.82,
        if dirty { 88. } else { 68. },
    );
    add("spongeCity", 1, w.storm > 0., 84.);

    if matches!(e.cycle, 3 | 4) {
        let d = e.demand;
        add("consumptionSupport", 1, d < 0.55, 82. + (1. - d) * 12.);
        let p = e.production;
        add(
            "industrialRelief",
            1,
            p < 0.58 || e.use_rate < 0.66,
            78. + (1. - p) * 12.,
        );
        let (a, b) = (e.supply_stress, e.capacity_stress);
        add(
            "infrastructureStimulus",
            1,
            a > 0.46 || b > 0.55,
            76. + a.max(b) * 12.,
        );
    }
    if net > 8. {
        add("criticalReserve492", 1, backup(t, v) < 0.9, 82.);
        let days = |stock: f64, w: &desk::Ware| {
            if w.demand > 0. {
                stock / w.demand
            } else {
                999.
            }
        };
        let least = days(e.stock, &e.wares[daily::market::GOODS])
            .min(days(f64::from(t.fuel), &e.wares[daily::market::FUEL]));
        let flow = 1.
            - e.wares[daily::market::FOOD]
                .shortage
                .max(e.wares[daily::market::GAS].shortage);
        add("emergencyStockpile492", 1, least < 3. || flow < 0.9, 78.);
    }
    list
}

/// T492. The part of the town's vital supply and of its trips that survives
/// when the largest plant stops or a street is closed. Bridges, flyovers and
/// interchanges count before anyone drives over them (L103558).
pub(super) fn backup(t: &Town, v: &View) -> f64 {
    let trips = v.now.traffic.trips.max(1.);
    let road = |i: usize| t.cells[i].kind.is_road();
    let ways = |i: usize| beside(i, t.n).filter(move |&j| road(j));
    let works = |i: usize| match () {
        () if t.has(i, "interchange") => 3,
        () if t.under(i).kind == Water => 2,
        () if t.has(i, "flyover") => 1,
        () => 0,
    };
    let mut busy: Vec<(f64, usize, i32)> = t
        .occupied()
        .filter(|&i| road(i) && ways(i).count() > 1)
        .map(|i| (t.junction_load(i), i, works(i)))
        .filter(|&(load, _, works)| load > 0. || works > 0)
        .collect();
    let rank = |q: &(f64, usize, i32)| q.0 + f64::from(q.2 * 5);
    busy.sort_by(|a, b| rank(b).total_cmp(&rank(a)).then(a.1.cmp(&b.1)));
    let far = |a: usize, b: usize| (a % t.n).abs_diff(b % t.n) + (a / t.n).abs_diff(b / t.n) > 2;
    let mut tested: Vec<(f64, usize, i32)> = Vec::new();
    for q in busy {
        if tested.iter().all(|p| p.2 != q.2 || far(p.1, q.1)) {
            tested.push(q);
        }
        if tested.len() == 12 {
            break;
        }
    }
    tested
        .into_iter()
        .map(|(load, i, _)| {
            let share = (load * 14. / trips).min(0.85);
            let mut open: Vec<usize> = ways(i).take(1).collect();
            let mut seen: HashSet<usize> = open.iter().copied().chain([i]).collect();
            while let Some(j) = open.pop() {
                if seen.len() > 5000 {
                    break;
                }
                open.extend(ways(j).filter(|&k| seen.insert(k)));
            }
            let kept = if ways(i).all(|j| seen.contains(&j)) {
                (1. - share * 0.45).max(0.68)
            } else {
                (0.72 - share * 2.6).max(0.12)
            };
            kept + 0.05
        })
        .fold(v.supply.feeders.backup, f64::min)
}

/// T504 L107032. Once the junctions are surveyed the mayor may pay for one
/// street programme every twenty days.
pub(super) fn streets(t: &mut Town, council: &mut Council, s: &crate::sim::Stats) {
    let last = t.mayor.paved;
    if last > 0 && t.day < last + 20 {
        return;
    }
    let (q, _) = crate::council::junctions(t, s);
    if q.count < 2. {
        return;
    }
    let id = if q.safety < 0.62 {
        "visionZero"
    } else if q.late_bus {
        "transitPriority"
    } else if q.late_rescue {
        "emergencyGreen"
    } else {
        return;
    };
    let cash = t.cash;
    if let Some(key) = policy_index(id)
        && let Some(name) = council.launch(key, t, s)
    {
        let (day, cost) = (t.day, f64::from(cash - t.cash));
        t.mayor.paved = day;
        t.mayor.add(day, format!("推行{name}"), 1, cost);
    }
}
