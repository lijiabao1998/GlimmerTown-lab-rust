use super::*;
use contracts::Commission;
use programs::{PROGRAMS, SECTIONS};

#[test]
fn research_costs_once_after_progress_and_excludes_the_other_branch() {
    let mut t = Town::blank();
    let mut c = Council::default();
    let s = t.stats();
    let cash = t.cash;
    assert!(c.start(1, &mut t).is_err());
    c.click(200, 220, &mut t, &s);
    c.tick(&mut t, &s);
    c.tick(&mut t, &s);
    assert_eq!(c.points(0), 1);
    c.start(9, &mut t).unwrap();
    c.start(0, &mut t).unwrap();
    assert_eq!(t.cash, cash - 800);
    t.sandbox = true;
    c.progress[0][..3].copy_from_slice(&POINTS[..3]);
    c.active = None;
    c.start(3, &mut t).unwrap();
    assert!(c.start(4, &mut t).is_err());
    c.progress[0][3] = POINTS[3];
    c.active = None;
    assert!(c.start(4, &mut t).is_err());
    c.start(5, &mut t).unwrap();
    assert!(c.valid());
    c.progress[0][4] = 1;
    assert!(!c.valid());
}

#[test]
fn cross_branch_and_final_research_requirements() {
    let mut c = Council::default();
    c.progress[3][..4].copy_from_slice(&POINTS[..4]);
    assert!(c.prerequisite(32).is_err());
    c.progress[2][..7].copy_from_slice(&POINTS[..7]);
    c.progress[2][4] = 0;
    assert!(c.prerequisite(32).is_ok());
    c.progress[3][5..8].copy_from_slice(&POINTS[5..8]);
    assert!(c.prerequisite(35).is_err());
    for route in &mut c.progress {
        *route = POINTS;
        route[4] = 0;
    }
    c.progress[3][8] = 0;
    assert!(c.prerequisite(35).is_ok());
    assert_eq!(c.learned(), 31);
    assert!(c.valid());
}

#[test]
fn policies_carry_costs_apply_after_work_and_can_be_reversed() {
    let mut t = Town::blank();
    let s = t.stats();
    let mut c = Council::default();
    c.click(300, 112, &mut t, &s);
    c.click(1145, 233, &mut t, &s);
    c.commission_plan(9, 0, &mut t, &s);
    assert_eq!(t.policy.tax_r, 1.0);
    for _ in 0..35 {
        t.day += 1;
        c.tick(&mut t, &s);
    }
    assert_eq!(t.policy.tax_r, 1.1);
    assert!(t.policy.fire < 0.61);
    assert_eq!(t.policy.daily_cost, 6);
    assert!(c.plans[&0].reviews > 0);
    let data = serde_json::to_vec(&c).unwrap();
    let mut loaded: Council = serde_json::from_slice(&data).unwrap();
    assert!(loaded.valid());
    loaded.decide(9, 2, t.day);
    loaded.sync(&mut t);
    assert_eq!(t.policy.fire, 1.0);
    assert_eq!(t.policy.daily_cost, 0);
}

#[test]
fn offers_replay_and_stock_is_checked_only_at_deadline() {
    let mut t = Town::blank();
    let mut s = t.stats();
    let mut c = Council::default();
    s.pop = 51;
    s.rank = 6;
    let offers = c.offers(t.seed, s.rank);
    assert_eq!(offers.len(), 3);
    assert_eq!(offers, c.offers(t.seed, s.rank));
    c.accept(1, &t, &s);
    assert_eq!(c.commission.unwrap().index, offers[1]);
    c.commission = Some(Commission {
        index: 9,
        start: 1,
        progress: 0,
    });
    t.steel = 60;
    let cash = t.cash;
    t.day = 120;
    c.tick(&mut t, &s);
    assert_eq!(t.cash, cash);
    t.day += 1;
    c.tick(&mut t, &s);
    assert_eq!(t.cash, cash + 3200);
    assert_eq!(t.steel, 60);
    assert!(c.commission.is_none());
}

