//! Native counterparts to the Lab T793, T786 and map-edge QA probes.
//! Run `cargo test regression -- --nocapture --test-threads=1` for the traces.
//! These probes never open player slots or write a city. The opt-in mature
//! city uses a caller-supplied, local Lab fixture; it is not embedded here.
use crate::{
    archive::State,
    canvas::{Canvas, H, W},
    catalog,
    game::{Action, Game, Page},
    goals::Mode,
    sim::{
        Cell,
        Kind::{self, *},
        Town,
    },
    world::{Scene, View},
};
use std::path::Path;
mod district;
mod mayor;

const N: usize = 72;

fn start(seed: u32) -> Game {
    let mut game = Game::default();
    assert!(!game.allow_disk);
    game.apply(Action::Open(Page::New));
    game.apply(Action::Size(0));
    game.apply(Action::Difficulty(1));
    game.seed = seed;
    game.apply(Action::Start(Mode::Free));
    assert_eq!(game.page, Page::City);
    assert_eq!(game.state.town.n, N);
    assert_eq!(game.state.town.difficulty, 1);
    assert_eq!(game.state.town.day, 1);
    assert_eq!(game.speed, 1);
    game
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

fn counts(t: &Town) -> (usize, usize, usize) {
    let (mut total, mut shops, mut upgraded) = (0, 0, 0);
    for i in t.occupied() {
        let c = t.cells[i];
        if c.kind.is_road() || matches!(c.kind, Home | Shop | Factory | Office) && c.level == 0 {
            continue;
        }
        total += 1;
        if c.kind == Shop {
            shops += 1;
            upgraded += usize::from(c.level >= 2);
        }
    }
    (total, shops, upgraded)
}

fn report(label: &str, g: &Game) {
    let t = &g.state.town;
    let (buildings, shops, upgraded) = counts(t);
    println!(
        "{label} seed={} day={} pop={} money={} demand_0_to_100={:?} buildings={buildings} shops={shops} upgraded={upgraded} active_shops={} traffic={} routes={} riders={} animated_commutes={}",
        t.seed,
        t.day,
        g.stats.pop,
        t.cash,
        g.stats.demand,
        g.stats.shops,
        g.stats.traffic,
        g.state.life.map_routes().count(),
        g.state.life.riders(),
        g.state.life.map_commutes().count()
    );
}

/// Fixed layout from probeComBoot793. All costs, clearing, legality and growth
/// are handled by the simulator. No money injection or pre-built stores.
fn place_plan(t: &mut Town) -> usize {
    let mut plan = vec![(24, 0, Power)];
    plan.extend((0..24).map(|x| (x, 0, Road)));
    for dy in [-2isize, -1, 1, 2] {
        for x in 1..=22 {
            plan.push((
                x,
                dy,
                match x {
                    1..=10 => Home,
                    11..=15 => Shop,
                    _ => Factory,
                },
            ));
        }
    }
    assert_eq!(plan.len(), 113);
    let mut sites = Vec::new();
    for y in 4usize..N - 5 {
        for x in 3usize..N - 27 {
            let cost = (x + 12).abs_diff(N / 2).pow(2) + y.abs_diff(N / 2).pow(2);
            sites.push((cost, y, x));
        }
    }
    sites.sort_unstable();
    let (_, y, x) = sites
        .into_iter()
        .find(|&(_, y, x)| {
            t.can_place(y * N + x - 1, Tower).is_ok()
                && plan.iter().all(|&(dx, dy, k)| {
                    t.can_place(y.saturating_add_signed(dy) * N + x + dx, k)
                        .is_ok()
                })
        })
        .unwrap_or_else(|| panic!("No legal H02 site for seed {}", t.seed));
    for (dx, dy, k) in plan {
        let i = y.saturating_add_signed(dy) * N + x + dx;
        t.place(i, k)
            .unwrap_or_else(|e| panic!("H02 {k:?} at {i}: {e}"));
    }
    for (kind, expected) in [
        (Power, 1),
        (Road, 24),
        (Home, 40),
        (Shop, 20),
        (Factory, 28),
    ] {
        assert_eq!(t.cells.iter().filter(|c| c.kind == kind).count(), expected);
    }
    println!(
        "H02 native seed={} site=({x},{y}) plant=1 roads=24 home=40 shops=20 industry=28 cash={}",
        t.seed, t.cash
    );
    y * N + x - 1
}

#[test]
fn h02_d07_commercial_cold_start_30_days() {
    let mut results = Vec::new();
    for seed in [777, 22] {
        let mut g = start(seed);
        let water = place_plan(&mut g.state.town);
        g.refresh();
        let mut tower_day = None;
        let mut first_retail = None;
        let trace = |g: &Game| {
            let m = &g.stats.market;
            if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
                g.state.life.trace_pairs(&g.state.town, &g.stats);
                for (&i, &value) in &g.state.town.access_jobs {
                    println!("ACCESS,{seed},{},{i},{value}", g.state.town.day);
                }
            }
            println!(
                "TRACE,{seed},{},{},{},{},{},{:.2},{:.2},{:.4},{:.4},{:.2},{:.1}",
                g.state.town.day,
                g.state.town.cash,
                g.stats.pop,
                g.stats.jobs,
                m.workers,
                m.employed,
                m.vacancies,
                m.employment,
                m.wage,
                m.retail_capacity,
                g.state.life.od_count(&g.state.town, &g.stats)
            );
        };
        for elapsed in 0..30 {
            let t = &mut g.state.town;
            assert_eq!(t.day, elapsed + 1);
            if tower_day.is_none() && t.can_place(water, Tower).is_ok() {
                t.place(water, Tower).expect("affordable tower");
                tower_day = Some(t.day);
            }
            g.refresh();
            if elapsed == 0 {
                trace(&g);
                assert_eq!(g.state.town.cash, if seed == 777 { 968 } else { 972 });
            }
            if g.stats.shops == 0 {
                // The web probe reports [-1,+1]. The native bar is [0,100]
                // and rounds via integer arithmetic, within one display point.
                let ratio = f64::from(g.stats.pop) / 20.;
                let expected = 50. + 50. * ((ratio - 3.) / 6.).clamp(-1., 1.);
                assert!(
                    (f64::from(g.stats.demand[1]) - expected).abs() <= 1.,
                    "D07 seed={seed} pop={} demand={} expected={expected}",
                    g.stats.pop,
                    g.stats.demand[1]
                );
            }
            g.tick(0.9);
            assert_eq!(g.state.town.day, elapsed + 2);
            if g.stats.shops > 0 && first_retail.is_none() {
                first_retail = Some(elapsed + 2);
            }
            let city = &g.state.town;
            if elapsed == 0 {
                let actual: Vec<_> = city
                    .occupied()
                    .filter(|&i| {
                        city.cells[i].level > 0
                            && matches!(city.cells[i].kind, Home | Shop | Factory)
                    })
                    .collect();
                let expected = if seed == 777 {
                    vec![2560, 2772, 2834]
                } else {
                    vec![2906, 2919, 3195]
                };
                assert_eq!(actual, expected);
                assert!(
                    g.stats.market.residents.is_empty()
                        && g.stats.market.active_positions.is_empty()
                );
                assert_eq!(
                    city.cash,
                    if seed == 777 { 954 } else { 957 },
                    "first settlement includes the opening tax"
                );
                assert_eq!(
                    (g.stats.pop, g.stats.jobs),
                    (0, 0),
                    "new buildings enter the next census"
                );
                let restored = decode(&encode(&g.state));
                assert_eq!(restored.town.reported_stats().pop, 0);
                assert_eq!(restored.town.reported_stats().income, g.stats.income);
                assert!(restored.town.stats().pop > 0);
            }
            let (start, count) = if seed == 777 {
                (3408212946u32, 130)
            } else {
                (842988011, 136)
            };
            // T793 H02 checkpoints from the independent Lab probe. Keep
            // the ledger, the decisive site, and the draw count separate.
            match (seed, city.day) {
                (777, 3) => assert_eq!((city.cash, g.stats.pop, g.stats.jobs), (944, 8, 4)),
                (22, 3) => {
                    assert_eq!((city.cash, g.stats.pop, g.stats.jobs), (948, 16, 5));
                    assert_eq!(g.state.life.od_count(city, &g.stats), 1.9);
                }
                (777, 6) => assert_eq!((city.cash, g.stats.pop, g.stats.jobs), (918, 22, 44)),
                (22, 6) => {
                    assert_eq!((city.cash, g.stats.pop, g.stats.jobs), (924, 37, 23));
                    assert_eq!(city.cells[3137].level, 0);
                }
                (777, 7) => assert_eq!(city.cells[2781].level, 0),
                (777, 14) => assert!(city.recovery.fires.contains_key(&2766)),
                (22, 7) => assert!(city.recovery.fires.contains_key(&3192)),
                (777, 10) => assert_eq!(g.stats.market.active_positions.get(&2854), Some(&4.)),
                (22, 10) => assert_eq!(g.stats.market.active_positions.get(&3207), Some(&4.)),
                (777, 20) => assert_eq!(
                    (g.stats.market.employed, g.stats.market.employment),
                    (36.67, 0.9168)
                ),
                (22, 21) => assert_eq!(g.stats.market.purchasing, 0.691),
                (22, 22) => assert_eq!(
                    format!("{:.1}", g.state.life.od_count(city, &g.stats)),
                    "19.1"
                ),
                (22, 25) => assert_eq!(g.stats.market.purchasing, 0.690),
                (22, 26) => assert_eq!(
                    format!("{:.1}", g.state.life.od_count(city, &g.stats)),
                    "20.2"
                ),
                (777, 26) => {
                    assert_eq!(city.hazard_days[6], 15);
                    assert_eq!(city.recovery.sick.len(), 10);
                    assert!((g.stats.market.taxes[0] - 2.993625).abs() < 1e-7);
                }
                (22, 18) => assert_eq!(city.cells[2910].level, 0),
                (22, 29) => assert!(city.ailments.contains(&3120)),
                (22, 30) => assert!(!g.stats.market.residents.contains_key(&3120)),
                (_, 31) => {
                    let (cash, pop, jobs, trips, draws) = if seed == 777 {
                        (1679, 113, 82, 27.0, 5283)
                    } else {
                        (1728, 91, 95, 20.7, 5346)
                    };
                    assert_eq!((city.cash, g.stats.pop, g.stats.jobs), (cash, pop, jobs));
                    // The Lab summary records tenths. Keep unrounded demand in the game.
                    assert_eq!(
                        format!("{:.1}", g.state.life.od_count(city, &g.stats)),
                        format!("{trips:.1}")
                    );
                    assert_eq!(
                        city.sequence.state,
                        start.wrapping_add(0x6d2b79f5u32.wrapping_mul(draws + 3))
                    );
                }
                (777, 15) | (22, 8) => {
                    let draws = if seed == 777 { 2240 } else { 1121 };
                    assert_eq!(
                        city.sequence.state,
                        start.wrapping_add(0x6d2b79f5u32.wrapping_mul(draws + 3))
                    );
                }
                _ => {}
            }
            println!("RANDOM,{seed},{},{}", city.day, city.sequence.state);
            if elapsed == 0 {
                assert_eq!(
                    city.sequence.state,
                    start.wrapping_add(0x6d2b79f5u32.wrapping_mul(count + 3))
                );
            }
            report("H02", &g);
            trace(&g);
        }
        let (total, shops, upgraded) = counts(&g.state.town);
        println!(
            "H02 result seed={seed} tower_day={tower_day:?} first_retail={first_retail:?} buildings={total} shops={shops} upgraded={upgraded} Lab_min=5"
        );
        assert!(g.state.town.validate());
        assert!(tower_day.is_some());
        results.push((seed, shops));
    }
    assert!(
        results.iter().all(|&(_, shops)| shops >= 5),
        "H02 below Lab commercial threshold: {results:?}"
    );
}

