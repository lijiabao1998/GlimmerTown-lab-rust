//! T793 save rows 105867–105875, 105891. Rebuild only configured lines.
//! Paths, capacities, fares and passenger totals are never trusted from a save.
use super::{Lab, Limited};
use crate::{
    archive::State,
    catalog,
    life::RouteImport,
    sim::{Kind, Town},
};
use serde::{Deserialize, Deserializer, de};
use std::{collections::BTreeMap, fmt, marker::PhantomData};

#[derive(Deserialize)]
pub(super) struct Bus {
    f: Option<i32>,
    s: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Rail {
    i: usize,
    s: Limited<usize, 10>,
    f: Option<i32>,
}

// T793 106164–106166: only missing fields trigger historical auto-seeding.
// An explicit null is the current representation of an empty network.
#[derive(Default)]
pub(super) enum Lines {
    #[default]
    Legacy,
    Saved(Option<Limited<Rail, 6>>),
}
impl<'de> Deserialize<'de> for Lines {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Option::deserialize(d).map(Self::Saved)
    }
}

#[derive(Deserialize)]
pub(super) struct Metro {
    n: Limited<[usize; 2], 10>,
    t: Option<i32>,
    u: Option<u8>,
    g: Option<String>,
    fp: Option<String>,
    sp: Option<String>,
    r: Option<Limited<u8, 9>>,
    gs: Option<String>,
    su: Option<Limited<(String, u8), 4096>>,
}

#[derive(Deserialize)]
struct Timetable {
    s: Option<String>,
    p: Option<String>,
}

pub(super) struct Table<T, const N: usize>(pub(super) BTreeMap<String, T>);
impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for Table<T, N> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read<T, const N: usize>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const N: usize> de::Visitor<'de> for Read<T, N> {
            type Value = Table<T, N>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("bounded transit settings")
            }
            fn visit_map<M: de::MapAccess<'de>>(self, mut m: M) -> Result<Self::Value, M::Error> {
                let mut table = BTreeMap::new();
                while let Some(key) = m.next_key::<String>()? {
                    if key.len() > 80 || table.len() >= N || table.contains_key(&key) {
                        return Err(de::Error::custom("invalid or repeated transit key"));
                    }
                    table.insert(key, m.next_value()?);
                }
                Ok(Table(table))
            }
        }
        d.deserialize_map(Read::<T, N>(PhantomData))
    }
}

#[derive(Deserialize)]
pub(super) struct Operations {
    v: u8,
    l: Option<Table<Timetable, 64>>,
    s: Option<Table<u8, 4096>>,
}

const MODES: [&str; 4] = ["bus", "tram", "rail", "metro"];
const SCHEDULES: [&str; 5] = ["balanced", "commuter", "allDay", "night", "economy"];
const DEFAULTS: [usize; 4] = [0, 2, 1, 0];

fn service(code: Option<&str>) -> usize {
    match code {
        Some("eco") => 0,
        Some("dense" | "freq") => 2,
        _ => 1,
    }
}

fn coordinate(key: &str, n: usize) -> Option<usize> {
    let (x, y) = key.split_once(',')?;
    let (x, y) = (x.parse::<usize>().ok()?, y.parse::<usize>().ok()?);
    if x < n && y < n {
        Some(y * n + x)
    } else {
        None
    }
}

fn line(mode: usize, slot: usize, fleet: i32, stops: Vec<usize>) -> RouteImport {
    RouteImport {
        mode: mode as u8,
        slot,
        stops,
        built: true,
        grade: 0,
        schedule: DEFAULTS[mode],
        pattern: 0,
        fleet: fleet.clamp(0, 12),
        policy: 1,
        fare: 1,
        upgrade: 0,
        paused: false,
        bends: Vec::new(),
        grades: Vec::new(),
        halls: BTreeMap::new(),
    }
}