#[test]
fn missed_transit_target_resets_the_streak() {
    let mut t = Town::blank();
    let s = t.stats();
    let mut c = Council {
        commission: Some(Commission {
            index: 5,
            start: 1,
            progress: 43,
        }),
        ..Council::default()
    };
    t.day = 45;
    c.set_riders(1200);
    c.tick(&mut t, &s);
    assert_eq!(c.commission.unwrap().progress, 44);
    t.day = 46;
    c.set_riders(1199);
    c.tick(&mut t, &s);
    assert_eq!(c.commission.unwrap().progress, 0);
}

#[test]
fn permanent_specialization_requires_confirmation_and_level_nine() {
    let mut t = Town::blank();
    let mut s = t.stats();
    let mut c = Council::default();
    c.click(866, 110, &mut t, &s);
    s.rank = 8;
    for _ in 0..2 {
        c.click(1020, 450, &mut t, &s);
    }
    assert_eq!(c.specialty, None);
    s.rank = 9;
    c.click(1020, 450, &mut t, &s);
    assert_eq!(c.specialty, None);
    c.click(1020, 450, &mut t, &s);
    assert_eq!(c.specialty, Some(2));
    assert_eq!(c.speed(), 2);
    assert_eq!(t.policy.daily_cost, 6);
    for _ in 0..2 {
        c.click(1020, 235, &mut t, &s);
    }
    assert_eq!(c.specialty, Some(2));
}

#[test]
fn all_programmes_are_reachable_and_have_review_dates() {
    let mut seen = std::collections::BTreeSet::new();
    for &(_, first, end) in &SECTIONS {
        assert_eq!(first, seen.len());
        assert!(end - first <= 10);
        for spec in &PROGRAMS[first..end] {
            assert!(seen.insert(spec.id));
            assert!(!spec.checks.is_empty());
            assert!(spec.days > 0 && spec.daily >= 0 && spec.fee >= 0);
        }
    }
    assert_eq!(seen.len(), 108);
}

#[test]
fn trade_counts_settled_food_only_and_does_not_replay_stale_shipments() {
    let mut town = Town::blank();
    let mut stats = town.stats();
    stats.food_sales = 3;
    stats.export = 1_500;
    stats.steel_used = 9;
    let mut council = Council {
        commission: Some(Commission {
            index: 2,
            start: 1,
            progress: 0,
        }),
        ..Council::default()
    };
    town.day = 2;
    council.set_trade(27, 1);
    council.tick(&mut town, &stats);
    assert_eq!(council.commission.unwrap().progress, 27);
    town.day = 3;
    council.tick(&mut town, &stats);
    assert_eq!(council.commission.unwrap().progress, 30);
    town.day = 4;
    council.commission = Some(Commission {
        index: 0,
        start: 3,
        progress: 0,
    });
    council.set_trade(10, 4);
    council.tick(&mut town, &stats);
    assert_eq!(council.commission.unwrap().progress, 4);
}

#[test]
fn interaction_view_never_acts_on_the_hidden_programme_rows() {
    let mut t = Town::blank();
    let stats = t.stats();
    let mut council = Council::default();
    council.commission_plan(3, 0, &mut t, &stats);
    council.click(480, 110, &mut t, &stats);
    council.click(1090, 155, &mut t, &stats);
    assert!(council.ui.interactions);
    council.click(1105, 220, &mut t, &stats);
    assert!(council.plans.contains_key(&3));
    council.click(1090, 155, &mut t, &stats);
    council.click(1105, 220, &mut t, &stats);
    assert!(council.plans.is_empty());
}

fn close_days(c: &mut Council, t: &mut Town, s: &Stats, count: usize) {
    for _ in 0..count {
        t.day += 1;
        c.tick(t, s);
    }
}

#[test]
fn work_on_a_policy_of_the_mayor_begins_the_day_after_the_order() {
    let mut t = Town::blank();
    let s = t.stats();
    let mut c = Council::default();
    c.tick(&mut t, &s);
    c.order(18, 0, &t, &s);
    assert_eq!((c.plans[&18].work, c.plans[&18].started), (0, t.day));
    close_days(&mut c, &mut t, &s, 1);
    assert!(c.plans[&18].work > 0);
}