#[test]
#[ignore = "Requires GLIMMER_LAB_MATURE pointing to native-city-mature36-021.json"]
fn h02_mature_layout_30_day_trace() {
    let fixture = std::env::var_os("GLIMMER_LAB_MATURE").expect("Set GLIMMER_LAB_MATURE");
    let mut g = start(777);
    g.state = crate::import::read(Path::new(&fixture)).expect("Lab mature layout");
    g.refresh();
    let day = g.state.town.day;
    assert!(counts(&g.state.town).0 > 0);
    let mut zero = Vec::new();
    report("H02 mature import", &g);
    for step in 1..=30 {
        g.tick(0.9);
        assert_eq!(g.state.town.day, day + step);
        if g.stats.shops == 0 {
            zero.push(g.state.town.day);
        }
        report("H02 mature", &g);
    }
    assert!(g.state.town.validate());
    println!(
        "H02 native days without active shops {zero:?}. Layout migration omits web ledgers. No cross-engine equality asserted."
    );
}

fn encode(s: &State) -> Vec<u8> {
    serde_json::to_vec(s).expect("State encoding")
}
fn decode(bytes: &[u8]) -> State {
    let state: State = serde_json::from_slice(bytes).expect("State decoding");
    assert!(state.valid());
    state
}
fn same_simulation(a: &State, b: &State) {
    // Sub-day carry and the 110-second sunlight cycle depend on frame time.
    // Compare the rest of the payload, including networks and residents.
    let canonical = |s: &State| {
        let mut value = serde_json::to_value(s).unwrap();
        let obj = value.as_object_mut().unwrap();
        obj.remove("hour");
        obj.remove("elapsed_day");
        value
    };
    let lhs = canonical(a);
    let rhs = canonical(b);
    let keys: Vec<_> = lhs
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| lhs[*k] != rhs[*k])
        .collect();
    assert!(
        keys.is_empty() && lhs == rhs,
        "daily state differed: seed={} day={} fields={keys:?} town={:?}",
        a.town.seed,
        a.town.day,
        lhs["town"]
            .as_object()
            .unwrap()
            .keys()
            .filter(|key| lhs["town"][*key] != rhs["town"][*key])
            .collect::<Vec<_>>()
    );
}

