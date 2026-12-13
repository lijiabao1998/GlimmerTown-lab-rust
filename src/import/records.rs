//! Persistent series and stocks. The Web history records operating income,
//! not the daily change in cash. Preserve missing fields as UNKNOWN.
use super::{Lab, Limited};
use crate::archive::State;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub(super) struct History {
    d0: u32,
    m: Limited<i32, 365>,
    n: Limited<f64, 365>,
    p: Limited<i32, 365>,
    h: Limited<f64, 365>,
}
#[derive(Deserialize)]
pub(super) struct Cycle {
    s: u8,
    c: u8,
    cd: u8,
    g: u8,
    h: Limited<[i64; 10], 60>,
}
fn series(h: &History, s: &mut State) -> Result<(), String> {
    let len = h.m.0.len();
    if len == 0 {
        return Ok(());
    }
    if h.d0 == 0
        || h.d0.saturating_add(len as u32 - 1) > s.town.day
        || [h.n.0.len(), h.p.0.len(), h.h.0.len()]
            .iter()
            .any(|&n| n != len)
    {
        return Err("Lab 歷史資料日期或欄位數不一致".into());
    }
    let mut daily = Vec::new();
    let mut weeks = Vec::new();
    let mut receipts = Vec::new();
    let mut posted = Vec::new();
    // L93838 / L105865 / L106153. Native daily and weekly rings are
    // independent. Keep the weekly sample even if a day falls off the ring.
    for i in 0..len {
        let day = h.d0 + i as u32;
        let money = i64::from(h.m.0[i]);
        let population = i64::from(h.p.0[i]);
        let net = h.n.0[i];
        let happy = h.h.0[i];
        if population < 0 || !(0.0..=1.).contains(&happy) || net.abs() > 1e9 {
            return Err("Lab 歷史指標超出範圍".into());
        }
        let mut data = [[i64::MIN; 6]; 6];
        data[0][0] = money;
        data[0][2] = net.round() as i64;
        data[1][0] = population;
        data[1][4] = (happy * 100.).round() as i64;
        if i > 0 {
            data[0][1] = money - i64::from(h.m.0[i - 1]);
            data[1][1] = population - i64::from(h.p.0[i - 1]);
        }
        let frame = json!({"day":day,"data":data});
        if i % 7 == 0 {
            weeks.push(frame.clone());
        }
        if len - i <= 180 {
            daily.push(frame);
            receipts.push(json!({"day":day,"opening":i64::MIN,"closing":money,
                "operating":data[0][2],"population":population,"transport":i64::MIN}));
        }
        if len - i <= 120 {
            posted.push(day);
        }
    }
    let mut obs = serde_json::to_value(&s.observatory).map_err(|_| "帳冊初始化失敗")?;
    obs["daily"] = json!(daily);
    obs["weeks"] = json!(weeks);
    obs["fiscal"]["history"] = json!(receipts);
    obs["fiscal"]["posted"] = json!(posted);
    obs["fiscal"]["settlement"] = json!(h.d0 + len as u32 - 1);
    s.observatory = serde_json::from_value(obs).map_err(|_| "Lab 歷史資料還原失敗")?;
    Ok(())
}

pub(super) fn restore(src: &Lab, s: &mut State) -> Result<(), String> {
    // L74709–47. Never accept a native object or arbitrary text as an award.
    const IDS: &str = "bridge park10 plant3 rich pop5k year3 ind20 happy metro1 metro2 metro3 civic1 civic2 civic3 svc1 svc2 svc3 megabridge parkland roadnet megabucks decade ecocity starmax saga1 saga_all towertown greenenergy transithub university_city resilient growthspurt frugal jobsheaven";
    let ids: Vec<_> = IDS
        .split_ascii_whitespace()
        .filter(|id| {
            src.ach
                .as_ref()
                .is_some_and(|list| list.0.iter().any(|v| v == *id))
        })
        .collect();
    s.awards =
        serde_json::from_value(json!({"unlocked":ids,"best_stars":src.star.unwrap_or_default()}))
            .map_err(|_| "Lab 成就還原失敗")?;
    if let Some(h) = &src.hi {
        series(h, s)?;
    }
    let m = &mut s.town.market;
    // This object starts from Rust defaults. Preserve the potentially
    // million-entry housing index without converting it to a JSON tree.
    let mut state = json!({
        "milestones":m.milestones,"best_stars":m.best_stars,
        "supplies":src.sup.unwrap_or_default(),"ships":src.ship_count.unwrap_or_default(),
        "progress":src.ship_progress.unwrap_or_default()
    });
    if let Some(occ) = src
        .h488
        .filter(|a| a.iter().all(|v| (0.35..=1.).contains(v)))
    {
        state["occ"] = json!(occ);
    }
    if let Some(c) = &src.c490 {
        // L76561–62. Native momentum uses the average of three components
        // from the most recent seven closes, not the composite pulse.
        let momentum: Vec<_> =
            c.h.0
                .iter()
                .skip(c.h.0.len().saturating_sub(7))
                .map(|v| {
                    v[3..6]
                        .iter()
                        .map(|&x| x.clamp(0, 1000) as f64)
                        .sum::<f64>()
                        / 3000.
                })
                .collect();
        state["history"] = json!(momentum);
        state["cycle"] = json!(if c.s < 6 { c.s } else { 0 });
        state["candidate"] = json!(if c.c < 6 { c.c } else { 0 });
        state["count"] = json!(c.cd.min(7));
        state["grace"] = json!(c.g.min(21));
    }
    // L106112–20. Sparse extraction updates are validated before insertion.
    if let Some(dep) = &src.rdep {
        let mut map = std::collections::BTreeMap::new();
        for &[tile, n] in &dep.0 {
            if tile >= s.town.cells.len() {
                return Err("Lab 開採座標超出地圖".into());
            }
            if n > 0 {
                map.insert(tile, n.min(240));
            }
        }
        state["extracted"] = json!(map);
    }
    let plots = std::mem::take(&mut m.plots);
    *m = serde_json::from_value(state).map_err(|_| "Lab 市場庫存還原失敗")?;
    m.plots = plots;
    Ok(())
}
