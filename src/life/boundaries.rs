//! Boundary cases use the same placement, line editing and commissioning
//! commands as the two ledgers; never inject a precomputed path.
use super::*;
use crate::sim::Cell;

fn lot(id: &str) -> Kind {
    Kind::Project(catalog::find(id).unwrap())
}
fn flat() -> Town {
    let mut t = Town::generate(72, 777, 3);
    t.cells.fill(Cell {
        kind: Kind::Grass,
        level: 0,
    });
    t
}
fn restore(l: &Life, t: &Town) -> Life {
    let mut new: Life = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    assert!(new.validate(t.n));
    new.refresh(t, &t.stats());
    new
}
fn corridor(mode: Mode) -> (Town, usize) {
    let mut t = flat();
    let row = 12 * t.n + 5;
    for i in row..=row + 24 {
        match mode {
            Mode::Bus => {
                t.place(i, Kind::Road).unwrap();
                t.place(i, lot("bus")).unwrap();
            }
            Mode::Tram => {
                t.place(i, lot("tram")).unwrap();
            }
            Mode::Rail => {
                t.place(i, lot("rail")).unwrap();
            }
            Mode::Metro => unreachable!(),
        }
    }
    if mode != Mode::Bus {
        for j in 0..=10 {
            t.place(
                row - t.n + 2 * j,
                lot(if mode == Mode::Rail {
                    "station"
                } else {
                    "tramStation"
                }),
            )
            .unwrap();
        }
    }
    (t, row)
}

#[test]
fn e01_bus_slots_station_limit_and_removal() {
    let (mut t, a) = corridor(Mode::Bus);
    let mut l = Life::default();
    assert!(l.route_point("busrt", a - 1, &t).is_err());
    assert!(l.network.lines.is_empty());
    for slot in 1..=8 {
        let ix = l.network.new_line(Mode::Bus).unwrap();
        assert_eq!(l.network.lines[ix].label(), format!("B{slot}"));
        assert_eq!(l.network.lines[ix].fleet, if slot <= 3 { 2 } else { 0 });
    }
    assert!(l.network.new_line(Mode::Bus).is_err());
    l.network.focus = 0;
    for j in 0..12 {
        l.route_point("busrt", a + 2 * j, &t).unwrap();
    }
    assert!(l.route_point("busrt", a + 24, &t).is_err());
    assert_eq!(l.network.lines[0].stops.len(), 12);
    l.route_point("busrt", a + 6, &t).unwrap();
    assert_eq!(l.network.lines[0].stops[3], a + 8);
    l.route_point("busrt", a + 24, &t).unwrap();
    assert_eq!(l.map_routes().count(), 1);
    t.place(a + 8, Kind::Clear).unwrap();
    l.refresh(&t, &t.stats());
    assert_eq!(l.network.lines[0].status(), "中斷");
    assert_eq!(l.map_routes().count(), 0);
    t.place(a + 8, lot("bus")).unwrap();
    let reloaded = restore(&l, &t);
    assert_eq!(reloaded.map_routes().count(), 1);
    assert_eq!(reloaded.network.lines[0].stops, l.network.lines[0].stops);
}

#[test]
fn e01_fleet_service_limits_and_riders_roundtrip() {
    let mut t = Town::new();
    let a = t.n * 10 + 6;
    let mut l = Life::default();
    for stop in [a, a + 8] {
        t.place(stop, lot("bus")).unwrap();
        l.route_point("busrt", stop, &t).unwrap();
    }
    assert!(l.riders() > 0);
    t.cash = 20_000;
    for _ in 0..3 {
        operate(&mut l.network.lines[0], 5, &mut t);
    }
    l.refresh(&t, &t.stats());
    assert_eq!(l.network.lines[0].fleet, 0);
    assert_eq!(l.network.lines[0].status(), "停駛");
    assert_eq!((l.riders(), l.revenue()), (0, 0));
    let before = t.cash;
    for _ in 0..13 {
        operate(&mut l.network.lines[0], 4, &mut t);
    }
    assert_eq!(l.network.lines[0].fleet, 12);
    assert_eq!(t.cash, before - 12 * Mode::Bus.price());
    for policy in [2, 0, 1] {
        operate(&mut l.network.lines[0], 2, &mut t);
        l.refresh(&t, &t.stats());
        let line = &l.network.lines[0];
        assert_eq!(line.policy, policy);
        assert!((2..=30).contains(&line.interval));
        assert!(line.riders.iter().zip(line.cap).all(|(&r, c)| r <= c));
        let saved = restore(&l, &t);
        assert_eq!(saved.network.lines[0].cap, line.cap);
        assert_eq!(saved.riders(), l.riders());
    }
}