#[test]
fn h03_mayor_60_days_frames_checkpoints_and_roundtrips() {
    // A controlled cadence comparison, not a wall-clock or GPU benchmark.
    let cadence = [0.016, 0.033, 0.014, 0.041, 0.020, 0.017];
    for seed in [20_261_104, 87] {
        let mut daily = start(seed);
        let mut framed = start(seed);
        for g in [&mut daily, &mut framed] {
            g.apply(Action::ToggleMayor);
            assert!(g.mayor && g.state.automation.on);
        }
        let mut frames = 0;
        for checkpoint in 1..=12 {
            for _ in 0..5 {
                daily.tick(0.9);
            }
            let day = 1 + 5 * checkpoint;
            while framed.state.town.day < day {
                framed.tick(cadence[frames % cadence.len()]);
                frames += 1;
                assert!(frames < 5000, "simulation did not advance");
            }
            assert_eq!(daily.state.town.day, day);
            assert_eq!(framed.state.town.day, day);
            assert_eq!(daily.stats.traffic, framed.stats.traffic);
            assert_eq!(daily.state.life.riders(), framed.state.life.riders());
            let payload = encode(&daily.state);
            let framed_bytes = encode(&framed.state);
            println!(
                "H03 initial_seed={seed} day={day} frames={frames} bytes={} daily_hash={:016x} frame_hash={:016x} hour_delta={:.6} carry_delta={:.6}",
                payload.len(),
                hash(&payload),
                hash(&framed_bytes),
                framed.state.hour - daily.state.hour,
                framed.state.elapsed_day - daily.state.elapsed_day
            );
            report("H03", &daily);
            same_simulation(&daily.state, &framed.state);
            let restored = decode(&payload);
            same_simulation(&daily.state, &restored);
        }
        assert!(daily.state.town.occupied().next().is_some());
        let first = encode(&daily.state);
        let second = encode(&decode(&first));
        let third = encode(&decode(&second));
        println!(
            "H03 seed={seed} raw save roundtrip hashes {:016x} {:016x} {:016x}",
            hash(&first),
            hash(&second),
            hash(&third)
        );
        assert!(
            serde_json::from_slice::<serde_json::Value>(&second).unwrap()
                == serde_json::from_slice::<serde_json::Value>(&third).unwrap(),
            "serialized state changed after second decode"
        );
    }
}

