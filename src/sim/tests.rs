use super::*;

fn starter() -> Town {
    let mut t = Town::blank();
    for x in 7..=13 {
        t.place(10 * N + x, Road).unwrap();
    }
    t.place(9 * N + 7, Power).unwrap();
    t.place(11 * N + 7, Tower).unwrap();
    t.place(9 * N + 12, Home).unwrap();
    t.place(9 * N + 13, Shop).unwrap();
    t
}

#[test]
fn first_shop_needs_residents_but_no_previous_shop() {
    let mut t = starter();
    assert_eq!(t.stats().shops, 0);
    for _ in 0..9 {
        t.tick();
    }
    let s = t.stats();
    assert!(s.pop > 0 && s.jobs > 0);
    assert_eq!(s.shops, 1);
    assert_eq!(s.power, POWER - 3);
    assert_eq!(s.water, WATER - 2);
}

#[test]
fn split_roads_cut_service_and_reconnecting_restores_it() {
    let mut t = starter();
    for _ in 0..9 {
        t.tick();
    }
    let pop = t.stats().pop;
    t.place(CENTER, Clear).unwrap();
    assert_eq!(t.stats().pop, 0);
    assert!(!t.stats().served[9 * N + 12]);
    t.place(CENTER, Road).unwrap();
    assert_eq!(t.stats().pop, pop);
    assert!(pop > 0);
}

#[test]
fn either_utility_missing_stops_growth() {
    for i in [9 * N + 7, 11 * N + 7] {
        let mut t = starter();
        t.place(i, Clear).unwrap();
        for _ in 0..9 {
            t.tick();
        }
        assert_eq!(t.stats().pop, 0);
        assert_eq!(t.cells[9 * N + 12].level, 0);
    }
}

#[test]
fn capacity_is_limited_and_independent_of_building_level() {
    let mut t = Town::blank();
    for x in 6..=18 {
        t.place(10 * N + x, Road).unwrap();
        t.place(9 * N + x, Factory).unwrap();
    }
    t.place(11 * N + 6, Power).unwrap();
    t.place(11 * N + 7, Tower).unwrap();
    let count = |t: &Town| {
        t.stats().served[9 * N + 6..=9 * N + 18]
            .iter()
            .filter(|&&yes| yes)
            .count()
    };
    assert_eq!(count(&t), 8);
    t.place(11 * N + 8, Power).unwrap();
    assert_eq!(count(&t), 10);
    t.place(11 * N + 9, Tower).unwrap();
    for _ in 0..8 {
        t.tick();
    }
    assert_eq!(count(&t), 13);
}

#[test]
fn invalid_placements_are_atomic() {
    let mut t = Town::new();
    let before = t.cells.clone();
    let cash = t.cash;
    assert!(t.place(CENTER, Shop).is_err());
    assert!(t.place(2, Road).is_err());
    assert!(t.place(AREA, Clear).is_err());
    assert_eq!(cash, t.cash);
    t.cash = t.cost_at(6 * N + 6, Road) - 1;
    assert!(t.place(6 * N + 6, Road).is_err());
    assert_eq!(t.cash, t.cost_at(6 * N + 6, Road) - 1);
    assert_eq!(t.cells, before);
}

#[test]
fn mayor_can_start_a_town_and_balance_the_books() {
    let mut t = Town::blank();
    for _ in 0..30 {
        t.mayor();
        t.tick();
    }
    let s = t.stats();
    assert!(s.pop > 0 && s.shops > 0 && s.income > 0 && t.cash > 0);
    assert!(t.validate());
}

#[test]
fn save_round_trip_and_reject_bad_cells() {
    let mut t = Town::new();
    assert!(t.validate());
    assert!(t.stats().income > 0);
    let json = serde_json::to_string(&t).unwrap();
    let mut loaded: Town = serde_json::from_str(&json).unwrap();
    assert!(loaded.validate());
    for _ in 0..5 {
        t.tick();
        loaded.tick();
    }
    assert_eq!(t.cells, loaded.cells);
    assert_eq!((t.day, t.cash), (loaded.day, loaded.cash));
    loaded.cells[0].level = 4;
    assert!(!loaded.validate());
    loaded.cells[0] = Cell {
        kind: Clear,
        level: 0,
    };
    assert!(!loaded.validate());
    loaded.cells.pop();
    assert!(!loaded.validate());
}

#[test]
fn starter_has_a_profitable_route_to_the_goal_without_the_mayor() {
    let mut t = Town::new();
    for (x, k) in [(6, Home), (8, Home), (11, Home), (12, Shop), (14, Shop)] {
        t.place(11 * N + x, k).unwrap();
    }
    assert_eq!(t.cash, 1420);
    for _ in 0..9 {
        t.tick();
    }
    let s = t.stats();
    assert!(s.pop >= 100 && s.shops >= 4 && s.income > 0);
    assert_eq!((s.power, s.water), (1, 3));
}

const SIDE: usize = 32;
fn site(x: usize, y: usize) -> usize {
    y * SIDE + x
}
fn tool(id: &str) -> Kind {
    Project(catalog::find(id).unwrap())
}
fn flat() -> Town {
    Town {
        n: SIDE,
        cells: vec![Cell::flat(Grass); SIDE * SIDE],
        cash: 25_000,
        disasters: false,
        ..Town::default()
    }
}
fn paved() -> Town {
    let mut t = flat();
    for x in 5..=21 {
        t.place(site(x, 10), Road).unwrap();
        t.place(site(x, 10), tool("wpipe")).unwrap();
    }
    t.place(site(5, 9), Power).unwrap();
    t.place(site(5, 11), Tower).unwrap();
    t
}

