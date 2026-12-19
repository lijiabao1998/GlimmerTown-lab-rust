use super::{desk::*, *};
use crate::{
    game::{Action, Game, Page},
    goals,
};

fn start(seed: u32) -> Game {
    let mut g = Game::default();
    g.apply(Action::Open(Page::New));
    g.apply(Action::Size(0));
    g.apply(Action::Difficulty(1));
    g.seed = seed;
    g.apply(Action::Start(goals::Mode::Free));
    g
}
fn run(g: &mut Game, days: u32) {
    let end = g.state.town.day + days;
    while g.state.town.day < end {
        g.tick(0.9);
    }
}
/// A town of forty days with its closing figures.
fn evening(seed: u32) -> (Game, ClosingSurvey) {
    let mut g = start(seed);
    g.apply(Action::ToggleMayor);
    run(&mut g, 38);
    let survey = g.state.town.tick_before_survey().expect("a mapped town");
    assert_eq!(g.state.town.day, 40);
    (g, survey)
}
/// Any free plot where this tool may stand.
fn plot(t: &Town, k: Kind) -> usize {
    (0..t.cells.len())
        .find(|&i| t.check_site(i, k, false).is_ok())
        .expect("a free plot")
}

#[test]
fn modes_follow_the_first_issue_and_the_purse() {
    let issue = |level, area| Issue {
        code: "power",
        area,
        severity: 1.,
        score: 90,
        level,
        reason: String::new(),
    };
    let mut v = Reading {
        money: 500.,
        happy: 0.9,
        ..Reading::default()
    };
    assert_eq!(v.mode(&[issue(1, Area::Infrastructure)]), Mode::Crisis);
    assert_eq!(v.mode(&[issue(1, Area::Services)]), Mode::Stabilize);
    assert_eq!(v.mode(&[issue(3, Area::Finance)]), Mode::Growth);
    v.happy = 0.5;
    assert_eq!(v.mode(&[issue(3, Area::Finance)]), Mode::Stabilize);
    v.money = 79.;
    assert_eq!(v.mode(&[]), Mode::Crisis);
    v = Reading {
        money: 20_000.,
        net: 40.,
        pop: 3000.,
        happy: 0.85,
        ..Reading::default()
    };
    assert_eq!(v.mode(&[]), Mode::Prosperity);
}

#[test]
fn the_budget_never_touches_the_reserve_and_fills_its_envelopes() {
    let v = Reading {
        money: 4000.,
        net: 20.,
        tax: 120.,
        ..Reading::default()
    };
    for mode in [
        Mode::Crisis,
        Mode::Stabilize,
        Mode::Growth,
        Mode::Prosperity,
    ] {
        for profile in [
            Profile::Balanced,
            Profile::Growth,
            Profile::Livability,
            Profile::Fiscal,
        ] {
            let b = v.budget(mode, profile);
            assert!(b.total > 0 && b.reserve >= 287);
            assert!(f64::from(b.total) <= v.money - f64::from(b.reserve));
            assert!((b.caps.iter().sum::<i32>() - b.total).abs() <= 3);
        }
    }
    let careful = v.budget(Mode::Growth, Profile::Fiscal);
    let eager = v.budget(Mode::Growth, Profile::Growth);
    assert!(careful.reserve > eager.reserve);
    let growth = |b: &Budget| b.caps[Fund::Growth as usize];
    assert!(growth(&eager) > growth(&careful));
    let poor = Reading {
        money: 100.,
        ..Reading::default()
    };
    assert_eq!(poor.budget(Mode::Crisis, Profile::Balanced).total, 0);
}

#[test]
fn an_adviser_changes_nothing_in_the_town() {
    let (mut idle, mut advised) = (start(777), start(777));
    advised.apply(Action::ToggleMayor);
    advised.apply(Action::Mandate);
    assert_eq!(advised.state.town.mayor.autonomy, Autonomy::Advisor);
    for g in [&mut idle, &mut advised] {
        run(g, 12);
    }
    let m = &advised.state.town.mayor;
    assert!(idle.state.town.mayor.history.is_empty());
    assert!(m.history.iter().all(|q| q.count == 0));
    assert!(m.history.len() >= 11 && !m.issues.is_empty());
    let city = |g: &Game| {
        let mut t = g.state.town.clone();
        t.mayor = Mayor::default();
        serde_json::to_value(&t).unwrap()
    };
    assert!(city(&idle) == city(&advised));
}

