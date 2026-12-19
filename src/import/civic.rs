//! Web v1 T343, T385 and T504. Translate whitelisted fields only; saved
//! programs are existing obligations, so never call the purchase handlers.
use super::{Lab, Limited, transit::Table};
use crate::{
    archive::State,
    council::{Council, policy_days, policy_index, tech_slot},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(super) struct Tech {
    act: String,
    done: Limited<String, 36>,
    prog: Table<u16, 36>,
}
#[derive(Deserialize)]
pub(super) struct Jobs {
    act: Option<String>,
    st: Option<u32>,
    n: Option<u32>,
    acc: Option<i32>,
    hold: Option<i32>,
    done: Option<Limited<String, 11>>,
}
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Setting {
    Switch(bool),
    Rate(f64),
}
impl Setting {
    fn read(&self, key: u8) -> Option<i32> {
        match self {
            Self::Rate(v) if key < 3 && (0.5..=2.).contains(v) => {
                Some((v * 10.).round() as i32 * 10)
            }
            Self::Rate(v) if key >= 3 && (*v == 0. || *v == 1.) => Some(*v as i32),
            Self::Switch(b) if key >= 3 => Some(i32::from(*b)),
            _ => None,
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Program {
    status: String,
    kind: String,
    key: String,
    created: u32,
    target: Option<Setting>,
    old: Option<Setting>,
    activated: Option<u32>,
    work: Option<f64>,
    review_index: Option<u8>,
    next_review: Option<u32>,
    verdict: Option<String>,
    confidence: Option<f64>,
    shocks: Option<u32>,
}
#[derive(Deserialize)]
struct LedgerRow {
    d: u32,
    text: String,
}
#[derive(Deserialize)]
pub(super) struct Policies {
    v: u8,
    programs: Limited<Program, 80>,
    ledger: Option<Limited<LedgerRow, 100>>,
}

// L75492–75519. Completed and partially researched slots are disjoint.
// The council also checks prerequisites and both mutually exclusive tracks.
fn technology(t: &Tech) -> Option<Value> {
    let mut points = [[0u16; 9]; 4];
    for id in &t.done.0 {
        let (i, cap) = tech_slot(id)?;
        let slot = &mut points[i / 9][i % 9];
        if *slot != 0 {
            return None;
        }
        *slot = cap;
    }
    for (id, &v) in &t.prog.0 {
        let (i, cap) = tech_slot(id)?;
        let slot = &mut points[i / 9][i % 9];
        if *slot != 0 || v == 0 || v >= cap {
            return None;
        }
        *slot = v;
    }
    let active = if t.act.is_empty() {
        None
    } else {
        Some(tech_slot(&t.act)?.0)
    };
    let state = json!({"progress":points,"active":active});
    serde_json::from_value::<Council>(state.clone())
        .ok()?
        .valid()
        .then_some(state)
}

// L74625–38, L74651–67. The old transit400 identifier survived the
// target increase; the Rust contract has the same ordinal.
fn jobs(t: &Jobs, day: u32) -> Option<Value> {
    const IDS: [&str; 11] = [
        "steel40",
        "steel80",
        "trade1200",
        "trade3000",
        "transit150",
        "transit400",
        "happy70",
        "happy80",
        "techC6",
        "ct_steel60",
        "ct_fuel80",
    ];
    let index = |id: &str| IDS.iter().position(|&s| s == id);
    let mut complete = 0u16;
    if let Some(done) = &t.done {
        for name in &done.0 {
            let bit = 1u16 << index(name)?;
            if complete & bit != 0 {
                return None;
            }
            complete |= bit;
        }
    }
    let current = if let Some(id) = t.act.as_deref().filter(|s| !s.is_empty()) {
        let i = index(id)?;
        let start = t.st?;
        let progress = if (4..8).contains(&i) { t.hold } else { t.acc }.unwrap_or(0);
        if !(1..=day).contains(&start)
            || complete & (1 << i) != 0
            || !(0..=100_000_000).contains(&progress)
        {
            return None;
        }
        json!({"index":i,"progress":progress,"start":start})
    } else {
        Value::Null
    };
    Some(
        json!({"commission":current,"completed":complete,"round":t.n.unwrap_or(0).min(10_000_000)}),
    )
}

fn plan(key: u8, old: i32, target: i32, day: u32, row: Option<&Program>) -> Option<Value> {
    let max = policy_days(key).checked_mul(1000)?;
    if max == 0 || old == target {
        return None;
    }
    let started = row.map_or(day, |p| p.created);
    if started == 0 || started > day {
        return None;
    }
    let pending = row.is_some_and(|p| p.status == "implementing");
    let live = if pending {
        0
    } else {
        row.and_then(|p| p.activated)
            .unwrap_or(started)
            .clamp(started, day)
    };
    let work = if pending {
        ((row?.work.unwrap_or(0.) * 1000.).round() as u32).min(max - 1)
    } else {
        max
    };
    // T793 L107031/34 stores raw work in addition to capped progress.
    // A completed programme can overshoot by at most one daily increment.
    let completed_work = row
        .filter(|_| live > 0)
        .and_then(|p| p.work)
        .map(|days| (days * 1000.).round() as u32)
        .filter(|v| (max * 999 / 1000..=max + 1000).contains(v));
    let next = row
        .and_then(|p| p.next_review)
        .filter(|&n| live > 0 && n >= live && n <= day + 10000)
        .unwrap_or(0);
    let verdict = match row.and_then(|p| p.verdict.as_deref()) {
        _ if pending => 0,
        Some("success") => 1,
        Some("partial") => 2,
        Some("fail") => 3,
        Some("indeterminate") => 4,
        _ => 0,
    };
    let confidence =
        (row.and_then(|p| p.confidence).unwrap_or(0.).clamp(0., 1.) * 100.).round() as u8;
    let reviews = if pending {
        0
    } else {
        row.and_then(|p| p.review_index).unwrap_or(0).min(4)
    };
    Some(
        json!({"old":old,"target":target,"work":work,"started":started,"live":live,"next":next,
        "completed_work":completed_work,"reviews":reviews,"baseline":0,"delta":0,"verdict":verdict,"confidence":confidence,
        "shock":row.is_some_and(|p|p.shocks.unwrap_or(0)>0),"retained":live>0&&next==0}),
    )
}

pub(super) fn restore(src: &Lab, s: &mut State) -> Result<(), String> {
    let day = src.day;
    let mut data = src
        .tech343
        .as_ref()
        .and_then(technology)
        .unwrap_or_else(|| json!({}));
    if let Some(j) = src.cms385.as_ref().and_then(|q| jobs(q, day)) {
        data.as_object_mut()
            .unwrap()
            .extend(j.as_object().unwrap().clone());
    }
    data["specialty"] = json!(
        ["ind", "green", "edu", "hub"]
            .iter()
            .position(|k| Some(*k) == src.spec386.as_deref())
    );
    data["last_day"] = json!(day);
    let mut plans = BTreeMap::new();
    let mut changed = BTreeMap::new();
    // L106140 and L107036: old saves only contain the effective switches.
    if let Some(pol) = &src.pol {
        for (name, v) in &pol.0 {
            let Some(key) = policy_index(name).filter(|&k| k < 29) else {
                continue;
            };
            let old = if key < 3 { 100 } else { 0 };
            if let Some(target) = v.read(key)
                && let Some(q) = plan(key, old, target, day, None)
            {
                plans.insert(key, q);
            }
        }
    }
    if let Some(policies) = src.p504.as_ref().filter(|p| p.v == 1) {
        for p in &policies.programs.0 {
            let Some(key) = policy_index(&p.key) else {
                continue;
            };
            if !(1..=day).contains(&p.created) {
                continue;
            }
            // T793 L107016/31. Approval starts implementation, not
            // cooldown. Activation is the fallback for cities without aiv470.
            if key < 29
                && p.kind == "policy"
                && p.status != "implementing"
                && let Some(d) = p.activated.filter(|d| (p.created..=day).contains(d))
            {
                let c = changed.entry(key).or_insert(0u32);
                *c = (*c).max(d);
            }
            if !matches!(
                p.status.as_str(),
                "implementing" | "active" | "review" | "adjusted"
            ) {
                continue;
            }
            let (old, target) = if key < 29 && p.kind == "policy" {
                let Some(a) = p.old.as_ref().and_then(|v| v.read(key)) else {
                    continue;
                };
                let Some(b) = p.target.as_ref().and_then(|v| v.read(key)) else {
                    continue;
                };
                (a, b)
            } else if key >= 29
                && matches!(
                    p.kind.as_str(),
                    "social505" | "cap506" | "inn507" | "gpn508" | "mob509"
                )
            {
                (0, 1)
            } else {
                continue;
            };
            if let Some(q) = plan(key, old, target, day, Some(p)) {
                plans.insert(key, q);
            }
        }
        if let Some(log) = &policies.ledger {
            let mut history: Vec<_> = log
                .0
                .iter()
                .rev()
                .filter(|r| (1..=day).contains(&r.d))
                .take(32)
                .map(|r| {
                    let message: String = r
                        .text
                        .chars()
                        .filter(|ch| !ch.is_control())
                        .take(104)
                        .collect();
                    format!("第 {} 天 · {}", r.d, message)
                })
                .collect();
            history.reverse();
            data["history"] = json!(history);
        }
    }
    // L91578/86, L105885, L106121. The recorded last change also
    // covers reversals, absent programmes and earlier effective settings.
    if let Some(last) = src.aiv470.as_ref().and_then(|m| m.pl.as_ref()) {
        for (id, &value) in &last.0 {
            let Some(key) = policy_index(id).filter(|&k| k < 29) else {
                continue;
            };
            if let Some(d) = u32::try_from(value).ok().filter(|d| (1..=day).contains(d)) {
                changed.insert(key, d);
            }
        }
    }
    // L105875 and L106129. Funding between half and one and a half.
    if let Some(sb) = &src.sb {
        data["budget"] = json!(super::SERVICES.map(|id| {
            let level = sb.0.get(id).copied().unwrap_or(1.).clamp(0.5, 1.5);
            ((level - 1.) * 10.).round() as i8
        }));
    }
    data["plans"] = json!(plans);
    data["last_changes"] = json!(changed);
    s.council = serde_json::from_value(data).map_err(|_| "Lab 市政欄位無法還原")?;
    if !s.council.valid() {
        return Err("Lab 政策內容不合法".into());
    }
    s.council.sync(&mut s.town);
    Ok(())
}