fn edge_frame(t: &Town, view: View) -> Canvas {
    let stats = t.stats();
    let mut out = Canvas::new(208, 164);
    Scene {
        town: t,
        stats: &stats,
        view,
        hover: None,
        tool: None,
        time: 0,
        hour: 12.,
        layer: 0,
        alerts: false,
        life: None,
    }
    .draw(&mut out);
    out
}

/// Measure occupancy against an independently rendered empty area. A recovered
/// terrain colour alone would not prove the legacy 56px cliff art exists.
#[derive(Default)]
struct Edges {
    cases: u32,
    safe_interior: u32,
    gaps: u32,
    deep_outside: u32,
    beyond_map: u32,
    seam_samples: u32,
    seam_missing: u32,
    wall_samples: u32,
    wall_missing: u32,
}
impl Edges {
    fn probe(&mut self, t: &Town, turn: u8, zoom: f32, anchor: usize, background: &Canvas) {
        let mut view = View {
            n: N,
            turn,
            zoom,
            pan: (0, 0),
        };
        view.center_on(anchor);
        let image = edge_frame(t, view);
        let (cx, cy) = ((W - image.w) / 2, (H - image.h) / 2);
        let present = |x: i32, y: i32| {
            let index = (x + y * image.w) as usize;
            image.rgb[index] != background.rgb[index]
        };
        self.cases += 1;
        for y in 0..image.h {
            for x in 0..image.w {
                let inside = |u, v| view.pick(x + cx + u, y + cy + v).is_some();
                if inside(0, 0) {
                    // Skip the single-pixel perimeter and fractional-zoom
                    // rounding ambiguities. Check the exact seam separately.
                    if inside(-4, 0) && inside(4, 0) && inside(0, -4) && inside(0, 4) {
                        self.safe_interior += 1;
                        self.gaps += u32::from(!present(x, y));
                    }
                } else {
                    let pad = (zoom * 34.).ceil() as i32 + 5;
                    if !inside(0, pad)
                        && !inside(0, -pad)
                        && !inside(-2 * pad, 0)
                        && !inside(2 * pad, 0)
                    {
                        self.deep_outside += 1;
                        self.beyond_map += u32::from(present(x, y));
                    }
                }
            }
        }
        // Exact shared half-edge of the two reported eastern perimeter tiles.
        // This span must contain no background, in all four orientations.
        if anchor == 65 * N + 71 {
            let a = view.point(65 * N + 71);
            let b = view.point(66 * N + 71);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            assert_eq!(view.pick(a.0, a.1), Some(65 * N + 71));
            assert_eq!(view.pick(b.0, b.1), Some(66 * N + 71));
            for j in -6..=6 {
                let x = (a.0 + b.0) / 2 - cx + j * dx / 16;
                let y = (a.1 + b.1) / 2 - cy - j * dy / 16;
                self.seam_samples += 1;
                self.seam_missing += u32::from(!present(x, y));
            }
            if turn == 1 {
                // At turn 1 the right-hand map border projects south-west.
                // Probe the expected visible face outside the last diamond.
                // Measure occupancy only. The soil colours and texture are
                // native artwork and are not expected to be pixel-identical.
                for j in 1..=5 {
                    let x = a.0 - cx - (zoom * 16.).round() as i32;
                    let y = a.1 - cy + (zoom * (8. + j as f32 * 2.)).round() as i32;
                    if view.pick(x + cx, y + cy).is_none() {
                        self.wall_samples += 1;
                        self.wall_missing += u32::from(!present(x, y));
                    }
                }
            }
        }
    }
    fn print(&self, label: &str) {
        println!(
            "H05 {label}: cases={} interior_holes={}/{} far_spill={}/{} seam_missing={}/{} cliff_absent={}/{}",
            self.cases,
            self.gaps,
            self.safe_interior,
            self.beyond_map,
            self.deep_outside,
            self.seam_missing,
            self.seam_samples,
            self.wall_missing,
            self.wall_samples
        );
    }
}