#[test]
fn contract_groups_round_separately_and_cancel_without_refunding_setup() {
    let mut t = Town::blank();
    let s = t.stats();
    let mut c = Council::default();
    t.cash = 10_000;
    // Two 13/day grants in distinct groups, both at exactly 35%.
    c.commission_plan(42, 0, &mut t, &s);
    c.commission_plan(51, 0, &mut t, &s);
    assert_eq!(t.cash, 7_200);
    c.sync(&mut t);
    assert_eq!(t.policy.daily_cost, 10);
    let mut saved: Council = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    saved.decide(42, 2, t.day);
    saved.sync(&mut t);
    assert_eq!(t.policy.daily_cost, 5);
    assert_eq!(t.cash, 7_200);
    saved.decide(51, 2, t.day);
    saved.sync(&mut t);
    assert_eq!(t.policy.daily_cost, 0);
    t.cash = 1199;
    saved.commission_plan(42, 0, &mut t, &s);
    assert!(saved.plans.is_empty());
    assert_eq!(t.cash, 1199);
}

#[test]
fn cooling_off_runs_from_activation_and_survives_withdrawal_and_reload() {
    let mut t = Town::blank();
    let mut s = t.stats();
    s.market.public_staff_fill = None; // Pre-payroll fallback.
    s.income = 0;
    let mut c = Council::default();
    c.commission_plan(0, 10, &mut t, &s);
    close_days(&mut c, &mut t, &s, 4);
    assert_eq!(c.plans[&0].work, 2912);
    assert_eq!(c.setting(0), 100);
    close_days(&mut c, &mut t, &s, 1);
    assert_eq!(c.plans[&0].live, 6);
    assert_eq!(c.setting(0), 110);
    t.day = 45;
    c.commission_plan(0, 10, &mut t, &s);
    assert_eq!(c.plans[&0].target, 110);
    t.day = 46;
    c.commission_plan(0, 10, &mut t, &s);
    assert_eq!(c.plans[&0].target, 120);
    assert_eq!(c.setting(0), 110);
    c.decide(0, 2, t.day);
    assert_eq!(c.setting(0), 110);
    assert_eq!(c.last_changes[&0], 6);
    c.decide(0, 2, t.day);
    assert_eq!(c.setting(0), 100);
    let mut loaded: Council = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert!(loaded.valid());
    t.day = 85;
    loaded.commission_plan(0, 10, &mut t, &s);
    assert!(loaded.plans.is_empty());
    t.day = 86;
    loaded.commission_plan(0, 10, &mut t, &s);
    assert_eq!(loaded.plans[&0].target, 110);
}

#[test]
fn tax_review_checks_demand_even_when_the_budget_improved() {
    let mut t = Town::blank();
    let mut s = t.stats();
    s.market.public_staff_fill = None; // Pre-payroll fallback.
    let mut c = Council::default();
    s.income = 20;
    s.demand[0] = 50;
    c.commission_plan(0, 10, &mut t, &s);
    close_days(&mut c, &mut t, &s, 5);
    s.income = 38;
    s.demand[0] = 47; // -0.06 / 0.12 crosses the -0.45 guardrail.
    close_days(&mut c, &mut t, &s, 7);
    let plan = &c.plans[&0];
    assert_eq!((plan.score, plan.confidence), (100, 78));
    assert!(plan.breached);
    assert_eq!(plan.verdict, 3);
    assert_eq!(plan.next, 36);
    s.demand[0] = 48;
    close_days(&mut c, &mut t, &s, 23);
    assert_eq!(c.plans[&0].verdict, 1);
    assert_eq!(c.plans[&0].next, 0);
    c.decide(0, 1, t.day);
    assert_eq!(c.plans[&0].next, 66);
    c.decide(0, 0, t.day);
    assert_eq!(c.plans[&0].next, 0);
    assert!(c.valid());
}