#[test]
fn old_three_field_save_and_invalid_project_id() {
    let t = Town::new();
    let old = serde_json::json!({"cells":t.cells,"cash":t.cash,"day":t.day});
    let mut v: Town = serde_json::from_value(old).unwrap();
    assert!(v.validate());
    assert_eq!(v.stats().pop, t.stats().pop);
    assert_eq!((v.n, v.tax, v.difficulty), (20, 100, 1));
    v.cells[0] = Cell::flat(Project(u16::MAX));
    assert!(!v.validate());
    assert!(t.can_place(0, Project(u16::MAX)).is_err());
}
#[test]
fn generated_maps_difficulty_and_free_sandbox() {
    for (d, cash) in [5000, 3000, 1500, 3000].into_iter().enumerate() {
        let mut t = Town::generate(72, 777, d as u8);
        assert_eq!((t.n, t.cash), (72, cash));
        assert!(t.validate());
        let i = t.cells.iter().position(|c| c.kind.open()).unwrap();
        t.place(i, Road).unwrap();
        assert_eq!(t.cash, if d == 3 { cash } else { cash - 15 });
    }
}
#[test]
fn terraforming_and_toll_for_bridge_then_upgrade() {
    let mut t = flat();
    let i = site(6, 7);
    t.place(i, Raise).unwrap();
    assert_eq!(t.cells[i].kind, Hill);
    t.place(i, Raise).unwrap();
    t.place(i, Dig).unwrap();
    assert_eq!(t.cost_at(i, Road), 75);
    t.place(i, Road).unwrap();
    assert_eq!(t.cost_at(i, tool("coll")), 13);
    t.place(i, tool("coll")).unwrap();
    assert!(t.place(i, Road).is_err());
    t.place(i, Clear).unwrap();
    assert_eq!(t.cells[i].kind, Water);
    t.place(i, Land).unwrap();
    assert_eq!(t.cells[i].kind, Grass);
}
#[test]
fn rectangular_lots_are_atomic_and_teardown_restores_the_site() {
    let mut t = flat();
    let i = site(12, 12);
    let j = site(13, 13);
    t.place(j, Road).unwrap();
    let cash = t.cash;
    assert!(t.place(i, tool("farm")).is_err());
    assert!(t.place(site(SIDE - 1, 1), tool("farm")).is_err());
    assert!(t.place(i, tool("port")).is_err());
    assert_eq!(t.cash, cash);
    t.place(j, Clear).unwrap();
    t.place(i, tool("farm")).unwrap();
    assert_eq!(t.anchor(j), i);
    assert_eq!(t.occupied().count(), 1);
    let mut saved: Town = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert!(saved.validate());
    saved.cells[j].level = 0;
    assert!(!saved.validate());
    t.place(j, Clear).unwrap();
    assert_eq!(t.occupied().count(), 0);
    assert!(t.cells.iter().all(|c| c.kind == Grass));
}
#[test]
fn power_and_water_are_separate_and_sector_has_two_tile_reach() {
    let mut t = paved();
    let i = site(15, 8);
    t.place(i, Home).unwrap();
    t.cells[i].level = 1;
    assert_eq!(
        (t.stats().pop, t.stats().power, t.stats().water),
        (8, 64, 79)
    );
    t.place(site(10, 10), Clear).unwrap();
    assert!(t.cells[site(10, 10)].kind.is_road());
    assert!(!t.stats().served[i]);
    // L76387, L92863: basic housing needs electricity, not a water connection, for occupancy.
    assert_eq!(t.stats().pop, 8);
    t.place(site(10, 10), Clear).unwrap();
    assert_eq!(t.stats().pop, 0);
}
#[test]
fn highways_do_not_create_local_frontage() {
    let mut t = flat();
    for x in 5..=12 {
        t.place(site(x, 10), tool("hwy")).unwrap();
    }
    t.place(site(5, 9), Power).unwrap();
    t.place(site(9, 9), Home).unwrap();
    for _ in 0..100 {
        t.tick();
    }
    assert_eq!(t.cells[site(9, 9)].level, 0);
}
#[test]
fn services_cover_residents_and_unlock_vertical_growth() {
    let mut t = paved();
    let i = site(9, 9);
    t.place(i, Home).unwrap();
    t.cells[i].level = 1;
    t.place(site(8, 11), Office).unwrap();
    t.cells[site(8, 11)].level = 1;
    for _ in 0..45 {
        t.tick();
    }
    assert_eq!(t.cells[i].level, 1);
    for (x, k) in [
        (6, "police"),
        (7, "school"),
        (8, "clinic"),
        (10, "fire"),
        (11, "dump"),
    ] {
        t.place(site(x, 9), tool(k)).unwrap();
    }
    let s = t.stats();
    assert_eq!((s.health, s.safety, s.education), (100, 100, 100));
    assert!(s.jobs > 0);
    t.place(site(9, 11), Factory).unwrap();
    t.cells[site(9, 11)].level = 3;
    // L92834–36, L93282: pollution from a plant and factory blocks
    // residential upgrades even when every service reaches this house.
    let polluted = t.stats();
    assert!(polluted.happy <= 45);
    for _ in 0..30 {
        t.tick();
    }
    assert_eq!(t.cells[i].level, 1);
    // Keep the same industrial capacity, but outside the residential radius.
    t.place(site(9, 11), Clear).unwrap();
    t.place(site(17, 11), Factory).unwrap();
    t.cells[site(17, 11)].level = 3;
    t.place(site(10, 11), Park).unwrap();
    // With T110 a dump affects homes up to five tiles away, and a
    // power plant reaches six. Move both sources out of the clean block.
    t.place(site(5, 9), Clear).unwrap();
    t.place(site(11, 9), Clear).unwrap();
    t.place(site(21, 9), Power).unwrap();
    t.place(site(20, 9), tool("dump")).unwrap();
    let clean = t.stats();
    assert_eq!(clean.fumes.get(&i).copied().unwrap_or(0), 0);
    assert!(clean.happy > 45 && clean.happy > polluted.happy);
    assert_eq!(
        (clean.health, clean.safety, clean.education),
        (100, 100, 100)
    );
    for _ in 0..250 {
        t.tick();
    }
    assert!(t.cells[i].level >= 2);
    assert_eq!(t.waste, 0);
    assert!(t.high_rank > 1);
}