#[test]
fn h05_map_boundary_surface_sweep_and_cliff_measurements() {
    let mut t = Town::generate(N, 777, 1);
    let background = edge_frame(
        &t,
        View {
            zoom: 1.,
            n: N,
            turn: 0,
            pan: (100_000, 100_000),
        },
    );
    let real = encode(&State::new(t.clone()));
    let mut native = Edges::default();
    let mut fixtures = Edges::default();
    const ZOOM: [f32; 4] = [0.75, 1., 1.6, 2.];
    const PAIR: usize = 65 * N + 71;
    for turn in 0..4 {
        for z in ZOOM {
            native.probe(&t, turn, z, PAIR, &background);
        }
    }
    assert!(
        encode(&State::new(t.clone())) == real,
        "drawing mutated the native terrain"
    );
    native.print("seed=777");
    assert_eq!(native.cases, 16);
    // Keep the synthetic fixtures separate from the game-generated map.
    // A raised strip just inland also tests sand and water transitions.
    for material in 0..4 {
        for raised in [false, true] {
            for (i, c) in t.cells.iter_mut().enumerate() {
                let (x, y) = (i % N, i / N);
                let (kind, level) = match material {
                    _ if raised && x < 71 => (Hill, 0),
                    0 => (if raised { Hill } else { Grass }, 0),
                    1 => (Grass, 1),
                    2 => (Water, 0),
                    _ if y.is_multiple_of(2) => (Water, 0),
                    _ => (Grass, 1),
                };
                *c = Cell { kind, level };
            }
            let before = t.cells.clone();
            for turn in 0..4 {
                for z in ZOOM {
                    for anchor in [PAIR, 71 * N + 65, 71 * N + 71] {
                        fixtures.probe(&t, turn, z, anchor, &background);
                    }
                }
            }
            assert_eq!(t.cells, before);
        }
    }
    fixtures.print("controlled terrain");
    assert_eq!(fixtures.cases, 384);
    assert!(fixtures.safe_interior > 0 && fixtures.deep_outside > 0 && fixtures.wall_samples > 0);
    assert_eq!(fixtures.seam_samples, 4 * 4 * 4 * 2 * 13);
    assert_eq!(
        native.gaps + fixtures.gaps,
        0,
        "background visible inside map"
    );
    assert_eq!(
        native.seam_missing + fixtures.seam_missing,
        0,
        "gap on (71,65)-(71,66)"
    );
    assert_eq!(
        native.beyond_map + fixtures.beyond_map,
        0,
        "pixels beyond outer terrain margin"
    );
    assert_eq!(native.wall_samples, 20);
    assert_eq!(fixtures.wall_samples, 160);
    assert_eq!(
        native.wall_missing + fixtures.wall_missing,
        0,
        "missing visible soil face at turn 1"
    );
}