fn check_rail(mode: Mode, key: &str, track: &str, wrong: &str) {
    let (mut t, row) = corridor(mode);
    let a = row - t.n;
    let mut l = Life::default();
    assert!(l.route_point(wrong, a, &t).is_err());
    assert!(l.route_point(key, row, &t).is_err());
    assert!(l.network.lines.is_empty());
    for _ in 0..6 {
        l.network.new_line(mode).unwrap();
    }
    assert!(l.network.new_line(mode).is_err());
    l.network.focus = 2;
    for j in 0..10 {
        l.route_point(key, a + j * 2, &t).unwrap();
    }
    assert!(l.route_point(key, a + 20, &t).is_err());
    assert!(l.network.lines[0].stops.is_empty());
    l.route_point(key, a + 6, &t).unwrap();
    assert_eq!(l.network.lines[2].stops[3], a + 8);
    l.route_point(key, a + 20, &t).unwrap();
    let intact = l.routes();
    assert_eq!(intact, vec![(row..=row + 20).collect::<Vec<_>>()]);
    t.place(row + 7, Kind::Clear).unwrap();
    l.refresh(&t, &t.stats());
    assert_eq!(l.network.lines[2].status(), "中斷");
    assert_eq!(l.map_routes().count(), 0);
    assert_eq!((l.riders(), l.revenue()), (0, 0));
    let mut l = restore(&l, &t);
    assert_eq!(l.map_routes().count(), 0);
    t.place(row + 7, lot(track)).unwrap();
    l.refresh(&t, &t.stats());
    assert_eq!(l.routes(), intact);
    assert_eq!(l.network.lines[2].status(), "正常");
}

#[test]
fn e02_heavy_rail_limits_cut_and_repair() {
    check_rail(Mode::Rail, "railrt", "rail", "tramrt");
}
#[test]
fn e02_light_rail_limits_cut_and_repair() {
    check_rail(Mode::Tram, "tramrt", "tram", "railrt");
}

#[test]
fn e02_grand_and_high_speed_platforms_resolve_to_station_roots() {
    let mut t = flat();
    let row = t.n * 20 + 5;
    for i in row..=row + 25 {
        t.place(i, lot("rail")).unwrap();
    }
    let mut l = Life::default();
    let roots = [row - t.n, row + 7 - 3 * t.n, row + 17 - 5 * t.n];
    for ((root, id), size) in roots
        .into_iter()
        .zip(["station", "grandStation", "hsrStation"])
        .zip([1, 3, 5])
    {
        t.place(root, lot(id)).unwrap();
        l.route_point("railrt", root + (size - 1) * (t.n + 1), &t)
            .unwrap();
    }
    assert_eq!(l.network.lines[0].stops, roots);
    assert_eq!(l.map_routes().count(), 1);
}

#[test]
fn e03_land_spacing_limit_and_undo() {
    let mut t = flat();
    let a = 10 * t.n + 5;
    let mut l = Life::default();
    t.place(a + 50, Kind::Dig).unwrap();
    assert!(l.route_point("metrort", a + 50, &t).is_err());
    t.place(a + 50, Kind::Road).unwrap();
    assert!(l.route_point("metrort", a + 50, &t).is_err());
    l.route_point("metrort", a, &t).unwrap();
    assert!(l.route_point("metrort", a + 2 + t.n, &t).is_err());
    for i in 1..10 {
        l.route_point("metrort", a + 4 * i, &t).unwrap();
    }
    assert!(l.route_point("metrort", a + 40, &t).is_err());
    assert!(l.route_point("metrort", a, &t).is_err());
    l.route_point("metrort", a + 36, &t).unwrap();
    assert_eq!(l.network.lines[0].stops.len(), 9);
    assert!(l.routes().is_empty());
}

#[test]
fn e03_grade_quotes_commission_and_adjustments_survive_reload() {
    let mut t = Town::new();
    t.cash = 20_000;
    let before = t.cash;
    let a = 10 * t.n + 6;
    let mut l = Life::default();
    for i in [a, a + 8] {
        l.route_point("metrort", i, &t).unwrap();
    }
    let auto = l.network.lines[0].costs;
    operate(&mut l.network.lines[0], 8, &mut t);
    l.refresh(&t, &t.stats());
    let underground = l.network.lines[0].costs;
    operate(&mut l.network.lines[0], 8, &mut t);
    l.refresh(&t, &t.stats());
    let elevated = l.network.lines[0].costs;
    assert!(underground > elevated && (elevated..=underground).contains(&auto));
    assert_eq!(t.cash, before);
    operate(&mut l.network.lines[0], 9, &mut t);
    assert_eq!(t.cash, before - elevated);
    l.refresh(&t, &t.stats());
    assert!(l.network.lines[0].worst.is_some());
    for op in [4, 3, 2, 7] {
        operate(&mut l.network.lines[0], op, &mut t);
    }
    assert_eq!(t.cash, before - elevated - Mode::Metro.price() - 350);
    let saved = restore(&l, &t);
    assert_eq!(saved.routes(), l.routes());
    let line = &saved.network.lines[0];
    assert_eq!(
        (line.fleet, line.fare, line.policy, line.grade),
        (3, 2, 2, 2)
    );
}