#[test]
fn empty_shops_grow_under_the_daily_build_limit() {
    let mut t = paved();
    for x in 7..=19 {
        t.place(site(x, 9), Home).unwrap();
        t.place(site(x, 11), Shop).unwrap();
    }
    let mut previous = 0;
    for _ in 0..45 {
        t.tick();
        let count = t.cells.iter().filter(|c| c.level > 0).count();
        assert!(count <= previous + 3);
        previous = count;
    }
    let s = t.stats();
    assert!(s.pop > 0 && s.shops > 0);
    assert!(t.achievements.iter().any(|v| v == "開張大吉"));
}
#[test]
fn borrowing_payments_and_tax_adjustment() {
    let mut t = flat();
    assert!(t.borrow());
    assert_eq!((t.cash, t.debt), (27000, 2400));
    assert!(!t.borrow());
    t.tick();
    assert_eq!((t.cash, t.debt), (26880, 2280));
    assert!(t.repay());
    assert_eq!((t.cash, t.debt), (24600, 0));
    t.place(site(5, 6), tool("bank")).unwrap();
    assert!(t.borrow());
    assert_eq!(t.debt, 6000);
    for _ in 0..40 {
        t.tick();
    }
    assert_eq!(t.debt, 0);
    let mut city = paved();
    city.place(site(8, 9), Home).unwrap();
    city.cells[site(8, 9)].level = 3;
    let before = city.stats();
    city.tax = 150;
    assert!(city.stats().income > before.income);
    // T481 changes purchasing power. T488 affects housing costs on
    // later days. The old immediate fixed happiness deduction had no basis.
    assert!(city.stats().market.purchasing < before.market.purchasing);
    assert_eq!(city.stats().happy, before.happy);
}
#[test]
fn seasonal_output_food_and_visitor_income_respond_to_buildings() {
    let mut t = paved();
    t.sandbox = true;
    t.place(site(6, 8), tool("farm")).unwrap();
    t.place(site(10, 8), tool("theater")).unwrap();
    t.place(site(14, 8), tool("hotel")).unwrap();
    let spring = t.stats();
    assert!(spring.tourists > 0);
    t.tick();
    assert!(t.food > 0);
    t.day = 101;
    assert!(t.stats().tourists > spring.tourists);
    t.day = 301;
    assert_eq!(t.stats().power, spring.power);
    assert!(t.stats().tourists < spring.tourists);
}
#[test]
fn repairs_and_fiscal_state_survive_save_reload() {
    let mut t = paved();
    t.place(site(9, 9), Home).unwrap();
    t.cells[site(9, 9)].level = 1;
    t.incidents.insert(site(9, 9), 2);
    t.borrow();
    let mut copy: Town = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert!(copy.validate());
    assert_eq!(copy.stats().pop, 0);
    for _ in 0..3 {
        copy.tick();
        t.tick();
    }
    assert_eq!(copy.stats().pop, 8);
    assert_eq!(copy.stats().pop, t.stats().pop);
    assert_eq!(copy.debt, t.debt);
    assert_eq!(copy.events, t.events);
}

#[test]
fn household_taxes_and_fiscal_imports_cannot_create_invalid_payment_states() {
    let mut t = flat();
    t.restore_loan(20, 120);
    assert_eq!(t.debt, 2400);
    t.restore_loan(i32::MAX, 150);
    assert_eq!(t.debt, 6000);
    t.restore_loan(-10, i32::MIN);
    assert!(t.validate());
    assert_eq!(t.debt, 0);
    t.installment = i32::MIN;
    assert!(!t.validate());
}

