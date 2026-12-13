use super::*;

#[test]
fn portrait_navigation_uses_the_same_observations_and_bookmarks() {
    let mut o = Observatory::default();
    let t = Town::new();
    let s = t.stats();
    let mut t = t;
    for d in 1..=10 {
        t.day = d;
        o.tick(&t, &s, 35, 5);
    }
    o.click_phone(272, 131);
    assert_eq!(o.ui.tab, 5);
    o.click_phone(224, 312);
    assert_eq!(o.ui.row, 5);
    o.click_phone(139, 378);
    assert_eq!(o.ui.window, 1);
    o.click_phone(72, 512);
    assert_eq!(o.ui.focus, Some(4));
    o.click_phone(25, 652);
    assert_eq!(o.bookmarks.len(), 1);
    o.click_phone(180, 652);
    o.click_phone(62, 700);
    assert_eq!(o.ui.compare, Some(4));
    o.click_phone(164, 712);
    assert!(o.ui.compare.is_none() && o.bookmarks.is_empty());
    assert!(o.click_phone(28, 29));
}

#[cfg(target_os = "windows")]
#[test]
fn all_datasets_draw_through_the_native_dashboard() {
    let mut t = Town::new();
    let mut o = Observatory::default();
    let mut p = Canvas::new(1280, 800);
    let mut phone = Canvas::new(390, 844);
    let mut f = Type::load();
    o.draw(&mut p, &mut f);
    for _ in 0..40 {
        day(&mut o, &mut t);
    }
    o.click(125, 684);
    o.click(322, 686);
    for k in 0..TAB_COUNT {
        o.click(65 + 198 * k as i32, 120);
        o.click(95, 280);
        o.draw(&mut p, &mut f);
        o.draw_phone(&mut phone, &mut f);
        assert_ne!(phone.rgb[0], phone.rgb[511 * 390 + 124]);
        assert_eq!(o.ui.tab, k);
        assert_eq!(o.ui.row, 1);
        assert_ne!(p.rgb[0], p.rgb[230 * 1280 + 395]);
    }
}

fn day(o: &mut Observatory, t: &mut Town) {
    o.begin_day(t, &t.stats());
    t.tick();
    o.tick(t, &t.stats(), 42, 0);
}

#[test]
fn cash_flow_reconciles_and_collection_is_read_only() {
    let mut t = Town::new();
    let mut o = Observatory::default();
    let balance = t.cash;
    let s = t.stats();
    o.begin_day(&t, &s);
    t.tick();
    t.cash += 9 - 50;
    let saved = serde_json::to_vec(&t).unwrap();
    o.tick(&t, &t.stats(), 81, 9);
    o.tick(&t, &t.stats(), 81, 9);
    assert_eq!(o.daily.len(), 1);
    let f = o.current().unwrap();
    assert_eq!(
        f.data[0],
        [
            i64::from(t.cash),
            i64::from(t.cash - balance),
            i64::from(s.income),
            9,
            -50,
            0
        ]
    );
    assert_eq!(f.data[2][0], 81);
    assert_eq!(f.data[4][5], i64::from(s.export));
    assert_eq!(serde_json::to_vec(&t).unwrap(), saved);
    assert!(o.valid());
}

#[test]
fn legacy_state_never_invents_prior_receipts() {
    let mut o: Observatory = serde_json::from_str("{}").unwrap();
    let mut t = Town::new();
    t.day = 888;
    t.sandbox = true;
    o.tick(&t, &t.stats(), 0, 700);
    let f = o.current().unwrap();
    assert_eq!(f.data[0][1], UNKNOWN);
    assert_eq!(f.data[0][3], 0);
    assert_eq!(f.data[1][1], UNKNOWN);
    assert_eq!(o.fiscal.history.len(), 1);
}