#[test]
fn insurance_requires_a_disaster_for_a_conclusive_review() {
    let mut t = Town::blank();
    let mut s = t.stats();
    s.market.public_staff_fill = None; // Pre-payroll fallback.
    s.income = 0;
    let mut c = Council::default();
    c.commission_plan(13, 0, &mut t, &s);
    close_days(&mut c, &mut t, &s, 13);
    assert!(!t.policy.insurance);
    close_days(&mut c, &mut t, &s, 1);
    assert!(t.policy.insurance);
    assert_eq!(t.policy.fire, 1.0);
    assert_eq!(t.policy.daily_cost, 18);
    close_days(&mut c, &mut t, &s, 90);
    assert_eq!((c.plans[&13].confidence, c.plans[&13].verdict), (38, 4));
    assert_eq!(c.plans[&13].next, t.day + 30);
    t.hazard_days[1] = 1;
    close_days(&mut c, &mut t, &s, 1);
    t.hazard_days[1] = 0;
    let mut loaded: Council = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    close_days(&mut loaded, &mut t, &s, 29);
    assert_eq!(loaded.plans[&13].verdict, 2);
    assert_eq!(loaded.plans[&13].next, 0);
}

#[test]
fn service_flags_do_not_double_charge_or_apply_to_unrelated_services() {
    let mut t = Town::blank();
    let mut s = t.stats();
    s.income = 0;
    let mut c = Council::default();
    for key in [4, 5, 6, 7, 8, 10, 14, 18, 22, 23, 24, 27, 28] {
        c.commission_plan(key, 0, &mut t, &s);
    }
    close_days(&mut c, &mut t, &s, 30);
    let e = t.policy;
    assert!(e.tour_promo && e.eco_reg && e.school_lunch && e.water_conserve && e.critical_reserve);
    assert!(e.stimulus && e.relief && e.stockpile && e.consumption);
    assert_eq!(
        (e.power, e.water, e.education, e.tourism, e.pollution),
        (1., 1., 1., 1., 1.)
    );
    assert_eq!((e.garbage, e.transit, e.fare), (0.85, 1.35, 0.));
    assert_eq!(e.industry_demand, 15);
    assert_eq!(e.daily_cost, 95);
    assert!(c.valid());
}

#[test]
fn migrate_pre_review_saves_and_reject_impossible_policy_states() {
    let mut t = Town::blank();
    let s = t.stats();
    let mut c = Council::default();
    c.commission_plan(3, 0, &mut t, &s);
    let mut data = serde_json::to_value(&c).unwrap();
    data.as_object_mut().unwrap().remove("last_changes");
    for key in ["sample", "score", "confidence", "breached"] {
        data["plans"]["3"].as_object_mut().unwrap().remove(key);
    }
    let mut loaded: Council = serde_json::from_value(data).unwrap();
    assert!(loaded.valid());
    loaded.plans.get_mut(&3).unwrap().work = 4_000;
    assert!(!loaded.valid());
    loaded.plans.get_mut(&3).unwrap().work = 0;
    loaded.last_changes.insert(255, 1);
    assert!(!loaded.valid());
}

#[test]
fn t504_surface_water_does_not_imply_an_insurance_shock() {
    let mut t = Town::blank();
    let s = t.stats();
    let mut c = Council::default();
    c.commission_plan(13, 0, &mut t, &s);
    c.commission_plan(21, 0, &mut t, &s);
    t.hazard_days[1] = 1;
    t.recovery.flood.insert(12);
    t.recovery.urban_flood.insert(12);
    close_days(&mut c, &mut t, &s, 1);
    assert!(!c.plans[&13].shock && !c.plans[&21].shock);
    t.recovery.rain = 3;
    close_days(&mut c, &mut t, &s, 1);
    assert!(!c.plans[&13].shock && c.plans[&21].shock);
}