#[test]
fn power_reaches_ninety_hops_and_relays_require_a_source() {
    let n = 108;
    let mut t = Town {
        n,
        cells: vec![Cell::flat(Grass); n * n],
        cash: 25000,
        ..Town::default()
    };
    for x in 1..=104 {
        t.place(4 * n + x, Road).unwrap();
    }
    let home = 5 * n + 102;
    t.place(home, Home).unwrap();
    t.cells[home].level = 1;
    t.place(5 * n + 81, tool("substation")).unwrap();
    assert_eq!(t.stats().pop, 0);
    t.place(3 * n + 1, Power).unwrap();
    // L76387, L92863: basic housing needs electricity, not a water connection, for occupancy.
    assert_eq!(t.stats().pop, 8);
    t.place(5 * n + 81, Clear).unwrap();
    assert_eq!(t.stats().pop, 0);
}
#[test]
fn raw_water_needs_a_treatment_plant_in_the_same_district() {
    let mut t = paved();
    t.sandbox = true;
    t.place(site(5, 11), Clear).unwrap();
    let i = site(12, 9);
    t.place(i, Home).unwrap();
    t.cells[i].level = 1;
    t.place(site(6, 11), tool("groundwater")).unwrap();
    assert!(!t.stats().served[i]);
    t.place(site(8, 11), tool("waterTreatment")).unwrap();
    assert_eq!(t.stats().water, 119);
    assert!(t.stats().served[i]);
}
#[test]
fn high_rank_does_not_fall_on_population_loss() {
    let mut t = paved();
    let i = site(5, 12);
    assert!(t.can_place(i, tool("theater")).is_err());
    t.restore_rank(8);
    t.tick();
    assert_eq!(t.stats().rank, 8);
    assert!(t.can_place(i, tool("theater")).is_ok());
}
#[test]
fn giant_blank_map_has_only_new_construction_in_its_index() {
    let mut t = Town {
        n: 1000,
        cells: vec![Cell::flat(Grass); 1000 * 1000],
        cash: 10_000,
        ..Town::default()
    };
    t.place(999_999, Road).unwrap();
    t.place(999_998, Home).unwrap();
    assert_eq!(t.occupied().collect::<Vec<_>>(), [999_998, 999_999]);
    t.tick();
    assert_eq!(t.stats().pop, 0);
    assert!(t.validate());
}

#[test]
fn plots_merge_at_their_anchor_and_demolish_as_one() {
    for size in [2, 3] {
        let mut t = paved();
        // A 20-road feeder keeps the merged tower powered without a
        // decimal tie in the published peak dispatch (see grid::T471).
        for x in 22..=24 {
            t.place(site(x, 10), Road).unwrap();
        }
        let root = site(9, 8);
        // A third row of empty plots can be incorporated into a large block.
        for i in footprint(root, SIDE, 2) {
            t.place(i, Home).unwrap();
            t.cells[i].level = 2;
        }
        let target = if size == 3 {
            t.place(site(11, 8), Home).unwrap();
            t.cells[site(11, 8)].level = 2;
            site(9, 7)
        } else {
            root
        };
        let mut s = t.stats();
        s.demand[0] = 95;
        s.happy = 88;
        for day in 1..=500 {
            t.day = day;
            t.redevelop(&s);
            if !t.towers.is_empty() {
                break;
            }
        }
        assert_eq!(t.towers.get(&target), Some(&size));
        assert_eq!(t.stats().pop, if size == 2 { 248 } else { 656 });
        let last = target + (SIDE + 1) * (size - 1);
        assert_eq!(t.anchor(last), target);
        let mut loaded: Town = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert!(loaded.validate());
        loaded.place(last, Clear).unwrap();
        assert!(loaded.towers.is_empty());
        assert!(footprint(target, SIDE, size).all(|i| loaded.cells[i].kind == Grass));
        assert!(loaded.validate());
    }
}

#[test]
fn tower_merge_respects_roads_and_the_large_city_sewer_gate() {
    let mut t = paved();
    for x in 22..=25 {
        t.place(site(x, 10), Road).unwrap();
    }
    let root = site(8, 8);
    for i in footprint(root, SIDE, 2) {
        t.place(i, Shop).unwrap();
        t.cells[i].level = 2;
    }
    assert!(!t.restore_tower(root, Shop, 3));
    let mut s = t.stats();
    s.happy = 85;
    s.demand[1] = 100;
    s.pop = 500;
    for day in 1..=250 {
        t.day = day;
        t.redevelop(&s);
    }
    assert!(t.towers.is_empty());
    assert!(t.restore_tower(root, Shop, 2));
    assert_eq!(t.stats().jobs, 175);
    assert!(!t.restore_tower(root + 1, Shop, 2));
}

#[test]
fn sandbox_hazards_hit_eligible_targets_and_recover() {
    let mut t = paved();
    assert!(!t.trigger(0));
    t.sandbox = true;
    assert!(!t.trigger(DISASTERS.len()));
    for hazard in [0, 1, 3, 4, 5, 6, 7, 8, 9] {
        assert!(!t.trigger(hazard));
    }
    t.disasters = true;
    for hazard in [1, 2, 5, 6, 7, 9] {
        assert!(!t.trigger(hazard));
    }
    t.place(site(8, 8), Dig).unwrap();
    assert!(t.trigger(1));
    assert_eq!(t.recovery.flood.len(), 8);
    assert!(t.trigger(0));
    assert_eq!(t.hazard_days[0], 20);
    assert_eq!(t.recovery.repairs.len(), 2);
    assert!(t.trigger(3));
    assert!((18..=35).contains(&t.hazard_days[3]));
    assert!(t.trigger(8));
    assert!((4..=7).contains(&t.hazard_days[8]));
    t.day = 101;
    assert!(t.trigger(7));
    assert_eq!(t.hazard_days[7], 100);
    assert!(t.validate());
}

