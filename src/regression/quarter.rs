//! Day 1 construction, then 90 ordinary daily settlements.
//! An opt-in T793 comparison and an independent Rust v2 save/resume check.
use super::*;
use crate::archive;

const END: usize = 91;
const STARTS: [Plan; 4] = [
    Plan {
        seed: 777,
        x: 24,
        y: 37,
        vertical: false,
        runs: &[(Home, 10), (Shop, 5), (Factory, 7)],
    },
    Plan {
        seed: 22,
        x: 20,
        y: 42,
        vertical: false,
        runs: &[(Home, 10), (Shop, 5), (Factory, 7)],
    },
    CASES[0],
    CASES[1],
];

fn run(plan: &Plan, resume: bool) -> (Vec<Action>, Vec<Metrics>) {
    let (mut game, actions) = plan.build();
    let mut rows = Vec::with_capacity(END);
    for day in 1..=END {
        if day > 1 {
            game.tick(0.9);
        }
        assert_eq!(game.state.town.day, day as u32);
        assert!(game.state.valid(), "invalid {} D{day}", plan.seed);
        if resume && matches!(day, 31 | 37 | 61 | 74) {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target")
                .join(format!(
                    "qa-v2-{}-{}-{day}.json",
                    std::process::id(),
                    plan.seed
                ));
            assert!(!path.exists());
            archive::save(&path, game.state.clone()).unwrap();
            let (state, backup) = archive::restore(&path).unwrap();
            fs::remove_file(&path).unwrap();
            assert!(!backup);
            game = Game::default();
            game.replace(state);
            game.page = crate::game::Page::City;
            assert!(!game.allow_disk);
        }
        rows.push(observe(&game));
    }
    (actions, rows)
}

fn units(n: f64, precision: usize) -> i64 {
    assert!(n.is_finite());
    (n * 10_f64.powi(precision as i32)).round() as i64
}

#[test]
fn quarter_v2_continue() {
    for plan in &STARTS {
        let (_, base) = run(plan, false);
        let (_, loaded) = run(plan, true);
        for (ix, (a, b)) in base.into_iter().zip(loaded).enumerate() {
            for ((key, d, x), (_, _, y)) in a.into_iter().zip(b) {
                assert_eq!(
                    units(x, d),
                    units(y, d),
                    "seed={} day={} {key}: {x} vs {y}",
                    plan.seed,
                    ix + 1
                );
            }
        }
    }
}

#[test]
#[ignore = "run qa/district-probe.mjs target/reference/lab-XXXXXX --quarter first"]
fn quarter_lab() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let capture: Capture =
        serde_json::from_slice(&fs::read(target.join("reference/quarter.json")).unwrap()).unwrap();
    assert_eq!(
        (capture.schema, capture.days + 1, capture.cases.len()),
        (2, END, STARTS.len())
    );
    let mut csv = String::new();
    let mut mismatches = Vec::new();
    for (plan, case) in STARTS.iter().zip(capture.cases) {
        let seed = plan.seed;
        assert_eq!(case.seed, seed);
        let (actions, rows) = run(plan, false);
        assert_eq!(actions, case.actions);
        assert_eq!(case.rows.len(), END);
        if csv.is_empty() {
            csv.push_str("seed,day");
            for (key, _, _) in rows[0] {
                write!(csv, ",{key}_lab,{key}_rust,{key}_delta").unwrap();
            }
            csv.push('\n');
        }
        let mut first = BTreeMap::new();
        let mut equal = 0;
        for (i, (row, reference)) in rows.into_iter().zip(case.rows).enumerate() {
            let day = i + 1;
            assert_eq!(reference["day"], day as f64);
            assert_eq!(reference.len(), row.len() + 1);
            write!(csv, "{seed},{day}").unwrap();
            for (key, d, n) in row {
                let a = units(reference[key], d);
                let b = units(n, d);
                let factor = 10_f64.powi(d as i32);
                for v in [a, b, b - a] {
                    write!(csv, ",{:.*}", d, v as f64 / factor).unwrap();
                }
                if a == b {
                    equal += 1;
                } else {
                    first.entry(key).or_insert(day);
                }
            }
            csv.push('\n');
        }
        if !first.is_empty() {
            mismatches.push((seed, first.clone()));
        }
        println!(
            "QUARTER {seed} matching fields {equal}/{} first deviations {first:?}",
            16 * END
        );
    }
    fs::create_dir_all(target.join("aligned")).unwrap();
    fs::write(target.join("aligned/quarter.csv"), csv).unwrap();
    // Fail only after saving every difference for diagnosis.
    assert!(
        mismatches.is_empty(),
        "First divergent days per field: {mismatches:?}"
    );
}
