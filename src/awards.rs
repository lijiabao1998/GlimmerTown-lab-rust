//! Persistent city awards. Use stable identifiers so reorganizing the menu
//! or translating labels never changes an existing city's unlocked awards.
use crate::catalog;
use crate::sim::{Kind, Stats, Town};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Awards {
    unlocked: BTreeSet<String>,
    best_stars: u8,
}

impl Awards {
    /// Evaluate the day's closing figures. A single day can earn multiple awards.
    pub fn update(&mut self, t: &Town, s: &Stats, stars: u8, wins: &[bool; 8]) -> Option<String> {
        if t.sandbox {
            return None;
        }
        self.best_stars = self.best_stars.max(stars.min(5));
        let progress = Progress::measure(t, s, self.best_stars, wins);
        let mut new_titles = Vec::new();
        for &(id, title, _, qualifies) in RULES {
            if !self.unlocked.contains(id) && qualifies(&progress) {
                self.unlocked.insert(id.to_owned());
                new_titles.push(title);
            }
        }
        (!new_titles.is_empty()).then(|| format!("解鎖成就　{}", new_titles.join("、")))
    }

    pub fn entries(&self) -> Vec<(String, bool)> {
        RULES
            .iter()
            .map(|&(id, title, goal, _)| (format!("{title} · {goal}"), self.unlocked.contains(id)))
            .collect()
    }
}

// T793 counts these sixteen specific services. A newer or larger counterpart
// does not add another type, nor can two copies of the same service do so.
const SERVICES: [&str; 16] = [
    "fire",
    "police",
    "hospital",
    "school",
    "water",
    "clinic",
    "library",
    "post",
    "cemetery",
    "stad",
    "dump",
    "ambulance",
    "recycling",
    "fireStation2",
    "prison",
    "university",
];

#[derive(Default)]
struct Progress {
    population: i32,
    jobs: i32,
    happiness: i32,
    level: i32,
    cash: i32,
    day: u32,
    disasters: bool,
    best_stars: u8,
    wins: usize,
    roads: usize,
    bridges: usize,
    parks: usize,
    thermal: usize,
    factories: usize,
    services: u16,
    towers: usize,
    solar: usize,
    wind: usize,
    hubs: u8,
    universities: usize,
}

impl Progress {
    fn measure(t: &Town, s: &Stats, best_stars: u8, wins: &[bool; 8]) -> Self {
        let mut p = Self {
            population: s.pop,
            jobs: s.jobs,
            happiness: s.happy,
            level: s.rank,
            cash: t.cash,
            day: t.day,
            disasters: t.disasters,
            best_stars,
            wins: wins.iter().filter(|&&won| won).count(),
            ..Self::default()
        };
        // Visit only occupied anchors. Do not scan a million cells or count
        // every tile of a campus as a separate university.
        // Count actual 2×2 residential and commercial towers, excluding 3×3 complexes.
        p.towers = t.towers.values().filter(|&&size| size == 2).count();
        for i in t.occupied() {
            let cell = t.cells[i];
            if cell.kind.is_road() {
                p.roads += 1;
                if t.under(i).kind == Kind::Water {
                    p.bridges += 1;
                }
                continue;
            }
            match cell.kind {
                Kind::Park => p.parks += 1,
                Kind::Power => p.thermal += 1,
                Kind::Factory if cell.level > 0 => p.factories += 1,
                Kind::Tower => p.record_facility("water"),
                Kind::Project(id) => {
                    if let Some(entry) = catalog::ITEMS.get(usize::from(id)) {
                        p.record_facility(entry.id);
                    }
                }
                _ => {}
            }
        }
        p
    }

    fn record_facility(&mut self, id: &str) {
        if let Some(index) = SERVICES.iter().position(|&service| service == id) {
            self.services |= 1 << index;
        }
        match id {
            "solar" => self.solar += 1,
            "wind" => self.wind += 1,
            "university" => self.universities += 1,
            "station" => self.hubs |= 1,
            "port" => self.hubs |= 2,
            "airport" => self.hubs |= 4,
            "tramStation" => self.hubs |= 8,
            _ => {}
        }
    }
}

type Rule = (
    &'static str,
    &'static str,
    &'static str,
    fn(&Progress) -> bool,
);

