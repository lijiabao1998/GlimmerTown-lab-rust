//! The automatic mayor over weeks: replays, saves and the town's own limits,
//! and seven towns beside the Web version's mayor.
use super::{counts, decode, encode, same_simulation, start};
use crate::game::{Action, Game};
use crate::sim::Kind::{self, Factory, Home, Office, Shop};
use serde::Deserialize;
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

fn run(g: &mut Game, days: u32) {
    for _ in 0..days {
        g.tick(0.9);
    }
}

#[test]
fn loading_in_the_middle_of_a_mayors_term_changes_nothing() {
    // Seed 777 gets a new street on the last of these days.
    for (seed, cash, days) in [(301, 3000, 44), (20_261_104, 9000, 44), (777, 3000, 29)] {
        let mut whole = start(seed);
        whole.state.town.cash = cash;
        whole.apply(Action::ToggleMayor);
        run(&mut whole, days);
        let mut loaded = start(seed);
        loaded.replace(decode(&encode(&whole.state)));
        assert!(loaded.mayor);
        same_simulation(&whole.state, &loaded.state);
        for _ in 0..8 {
            run(&mut whole, 2);
            run(&mut loaded, 2);
            same_simulation(&whole.state, &loaded.state);
        }
        assert!(whole.stats.pop > 40);
    }
}

#[test]
fn the_mayor_builds_a_living_town_from_bare_ground() {
    // People and buildings on day 61 in the Web version: 187 and 108 for
    // seed 301, 313 and 119 for seed 20261104.
    for (seed, people) in [(301, 150), (20_261_104, 250)] {
        let mut g = start(seed);
        g.apply(Action::ToggleMayor);
        run(&mut g, 60);
        let m = &g.state.town.mayor;
        assert!(g.stats.pop >= people, "{seed}: {} people", g.stats.pop);
        assert!(m.started() && !m.issues.is_empty() && m.history.len() > 20);
        assert!(g.state.valid());
        // The council has adopted a policy on the mayor's motion.
        assert!(m.history.iter().any(|q| q.text.starts_with("推行")));
    }
}

/// What qa/mayor-probe.mjs writes down each day.
const COLUMNS: [&str; 7] = [
    "people",
    "money",
    "buildings",
    "roads",
    "zones",
    "jobs",
    "happiness",
];

#[derive(Deserialize)]
struct Capture {
    schema: u8,
    days: usize,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    seed: u32,
    /// The day, then the columns.
    rows: Vec<[f64; 8]>,
}

fn observe(g: &Game) -> [f64; 7] {
    let t = &g.state.town;
    let count = |f: fn(Kind) -> bool| {
        let sites = t.occupied().filter(|&i| f(t.cells[i].kind));
        sites.count() as f64
    };
    [
        g.stats.pop.into(),
        t.cash.into(),
        counts(t).0 as f64,
        count(Kind::is_road),
        count(|k| matches!(k, Home | Shop | Factory | Office)),
        g.stats.jobs.into(),
        g.stats.happy.into(),
    ]
}

/// The two mayors follow the same rules, but the towns part ways within weeks
/// (docs/mayor.md tells why). So this asks for no equal numbers, only that the
/// seven towns together never have fewer people than the Web version's.
#[test]
#[ignore = "run qa/mayor-probe.mjs target/reference/lab-XXXXXX first"]
fn the_mayor_beside_the_web_version() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let raw = fs::read(target.join("reference/mayor.json")).expect("run qa/mayor-probe.mjs first");
    let capture: Capture = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        (capture.schema, capture.days, capture.cases.len()),
        (1, 180, 7)
    );
    let mut csv = String::from("seed,day");
    for key in COLUMNS {
        write!(csv, ",{key}_lab,{key}_rust").unwrap();
    }
    csv.push('\n');
    let mut people = BTreeMap::<u32, [f64; 2]>::new();
    for case in capture.cases {
        let mut g = start(case.seed);
        g.apply(Action::ToggleMayor);
        let mut equal = None;
        assert_eq!(case.rows.len(), capture.days);
        for [day, mut lab @ ..] in case.rows {
            // The Web version reports happiness as a share of one.
            lab[6] = (lab[6] * 100.).round();
            g.tick(0.9);
            let day = day as u32;
            assert_eq!(g.state.town.day, day);
            let rust = observe(&g);
            write!(csv, "{},{day}", case.seed).unwrap();
            for (a, b) in lab.into_iter().zip(rust) {
                write!(csv, ",{a},{b}").unwrap();
            }
            csv.push('\n');
            if equal.is_none() && lab != rust {
                equal = Some(day - 1);
            }
            let sum = people.entry(day).or_default();
            sum[0] += lab[0];
            sum[1] += rust[0];
        }
        assert!(g.state.valid());
        let equal = equal.unwrap_or(g.state.town.day);
        println!("MAYOR {} equal through day {equal}", case.seed);
    }
    fs::create_dir_all(target.join("aligned")).unwrap();
    fs::write(target.join("aligned/mayor.csv"), csv).unwrap();
    for day in [61, 91, 121, 181] {
        let [lab, rust] = people[&day];
        println!("MAYOR day {day}: {lab} people in the Web version, {rust} here");
        assert!(
            rust >= lab,
            "day {day}: {rust} people, {lab} in the Web version"
        );
    }
}