// T501 line keys use 1-based service ids. Ordinary station upgrades in the
// native simulation currently apply to a whole line; use its highest tier.
fn apply_ops(l: &mut RouteImport, ops: Option<&Operations>, n: usize) {
    let Some(ops) = ops.filter(|q| q.v == 1) else {
        return;
    };
    let mode = MODES[l.mode as usize];
    if let Some(q) = ops
        .l
        .as_ref()
        .and_then(|m| m.0.get(&format!("{mode}:{}", l.slot)))
    {
        if let Some(i) = SCHEDULES.iter().position(|s| Some(*s) == q.s.as_deref()) {
            l.schedule = i;
        }
        if l.mode >= 2 {
            l.pattern = match q.p.as_deref() {
                Some("express") => 1,
                Some("short") => 2,
                _ => 0,
            };
        }
    }
    let Some(stations) = &ops.s else {
        return;
    };
    if l.mode == 3 {
        for (key, &level) in &stations.0 {
            if let Some(i) = key
                .strip_prefix("metro|metro:")
                .and_then(|v| coordinate(v, n))
                && (1..=2).contains(&level)
            {
                let tier = l.halls.entry(i).or_default();
                *tier = (*tier).max(level);
            }
        }
    } else {
        for &i in &l.stops {
            if let Some(&tier) = stations.0.get(&format!("{mode}|{mode}:{i}"))
                && tier <= 2
            {
                l.upgrade = l.upgrade.max(tier);
            }
        }
    }
}

fn station(t: &Town, mode: usize, i: usize) -> bool {
    if mode == 0 {
        return t.cells[i].kind.is_road()
            && t.layers(i).iter().any(|&id| catalog::get(id).id == "bus");
    }
    let Kind::Project(id) = t.cells[i].kind else {
        return false;
    };
    let id = catalog::get(id).id;
    t.anchor(i) == i
        && if mode == 1 {
            id == "tramStation"
        } else {
            matches!(id, "station" | "grandStation" | "hsrStation")
        }
}

fn trim_stops(
    t: &Town,
    mode: usize,
    stops: &[usize],
    skipped: &mut usize,
) -> Result<Vec<usize>, String> {
    let mut keep = Vec::new();
    for &i in stops {
        if i >= t.cells.len() {
            return Err("交通站點超出地圖".into());
        }
        if !keep.contains(&i) && station(t, mode, i) {
            keep.push(i);
        } else {
            *skipped += 1;
        }
    }
    Ok(keep)
}

fn neighbors(i: usize, n: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % n, i / n);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < n).then_some(i + 1),
        (y > 0).then(|| i - n),
        (y + 1 < n).then_some(i + n),
    ]
    .into_iter()
    .flatten()
}

// T463 103148. Number connected components once, then use the lowest adjacent
// track index of each station. Never connect stations across a break.
fn legacy(t: &Town, mode: usize, out: &mut Vec<RouteImport>) {
    let Some(track) = catalog::find(if mode == 1 { "tram" } else { "rail" }) else {
        return;
    };
    let mut components = vec![0u32; t.cells.len()];
    let mut group = 0;
    let mut stack = Vec::new();
    for i in t.layered_sites() {
        if components[i] != 0 || !t.layers(i).contains(&track) {
            continue;
        }
        group += 1;
        components[i] = group;
        stack.push(i);
        while let Some(j) = stack.pop() {
            for k in neighbors(j, t.n) {
                if components[k] == 0 && t.layers(k).contains(&track) {
                    components[k] = group;
                    stack.push(k);
                }
            }
        }
    }
    if group == 0 {
        return;
    }
    let mut groups = BTreeMap::<u32, Vec<usize>>::new();
    for i in t.occupied().filter(|&i| station(t, mode, i)) {
        let Kind::Project(id) = t.cells[i].kind else {
            continue;
        };
        let size = catalog::get(id).size;
        let port = (0..size * size)
            .flat_map(|j| neighbors(i + j % size + j / size * t.n, t.n))
            .filter(|&q| components[q] != 0)
            .min();
        if let Some(j) = port {
            let stops = groups.entry(components[j]).or_default();
            if stops.len() < 10 {
                stops.push(i);
            }
        }
    }
    let mut groups: Vec<_> = groups.into_values().filter(|q| q.len() > 1).collect();
    groups.sort_unstable_by_key(|q| q[0]);
    for (slot, stops) in groups.into_iter().take(6).enumerate() {
        let fleet = if stops.len() == 2 { 1 } else { 2 };
        out.push(line(mode, slot + 1, fleet, stops));
    }
}

