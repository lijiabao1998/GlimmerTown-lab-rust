//! Samples residents independently from population accounting. Their histories
//! never consume the town's random stream or create extra workers or shoppers.
mod motion;
mod panel;
mod steward;
pub(crate) use transit::RouteImport;
mod transit;

use crate::{
    catalog::{self, Class},
    sim::{Kind, Stats, Town},
};
pub use panel::Ledger;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
use transit::{Mode, Network};

const SAMPLE_LIMIT: usize = 48;
const FEED_LIMIT: usize = 120;
const HISTORY_LIMIT: usize = 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum Event {
    Birth,
    School,
    Hire,
    Lost,
    Retire,
    Death,
    Shop,
    Pay,
    Leave,
}
impl Event {
    fn label(self) -> &'static str {
        match self {
            Self::Birth => "出生／移入",
            Self::School => "入學",
            Self::Hire => "就業",
            Self::Lost => "失業",
            Self::Retire => "退休",
            Self::Death => "辭世",
            Self::Shop => "消費",
            Self::Pay => "收入",
            Self::Leave => "遷出",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    day: u32,
    person: u32,
    kind: Event,
    detail: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Resident {
    id: u32,
    name: String,
    home: usize,
    work: Option<usize>,
    age: u8,
    profession: String,
    departed: Option<u32>,
    log: VecDeque<Record>,
    commute: Vec<usize>,
    #[serde(skip)]
    motion: motion::Motion,
}

impl Resident {
    fn status(&self) -> &'static str {
        if self.departed.is_some() {
            return if self.age >= 82 {
                "已辭世"
            } else {
                "已遷出"
            };
        }
        match self.age {
            0..=6 => "幼兒",
            7..=17 => "學生",
            65.. => "退休",
            _ if self.work.is_some() => "就業",
            _ => "待業",
        }
    }
    fn note(
        &mut self,
        feed: &mut VecDeque<Record>,
        day: u32,
        kind: Event,
        detail: impl Into<String>,
    ) {
        let r = Record {
            day,
            person: self.id,
            kind,
            detail: detail.into(),
        };
        if self.log.len() == HISTORY_LIMIT {
            self.log.pop_front();
        }
        self.log.push_back(r.clone());
        if feed.len() == FEED_LIMIT {
            feed.pop_front();
        }
        feed.push_back(r);
    }
    fn hire(&mut self, work: usize, town: &Town) {
        self.work = Some(work);
        let titles = match class(town.cells[work].kind) {
            Some(Class::Industry) => ["品保員", "技師", "工務員"],
            Some(Class::Office) => ["出納員", "程式設計師", "企劃"],
            _ => ["店員", "烘焙師", "採購員"],
        };
        self.profession = titles[(self.id % 3) as usize].into();
    }
}

// A stable hash allows save / restore to preserve the next selected resident.
fn pick(seed: u32, day: u32, tag: u32, n: usize) -> usize {
    let mut x = seed ^ day.wrapping_mul(0x9e37_79b9) ^ tag.wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    (x ^ (x >> 16)) as usize % n.max(1)
}

fn class(k: Kind) -> Option<Class> {
    match k {
        Kind::Project(id) => Some(catalog::get(id).class),
        Kind::Home => Some(Class::Housing),
        Kind::Shop => Some(Class::Commerce),
        Kind::Office => Some(Class::Office),
        Kind::Factory => Some(Class::Industry),
        _ => None,
    }
}

// Basic zones can house residents and staff businesses on electricity alone.
// The water penalty affects capacity, not whether the parcel exists.
fn active_site(t: &Town, s: &Stats, i: usize) -> bool {
    s.served[i]
        || (s.powered.contains(&i)
            && matches!(
                t.cells[i].kind,
                Kind::Home | Kind::Shop | Kind::Factory | Kind::Office
            ))
}

fn places(town: &Town, stats: &Stats) -> (Vec<usize>, Vec<usize>) {
    let mut homes = Vec::new();
    let mut work = Vec::new();
    for i in town.occupied() {
        let tile = town.cells[i];
        if !active_site(town, stats, i)
            || (tile.level == 0 && !matches!(tile.kind, Kind::Project(_)))
        {
            continue;
        }
        match class(tile.kind) {
            Some(Class::Housing) => homes.push(i),
            Some(Class::Commerce | Class::Office | Class::Industry) => work.push(i),
            _ => {}
        }
    }
    homes.sort_unstable();
    work.sort_unstable();
    (homes, work)
}

fn sample(id: u32, seed: u32, home: usize) -> Resident {
    let family = [
        "鄭", "何", "朱", "徐", "蔡", "江", "林", "田", "高", "葉", "程", "柳", "張", "卓", "王",
        "何", "余", "陶", "彭", "吳", "李", "杜", "宋", "金", "孫", "唐",
    ];
    let given = [
        "明禾", "織安", "嘉玉", "雲", "德成", "亞亭", "又倫", "展榮", "嘉玲", "尚禹", "一凡",
        "心瑜", "玉真", "欣文", "若凡", "彥志", "芸", "宜青", "俊賢", "允禎", "宥庭", "友信",
        "孟書", "芝言", "廷中", "春慧", "子晴", "采柔", "文達", "廷嘉", "思涵", "淑華",
    ];
    let name = format!(
        "{}{}",
        family[pick(seed, id, 1, family.len())],
        given[pick(seed, id, 2, given.len())]
    );
    Resident {
        id,
        name,
        home,
        work: None,
        age: 6 + pick(seed, id, 3, 74) as u8,
        profession: String::new(),
        departed: None,
        log: VecDeque::new(),
        commute: Vec::new(),
        motion: motion::Motion::default(),
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Life {
    people: Vec<Resident>,
    feed: VecDeque<Record>,
    next_id: u32,
    last_day: u32,
    network: Network,
}

impl Life {
    pub fn validate(&self, n: usize) -> bool {
        if !(1..=1000).contains(&n) {
            return false;
        }
        let size = n * n;
        let mut ids = BTreeSet::new();
        let valid = |r: &Record| r.day <= self.last_day && r.detail.len() <= 240;
        self.network.validate(size)
            && self.feed.len() <= FEED_LIMIT
            && self.people.len() <= SAMPLE_LIMIT + FEED_LIMIT
            && self.people.iter().filter(|r| r.departed.is_none()).count() <= SAMPLE_LIMIT
            && self.people.iter().all(|r| {
                r.id != 0
                    && r.id <= self.next_id
                    && ids.insert(r.id)
                    && r.home < size
                    && r.work.is_none_or(|w| w < size)
                    && r.age <= 82
                    && r.departed.is_none_or(|d| d <= self.last_day)
                    && r.name.len() <= 40
                    && r.profession.len() <= 40
                    && r.log.len() <= HISTORY_LIMIT
                    && r.log.iter().all(|e| e.person == r.id && valid(e))
                    && r.commute.len() <= size + 2
                    && r.commute.iter().all(|&t| t < size)
            })
            && self
                .feed
                .iter()
                .all(|r| ids.contains(&r.person) && valid(r))
    }
    pub fn tick(&mut self, town: &Town, stats: &Stats) {
        self.network.update(town, stats);
        let day = town.day;
        if self.last_day == day {
            return;
        }
        self.last_day = day;
        let (homes, jobs) = places(town, stats);
        let cap = SAMPLE_LIMIT.min(stats.pop.max(0) as usize / 8);
        let mut count = 0usize;
        for p in &mut self.people {
            if p.departed.is_some() {
                continue;
            }
            if homes.binary_search(&p.home).is_err() || count >= cap {
                p.departed = Some(day);
                p.work = None;
                p.commute.clear();
                p.note(
                    &mut self.feed,
                    day,
                    Event::Leave,
                    "離開原來的住處，搬出小鎮",
                );
                continue;
            }
            if p.work.is_some_and(|w| jobs.binary_search(&w).is_err()) {
                p.work = None;
                p.commute.clear();
                p.profession.clear();
                p.note(
                    &mut self.feed,
                    day,
                    Event::Lost,
                    "原職場停業，正在尋找新工作",
                );
            }
            if day.is_multiple_of(40) {
                p.age = p.age.saturating_add(1);
                match p.age {
                    7 => p.note(&mut self.feed, day, Event::School, "背上書包，開始上學"),
                    65 => {
                        p.work = None;
                        p.commute.clear();
                        p.note(&mut self.feed, day, Event::Retire, "告別職場，開始退休生活");
                    }
                    82.. => {
                        p.departed = Some(day);
                        p.work = None;
                        p.commute.clear();
                        p.note(
                            &mut self.feed,
                            day,
                            Event::Death,
                            "在小鎮度過最後一個生日，享年 82 歲",
                        );
                        continue;
                    }
                    _ => {}
                }
            }
            count += 1;
        }
        if count < cap && !homes.is_empty() && self.next_id < u32::MAX {
            self.next_id += 1;
            let start = pick(town.seed, day, self.next_id, homes.len());
            let home = (0..homes.len().min(SAMPLE_LIMIT + 1))
                .map(|off| homes[(start + off) % homes.len()])
                .find(|&i| {
                    !self
                        .people
                        .iter()
                        .any(|p| p.departed.is_none() && p.home == i)
                })
                .unwrap_or(homes[start]);
            let mut p = sample(self.next_id, town.seed, home);
            p.note(
                &mut self.feed,
                day,
                Event::Birth,
                format!("登記入住第 {} 街區的住宅", home / town.n + 1),
            );
            self.people.push(p);
        }
        let mut active = Vec::new();
        for (ix, p) in self.people.iter_mut().enumerate() {
            if p.departed.is_some() {
                continue;
            }
            active.push(ix);
            if (18..65).contains(&p.age)
                && p.work.is_none()
                && !jobs.is_empty()
                && stats.jobs > 0
                && !p
                    .log
                    .back()
                    .is_some_and(|r| r.kind == Event::Lost && r.day == day)
            {
                let work = jobs[pick(town.seed, day, p.id, jobs.len())];
                p.hire(work, town);
                p.note(
                    &mut self.feed,
                    day,
                    Event::Hire,
                    format!(
                        "到 ({},{}) 擔任{}",
                        work % town.n + 1,
                        work / town.n + 1,
                        p.profession
                    ),
                );
            }
            if let Some(w) = p.work
                && (p.commute.is_empty()
                    || (day.wrapping_add(p.id)).is_multiple_of(7)
                    || p.commute
                        .iter()
                        .any(|&i| !town.cells[i].kind.is_road() || town.road_closed(i)))
            {
                p.commute = transit::walk(town, p.home, w);
            }
        }
        if !active.is_empty() {
            for off in 0..active.len().min(3) {
                let pos = (pick(town.seed, day, 589, active.len()) + off) % active.len();
                let p = &mut self.people[active[pos]];
                let (item, stock) = if (day.wrapping_add(off as u32)).is_multiple_of(2) {
                    ("糧食", town.food)
                } else {
                    ("日用品", town.goods)
                };
                let note = if stats.shops == 0 {
                    format!("附近還沒有商店可買{item}")
                } else if stock <= 0 {
                    format!("{item} 缺貨，這次沒買到")
                } else {
                    format!("到店裡採買{item}，城內存量 {stock}")
                };
                p.note(&mut self.feed, day, Event::Shop, note);
            }
            if day % 7 == 3 {
                for off in 0..active.len().min(2) {
                    let p = &mut self.people
                        [active[(pick(town.seed, day, 590, active.len()) + off) % active.len()]];
                    if p.age < 18 {
                        continue;
                    }
                    let (title, rate) = if p.age >= 65 {
                        ("年金", 60)
                    } else if p.work.is_some() {
                        (
                            "薪資",
                            if p.profession.chars().count() <= 2 {
                                110
                            } else {
                                90
                            },
                        )
                    } else {
                        ("零工收入", 95)
                    };
                    let amount = rate * (stats.rank / 5 + 1).clamp(1, 5)
                        + pick(town.seed, day, p.id, 40) as i32;
                    p.note(
                        &mut self.feed,
                        day,
                        Event::Pay,
                        format!("本週{title} ${amount}"),
                    );
                }
            }
        }
        // Keep a departed person's profile for as long as it is linked in the feed.
        let refs: BTreeSet<_> = self.feed.iter().map(|e| e.person).collect();
        self.people
            .retain(|p| p.departed.is_none() || refs.contains(&p.id));
    }
    pub fn refresh(&mut self, town: &Town, stats: &Stats) {
        self.network.update(town, stats);
        self.reroute(town, stats);
    }
    pub fn route_point(&mut self, id: &str, i: usize, town: &Town) -> Result<String, String> {
        let mode = Mode::parse(id).ok_or("請選擇交通路線")?;
        self.network.add_stop(mode, i, town)
    }
    pub fn settlement(&self, t: &Town) -> f64 {
        self.network.settlement(t)
    }
    pub fn revenue(&self) -> i32 {
        self.network.net()
    }
    pub fn riders(&self) -> i32 {
        self.network
            .lines
            .iter()
            .filter(|line| !line.paused && line.built && !line.path.is_empty())
            .flat_map(|line| line.riders)
            .sum()
    }
    #[cfg(test)]
    pub fn routes(&self) -> Vec<Vec<usize>> {
        self.network.paths()
    }
    pub fn map_routes(&self) -> impl Iterator<Item = (u8, &[usize], &[usize])> {
        self.network
            .lines
            .iter()
            .filter(|l| {
                !l.paused && l.built && l.fleet > 0 && l.stops.len() >= 2 && !l.path.is_empty()
            })
            .map(|l| (l.mode as u8, l.path.as_slice(), l.stations.as_slice()))
    }
    #[cfg(test)]
    pub fn map_commutes(&self) -> impl Iterator<Item = &[usize]> {
        self.people
            .iter()
            .filter(|p| !p.commute.is_empty())
            .map(|p| p.commute.as_slice())
    }
    pub(crate) fn trips(&self) -> impl Iterator<Item = (usize, Option<usize>, usize)> {
        self.people
            .iter()
            .filter(|p| p.departed.is_none() && (18..65).contains(&p.age))
            .map(|p| (p.home, p.work, p.commute.len()))
    }
    #[cfg(test)]
    pub fn commutes(&self) -> Vec<Vec<usize>> {
        self.people
            .iter()
            .filter(|p| !p.commute.is_empty())
            .map(|p| p.commute.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_life_and_its_obituary_are_linked_and_bounded() {
        let mut town = Town::new();
        let mut life = Life::default();
        life.tick(&town, &town.stats());
        assert_eq!(life.people.len(), 1);
        assert_eq!(life.feed.front().unwrap().kind, Event::Birth);
        let id = life.people[0].id;
        life.people[0].age = 81;
        town.day = 40;
        life.tick(&town, &town.stats());
        assert!(
            life.feed
                .iter()
                .any(|e| e.kind == Event::Death && e.person == id)
        );
        assert_eq!(life.people[0].departed, Some(40));
        for d in 41..220 {
            town.day = d;
            life.tick(&town, &town.stats());
        }
        assert!(life.feed.len() <= FEED_LIMIT);
        assert!(life.validate(town.n));
        let data = serde_json::to_vec(&life).unwrap();
        let saved: Life = serde_json::from_slice(&data).unwrap();
        assert!(saved.validate(town.n));
        assert_eq!(saved.feed.len(), life.feed.len());
        assert_eq!(saved.commutes(), life.commutes());
    }
    #[test]
    fn no_duplicate_on_same_day_and_no_out_of_map_home() {
        let town = Town::new();
        let mut life = Life::default();
        let s = town.stats();
        life.tick(&town, &s);
        let before = life.feed.len();
        life.tick(&town, &s);
        assert_eq!(before, life.feed.len());
        life.people[0].home = town.n * town.n;
        assert!(!life.validate(town.n));
    }
}
