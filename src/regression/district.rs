//! Two independent starts in addition to the H02 commercial cold-start test.
//! To update the local reference, run
//! `node qa/district-probe.mjs target/reference/lab-XXXXXX` with a clean QA copy.
//! `cargo test regression::district::compare_districts -- --ignored --nocapture`
//! compares all 42 daily observations and writes target/aligned/district.csv.
use super::{Game, N, start};
use crate::sim::Kind::{self, Factory, Home, Power, Road, Shop, Tower};
use serde::Deserialize;
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

#[path = "quarter.rs"]
mod quarter;

const DAYS: usize = 20;
const CASES: [Plan; 2] = [
    Plan {
        seed: 41_021,
        x: 11,
        y: 36,
        vertical: false,
        runs: &[(Home, 10), (Shop, 3), (Factory, 3)],
    },
    Plan {
        seed: 87_263,
        x: 47,
        y: 33,
        vertical: true,
        runs: &[(Factory, 6), (Shop, 4), (Home, 6), (Factory, 2)],
    },
];

#[derive(Clone, Copy)]
struct Plan {
    seed: u32,
    x: usize,
    y: usize,
    vertical: bool,
    runs: &'static [(Kind, usize)],
}

type Action = (String, usize, usize);
type Metrics = [(&'static str, usize, f64); 16];

impl Plan {
    fn build(&self) -> (Game, Vec<Action>) {
        let mut g = start(self.seed);
        let mut moves = Vec::new();
        let mut place = |distance: isize, side: isize, k: Kind| {
            let (dx, dy) = if self.vertical {
                (side, distance)
            } else {
                (distance, side)
            };
            let x = self.x.checked_add_signed(dx).unwrap();
            let y = self.y.checked_add_signed(dy).unwrap();
            assert!(x < N && y < N);
            let tool = match k {
                Power => "plant",
                Road => "road",
                Home => "zr",
                Shop => "zc",
                Factory => "zi",
                Tower => "water",
                _ => unreachable!(),
            };
            g.state
                .town
                .place(y * N + x, k)
                .unwrap_or_else(|err| panic!("seed {} at ({x},{y}) {tool}: {err}", self.seed));
            moves.push((tool.to_owned(), x, y));
        };
        let road_len = self.runs.iter().map(|&(_, count)| count).sum::<usize>() as isize + 2;
        place(road_len, 0, Power);
        for i in 0..road_len {
            place(i, 0, Road);
        }
        for offset in [-2, -1, 1, 2] {
            let mut distance = 1;
            for &(kind, count) in self.runs {
                for _ in 0..count {
                    place(distance, offset, kind);
                    distance += 1;
                }
            }
        }
        place(-1, 0, Tower);
        g.refresh();
        assert!(!g.allow_disk && !g.state.town.sandbox);
        assert_eq!(
            moves.len(),
            2 + road_len as usize + 4 * (road_len as usize - 2)
        );
        (g, moves)
    }

    fn simulate(&self) -> (Vec<Action>, Vec<Metrics>) {
        let (mut g, actions) = self.build();
        let mut rows = Vec::with_capacity(DAYS + 1);
        for day in 1..=DAYS + 1 {
            if day > 1 {
                g.tick(0.9);
            }
            assert_eq!(g.state.town.day, day as u32, "seed {}", self.seed);
            assert!(
                g.state.town.validate(),
                "invalid town seed {} day {day}",
                self.seed
            );
            rows.push(observe(&g));
        }
        assert!(
            g.stats.pop > 0 && g.stats.jobs > 0,
            "no growth for seed {}",
            self.seed
        );
        (actions, rows)
    }
}

fn observe(g: &Game) -> Metrics {
    let city = &g.state.town;
    let m = &g.stats.market;
    // Census and payroll are the published totals. Physical development
    // is observed separately, including lots built during this settlement.
    let developed = |k| {
        city.cells
            .iter()
            .filter(|c| c.kind == k && c.level > 0)
            .count() as f64
    };
    [
        ("money", 0, city.cash.into()),
        ("population", 0, g.stats.pop.into()),
        ("jobs", 0, g.stats.jobs.into()),
        ("workers", 0, m.workers.into()),
        ("employed", 2, m.employed),
        ("vacancies", 2, m.vacancies),
        ("employment_rate", 4, m.employment),
        ("wage_index", 4, m.wage),
        ("retail_capacity", 2, m.retail_capacity),
        (
            "total_trips",
            1,
            g.state.life.reported_trips(city, &g.stats),
        ),
        ("developed_r", 0, developed(Home)),
        ("developed_c", 0, developed(Shop)),
        ("developed_i", 0, developed(Factory)),
        ("tax_r", 6, m.taxes[0]),
        ("tax_c", 6, m.taxes[1]),
        ("tax_i", 6, m.taxes[2]),
    ]
}

#[test]
fn independent_district_growth() {
    for plan in &CASES {
        let (_, rows) = plan.simulate();
        assert_eq!(rows.len(), DAYS + 1);
        assert!(rows.iter().flatten().all(|(_, _, v)| v.is_finite()));
    }
}

#[derive(Deserialize)]
struct Capture {
    schema: u8,
    days: usize,
    cases: Vec<Reference>,
}
#[derive(Deserialize)]
struct Reference {
    seed: u32,
    actions: Vec<Action>,
    rows: Vec<BTreeMap<String, f64>>,
}

#[test]
#[ignore = "Run qa/district-probe.mjs against the private Lab QA copy first"]
fn compare_districts() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let raw =
        fs::read(target.join("reference/district.json")).expect("run qa/district-probe.mjs first");
    let capture: Capture = serde_json::from_slice(&raw).expect("district reference");
    assert_eq!(
        (capture.schema, capture.days, capture.cases.len()),
        (2, DAYS, CASES.len())
    );
    let mut csv = String::new();
    let mut errors = BTreeMap::new();
    for (plan, case) in CASES.iter().zip(capture.cases) {
        let seed = plan.seed;
        assert_eq!(seed, case.seed);
        assert_eq!(case.rows.len(), DAYS + 1);
        // A captured reset that shares the previous city's tax ledger
        // cannot be used to check the opening settlement.
        for tax in ["tax_r", "tax_c", "tax_i"] {
            assert_eq!(case.rows[0][tax], 0., "stale opening tax {tax} on {seed}");
        }
        let (actions, rows) = plan.simulate();
        assert_eq!(actions, case.actions, "construction mismatch for {seed}");
        if csv.is_empty() {
            csv.push_str("seed,day");
            for (name, _, _) in rows[0] {
                write!(csv, ",{name}_lab,{name}_rust,{name}_delta").unwrap();
            }
            csv.push('\n');
        }
        for (index, (metrics, reference)) in rows.into_iter().zip(case.rows).enumerate() {
            let day = index + 1;
            assert_eq!(reference["day"], day as f64);
            assert_eq!(reference.len(), metrics.len() + 1);
            write!(csv, "{seed},{day}").unwrap();
            for (name, precision, actual) in metrics {
                let expected = reference[name];
                assert!(
                    actual.is_finite() && expected.is_finite(),
                    "{seed} D{day} {name}"
                );
                // Subtract integer units at the published precision to avoid
                // floating-point tails and negative zero in the CSV.
                let factor = 10f64.powi(precision as i32);
                let left = (expected * factor).round() as i64;
                let right = (actual * factor).round() as i64;
                let delta = right - left;
                for value in [left, right, delta] {
                    write!(csv, ",{:.*}", precision, value as f64 / factor).unwrap();
                }
                if delta != 0 {
                    let entry = errors.entry((seed, name)).or_insert((day, 0));
                    entry.1 += 1;
                }
            }
            csv.push('\n');
        }
    }
    let out = target.join("aligned");
    fs::create_dir_all(&out).unwrap();
    let tmp = out.join(format!(".district-{}.tmp", std::process::id()));
    fs::write(&tmp, csv).unwrap();
    fs::rename(tmp, out.join("district.csv")).unwrap();
    for ((seed, name), (first, count)) in &errors {
        println!("district {seed} {name}: first D{first}, {count} different rows");
    }
    assert!(
        errors.is_empty(),
        "daily discrepancies recorded in target/aligned/district.csv"
    );
}