fn save_recovery(t: &Town) -> Town {
    let city: Town = serde_json::from_slice(&serde_json::to_vec(t).unwrap()).unwrap();
    assert!(city.validate());
    city
}

#[test]
fn d11_fire_dispatch_uses_real_roads_and_insurance_only_pays_once() {
    let mut city = paved();
    let home = site(15, 9);
    city.sandbox = true;
    city.place(home, Home).unwrap();
    city.cells[home].level = 1;
    city.place(site(11, 9), tool("fire")).unwrap();
    assert!(city.trigger(2));
    let mut isolated = save_recovery(&city);
    // Keep staffing identical on both networks. A four-link trip requires
    // 4 / 2.6 game seconds, more than the 0.9 seconds available on day one.
    let mut staff = city.stats();
    staff.jobs = 24; // T495 public payroll for the three-school road fixture.
    staff.market.public_staff_fill = Some(1.);
    staff.powered.insert(site(11, 9));
    city.dispatch_with(&staff);
    assert!(city.recovery.fires.contains_key(&home));
    assert_eq!(city.rescue_vehicles().next().unwrap().1, site(13, 10));
    city.dispatch_with(&staff);
    assert!(city.recovery.fires.is_empty());
    assert!(city.cells[home].level > 0);
    // The first demolition removes the pipe, the second severs the road.
    isolated.place(site(13, 10), Clear).unwrap();
    isolated.place(site(13, 10), Clear).unwrap();
    isolated.dispatch_with(&staff);
    isolated.dispatch_with(&staff);
    assert!(isolated.recovery.fires.contains_key(&home));
    assert_eq!(isolated.rescue_vehicles().count(), 0);
    let mut covered = isolated.clone();
    covered.policy.insurance = true;
    for _ in 0..6 {
        isolated.tick();
        covered.tick();
    }
    assert_eq!(covered.cash, isolated.cash + 35);
    assert_eq!(covered.recovery.claims, 1);
    assert_eq!(covered.availability(home), 0.0);
    let mut copy = save_recovery(&covered);
    assert_eq!(copy.can_place(home, Shop), Err("焦土需先清理"));
    copy.place(home, Clear).unwrap();
    copy.place(home, Shop).unwrap();
    assert!(copy.validate() && !copy.incidents.contains_key(&home));
}

#[test]
fn d11_meteor_impacts_a_square_and_cleanup_requires_full_budget() {
    let mut t = flat();
    t.sandbox = true;
    t.disasters = true;
    let target = loop {
        let i = super::daily::roll(t.seed, t.day, 854) as usize % t.cells.len();
        if (2..SIDE - 2).contains(&(i % SIDE)) && (2..SIDE - 2).contains(&(i / SIDE)) {
            break i;
        }
        t.seed += 1;
    };
    let corner = target + 2 * SIDE + 2;
    for i in [target, corner] {
        t.place(i, Shop).unwrap();
        t.cells[i].level = 1;
    }
    t.place(target - 1, Tree).unwrap();
    assert!(t.trigger(4));
    assert!(t.recovery.ruins.contains(&corner));
    assert_eq!(t.cells[target - 1].kind, Grass);
    let mut copy = save_recovery(&t);
    copy.sandbox = false;
    assert_eq!(copy.can_place(target, Home), Err("隕石坑需先剷除"));
    copy.cash = 119;
    assert!(copy.place(target, Clear).is_err());
    copy.cash = 120;
    copy.place(target, Clear).unwrap();
    assert_eq!(copy.cash, 0);
    assert!(!copy.clear_crater(target));
    copy.cash = 200;
    copy.place(target, Home).unwrap();
    assert!(copy.validate());
}

#[test]
fn inspect_damaged_plant_both_layouts_and_undo_approval() {
    use crate::game::{Action, Game, Page};
    for narrow in [false, true] {
        let mut g = Game::default();
        g.active = true;
        g.narrow = narrow;
        g.state.town = paved();
        let i = site(5, 9);
        assert!(g.state.town.damage(i, 2));
        for _ in 0..4 {
            g.state.town.day += 1;
            g.state.town.repair_step();
        }
        g.refresh();
        g.page = Page::Inspect;
        g.selected = Some(i);
        let b = crate::hud::widgets(&g);
        for n in 0..4 {
            let q = b
                .iter()
                .find(|q| q.action == Action::RestoreSite(n))
                .unwrap();
            assert!(
                q.x >= 0
                    && q.y >= 0
                    && q.x + q.w <= if narrow { 390 } else { 1280 }
                    && q.y + q.h <= if narrow { 844 } else { 800 }
            );
        }
        crate::click(&mut g, Action::RestoreSite(0));
        assert!(g.message.contains("已執行"), "{}", g.message);
        g.page = Page::City;
        g.apply(Action::Undo);
        assert!(g.state.town.repair_status(i).unwrap().contains("待批准"));
    }
}