fn project(name: &str) -> Kind {
    Project(catalog::find(name).expect("known transport tool"))
}
fn travel(s: &State, label: &str) -> Vec<Vec<usize>> {
    let routes = s
        .life
        .map_routes()
        .map(|(_, path, _)| path.to_vec())
        .collect::<Vec<_>>();
    let stats = s.town.stats();
    println!(
        "E07 {label} path_lengths={:?} traffic={} safety={} riders={} animated_commutes={}",
        routes.iter().map(Vec::len).collect::<Vec<_>>(),
        stats.traffic,
        stats.safety,
        s.life.riders(),
        s.life.map_commutes().count()
    );
    routes
}

#[test]
fn e07_junction_power_and_bus_path_with_mobility_tools() {
    let mut t = Town::generate(N, 777, 3);
    t.cells.fill(Cell {
        kind: Grass,
        level: 0,
    });
    let j = 36 * N + 36;
    for i in j - 5..=j + 5 {
        t.place(i, Road).unwrap();
    }
    let light = project("light");
    assert!(
        t.can_place(j, light).is_err(),
        "signal accepted away from a junction"
    );
    t.place(j - N, Road).unwrap();
    t.place(j + N, Road).unwrap();
    t.place(j, light).unwrap();
    assert!(!t.stats().served[j]);
    t.place(j - 6, Power).unwrap();
    assert!(t.stats().served[j]);
    t.place(j + 6, Tower).unwrap();
    for i in j - 5..=j + 5 {
        t.place(i, project("wpipe")).unwrap();
    }
    // Synthetic occupied districts either side of a real, connected network.
    // Setting the existing lot stage avoids making this a growth lottery.
    for dx in 3..=5 {
        let home = j + N - dx;
        let work = j - N + dx;
        t.place(home, Home).unwrap();
        t.place(work, Factory).unwrap();
        t.cells[home].level = 2;
        t.cells[work].level = 2;
    }
    let mut state = State::new(t);
    let stats = state.town.stats();
    assert!(stats.pop > 0 && stats.jobs > 0 && stats.traffic > 0);
    state.life.tick(&state.town, &stats);
    for i in [j - 5, j + 5] {
        state.town.place(i, project("bus")).unwrap();
        state.life.route_point("busrt", i, &state.town).unwrap();
    }
    let before = travel(&state, "signal powered");
    assert_eq!(before.len(), 1);
    assert!(
        state.life.riders() > 0,
        "a connected route must carry riders"
    );
    assert!(before[0].contains(&j));
    for (i, name) in [
        (j - 4 - N, "footpath502"),
        (j - 3 - N, "bikePath502"),
        (j - 2 - N, "bikeRack502"),
        (j - 1 - N, "bikeLane502"),
        (j + 2 + N, "stationEntrance502"),
        (j + 3 + N, "parkRide502"),
        (j + 4 + N, "crossing502"),
        (j + 1, "busLane"),
    ] {
        state.town.place(i, project(name)).unwrap();
    }
    let refresh = |s: &mut State| s.life.refresh(&s.town, &s.town.stats());
    refresh(&mut state);
    let after = travel(&state, "walking, cycling, parking and station access");
    assert!(after.iter().any(|path| path.contains(&j)));
    let mut restored = decode(&encode(&state));
    refresh(&mut restored);
    assert_eq!(after, travel(&restored, "restored"));
    assert_eq!(state.life.riders(), restored.life.riders());
    assert_eq!(state.town.layers(j + 1), restored.town.layers(j + 1));
    assert_eq!(state.town.layers(j), restored.town.layers(j));
    restored.town.place(j - 6, Clear).unwrap();
    refresh(&mut restored);
    assert!(!restored.town.stats().served[j]);
    assert_eq!(state.town.layers(j), restored.town.layers(j));
    travel(&restored, "signal power disconnected");
    assert_eq!(
        restored.life.riders(),
        0,
        "unserved lots cannot produce riders"
    );
    restored.town.place(j - 6, Power).unwrap();
    refresh(&mut restored);
    assert!(restored.life.riders() > 0);
    // Remove a water pipe and its underlying road. Neither station moves,
    // but the bus must no longer have a contiguous route.
    restored.town.place(j - 2, Clear).unwrap();
    restored.town.place(j - 2, Clear).unwrap();
    refresh(&mut restored);
    assert!(travel(&restored, "road severed").is_empty());
    println!(
        "E07: native routing and grid state only. No independent turn delay, conflict or emergency-priority counters in this public API."
    );
}