#[test]
fn shock_gates_distinguish_earthquakes_from_meteor_damage() {
    let mut t = Town::blank();
    let s = t.stats();
    let mut c = Council::default();
    c.commission_plan(13, 0, &mut t, &s);
    c.commission_plan(21, 0, &mut t, &s);
    t.hazard_days[4] = 7;
    close_days(&mut c, &mut t, &s, 1);
    assert!(!c.plans[&13].shock);
    assert!(!c.plans[&21].shock);
    t.hazard_days[0] = 7;
    close_days(&mut c, &mut t, &s, 1);
    assert!(c.plans[&13].shock);
    assert!(!c.plans[&21].shock);
    t.hazard_days[1] = 7;
    close_days(&mut c, &mut t, &s, 1);
    assert!(c.plans[&21].shock);
}

#[test]
fn tax_cuts_are_reviewed_for_demand_and_fiscal_guardrails() {
    let mut t = Town::blank();
    let mut s = t.stats();
    s.market.public_staff_fill = None; // Pre-payroll fallback.
    let mut c = Council::default();
    s.income = 20;
    s.demand[2] = 40;
    c.commission_plan(2, -10, &mut t, &s);
    c.commission_plan(0, 10, &mut t, &s);
    close_days(&mut c, &mut t, &s, 5);
    s.demand[2] = 46;
    s.income = 11;
    close_days(&mut c, &mut t, &s, 7);
    let p = &c.plans[&2];
    assert_eq!(p.score, 100);
    assert_eq!(p.confidence, 70);
    assert!(p.breached);
    assert_eq!(p.verdict, 3);
}

#[test]
fn t793_public_staff_fiscal_and_administrative_capacity_advance_once() {
    let mut t = Town::blank();
    let mut s = t.stats();
    s.income = 0;
    t.cash = 100;
    let mut c = Council::default();
    c.commission_plan(0, 10, &mut t, &s);
    // A staffed city, a half-filled one, and a cash deficit all differ.
    s.market.public_staff_fill = Some(1.);
    close_days(&mut c, &mut t, &s, 1);
    c.tick(&mut t, &s);
    assert_eq!(c.plans[&0].work, 820);
    s.market.public_staff_fill = Some(0.5);
    s.income = -1;
    close_days(&mut c, &mut t, &s, 1);
    assert_eq!(c.plans[&0].work, 820 + 599);
    s.market.public_staff_fill = Some(0.);
    t.cash = -1;
    close_days(&mut c, &mut t, &s, 1);
    assert_eq!(c.plans[&0].work, 820 + 599 + 373);
    // Campus contributes two units per root. Cap at four units.
    let campus = Kind::Project(catalog::find("adminCampus").unwrap());
    for i in [0, 6, 12] {
        t.cells[i].kind = campus;
        t.cells[i].level = 0;
    }
    close_days(&mut c, &mut t, &s, 1);
    assert_eq!(c.plans[&0].work, 820 + 599 + 373 + 553);
}

#[test]
fn t793_progressive_effects_and_day_fees_have_distinct_scales() {
    let mut t = Town::blank();
    t.cash = 10_000;
    let s = t.stats();
    let mut c = Council::default();
    c.commission_plan(36, 0, &mut t, &s); // mobility support, +10%
    c.commission_plan(80, 0, &mut t, &s); // working capital passport, +4%
    c.sync(&mut t);
    assert_eq!(
        (t.policy.transit, t.policy.tax_c, t.policy.daily_cost),
        (1., 1., 7)
    );
    c.plans.get_mut(&36).unwrap().work = 7_000;
    c.plans.get_mut(&80).unwrap().work = 14_000;
    c.sync(&mut t);
    assert!((t.policy.transit - 1.05).abs() < 1e-6);
    assert!((t.policy.tax_c - 1.01748).abs() < 1e-6);
    assert_eq!(t.policy.daily_cost, 12); // round(5.4) + round(7.425)
    let mut loaded: Council = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    assert!(loaded.valid());
    close_days(&mut loaded, &mut t, &s, 45);
    assert_eq!(
        (t.policy.transit, t.policy.tax_c, t.policy.daily_cost),
        (1.10, 1.04, 19)
    );
    loaded.decide(80, 2, t.day);
    loaded.sync(&mut t);
    assert_eq!((t.policy.tax_c, t.policy.daily_cost), (1., 8));
}

