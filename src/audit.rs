//! Opt-in native measurements. No player saves or user settings are touched.
use crate::{
    archive,
    canvas::Canvas,
    game::{Action, Game, Page, SIZES},
    goals::Mode,
    world::Scene,
};
use std::{
    fs,
    io::{self, Write},
    time::Instant,
};

pub fn survey() -> io::Result<()> {
    fs::create_dir_all("target/aligned")?;
    let mut out = fs::File::create("target/aligned/sizes.csv")?;
    writeln!(
        out,
        "size,seed,start_ms,first_cpu_draw_ms,zoom_draw_ms,save_ms,read_ms,bytes"
    )?;
    for (size, n) in SIZES.into_iter().enumerate() {
        let mut g = Game::default();
        g.apply(Action::Open(Page::New));
        g.apply(Action::Size(size));
        let instant = Instant::now();
        g.apply(Action::Start(Mode::Free));
        let start = instant.elapsed().as_millis();
        let mut surface = Canvas::new(1280, 800);
        let mut paint = |g: &Game| {
            let clock = Instant::now();
            Scene {
                town: &g.state.town,
                stats: &g.stats,
                view: g.view,
                hover: None,
                tool: None,
                time: 0,
                hour: g.state.hour,
                layer: 0,
                alerts: true,
                life: Some(&g.state.life),
            }
            .draw(&mut surface);
            std::hint::black_box(&surface);
            clock.elapsed().as_millis()
        };
        let first = paint(&g);
        g.apply(Action::Zoom(-4));
        let zoom = paint(&g);
        let path =
            std::path::PathBuf::from(format!("target/aligned/qa-{}-{n}.json", std::process::id()));
        assert!(!path.exists());
        let clock = Instant::now();
        archive::save(&path, g.state.clone())?;
        let save = clock.elapsed().as_millis();
        let len = path.metadata()?.len();
        let clock = Instant::now();
        let state = archive::load(&path).map_err(io::Error::other)?;
        let load = clock.elapsed().as_millis();
        assert_eq!(state.town.n, n);
        assert_eq!(state.town.cells, g.state.town.cells);
        assert_eq!(state.town.stats().pop, g.stats.pop);
        fs::remove_file(path)?;
        writeln!(
            out,
            "{n},{},{start},{first},{zoom},{save},{load},{len}",
            g.seed
        )?;
        println!("Verified {n}x{n} ({} bytes)", len);
    }
    slot_survey()
}

