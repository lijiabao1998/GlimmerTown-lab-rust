//! Optional Lab v1 fields. Source lines refer to the T793 save/load pair.
use super::{Lab, Limited, transit::Table};
use crate::{
    archive::State,
    goals::Mode,
    sim::{
        Kind, Town,
        mayor::{Autonomy, Profile},
    },
};
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Exposure {
    cells: Limited<usize, 1_000_000>,
    days: u32,
}
#[derive(Deserialize)]
pub(super) struct Notice {
    d: u32,
    m: String,
}
// T299 L105875/106128. The inactive wire value is a number, never
// a native city-event object. Read only the slot and remaining days.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Event {
    Number(i64),
    Active { i: i64, d: Option<i64> },
}

#[derive(Deserialize)]
pub(super) struct Mayor {
    a: Option<String>,
    p: Option<String>,
    pub(super) pl: Option<Table<i64, 128>>,
    dn: Option<Table<i64, 400>>,
    bl: Option<Table<i64, 8>>,
    fb: Option<Review>,
}
#[derive(Deserialize)]
struct Review {
    l: Option<Table<i64, 400>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Campaign {
    id: String,
    start_day: Option<u32>,
    hold: Option<u32>,
}
#[derive(Deserialize)]
pub(super) struct Custom {
    goal: Option<Rule>,
    cash: Option<i32>,
    bonus: Option<i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    #[serde(rename = "type")]
    kind: Option<String>,
    target: Option<f64>,
    hold: Option<i32>,
    field: Option<String>,
    by_day: Option<u32>,
}

fn restore_custom(c: &Custom, s: &mut State) -> bool {
    let Some(q) = &c.goal else {
        return false;
    };
    let Some(days @ 1..=1_000_000) = q.by_day else {
        return false;
    };
    let v = q.target.unwrap_or_default();
    let (rule, target) = match q.kind.as_deref() {
        Some("pop") if v.fract() == 0. => (0, v as i32),
        Some("cash") if v.fract() == 0. => (1, v as i32),
        Some("star") if v.fract() == 0. && v <= 5. => (2, v as i32),
        Some("happy") if v == 0.78 => (3, q.hold.unwrap_or_default()),
        Some("debt") => (4, days as i32),
        Some("coverage") if (0.0..=1.0).contains(&v) => {
            let rule = match q.field.as_deref() {
                Some("police") => 5,
                Some("hospital") => 6,
                _ => return false,
            };
            (rule, (v * 100.0 - 1e-9).ceil() as i32)
        }
        _ => return false,
    };
    let prize = c.bonus.unwrap_or_default();
    let funds = c.cash.unwrap_or(s.town.cash);
    if !(1..=1_000_000).contains(&target)
        || !(0..=1_000_000).contains(&prize)
        || !(0..=1_000_000).contains(&funds)
    {
        return false;
    }
    s.goal.mode = Mode::Custom;
    s.goal.start = s.town.day;
    s.goal.rule = rule;
    s.goal.target = target;
    s.goal.days = days;
    s.goal.prize = prize;
    s.goal.funds = funds;
    s.town.cash = funds;
    s.town.sandbox = false;
    s.town.difficulty = 1;
    true
}

// 74763–74800, 104010–104037, 104108–104118, 106091–106092.
// An editor payload can never set an official campaign id or completion flag.
fn goal(src: &Lab, s: &mut State) -> Result<(), String> {
    if let Some(c) = &src.egoal {
        if !restore_custom(c, s) {
            s.town.events.push("場景條件未能對應，僅載入原城。".into());
        }
    } else if let Some(sc) = &src.sc
        && !s.town.sandbox
    {
        let ids = [
            "sc_founding",
            "sc_treasury",
            "sc_starlight",
            "sc_harmony",
            "sc_frugal",
            "sc_rebuild",
            "sc_safeharbor",
            "sc_wellcare",
        ];
        if let Some(i) = ids.iter().position(|&id| id == sc.id) {
            let start = sc.start_day.filter(|&v| v > 0).unwrap_or(s.town.day);
            let held = sc.hold.unwrap_or_default();
            if start > s.town.day || held >= 1_000_000 {
                return Err("Lab 戰役日期或進度錯誤".into());
            }
            s.goal.mode = Mode::Campaign(i);
            s.goal.start = start;
            if i == 3 {
                s.goal.held = held;
                s.goal.held_day = Some(s.town.day);
            }
        }
    }
    Ok(())
}

fn stock(n: Option<f64>) -> Result<i32, String> {
    let n = n.unwrap_or_default();
    if !(0.0..=100_000_000.).contains(&n) {
        return Err("Lab 物資數量超限".into());
    }
    Ok(n.round() as i32)
}

fn mark(t: &mut Town, i: usize, kind: usize, days: u8) {
    let time = t.incidents.entry(i).or_default();
    *time = (*time).max(days);
    t.hazard_days[kind] = t.hazard_days[kind].max(days);
}

// 93425–93431, 105843–105855, 106096, 106142–106151. Weather effects are
// transient on the web too. Native incidents model temporary service interruption.
fn conditions(src: &Lab, t: &mut Town) -> Result<(), String> {
    t.weather = 0;
    // L105827–34, L106081–86. Only the matching occupied roots may
    // receive household flags. Death takes precedence over illness.
    let read = |field: &Option<String>, max| match field {
        Some(data) => super::channel(data, t.cells.len(), src.z == 1, max),
        None => Ok(Vec::new()),
    };
    let sick = read(&src.sk, 1)?;
    let sick_days = read(&src.skd, 9)?;
    let dead = read(&src.dt, 1)?;
    let death_age = read(&src.dtd, 9)?;
    let crime = read(&src.cm, 1)?;
    // T412 L105834/38, L106085/86. The clock uses ASCII 48..63,
    // saturating at 15 days. Only the separate flag proves abandonment.
    let crime_days = read(&src.cmd, 15)?;
    let abandoned = read(&src.ab, 1)?;
    let ruins = read(&src.rn, 1)?;
    let craters = read(&src.ctr, 1)?;
    let flood = read(&src.fl, 1)?;
    for (i, c) in t.cells.iter().enumerate() {
        if craters.get(i) == Some(&1) {
            t.recovery.craters.insert(i);
        }
        if flood.get(i) == Some(&1) {
            t.recovery.flood.insert(i);
        }
        if !matches!(c.kind, Kind::Home | Kind::Shop | Kind::Factory)
            || t.anchor(i) != i
            || t.towers.contains_key(&i)
        {
            continue;
        }
        if c.level == 0 {
            if ruins.get(i) == Some(&1) {
                t.recovery.ruins.insert(i);
                t.incidents.insert(i, 1);
            }
            continue;
        }
        if crime.get(i) == Some(&1) {
            t.recovery.crime.insert(i);
            if let Some(&days) = crime_days.get(i).filter(|&&v| v > 0) {
                t.recovery.crime_days.insert(i, u16::from(days));
            }
        }
        // Police can clear crime after abandonment (L95373, L102473).
        // Loading that building must not reopen its case or restart taxation.
        if abandoned.get(i) == Some(&1) {
            t.recovery.abandoned.insert(i);
        }
        if c.kind == Kind::Home {
            if dead.get(i) == Some(&1) {
                t.deaths
                    .insert(i, death_age.get(i).copied().unwrap_or_default());
            }
            if sick.get(i) == Some(&1) {
                t.ailments.insert(i);
                if let Some(&days) = sick_days.get(i).filter(|&&v| v > 0) {
                    t.sick_days.insert(i, days);
                }
            }
        }
    }
    for lot in &src.bl.0 {
        if (1..=3).contains(&lot.code)
            && let Some(age @ 1..=4) = lot.fire_or_size
            && matches!(
                t.cells[lot.tile].kind,
                Kind::Home | Kind::Factory | Kind::Office | Kind::Shop
            )
        {
            if t.cells[lot.tile].kind != Kind::Office && t.cells[lot.tile].level > 0 {
                t.recovery.fires.insert(lot.tile, age);
            }
            mark(t, lot.tile, 2, 5 - age);
        }
    }
    for (kind, info) in [(5, &src.riot), (6, &src.plague)] {
        let Some(data) = info else {
            continue;
        };
        if data.cells.0.len() > t.cells.len() {
            return Err("災害範圍超限".into());
        }
        for &i in &data.cells.0 {
            let cell = t.cells.get(i).ok_or("災害位置超出地圖")?;
            let anchor = t.anchor(i);
            let group = if kind == 5 {
                &mut t.recovery.riots
            } else {
                &mut t.recovery.sick
            };
            if group.len() < 10
                && cell.kind == Kind::Home
                && cell.level > 0
                && anchor == i
                && !t.towers.contains_key(&i)
            {
                group.insert(i);
                mark(t, i, kind, data.days.clamp(1, 30) as u8);
            }
        }
    }
    Ok(())
}

/// 91575–91582 and 106121. The mayor keeps the orders of the player. Cities
/// without a governance profile used the full automatic mayor, and a level
/// that we do not know only gives advice.
fn office(src: &Lab, t: &mut Town) {
    let (day, m) = (t.day, &mut t.mayor);
    if let Some(reach) = src.reach {
        m.reach(reach);
    }
    let Some(desk) = &src.aiv470 else { return };
    m.autonomy = match desk.a.as_deref() {
        None | Some("auto") => Autonomy::Full,
        Some("co") => Autonomy::Shared,
        Some(_) => Autonomy::Advisor,
    };
    m.profile = match desk.p.as_deref() {
        Some("growth") => Profile::Growth,
        Some("livability") => Profile::Livability,
        Some("fiscal") => Profile::Fiscal,
        _ => Profile::Balanced,
    };
    let dates = |list: Option<&Table<i64, 400>>| -> Vec<(String, u32)> {
        list.into_iter()
            .flat_map(|q| &q.0)
            .filter_map(|(id, &d)| Some((id.clone(), u32::try_from(d).ok()?)))
            .collect()
    };
    m.refuse(dates(desk.dn.as_ref()), day);
    m.rest(dates(desk.fb.as_ref().and_then(|q| q.l.as_ref())), day);
    if let Some(last) = &desk.bl {
        let moved = |id| last.0.get(id).and_then(|&d| u32::try_from(d).ok());
        m.funded(super::SERVICES.map(|id| moved(id).unwrap_or(0)), day);
    }
}

pub(super) fn restore(src: &Lab, s: &mut State) -> Result<(), String> {
    let t = &mut s.town;
    t.event = match src.cev {
        None | Some(Event::Number(0)) => Default::default(),
        Some(Event::Number(_)) => return Err("Lab 城市活動格式錯誤".into()),
        Some(Event::Active { i, d }) => {
            crate::sim::city_event::CityEvent::from_lab(i, d.unwrap_or(1))
        }
    };
    t.fuel = stock(src.fuel364)?;
    t.steel = stock(src.steel364)?;
    conditions(src, t)?;
    s.name = src
        .nm
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("微光小鎮")
        .chars()
        .filter(|c| !c.is_control())
        .take(32)
        .collect();
    s.goal.best = src.star.unwrap_or_default();
    s.automation.on = src.aim == Some(1);
    office(src, t);
    if let Some(log) = &src.nl {
        let mut recent: Vec<_> = log
            .0
            .iter()
            .rev()
            .take(12)
            .map(|e| {
                let msg: String = e.m.chars().filter(|c| !c.is_control()).take(108).collect();
                format!("第 {} 天 · {msg}", e.d)
            })
            .collect();
        recent.reverse();
        t.events.splice(..0, recent);
    }
    goal(src, s)
}