#[test]
#[ignore = "Uses elapsed wall time while drawing two CPU canvases, about 11 seconds at 5x"]
fn h03_elapsed_native_cpu_frames() {
    use std::time::{Duration, Instant};
    let mut games = [20_261_104, 87].map(|seed| {
        let mut live = start(seed);
        let mut reference = start(seed);
        live.apply(Action::ToggleMayor);
        reference.apply(Action::ToggleMayor);
        for _ in 0..3 {
            live.apply(Action::Speed);
        }
        assert_eq!(crate::game::SPEEDS[live.speed], 5);
        (live, reference)
    });
    let mut canvas = Canvas::new(W, H);
    let begin = Instant::now();
    let mut last = begin;
    let mut frame = 0;
    let mut worst = Duration::ZERO;
    let mut capped = 0;
    while games[0].0.state.town.day < 61 {
        // The real elapsed interval includes both CPU renders, scheduler jitter
        // and this small yield. There is no GPU presentation or input replay.
        for (g, _) in &games {
            Scene {
                town: &g.state.town,
                stats: &g.stats,
                view: g.view,
                hover: None,
                tool: None,
                time: (g.seconds * 10.) as u32,
                hour: g.state.hour,
                layer: 0,
                alerts: true,
                life: Some(&g.state.life),
            }
            .draw(&mut canvas);
            std::hint::black_box(&canvas.rgb);
        }
        std::thread::sleep(Duration::from_millis(5));
        let now = Instant::now();
        let elapsed = now - last;
        last = now;
        worst = worst.max(elapsed);
        frame += 1;
        // Never skip a five-day checkpoint on slow/debug builds.
        let dt = elapsed.as_secs_f32().min(0.175);
        if elapsed.as_secs_f32() > dt {
            capped += 1;
        }
        for (live, reference) in &mut games {
            let day = live.state.town.day;
            live.tick(dt);
            if live.state.town.day == day {
                continue;
            }
            reference.tick(0.9);
            assert_eq!(reference.state.town.day, live.state.town.day);
            if day.is_multiple_of(5) {
                report("H03 CPU elapsed", live);
                println!(
                    "H03 CPU checkpoint seed={} delta_traffic={} delta_riders={} delta_pop={}",
                    live.seed,
                    live.stats.traffic - reference.stats.traffic,
                    live.state.life.riders() - reference.state.life.riders(),
                    live.stats.pop - reference.stats.pop
                );
                same_simulation(&live.state, &reference.state);
            }
        }
    }
    let duration = begin.elapsed().as_secs_f64();
    println!(
        "H03 CPU both seeds frames={frame} seconds={duration:.3} mean_ms={:.2} worst_ms={:.2} capped_frames={capped}",
        duration * 1000. / f64::from(frame),
        worst.as_secs_f64() * 1000.
    );
}