#[test]
fn d11_repairs_need_approval_parts_and_access_and_never_rebill_on_load() {
    let mut t = paved();
    let plant = site(5, 9);
    assert!(t.damage(plant, 2));
    assert_eq!(t.availability(plant), 0.52);
    let initial = t.cash;
    for _ in 0..4 {
        t.day += 1;
        t.repair_step();
    }
    assert_eq!(t.cash, initial);
    assert!(t.repair_status(plant).unwrap().contains("待批准"));
    assert!(t.repair(plant));
    t.day += 1;
    t.repair_step();
    assert!(t.repair_status(plant).unwrap().contains("缺材料"));
    assert!(!t.import_parts(plant));
    t.market.trade_capacity = 3;
    assert!(t.import_parts(plant));
    assert_eq!(
        (t.market.supplies, t.steel, t.fuel, t.cash),
        (8.0, 6, 2, initial - 220)
    );
    t.place(site(5, 10), Clear).unwrap();
    t.place(site(5, 10), Clear).unwrap();
    t.day += 1;
    t.repair_step();
    assert!(t.repair_status(plant).unwrap().contains("道路中斷"));
    t.place(site(5, 10), Road).unwrap();
    let cash = t.cash;
    t.day += 1;
    t.repair_step();
    assert_eq!(
        (t.market.supplies, t.steel, t.fuel, t.cash),
        (0.0, 0, 0, cash - 210)
    );
    let mut loaded = save_recovery(&t);
    let mut saw_testing = false;
    for _ in 0..20 {
        loaded.day += 1;
        loaded.repair_step();
        saw_testing |= loaded.availability(plant) == 0.92;
    }
    assert!(saw_testing);
    assert_eq!(loaded.availability(plant), 1.0);
    assert!(!loaded.damaged(plant));
    assert_eq!(loaded.cash, cash - 210);
    assert!(loaded.validate());
}

#[test]
fn d11_flood_requires_wet_footprints_and_levees_protect_their_own_tile() {
    let mut t = paved();
    let plant = site(5, 9);
    t.place(site(4, 8), Dig).unwrap();
    t.sandbox = true;
    t.disasters = true;
    let mut dry = t.clone();
    dry.place(site(4, 8), Land).unwrap();
    assert!(!dry.trigger(1));
    assert!(t.trigger(1));
    assert!(t.damaged(plant));
    assert_eq!(t.availability(plant), 0.12);
    assert!(!t.damaged(site(5, 11)));
    let mut protected = flat();
    protected.place(site(10, 10), Dig).unwrap();
    protected.sandbox = true;
    protected.disasters = true;
    let bank = site(9, 10);
    protected.place(bank, tool("levee")).unwrap();
    assert!(protected.trigger(1));
    assert!(!protected.recovery.flood.contains(&bank));
    assert_eq!(protected.recovery.flood.len(), 7);
}

#[test]
fn d11_tornado_moves_one_square_per_day_and_stops_at_map_edge() {
    let mut t = flat();
    t.recovery.tornado = Some((site(SIDE - 3, 6), 1, 0));
    t.hazard_days[3] = 18;
    let first = site(SIDE - 2, 6);
    t.place(first, Home).unwrap();
    t.cells[first].level = 1;
    t.place(first + 1, Tree).unwrap();
    let mut copy = save_recovery(&t);
    copy.tick();
    assert!(copy.recovery.ruins.contains(&first));
    assert_eq!(copy.cells[first + 1].kind, Tree);
    copy.tick();
    assert_eq!(copy.cells[first + 1].kind, Grass);
    copy.tick();
    assert_eq!(copy.recovery.tornado, None);
    assert_eq!(copy.hazard_days[3], 0);
    assert!(copy.validate());
}

#[test]
fn d11_temporary_supply_has_a_single_charge_and_reopens_roads() {
    let mut t = paved();
    let road = site(9, 10);
    assert!(t.damage(road, 4));
    assert!(t.road_closed(road));
    assert!(!t.temporary(road));
    t.fuel = 3;
    let cash = t.cash;
    assert!(t.temporary(road));
    assert!(t.temporary(road));
    assert!(!t.road_closed(road));
    assert_eq!((t.fuel, t.cash), (0, cash - 160));
    let mut loaded = save_recovery(&t);
    assert_eq!(loaded.availability(road), 0.50);
    loaded.incidents.remove(&road);
    assert!(!loaded.validate());
}

#[test]
fn d11_riot_and_plague_need_hotspots_and_responders_need_frontage() {
    let mut t = paved();
    t.sandbox = true;
    t.disasters = true;
    for x in 7..13 {
        let i = site(x, 9);
        t.place(i, Home).unwrap();
        t.cells[i].level = 1;
    }
    t.policy.happy = -100;
    assert!(!t.trigger(5));
    t.recovery.crime.extend([site(7, 9), site(8, 9)]);
    let mut riot = t.clone();
    assert!(riot.trigger(5));
    assert!(riot.road_closed(site(9, 10)));
    riot.hazard_days[5] = 1;
    riot.disasters = false;
    riot.tick();
    assert!(!riot.road_closed(site(9, 10)));
    assert!(t.trigger(6));
    t.place(site(15, 9), tool("police")).unwrap();
    t.place(site(16, 9), tool("ambulance")).unwrap();
    let mut copy = save_recovery(&t);
    // L95359–60. Individual illness is distinct from a plague outbreak.
    let count = copy.recovery.sick.len();
    assert!(count > 0);
    copy.ailments.insert(site(12, 9));
    for _ in 0..4 {
        copy.dispatch();
    }
    assert!(copy.ailments.is_empty());
    assert_eq!(copy.recovery.sick.len(), count);
    assert_eq!(copy.recovery.crime.len(), 1);
    for _ in 0..4 {
        copy.dispatch();
    }
    assert!(copy.recovery.crime.is_empty());
}