#[test]
fn t793_reviews_use_cycle_metrics_and_housing_pressure_after_reload() {
    let mut t = Town::blank();
    let mut s = t.stats();
    s.income = 0;
    s.market.public_staff_fill = Some(1.);
    s.market.indicators = Some([0.4, 0.5, 0.3, 0.4]);
    s.market.employment = 0.8;
    s.market.affordability = 0.7;
    s.market.pressure = 0.2;
    let mut c = Council::default();
    for key in [15, 22, 23, 24] {
        c.commission_plan(key, 0, &mut t, &s);
    }
    let mut loaded: Council = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    s.market.indicators = Some([0.52, 0.60, 0.18, 0.28]);
    s.market.employment = 0.88;
    s.market.affordability = 0.82;
    s.market.pressure = 0.26;
    close_days(&mut loaded, &mut t, &s, 28);
    // Same jobs, population and RCI bars, but the market improved.
    for key in [22, 23, 24] {
        let p = &loaded.plans[&key];
        assert_eq!((p.score, p.verdict), (100, 1));
    }
    let housing = &loaded.plans[&15];
    assert_eq!(
        (housing.score, housing.breached, housing.verdict),
        (100, true, 3)
    );
}

#[test]
fn t793_shortage_gate_follows_actual_unmet_demand_and_retained_observation() {
    let mut t = Town::blank();
    let mut s = t.stats();
    t.food = 0;
    s.market.indicators = Some([0.; 4]);
    s.market.supply = [1.; 6];
    s.market.supply[2] = 0.88;
    let mut c = Council::default();
    c.commission_plan(28, 0, &mut t, &s);
    close_days(&mut c, &mut t, &s, 36);
    assert!(c.plans[&28].live > 0);
    assert!(!c.plans[&28].shock);
    c.decide(28, 0, t.day);
    s.market.supply[2] = 0.8799;
    close_days(&mut c, &mut t, &s, 1);
    assert!(c.plans[&28].shock);
    assert_eq!(c.plans[&28].next, 0);
    c.decide(28, 1, t.day);
    s.market.supply = [1.; 6];
    close_days(&mut c, &mut t, &s, 30);
    assert_eq!(c.plans[&28].verdict, 1);
}

#[test]
fn t793_daily_fee_rounds_once_per_group_and_ignores_pending_city_toggles() {
    let mut t = Town::blank();
    let s = t.stats();
    t.cash = 10_000;
    let mut c = Council::default();
    c.commission_plan(35, 0, &mut t, &s);
    c.commission_plan(37, 0, &mut t, &s);
    c.commission_plan(13, 0, &mut t, &s);
    c.sync(&mut t);
    // 9 + 14 = 23, and 35% is charged up front. Insurance is still pending.
    assert_eq!(t.policy.daily_cost, 8);
    // Two programmes costing 9 and 8: their 35% fees are 3.15 and 2.80.
    c.decide(37, 2, t.day);
    c.commission_plan(36, 0, &mut t, &s);
    c.plans.get_mut(&35).unwrap().work = 2_000;
    c.plans.get_mut(&36).unwrap().work = 1_600;
    // 3.41 + 3.394... -> 7, not two individually rounded fees of 3.
    c.sync(&mut t);
    assert_eq!(t.policy.daily_cost, 7);
}