/// Keep the real slot paths, but place the process in a fresh QA directory.
/// Called only by the single-threaded --survey entry point.
fn slot_survey() -> io::Result<()> {
    let cwd = std::env::current_dir()?;
    let scratch = cwd.join("target").join(format!(
        "qa-slots-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir(&scratch)?;
    std::env::set_current_dir(&scratch)?;
    let result = slot_replay();
    std::env::set_current_dir(cwd)?;
    result
}
fn slot_replay() -> io::Result<()> {
    use crate::click;
    let mut g = Game::desktop();
    assert!(!g.active);
    assert_eq!(g.slot_ready, [false; 3]);
    for mode in [2, 0, 1] {
        g.apply(Action::Sound);
        g = Game::desktop();
        assert_eq!(g.prefs.sound, mode);
    }
    println!("Preferences: sound 1 -> 2 -> 0 -> 1 across three fresh sessions");
    click(&mut g, Action::Open(Page::New));
    click(&mut g, Action::Start(Mode::Free));
    for _ in 0..26 {
        g.tick(1.);
    }
    assert!(g.slot_ready[0]);
    let baseline = fs::read(archive::path(0, false))?;
    g.apply(Action::Open(Page::Slots));
    for i in [1, 2] {
        g.state.name = format!("QA {i}");
        click(&mut g, Action::Save(i));
        assert_eq!(g.prefs.slot, i);
    }
    assert_eq!(g.slot_ready, [true; 3]);
    click(&mut g, Action::Share);
    fs::copy("saves/export.txt", "saves/import.txt")?;
    let original = fs::read(archive::path(2, false))?;
    click(&mut g, Action::Receive);
    assert!(g.pending);
    g.state.town.cash = 99;
    g.refresh();
    g.auto();
    assert_eq!(fs::read(archive::path(2, false))?, original);
    let mut g = Game::desktop();
    click(&mut g, Action::Continue);
    assert_eq!(g.state.name, "QA 2");
    assert_eq!(g.state.town.day, 29);
    let saved = g.state.town.cash;
    g.apply(Action::LabCopy);
    g.state.town.cash = 111;
    g.refresh();
    g.auto();
    g.apply(Action::LabCopy);
    assert!(!g.state.town.sandbox);
    assert_eq!(g.state.town.cash, saved);
    g.apply(Action::Difficulty(3));
    g.apply(Action::Start(Mode::Free));
    g.apply(Action::Save(0));
    assert!(archive::path(0, true).is_file());
    assert_eq!(fs::read(archive::path(0, false))?, baseline);
    println!("SLOTS OK: autosave, 3 regular slots, restart, share, sandbox and temporary copy");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::click;
    #[test]
    fn campaign_sequence_and_custom_isolation() {
        let mut g = Game::default();
        click(&mut g, Action::Open(Page::Campaign));
        click(&mut g, Action::Start(Mode::Campaign(1)));
        assert_eq!(g.page, Page::Campaign);
        click(&mut g, Action::Start(Mode::Campaign(0)));
        assert_eq!(g.state.town.seed, 20260701);
        g.apply(Action::Start(Mode::Editor));
        g.apply(Action::Rule);
        g.apply(Action::Funds(4000));
        g.apply(Action::PlayGoal);
        g.tick(0.93);
        assert_eq!(g.state.goal.outcome, 1);
        assert_eq!(g.prefs.wins, [false; 8]);
    }
    #[test]
    fn settings_cancel_and_apply() {
        let mut g = Game::default();
        for a in [Action::Back, Action::ApplySettings] {
            click(&mut g, Action::Open(Page::Settings));
            click(&mut g, Action::Night);
            // The header and footer use the same return action.
            click(&mut g, a);
            assert_eq!(g.prefs.night, a == Action::Back);
        }
    }
    #[test]
    fn all_categories_have_clickable_hit_targets() {
        let mut g = Game::default();
        g.apply(Action::Start(Mode::Free));
        for narrow in [false, true] {
            g.narrow = narrow;
            click(&mut g, Action::Open(Page::Catalog));
            for i in 0..crate::game::SECTIONS.len() {
                click(&mut g, Action::Category(i));
                let count = g.catalog().len();
                assert!(count > 0);
                let mut seen = 0;
                for _ in 0..count.div_ceil(g.page_size()) {
                    for b in crate::hud::widgets(&g) {
                        if let Action::Select(_) = b.action {
                            assert_eq!(
                                Some(b.action),
                                crate::hud::widgets(&g)
                                    .into_iter()
                                    .rev()
                                    .find(|q| q.contains(b.x + b.w / 2, b.y + b.h / 2))
                                    .map(|q| q.action)
                            );
                            seen += 1;
                        }
                    }
                    click(&mut g, Action::List(1));
                }
                assert_eq!(count, seen);
            }
            click(&mut g, Action::Back);
        }
    }
    #[test]
    fn all_challenges_restore_standard_difficulty() {
        for i in 0..3 {
            let mut g = Game::default();
            g.apply(Action::Difficulty(3));
            g.apply(Action::Start(Mode::Challenge(i)));
            assert!(!g.state.town.sandbox);
            assert_eq!(g.state.town.difficulty, 1);
        }
    }
    #[test]
    fn catalog_search_ignores_recent_and_favorite_filters() {
        let mut g = Game::default();
        g.apply(Action::Start(Mode::Free));
        g.apply(Action::Open(Page::Catalog));
        let mut total = 0;
        for i in 0..crate::game::SECTIONS.len() {
            g.apply(Action::Category(i));
            total += g.catalog().len();
        }
        assert_eq!(total, 387);
        g.apply(Action::Filter(2));
        assert!(g.catalog().is_empty());
        g.search = "HSR".into();
        let tool = crate::sim::Kind::Project(crate::catalog::find("hsrStation").unwrap());
        assert!(g.catalog().contains(&Some(tool)));
        g.apply(Action::Favorite(tool));
        g.apply(Action::ClearSearch);
        assert_eq!(g.catalog(), vec![Some(tool)]);
        g.search = "no-such-tool".into();
        assert!(g.catalog().is_empty());
        g.apply(Action::Category(11));
        g.apply(Action::Back);
        assert_eq!(g.cat, 0);
    }

    #[test]
    fn fresh_city_is_independent_of_previous_city_and_menu_time() {
        let mut reference = None;
        for (days, rate, mayor) in [
            (0, 1, false),
            (8, 0, false),
            (5, 1, false),
            (12, 3, false),
            (60, 1, true),
        ] {
            let mut g = Game::default();
            if rate == 0 {
                g.tick(days as f32);
            } else if days > 0 {
                g.apply(Action::Start(Mode::Free));
                g.state.pin = Some(777);
                g.speed = rate;
                if mayor {
                    g.apply(Action::ToggleMayor);
                }
                for _ in 0..days {
                    g.tick(if mayor { 0.901 } else { 1. });
                }
            }
            g.apply(Action::Open(Page::New));
            g.apply(Action::Start(Mode::Free));
            let first = serde_json::to_value(&g.state).unwrap();
            for _ in 0..5 {
                g.tick(0.901);
            }
            assert_eq!(g.state.town.day, 6);
            let pair = (first, serde_json::to_value(&g.state).unwrap());
            if let Some(expected) = &reference {
                assert!(
                    expected == &pair,
                    "Unexpected carry-over from {days}/{rate}/{mayor}"
                );
            } else {
                reference = Some(pair);
            }
        }
    }

    #[test]
    fn capped_catchup_and_clean_reset() {
        let mut g = Game::default();
        g.apply(Action::Start(Mode::Free));
        g.apply(Action::ToggleMayor);
        g.tick(90.);
        assert!((8..=9).contains(&g.state.town.day));
        g.apply(Action::Start(Mode::Free));
        assert_eq!(g.state.town.day, 1);
        assert_eq!(g.state.town.cash, 3000);
        assert!(g.state.history.is_empty() && !g.mayor);
    }
}