#[test]
fn d07_empty_retail_denominator_and_noncommercial_demand() {
    let mut t = Town::generate(N, 777, 3);
    t.cells.fill(Cell {
        kind: Grass,
        level: 0,
    });
    let start = N * 36 + 30;
    t.place(start - 1, Power).unwrap();
    t.place(start + 9, Tower).unwrap();
    for i in start..start + 9 {
        t.place(i, Road).unwrap();
        t.place(i, project("wpipe")).unwrap();
    }
    let home = start - N;
    t.place(home, Home).unwrap();
    t.cells[home].level = 1;
    let first = t.stats();
    assert!(first.pop > 0 && first.served[home]);
    let mut previous = 100;
    for stores in 0..=8 {
        if stores > 0 {
            t.place(home + stores, Shop).unwrap();
        }
        let stats = t.stats();
        assert_eq!(stats.shops, 0);
        assert_eq!(stats.pop, first.pop);
        let expected =
            50. + 50. * ((f64::from(stats.pop) / (stores.max(1) as f64) - 3.) / 6.).clamp(-1., 1.);
        assert!((f64::from(stats.demand[1]) - expected).abs() <= 1.);
        assert!(stats.demand[1] <= previous);
        previous = stats.demand[1];
        for i in [0, 2] {
            assert_eq!(stats.demand[i], first.demand[i]);
        }
        println!(
            "D07 vacant_zones={stores} pop={} demand_0_to_100={:?}",
            stats.pop, stats.demand
        );
    }
    assert!(previous < first.demand[1]);
    t.cells[home + 1].level = 1;
    let trading = t.stats();
    assert_eq!(trading.shops, 1);
    assert!(trading.jobs > first.jobs);
    println!(
        "D07 first active store jobs={} demand_0_to_100={:?}. No web post-opening oracle.",
        trading.jobs, trading.demand
    );
}