#[test]
fn d11_leak_lasts_six_days_and_cannot_stack() {
    let mut t = paved();
    t.sandbox = true;
    t.disasters = true;
    let i = site(10, 9);
    t.place(i, Factory).unwrap();
    t.cells[i].level = 1;
    t.place(site(11, 9), tool("fire")).unwrap();
    assert!(t.trigger(9));
    assert!(!t.trigger(9));
    assert!(t.recovery.fires.contains_key(&i));
    let mut t = save_recovery(&t);
    t.disasters = false;
    // Isolate the leak timer from T495. An empty town cannot staff the
    // station on its own. Dispatch a funded crew to the adjacent factory.
    let mut crew = t.stats();
    crew.market.public_staff_fill = Some(1.);
    crew.jobs += 24;
    crew.powered.insert(site(11, 9));
    t.dispatch_with(&crew);
    assert!(!t.recovery.fires.contains_key(&i));
    for day in 1..=6 {
        t.tick();
        assert_eq!(t.recovery.leaks.get(&i).copied().unwrap_or(0), 6 - day);
    }
    assert!(!t.recovery.ruins.contains(&i));
}

#[test]
fn policy_factors_change_costs_and_are_rebuilt_after_load() {
    let mut t = paved();
    t.place(site(11, 9), Home).unwrap();
    t.cells[site(11, 9)].level = 3;
    let base = t.stats();
    t.policy.tax_r = 2.;
    t.policy.build = 0.9;
    t.policy.happy = 3;
    assert_eq!(t.cost_at(site(12, 9), Tower), 360);
    assert!(t.stats().income > base.income);
    assert_eq!(t.stats().happy, base.happy + 3);
    let loaded: Town = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert_eq!(loaded.stats().income, base.income);
}

#[test]
fn trade_feeds_a_mill_and_sold_goods_leave_the_inventory() {
    let mut t = paved();
    t.sandbox = true;
    t.place(site(6, 11), tool("steelMill")).unwrap();
    t.place(site(10, 11), tool("tradepost")).unwrap();
    t.goods = 30;
    let mut staffed = t.clone();
    assert_eq!(t.stats().market.imports[3], 3);
    assert_eq!(t.stats().market.exports[1], 0);
    // A stocked reserve frees the same quota for goods exports.
    t.steel = 12;
    assert_eq!(t.stats().market.exports[1], 3);
    t.tick();
    assert_eq!((t.steel, t.goods), (12, 27));
    assert!(t.validate());
    staffed.place(site(13, 9), Home).unwrap();
    staffed.cells[site(13, 9)].level = 3;
    staffed.place(site(15, 8), tool("greenhouse")).unwrap();
    let staffed_day = staffed.stats();
    assert_eq!(staffed_day.pop, 54);
    assert_eq!(
        (staffed_day.market.imports[3], staffed_day.market.exports[1]),
        (3, 0)
    );
    staffed.tick();
    assert_eq!((staffed.steel, staffed.goods), (3, 30));
    assert!(staffed.validate());
}

#[test]
fn d10_relief_requires_all_three_post_settlement_conditions() {
    // Vary one gate at a time, holding the immediately preceding grant at day 20.
    // The opening balance alone must not decide eligibility.
    for (elapsed, cash, fee, grant) in [
        (60, 19, 0, false),
        (61, 20, 0, false),
        (61, 19, 0, true),
        (61, 21, 1, false),
        (61, 21, 2, true),
    ] {
        let mut t = flat();
        t.relief = 20;
        t.day = 20 + elapsed;
        t.cash = cash;
        t.policy.daily_cost = fee;
        assert_eq!(t.stats().income, -fee);
        t.tick();
        assert_eq!(t.cash, cash - fee + if grant { 250 } else { 0 });
        assert_eq!(t.relief, if grant { 20 + elapsed } else { 20 });
        assert_eq!(
            t.events.iter().filter(|v| v.contains("紓困金")).count(),
            usize::from(grant)
        );
    }
    // A profitable day never qualifies, even if cash closes at only $19.
    let mut city = Town::new();
    city.day = 61;
    city.cash = 18;
    city.policy.daily_cost = city.stats().income - 1;
    assert_eq!(city.stats().income, 1);
    city.tick();
    assert_eq!((city.cash, city.relief), (19, 0));
}

#[test]
fn d10_loan_is_charged_before_relief_and_cooldown_survives_load() {
    let mut t = flat();
    t.day = 61;
    t.cash = 139;
    t.restore_loan(1, 120);
    assert_eq!(t.stats().income, -120);
    t.tick();
    assert_eq!((t.cash, t.debt, t.relief), (269, 0, 61));
    let mut loaded: Town = serde_json::from_slice(&serde_json::to_vec(&t).unwrap()).unwrap();
    assert!(loaded.validate());
    loaded.cash = 19;
    // Days 62 through 121 inclusive are still inside the exclusion window.
    for _ in 0..60 {
        loaded.tick();
        assert_eq!((loaded.cash, loaded.relief), (19, 61));
    }
    assert_eq!(loaded.day, 122);
    loaded.tick();
    assert_eq!((loaded.cash, loaded.relief), (269, 122));
    assert_eq!(
        loaded
            .events
            .iter()
            .filter(|v| v.contains("紓困金"))
            .count(),
        2
    );
}