#[test]
fn policy_probe_t793_eleven_junctions_cancel_overlap_and_review() {
    // qa/policy-probe.mjs, standard difficulty, 777. Only the Council
    // clock advances so no population, services or traffic confound the probe.
    let mut t = Town::generate(72, 777, 1);
    let mut c = Council::default();
    let mut s = t.stats();
    c.commission_plan(29, 0, &mut t, &s);
    assert!(c.plans.is_empty());
    for x in 24..48 {
        t.place(72 * 37 + x, Kind::Road).unwrap();
        if x % 2 == 1 && x < 47 {
            t.place(72 * 38 + x, Kind::Road).unwrap();
        }
    }
    s = t.stats();
    s.market.public_staff_fill = None;
    s.income = 0;
    let initial = t.cash;
    for key in [31, 32, 34] {
        c.commission_plan(key, 0, &mut t, &s);
    }
    assert!(c.plans.is_empty());
    assert_eq!(initial, t.cash);
    for key in [29, 30] {
        c.commission_plan(key, 0, &mut t, &s);
    }
    assert_eq!(t.cash, initial - 1150);
    c.sync(&mut t);
    assert_eq!(t.policy.daily_cost, 5);
    for (day, count, charge) in [(4, 0, 6), (8, 2, 8), (12, 3, 9), (16, 4, 10), (18, 5, 11)] {
        let n = (day - t.day) as usize;
        close_days(&mut c, &mut t, &s, n);
        c.tick(&mut t, &s);
        assert_eq!(t.policy.daily_cost, charge);
        assert_eq!(c.junctions.len(), count);
    }
    assert_eq!(
        c.junctions.keys().copied().collect::<Vec<_>>(),
        [2689, 2691, 2693, 2695, 2697]
    );
    assert_eq!(c.plans[&29].deployment().unwrap(), "路口 5/10　對照 1");
    assert_eq!(c.plans[&30].deployment().unwrap(), "路口 5/8　對照 3");
    let factor = t.policy.junction_factor(&t, &s, 2689, 1);
    assert!((factor - 1. / (1. + 2.79 / 14.)).abs() < 1e-10);
    assert_eq!(t.policy.junction_factor(&t, &s, 2690, 0), 1.);
    c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert!(c.valid());
    c.decide(30, 2, t.day);
    c.decide(30, 2, t.day);
    assert!(c.junctions.is_empty());
    c.sync(&mut t);
    assert_eq!(t.policy.daily_cost, 5);
    close_days(&mut c, &mut t, &s, 30);
    let p = &c.plans[&29];
    assert_eq!((p.live, p.reviews, p.verdict), (34, 1, 1));
    assert_eq!((p.score, p.confidence), (118, 79));
    assert_eq!(p.review_milli, Some([1183, 793]));
    let mut saved = serde_json::to_value(&c).unwrap();
    let mut restored: Council = serde_json::from_value(saved.clone()).unwrap();
    assert!(restored.valid());
    assert_eq!(restored.plans[&29].review_milli, Some([1183, 793]));
    restored.plans.get_mut(&29).unwrap().review_milli = Some([1183, 1001]);
    assert!(!restored.valid());
    saved["plans"]["29"]
        .as_object_mut()
        .unwrap()
        .remove("review_milli");
    let old: Council = serde_json::from_value(saved).unwrap();
    assert!(old.valid());
    assert_eq!(old.plans[&29].review_milli, None);
    assert_eq!((old.plans[&29].score, old.plans[&29].confidence), (118, 79));
    c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(c.junctions.len(), 5);
    close_days(&mut c, &mut t, &s, 12);
    c.decide(29, 0, t.day);
    assert_eq!(c.plans[&29].next, 0);
    c.decide(29, 1, t.day);
    assert_eq!(c.plans[&29].next, 90);
    c.decide(29, 2, t.day);
    c.sync(&mut t);
    assert_eq!(t.policy.daily_cost, 0);
    assert!(c.junctions.is_empty());
}

#[test]
fn street_budget_is_charged_only_for_eligible_affordable_targets() {
    let mut t = Town::generate(72, 777, 1);
    let mut c = Council::default();
    for i in [2688, 2689, 2690, 2761] {
        t.place(i, Kind::Road).unwrap();
    }
    let s = t.stats();
    t.cash = 649;
    c.commission_plan(29, 0, &mut t, &s);
    assert_eq!(t.cash, 649);
    assert!(c.plans.is_empty());
    t.cash = 650;
    c.commission_plan(29, 0, &mut t, &s);
    assert_eq!(t.cash, 0);
    assert_eq!(c.plans[&29].deployment().unwrap(), "路口 0/1　對照 0");
    c.decide(29, 2, t.day);
    assert_eq!(t.cash, 0);
    assert!(c.plans.is_empty());
}
