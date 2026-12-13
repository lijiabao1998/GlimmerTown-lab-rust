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