#[test]
fn a_full_purse_does_not_keep_the_town_dark() {
    // The Web version waits for a nuclear station here and stays empty.
    let mut g = start(22);
    g.state.town.cash = 23_000;
    g.apply(Action::ToggleMayor);
    run(&mut g, 30);
    assert!(g.stats.pop > 40, "{} people", g.stats.pop);
    assert!(g.state.town.cash > 5000);
}

#[test]
fn the_players_reserve_binds_the_mayor() {
    let mut g = start(777);
    g.state.town.cash = 3000;
    g.reserve = 2500;
    g.apply(Action::ToggleMayor);
    for _ in 0..12 {
        let before = g.state.town.cash;
        run(&mut g, 1);
        let after = g.state.town.cash;
        // Only wages and upkeep may go below it.
        assert!(after >= 2500 - 60 || after >= before - 60);
    }
    assert!(g.state.town.cash >= 2300);
}

#[test]
fn allowed_work_starts_and_refused_work_waits_ninety_days() {
    let mut g = start(301);
    let s = &mut g.state;
    let park = plot(&s.town, Park);
    let cost = s.town.cost_at(park, Park);
    s.town.propose("park", park, f64::from(cost), 71.4);
    let p = s.town.mayor.proposal.clone().unwrap();
    assert_eq!((p.cost, p.score, p.expires), (cost, 71, s.town.day + 60));
    // One at a time.
    s.town.propose("school", park, 350., 80.);
    assert_eq!(s.town.mayor.proposal.as_ref(), Some(&p));
    let cash = s.town.cash;
    assert!(approve(&mut s.town, &g.stats, &mut s.life).is_some());
    assert_eq!(s.town.cells[park].kind, Park);
    assert_eq!(s.town.cash, cash - cost);
    assert!(s.town.mayor.proposal.is_none() && s.town.mayor.approvals.is_empty());
    assert!(approve(&mut s.town, &g.stats, &mut s.life).is_none());

    // A plot that is taken by now leaves a licence for 45 days.
    s.town.propose("school", park, 350., 80.);
    assert!(approve(&mut s.town, &g.stats, &mut s.life).is_some());
    assert!(s.town.mayor.approved("school", s.town.day + 45));
    assert!(!s.town.mayor.approved("school", s.town.day + 46));
    assert_eq!(s.town.cash, cash - cost);

    s.town.propose("clinic", park, 250., 60.);
    assert!(decline(&mut s.town) && !decline(&mut s.town));
    s.town.propose("clinic", park, 250., 60.);
    assert!(s.town.mayor.proposal.is_none());
    s.town.day += 90;
    s.town.propose("clinic", park, 250., 60.);
    assert!(s.town.mayor.proposal.is_some());
}

#[test]
fn a_shared_office_asks_before_large_works() {
    let (mut g, survey) = evening(301);
    let t = &mut g.state.town;
    let k = kind_of("botanical");
    assert!(major("botanical", f64::from(k.cost())));
    t.cash = 30_000;
    t.high_rank = 26;
    t.mayor.mode = Mode::Prosperity;
    t.mayor.issues.clear();
    t.mayor.options.clear();
    t.mayor.budget = Budget {
        total: 9000,
        reserve: 500,
        caps: [2500; 6],
    };
    t.mayor.center = (36, 36);
    let cost = f64::from(k.cost());
    // The first plot with a fair address.
    let site = (0..t.cells.len())
        .find(|&i| {
            t.check_site(i, k, false).is_ok() && t.mayor_prospect("botanical", i, k.size()) >= 32.
        })
        .expect("a good address");
    t.mayor.autonomy = Autonomy::Full;
    assert!(t.mayor_allows(&survey, site, k, cost, false));
    t.mayor.autonomy = Autonomy::Shared;
    assert!(!t.mayor_allows(&survey, site, k, cost, false));
    assert_eq!(t.mayor.proposal.as_ref().unwrap().tool, "botanical");
    t.mayor.autonomy = Autonomy::Advisor;
    assert!(!t.mayor_allows(&survey, site, Park, 60., true));
}