// 105867–105875 and 106126–106167. The slot is a stable line id, not an
// index into the compact array of active services.
pub(super) fn restore(source: &Lab, s: &mut State) -> Result<(), String> {
    let t = &s.town;
    let mut routes = Vec::new();
    let mut skipped = 0;
    for i in 0..8 {
        let config = source
            .bop468
            .as_ref()
            .and_then(|v| v.0.get(i))
            .and_then(Option::as_ref);
        let stops = source
            .bus_rt
            .as_ref()
            .and_then(|v| v.0.get(i))
            .and_then(Option::as_ref);
        let stops = trim_stops(t, 0, stops.map_or(&[], |q| q.0.as_slice()), &mut skipped)?;
        let default = if i < 3 { 2 } else { 0 };
        let mut r = line(0, i + 1, config.and_then(|v| v.f).unwrap_or(default), stops);
        r.policy = service(config.and_then(|v| v.s.as_deref()));
        apply_ops(&mut r, source.ops501.as_ref(), t.n);
        if !r.stops.is_empty()
            || r.fleet != default
            || r.policy != 1
            || r.schedule != 0
            || r.upgrade > 0
        {
            routes.push(r);
        }
    }
    for (mode, raw) in [(1, &source.tln463), (2, &source.rln463)] {
        let start = routes.len();
        match raw {
            Lines::Legacy => legacy(t, mode, &mut routes),
            Lines::Saved(None) => (),
            Lines::Saved(Some(data)) => {
                for entry in &data.0 {
                    if !(1..=6).contains(&entry.i) {
                        return Err("軌道路線編號超限".into());
                    }
                    let stops = trim_stops(t, mode, &entry.s.0, &mut skipped)?;
                    routes.push(line(mode, entry.i, entry.f.unwrap_or_default(), stops));
                }
            }
        }
        routes[start..].sort_unstable_by_key(|q| q.slot);
        for l in &mut routes[start..] {
            apply_ops(l, source.ops501.as_ref(), t.n);
        }
    }
    if let Some(metro) = &source.mln {
        for (slot, m) in metro.0.iter().enumerate() {
            if m.n.0.len() < 2 {
                skipped += 1;
                continue;
            }
            let mut stops = Vec::new();
            for &[x, y] in &m.n.0 {
                if x >= t.n || y >= t.n {
                    return Err("地鐵控制點超出地圖".into());
                }
                stops.push(y * t.n + x);
            }
            let fleet = m.t.filter(|&v| v != 0).unwrap_or(2).max(1);
            let mut r = line(3, slot + 1, fleet, stops);
            r.grade = match m.g.as_deref() {
                Some("auto") => 0,
                Some("underground") => 1,
                Some("elevated") => 2,
                _ if m.u == Some(1) => 1,
                _ => 2,
            };
            r.fare = match m.fp.as_deref() {
                Some("low") => 0,
                Some("high") => 2,
                _ => 1,
            };
            r.policy = service(m.sp.as_deref());
            if let Some(bends) = &m.r
                && bends.0.iter().all(|&v| v <= 1)
            {
                r.bends = bends.0.iter().map(|&v| v == 0).collect();
            }
            if let Some(gs) = &m.gs
                && gs.len() <= 65_536
            {
                r.grades = gs.as_bytes().to_vec();
            }
            if let Some(upgrades) = &m.su {
                for (key, level) in &upgrades.0 {
                    if let Some(i) = coordinate(key, t.n)
                        && (1..=2).contains(level)
                    {
                        r.halls.insert(i, *level);
                    }
                }
            }
            apply_ops(&mut r, source.ops501.as_ref(), t.n);
            routes.push(r);
        }
    }
    let count = routes.len();
    if count > 0 {
        s.life.restore_routes(&s.town, routes)?;
    }
    if count > 0 || skipped > 0 {
        s.town.events.push(format!(
            "交通配置 {count} 線，略過重複或失效站點與草稿 {skipped} 筆。路徑、載客量重新計算。"
        ));
    }
    Ok(())
}