#[rustfmt::skip]
static RULES: &[Rule] = &[
    ("bridge", "兩岸相連", "在水面鋪設 1 格道路", |p| p.bridges >= 1),
    ("park10", "街角綠意", "保有 10 座公園", |p| p.parks >= 10),
    ("plant3", "穩定供電", "保有 3 座火力發電廠", |p| p.thermal >= 3),
    ("rich", "財政充裕", "市庫達 $50,000", |p| p.cash >= 50_000),
    ("pop5k", "五千市民", "人口達 5,000", |p| p.population >= 5_000),
    ("year3", "第三年", "經營到第 1,080 天", |p| p.day >= 1_080),
    ("ind20", "生產線", "保有 20 棟已開發工廠", |p| p.factories >= 20),
    ("happy", "安居樂業", "人口達 500 且幸福度達 75%", |p| p.population >= 500 && p.happiness >= 75),
    ("metro1", "千人小鎮", "人口達 1,000", |p| p.population >= 1_000),
    ("metro2", "萬人之城", "人口達 10,000", |p| p.population >= 10_000),
    ("metro3", "都市圈", "人口達 100,000", |p| p.population >= 100_000),
    ("civic1", "小鎮初成", "城市升至 6 級", |p| p.level >= 6),
    ("civic2", "城區擴張", "城市升至 13 級", |p| p.level >= 13),
    ("civic3", "最高榮譽", "城市升至 26 級", |p| p.level >= 26),
    ("svc1", "社區日常", "同時提供 6 種指定公共服務", |p| p.services.count_ones() >= 6),
    ("svc2", "市民所需", "同時提供 11 種指定公共服務", |p| p.services.count_ones() >= 11),
    ("svc3", "全城照護", "同時提供 16 種指定公共服務", |p| p.services.count_ones() == 16),
    ("megabridge", "水上通途", "水面道路達 15 格", |p| p.bridges >= 15),
    ("parkland", "綠蔭遍城", "保有 30 座公園", |p| p.parks >= 30),
    ("roadnet", "縱橫街道", "道路達 400 格", |p| p.roads >= 400),
    ("megabucks", "百萬身家", "市庫達 $1,000,000", |p| p.cash >= 1_000_000),
    ("decade", "十年市政", "經營到第 3,650 天", |p| p.day >= 3_650),
    ("ecocity", "清新家園", "人口達 1,000 且沒有已開發工廠", |p| p.population >= 1_000 && p.factories == 0),
    ("starmax", "滿天星", "城市曾獲五星", |p| p.best_stars >= 5),
    ("saga1", "首場勝利", "通過 1 個場景", |p| p.wins >= 1),
    ("saga_all", "場景全制霸", "通過全部 8 個場景", |p| p.wins == 8),
    ("towertown", "高樓林立", "保有 5 棟 2×2 住宅塔或商業塔", |p| p.towers >= 5),
    ("greenenergy", "風光並濟", "太陽能、風力發電站各 3 座", |p| p.solar >= 3 && p.wind >= 3),
    ("transithub", "海陸空聯運", "同時有火車站、港口、機場、輕軌站", |p| p.hubs == 15),
    ("university_city", "大學城", "保有 2 所大學", |p| p.universities >= 2),
    ("resilient", "風雨同行", "啟用災害、天數達 200 且曾獲三星", |p| p.disasters && p.day >= 200 && p.best_stars >= 3),
    ("growthspurt", "快速移居", "前 60 天內人口達 200", |p| p.population >= 200 && p.day <= 60),
    ("frugal", "開源節流", "前 30 天內市庫達 $5,000", |p| p.cash >= 5_000 && p.day <= 30),
    ("jobsheaven", "招募盛況", "提供 3,000 個工作機會", |p| p.jobs >= 3_000),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Cell;

    fn qualifies(id: &str, p: &Progress) -> bool {
        let (_, _, _, condition) = RULES.iter().find(|r| r.0 == id).unwrap();
        condition(p)
    }

    #[test]
    fn stable_ids_and_inclusive_deadlines() {
        let ids: BTreeSet<_> = RULES.iter().map(|r| r.0).collect();
        assert_eq!(ids.len(), 34);
        assert_eq!(Awards::default().entries().len(), ids.len());
        let mut p = Progress {
            population: 200,
            cash: 5_000,
            day: 30,
            ..Progress::default()
        };
        assert!(qualifies("frugal", &p));
        p.day = 31;
        assert!(!qualifies("frugal", &p));
        p.day = 60;
        assert!(qualifies("growthspurt", &p));
        p.day = 61;
        assert!(!qualifies("growthspurt", &p));
    }

    #[test]
    fn services_and_hubs_require_distinct_types() {
        let mut p = Progress::default();
        for _ in 0..16 {
            p.record_facility("hospital");
        }
        assert!(!qualifies("svc1", &p));
        for id in SERVICES {
            p.record_facility(id);
        }
        assert!(qualifies("svc3", &p));
        assert!(!qualifies("university_city", &p));
        p.record_facility("university");
        assert!(qualifies("university_city", &p));
        for id in ["port", "tramStation", "airport", "grandStation"] {
            p.record_facility(id);
        }
        assert!(!qualifies("transithub", &p));
        p.record_facility("station");
        assert!(qualifies("transithub", &p));
    }

    #[test]
    fn sandbox_and_saved_best_rating() {
        let mut town = Town::blank();
        let stats = town.stats();
        let mut awards = Awards::default();
        town.sandbox = true;
        assert!(awards.update(&town, &stats, 5, &[true; 8]).is_none());
        assert!(awards.unlocked.is_empty());
        town.sandbox = false;
        town.day = 199;
        town.disasters = true;
        assert!(awards.update(&town, &stats, 3, &[true; 8]).is_some());
        assert!(awards.unlocked.contains("saga1"));
        assert!(awards.unlocked.contains("saga_all"));
        assert!(!awards.unlocked.contains("starmax"));
        assert!(!awards.unlocked.contains("resilient"));
        let save = serde_json::to_vec(&awards).unwrap();
        let mut restored: Awards = serde_json::from_slice(&save).unwrap();
        town.day = 200;
        assert!(restored.update(&town, &stats, 1, &[true; 8]).is_some());
        assert!(restored.unlocked.contains("resilient"));
        assert!(restored.update(&town, &stats, 1, &[true; 8]).is_none());
    }

    #[test]
    fn count_only_developed_factories_and_merged_towers() {
        let mut town = Town::blank();
        let stats = town.stats();
        for y in 0..2 {
            for x in 0..10 {
                town.cells[y * town.n + x] = Cell {
                    kind: Kind::Home,
                    level: 3,
                };
            }
        }
        for root in (0..10).step_by(2) {
            town.towers.insert(root, 2);
        }
        town.cells[10] = Cell {
            kind: Kind::Factory,
            level: 0,
        };
        let count = |t: &Town| Progress::measure(t, &stats, 0, &[false; 8]);
        let p = count(&town);
        assert_eq!(p.factories, 0);
        assert!(qualifies("towertown", &p));
        town.towers.remove(&8);
        town.towers.insert(80, 3);
        town.cells[10].level = 1;
        let p = count(&town);
        assert_eq!(p.factories, 1);
        assert_eq!(p.towers, 4);
    }
}