#[test]
fn t790_new_city_has_no_inherited_bookmarks_or_cadence() {
    let mut t = Town::new();
    let mut o = Observatory::default();
    for _ in 0..60 {
        day(&mut o, &mut t);
    }
    o.toggle_bookmark();
    assert!(!o.bookmarks.is_empty());
    let mut fresh = Observatory::default();
    let mut city = Town::new();
    assert_eq!(fresh.fiscal.settlement, 0);
    assert!(fresh.daily.is_empty() && fresh.bookmarks.is_empty());
    for _ in 0..5 {
        day(&mut fresh, &mut city);
    }
    assert_eq!(city.day, 6);
    assert_eq!(fresh.weeks.len(), 1);
    assert_eq!(fresh.fiscal.inventory, 2);
    assert_eq!(fresh.fiscal.settlement, 6);
}

#[test]
fn t791_fourteen_days_keeps_samples_fifteen_resets_only_the_clocks() {
    let mut o = Observatory::default();
    let mut city = Town::new();
    city.day = 85;
    for _ in 0..15 {
        day(&mut o, &mut city);
    }
    o.toggle_bookmark();
    assert_eq!(o.weeks.back().unwrap().day, 100);
    assert_eq!(o.fiscal.inventory, 100);
    let json = serde_json::to_vec(&o).unwrap();
    o.reset_stale(86);
    assert_eq!(serde_json::to_vec(&o).unwrap(), json);
    let ledger = (
        o.fiscal.history.len(),
        o.fiscal.closes.len(),
        o.fiscal.assets.len(),
        o.fiscal.maintenance,
        o.fiscal.posted.clone(),
    );
    o.reset_stale(85);
    assert!(o.weeks.is_empty() && o.daily.is_empty() && o.bookmarks.is_empty());
    let q = &o.fiscal;
    assert_eq!(
        [
            q.aggregate,
            q.backlog,
            q.settlement,
            q.inventory,
            q.completion
        ],
        [0; 5]
    );
    assert_eq!(
        ledger,
        (
            q.history.len(),
            q.closes.len(),
            q.assets.len(),
            q.maintenance,
            q.posted.clone()
        )
    );
    city.day = 85;
    for _ in 0..30 {
        day(&mut o, &mut city);
    }
    assert!(o.fiscal.aggregate > 100 && o.fiscal.inventory > 100);
    assert_eq!(o.fiscal.history.iter().filter(|v| v.day == 100).count(), 1);
    assert_eq!(o.weeks.len(), 5);
    assert!(o.valid());
}

#[test]
fn bounds_round_trip_and_scrubbing_through_real_controls() {
    let mut o = Observatory::default();
    let mut t = Town::blank();
    let s = t.stats();
    for d in 1..=620 {
        t.day = d;
        o.tick(&t, &s, 0, 0);
        if d <= 20 {
            o.toggle_bookmark();
        }
    }
    assert_eq!(
        (o.weeks.len(), o.daily.len(), o.bookmarks.len()),
        (60, 180, 16)
    );
    assert_eq!(
        (
            o.fiscal.history.len(),
            o.fiscal.posted.len(),
            o.fiscal.closes.len()
        ),
        (180, 120, 80)
    );
    let mut loaded: Observatory = serde_json::from_slice(&serde_json::to_vec(&o).unwrap()).unwrap();
    assert!(loaded.valid());
    assert!(!loaded.click(275, 120));
    assert_eq!(loaded.ui.tab, 1);
    loaded.click(1167, 212);
    assert_eq!(loaded.ui.window, 3);
    loaded.click(530, 385);
    assert_eq!(loaded.ui.focus, loaded.weeks.front().map(|v| v.day));
    loaded.click(350, 681);
    assert_eq!(loaded.ui.compare, Some(5));
    loaded.click(490, 681);
    assert_eq!(loaded.ui.compare, None);
    assert_eq!(loaded.bookmarks.len(), 15);
    assert!(loaded.click(1150, 62));
    let duplicate = *loaded.daily.back().unwrap();
    loaded.daily.pop_front();
    loaded.daily.push_back(duplicate);
    assert!(!loaded.valid());
}