#[test]
fn a_thriving_town_gets_one_large_building_every_fourth_day() {
    let (mut g, survey) = evening(301);
    let traffic = g.state.life.traffic(&g.state.town, survey.census());
    let t = &mut g.state.town;
    t.cash = 60_000;
    t.high_rank = 26;
    t.mayor.mode = Mode::Prosperity;
    let mut built = HashSet::new();
    for _ in 0..4 {
        t.mayor.open(t.day);
        t.mayor.issues.clear();
        t.mayor.options.clear();
        let mut v = View::new(t, &survey, &traffic);
        v.now.pop = 6000.;
        v.now.happy = 0.9;
        v.now.net = 80.;
        v.now.demand = [0.4, 0.4, 0.4];
        t.mayor.budget = Budget {
            total: 12_000,
            reserve: 800,
            caps: [2000; 6],
        };
        let (cash, before) = (t.cash, t.cells.clone());
        capital::run(t, &survey, &v);
        assert_eq!(t.mayor.count, 1);
        assert!(t.cash < cash && f64::from(cash - t.cash) == t.mayor.total());
        let new: Vec<_> = (0..before.len())
            .filter(|&i| before[i].kind != t.cells[i].kind && t.anchor(i) == i)
            .collect();
        assert_eq!(new.len(), 1);
        built.insert(t.cells[new[0]].kind.id());
        // The next round waits until the fourth day.
        t.mayor.open(t.day);
        t.day += 1;
        capital::run(t, &survey, &v);
        assert_eq!(t.mayor.count, 0);
        t.day += 3;
    }
    // A building that reached its quota gives way to the next one.
    assert!(built.len() >= 2, "{built:?}");
}

#[test]
fn a_metro_opens_once_the_town_can_pay_for_the_whole_line() {
    const SIDE: usize = 72;
    let mut t = Town {
        n: SIDE,
        cells: vec![Cell::flat(Grass); SIDE * SIDE],
        cash: 9000,
        ..Town::default()
    };
    // Four busy quarters along one lit street.
    for x in 2..=50 {
        t.place(30 * SIDE + x, Road).unwrap();
    }
    t.place(29 * SIDE + 2, Power).unwrap();
    for x in [5, 20, 35, 50] {
        let i = 31 * SIDE + x;
        t.place(i, Home).unwrap();
        t.cells[i].level = 3;
    }
    let (s, mut life) = (t.stats(), Life::default());
    let mut ask = |t: &mut Town, cash: i32| {
        t.cash = cash;
        t.propose(lines::METRO, 30 * SIDE + 20, 1600., 70.);
        assert!(t.mayor.proposal.is_some() && t.mayor.valid(t.day, SIDE * SIDE));
        assert!(approve(t, &s, &mut life).is_some() && t.mayor.proposal.is_none());
        life.lines_of(lines::METRO)
    };
    assert_eq!((ask(&mut t, 100), t.cash), (0, 100));
    assert_eq!(ask(&mut t, 9000), 1);
    let paid = 9000 - t.cash;
    assert!(paid > 0);
    let booked = |q: &Note| q.count == 1 && q.cost == paid;
    assert!(t.mayor.history.iter().any(booked));
}

#[test]
fn the_land_map_agrees_with_the_daily_appraisal() {
    let (mut g, _) = evening(301);
    let t = &mut g.state.town;
    // A building counts from the day after it opens.
    t.day += 1;
    let (s, map) = (t.stats(), t.land_map());
    let lots: Vec<_> = t
        .occupied()
        .filter(|&i| matches!(t.cells[i].kind, Home | Shop | Factory) && t.cells[i].level > 0)
        .collect();
    assert!(lots.len() > 20);
    for &i in &lots {
        let daily = daily::land_at(t, i, &s.coverage, &s.fumes);
        assert_eq!(map[i], daily, "cell {i}");
    }
    let worth = |i: &usize| map[*i];
    assert!(lots.iter().map(worth).any(|v| v != worth(&lots[0])));
}

#[test]
fn one_day_of_the_mayor_can_be_tried_and_undone() {
    let mut g = start(777);
    run(&mut g, 2);
    let before = g.state.town.cells.clone();
    let (day, cash) = (g.state.town.day, g.state.town.cash);
    g.apply(Action::Step);
    assert!(!g.mayor && g.state.town.day == day + 1);
    assert!(g.state.town.cells != before && g.state.town.cash < cash);
    g.apply(Action::Undo);
    assert!(g.state.town.cells == before);
    assert_eq!((g.state.town.day, g.state.town.cash), (day, cash));
}