#[test]
fn a06_save_before_each_season_boundary_replays_production_and_demand() {
    let mut base = paved();
    base.sandbox = true;
    // 22 lit streets keep the greenhouse powered across all four seasons.
    for x in 22..=26 {
        base.place(site(x, 10), Road).unwrap();
    }
    // A 20-unit outdoor farm makes every seasonal multiplier observable.
    // The greenhouse adds six in all four seasons, and visitors consume one.
    for (x, y, id) in [
        (6, 5, "bigFarm"),
        (11, 8, "theater"),
        (14, 8, "hotel"),
        (17, 8, "greenhouse"),
    ] {
        base.place(site(x, y), tool(id)).unwrap();
    }
    // Before and after values use spring, summer, autumn and winter order.
    let power = [51; 4];
    let visitors = [12, 15, 14, 10];
    let net_food = [25, 28, 33, 13];
    for (from, last_day) in [100, 200, 300, 360].into_iter().enumerate() {
        let to = (from + 1) % 4;
        let mut city = base.clone();
        city.day = last_day;
        let before = city.stats();
        assert_eq!(city.season(), from);
        assert_eq!(
            (before.power, before.tourists),
            (power[from], visitors[from])
        );
        let encoded = serde_json::to_vec(&city).unwrap();
        let mut loaded: Town = serde_json::from_slice(&encoded).unwrap();
        assert!(loaded.validate());
        for expected_food in [net_food[from], net_food[to]] {
            let cash = loaded.cash;
            let net = loaded.stats().income;
            loaded.tick();
            city.tick();
            assert_eq!(loaded.season(), to);
            assert_eq!(loaded.cash, cash + net);
            assert_eq!(loaded.food, expected_food);
            let after = loaded.stats();
            assert_eq!((after.power, after.tourists), (power[to], visitors[to]));
            assert_eq!(
                serde_json::to_vec(&loaded).unwrap(),
                serde_json::to_vec(&city).unwrap()
            );
        }
        let winters = loaded.events.iter().filter(|e| e.contains("入冬")).count();
        let springs = loaded.events.iter().filter(|e| e.contains("春")).count();
        assert_eq!(
            (winters, springs),
            (usize::from(last_day == 300), usize::from(last_day == 360))
        );
    }
}

#[test]
fn a06_saved_summer_drought_stops_at_autumn_with_days_remaining() {
    let mut t = paved();
    t.day = 199;
    t.disasters = true;
    t.sandbox = true;
    assert!(t.trigger(7));
    t.tick();
    assert_eq!(
        (
            t.day,
            t.season(),
            t.hazard_days[7],
            t.weather,
            t.stats().water
        ),
        (200, 1, 1, 4, 60)
    );
    let mut copy: Town = serde_json::from_slice(&serde_json::to_vec(&t).unwrap()).unwrap();
    copy.hazard_days[7] = 13; // Also accept old saves with a fixed countdown.
    copy.tick();
    assert_eq!(
        (
            copy.day,
            copy.season(),
            copy.hazard_days[7],
            copy.stats().water
        ),
        (201, 2, 0, 80)
    );
    assert_ne!(copy.weather, 4);
}

#[test]
fn water_below_a_bridge_still_is_water_and_large_works_measure_from_their_corner() {
    let n = 40;
    let mut t = Town {
        n,
        cells: vec![Cell::flat(Grass); n * n],
        cash: 900_000,
        ..Town::default()
    };
    let lot = |id: &str| Project(catalog::find(id).unwrap());
    let i = 20 * n + 20;
    let fits = |t: &Town, i: usize, id: &str| t.check_site(i, lot(id), false).is_ok();
    // A treatment plant between two bridges.
    for j in [i - n, i - n + 1] {
        t.cells[j] = Cell::flat(Water);
    }
    assert!(fits(&t, i, "sewage"));
    t.place(i - n, Road).unwrap();
    t.place(i - n + 1, Road).unwrap();
    assert!(t.cells[i - n].kind == Road && fits(&t, i, "sewage"));
    // L88709–18: two cells from the first cell of the lot, whatever its size.
    let mut t = Town {
        cells: vec![Cell::flat(Grass); n * n],
        ..t
    };
    t.ground.clear();
    t.sites.clear();
    let size = lot("shipyard").size();
    assert!(size > 1);
    for y in 0..2 {
        t.cells[(20 + y) * n + 20 + size + 1] = Cell::flat(Water);
    }
    assert!(!fits(&t, i, "shipyard"));
    for y in 0..2 {
        t.cells[(20 + y) * n + 18] = Cell::flat(Water);
    }
    assert!(fits(&t, i, "shipyard"));
    // L88553: the four sides of a terminal, not its corners.
    let i = 5 * n + 5;
    let size = lot("bulkTerminal").size();
    let corners = [i - n - 1, i - n + size, i + size * n - 1];
    for j in corners.into_iter().chain([i + size * n + size]) {
        t.cells[j] = Cell::flat(Water);
    }
    assert!(!fits(&t, i, "bulkTerminal"));
    for x in 0..4 {
        t.cells[i - n + x % size] = Cell::flat(Water);
    }
    assert_eq!(fits(&t, i, "bulkTerminal"), size >= 4);
}