#[test]
fn a_shared_office_offers_a_loan_or_a_farm_in_an_emergency() {
    let (mut g, _) = evening(301);
    g.apply(Action::Mandate);
    g.apply(Action::Mandate);
    let mut s = g.state.town.stats();
    let t = &mut g.state.town;
    assert_eq!(t.mayor.autonomy, Autonomy::Shared);
    let mut council = Council::default();
    let mut ask = |t: &mut Town, cash: i32, food: f64| {
        t.cash = cash;
        t.mayor.proposal = None;
        s.market.desk.wanted[0] = 4.;
        s.market.supply[0] = food;
        super::evening(t, &mut council, &s);
        assert!(t.mayor.valid(t.day, t.cells.len()));
        t.mayor.proposal.clone()
    };
    assert_eq!(ask(t, 0, 1.), None);
    let p = ask(t, -420, 1.).unwrap();
    assert_eq!(
        (p.title(), p.cost, p.installment()),
        ("緊急貸款", 1300, Some(52))
    );
    assert_eq!(ask(t, -9000, 1.).unwrap().cost, 3000);
    // Hunger asks for a farm, or for the money to build one.
    assert_eq!(ask(t, 5000, 0.2).unwrap().tool, "farm");
    assert_eq!(ask(t, 20, 0.2).unwrap().cost, 1000);
    assert_eq!(ask(t, 20, 0.3), None);
    // The player puts the loan off.
    assert!(ask(t, -1, 1.).is_some() && decline(t));
    assert_eq!(ask(t, -1, 1.), None);
    t.day += 90;
    assert!(ask(t, -1, 1.).is_some());
    let (census, mut life) = (t.stats(), Life::default());
    assert_eq!(approve(t, &census, &mut life), Some("緊急貸款已入帳"));
    assert_eq!((t.cash, t.debt), (999, 30 * 40));
    assert!(t.validate());
    // One loan at a time. A mayor with full authority never asks.
    assert_eq!(ask(t, -1, 1.), None);
    t.debt = 0;
    t.installment = 0;
    t.mayor.autonomy = Autonomy::Full;
    assert_eq!(ask(t, -1, 1.), None);
}

#[test]
fn a_gateway_that_is_not_built_makes_way_for_the_metro() {
    const SIDE: usize = 72;
    let mut t = Town {
        n: SIDE,
        cells: vec![Cell::flat(Grass); SIDE * SIDE],
        cash: 90_000,
        day: 39,
        disasters: false,
        ..Town::default()
    };
    // Four busy quarters along one lit street, and a railway in the south.
    for x in 2..=50 {
        t.place(30 * SIDE + x, Road).unwrap();
        t.place(50 * SIDE + x, project("rail")).unwrap();
    }
    t.place(29 * SIDE + 2, Power).unwrap();
    for x in [5, 20, 35, 50] {
        let i = 31 * SIDE + x;
        t.place(i, Home).unwrap();
        t.cells[i].level = 3;
    }
    let station = project("station");
    for x in [10, 40] {
        let i = (50 - station.size()) * SIDE + x;
        t.place(i, station).unwrap();
    }
    let s = t.tick_before_survey().expect("a mapped town");
    let mut life = Life::default();
    let traffic = life.traffic(&t, s.census());
    let mut v = View::new(&t, &s, &traffic);
    (v.now.pop, v.now.rank, v.now.happy) = (6000., 20, 0.9);
    (v.now.traffic.trips, v.now.traffic.car) = (100., 90.);
    t.mayor.open(t.day);
    t.mayor.mode = Mode::Prosperity;
    t.mayor.center = v.now.center;
    t.mayor.budget = Budget {
        total: 60_000,
        reserve: 500,
        caps: [30_000; 6],
    };
    let gates = |t: &Town| {
        t.occupied()
            .filter(|&i| t.cells[i].kind.id() == "hsrStation")
            .count()
    };
    // A shared office asks for both, the railway first.
    let (mut shared, mut lines) = (t.clone(), life.clone());
    shared.mayor.autonomy = Autonomy::Shared;
    super::lines::run(&mut shared, &s, &mut lines, &v);
    assert_eq!(lines.lines_of("railrt"), 1);
    let p = shared.mayor.proposal.as_ref().expect("a proposal");
    assert_eq!(
        (p.tool.as_str(), p.score, gates(&shared)),
        ("hsrStation", 70, 0)
    );
    let done = approve(&mut shared, s.census(), &mut lines);
    assert_eq!((done, gates(&shared)), (Some("已核准並開工"), 1));
    // The last large station was built not long ago.
    t.mayor.autonomy = Autonomy::Full;
    t.mayor.locks.insert("hsrStation".into(), t.day + 10);
    super::lines::run(&mut t, &s, &mut life, &v);
    assert_eq!((gates(&t), life.lines_of(super::lines::METRO)), (0, 1));
}
