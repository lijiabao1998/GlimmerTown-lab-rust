//! City research, specialization, commissions and policies.
//! Saved decisions live here. Effects are rebuilt on load and after a decision.
use crate::{
    catalog,
    sim::{Kind, Stats, Town},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod contracts;
mod panel;
mod policy;
mod programs;
pub(crate) use policy::streets::survey as junctions;

pub(crate) fn policy_index(name: &str) -> Option<u8> {
    programs::PROGRAMS
        .iter()
        .position(|p| p.id == name)
        .map(|i| i as u8)
}
pub(crate) fn policy_days(key: u8) -> u32 {
    programs::PROGRAMS
        .get(usize::from(key))
        .map_or(0, |p| p.days)
}
pub(crate) fn tech_slot(id: &str) -> Option<(usize, u16)> {
    TECH.iter()
        .position(|t| t.0 == id)
        .map(|i| (i, POINTS[i % 9]))
}
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug)]
pub struct Effects {
    pub tax_r: f32,
    pub tax_c: f32,
    pub tax_i: f32,
    pub build: f32,
    pub education: f32,
    pub transit: f32,
    pub fare: f32,
    pub growth: f32,
    pub points: f32,
    pub pollution: f32,
    pub power: f32,
    pub water: f32,
    pub fire: f32,
    pub crime: f32,
    pub tourism: f32,
    pub shipyard: f32,
    pub happy: i32,
    pub industry_demand: i32,
    pub daily_cost: i32,
    pub garbage: f32,
    pub insurance: bool,
    pub stockpile: bool,
    pub stimulus: bool,
    pub relief: bool,
    pub consumption: bool,
    pub tour_promo: bool,
    pub school_lunch: bool,
    pub water_conserve: bool,
    pub eco_reg: bool,
    pub critical_reserve: bool,
    pub reclaim: bool,
    pub pretreat: bool,
    pub sponge: bool,
    /// Funding of fire, police, health and schools in tenths above or
    /// below the normal level.
    pub budget: [i8; 4],
    pub(crate) street_settings: [Option<(usize, policy::streets::Settings)>; 52],
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            tax_r: 1.0,
            tax_c: 1.0,
            tax_i: 1.0,
            build: 1.0,
            education: 1.0,
            transit: 1.0,
            fare: 1.0,
            growth: 1.0,
            points: 1.0,
            pollution: 1.0,
            power: 1.0,
            water: 1.0,
            fire: 1.0,
            crime: 1.0,
            tourism: 1.0,
            shipyard: 1.0,
            happy: 0,
            industry_demand: 0,
            daily_cost: 0,
            garbage: 1.0,
            insurance: false,
            stockpile: false,
            stimulus: false,
            relief: false,
            consumption: false,
            tour_promo: false,
            school_lunch: false,
            water_conserve: false,
            eco_reg: false,
            critical_reserve: false,
            reclaim: false,
            pretreat: false,
            sponge: false,
            budget: [0; 4],
            street_settings: [None; 52],
        }
    }
}

#[derive(Clone, Default)]
struct Selection {
    tab: usize,
    route: usize,
    page: usize,
    review: usize,
    interactions: bool,
    arm: Option<u8>,
    note: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Council {
    // In each branch, stage 4 occupies two mutually exclusive slots.
    progress: [[u16; 9]; 4],
    active: Option<u8>,
    specialty: Option<u8>,
    commission: Option<contracts::Commission>,
    completed: u16,
    round: u32,
    plans: BTreeMap<u8, policy::Plan>,
    junctions: BTreeMap<usize, policy::streets::Settings>,
    // Keep the change date even after the player withdraws a live policy.
    last_changes: BTreeMap<u8, u32>,
    history: Vec<String>,
    last_day: u32,
    population: i32,
    research_bonus: u16,
    park_bonus: u8,
    riders: i32,
    trade_today: [i32; 2],
    /// T294. Funding of the four services, in tenths above or below normal.
    budget: [i8; 4],
    #[serde(skip)]
    pending_trade: Option<[i32; 2]>,
    #[serde(skip)]
    ui: Selection,
}

const COST: [i32; 9] = [400, 900, 1500, 2400, 2400, 3600, 5200, 7000, 9000];
const POINTS: [u16; 9] = [40, 55, 70, 85, 85, 100, 115, 130, 150];
const ROUTES: [&str; 4] = ["產業", "民生", "文教", "治理"];
const TECH: [(&str, &str, &str); 36] = [
    ("A1", "工序標準", "工業稅收 +4%"),
    ("A2", "貨運整合", "公共運能 +12%"),
    ("A3", "供應融資", "商業稅收 +4%"),
    ("A4a", "重工優先", "工業稅收 +8%　火災風險 +10%"),
    ("A4b", "低碳製程", "工業稅收 −2%　火災風險 −15%"),
    ("A5", "製程改善", "建築升級機率 +10%"),
    ("A6", "拓展外銷", "商業稅收 +5%"),
    ("A7", "產業園區", "工業需求 +10"),
    ("A8", "自動製造", "工業稅收 +6%"),
    ("B1", "社區議會", "幸福度 +1"),
    ("B2", "鄰里巡守", "犯罪風險 −8%"),
    ("B3", "防火網", "火災風險 −10%"),
    ("B4a", "社會保障", "幸福度 +2　每天支出 $10"),
    ("B4b", "商業自由", "商業稅收 +5%　犯罪風險 +5%"),
    ("B5", "簡化行政", "建造費 −5%"),
    ("B6", "社區保健", "幸福度 +1.5"),
    ("B7", "警務革新", "犯罪風險 −10%"),
    ("B8", "宜居社區", "幸福度 +2"),
    ("C1", "全民閱讀", "教育 +5%"),
    ("C2", "產學合作", "建築升級機率 +8%"),
    ("C3", "藝文基金", "商業稅收 +3%"),
    ("C4a", "專才培育", "教育 +15%　每天支出 $8"),
    ("C4b", "教育平權", "教育 +8%　幸福度 +1"),
    ("C5", "旅遊行銷", "公共運能 +8%"),
    ("C6", "學術協作網", "每天研究 +1"),
    ("C7", "創意社區", "幸福度 +1.5"),
    ("C8", "市政智庫", "建造費 −5%"),
    ("D1", "市政檔案館", "城市點數 +5%"),
    ("D2", "數位市政", "每天研究 +1"),
    ("D3", "市場融資", "商業稅收 +4%"),
    ("D4a", "工程統籌", "建造費 −10%"),
    ("D4b", "精準規劃", "城市點數 +10%"),
    ("D5", "研究特區", "每天研究 +2　另需 C6"),
    ("D6", "城市形象", "幸福度 +2"),
    ("D7", "學府聯盟", "教育 +10%"),
    ("D8", "市政革新", "幸福度 +3　另需已完成 30 項"),
];

const SPECIALTIES: [(&str, &str); 4] = [
    ("工業港灣", "工業稅收 +6%　造船收入 +25%　火災風險 +8%"),
    ("綠色家園", "火災風險 −10%　觀光 +15%　工業稅收 −8%"),
    (
        "教育研發",
        "教育 +8%　每天研究 +1　每天支出 $6 至 $40，隨人口增加",
    ),
    ("轉運都會", "公共運能 +12%　商業稅收 +3%　建造費 +5%"),
];

impl Council {
    fn points(&self, i: usize) -> u16 {
        self.progress[i / 9][i % 9]
    }

    fn done(&self, i: usize) -> bool {
        self.points(i) == POINTS[i % 9]
    }

    fn learned(&self) -> usize {
        (0..TECH.len()).filter(|&i| self.done(i)).count()
    }

    fn prerequisite(&self, i: usize) -> Result<(), &'static str> {
        let slot = i % 9;
        if matches!(slot, 3 | 4) {
            let other = i / 9 * 9 + 7 - slot;
            if self.points(other) > 0 || self.active == Some(other as u8) {
                return Err("已選另一條路線");
            }
        }
        let ready = match slot {
            0 => true,
            4 => self.done(i - 2),
            5 => self.done(i - 1) || self.done(i - 2),
            _ => self.done(i - 1),
        };
        if !ready {
            return Err("請先完成上階研究");
        }
        if i == 32 && !self.done(24) {
            return Err("還需 C6");
        }
        if i == 35 && self.learned() < 30 + usize::from(self.done(i)) {
            return Err("需先完成 30 項");
        }
        Ok(())
    }

    fn start(&mut self, i: usize, t: &mut Town) -> Result<(), &'static str> {
        if self.done(i) {
            return Err("已完成研究");
        }
        if self.active == Some(i as u8) {
            return Ok(());
        }
        self.prerequisite(i)?;
        let fee = if t.sandbox || self.points(i) > 0 {
            0
        } else {
            COST[i % 9]
        };
        if t.cash < fee {
            return Err("市庫不足，暫時無法啟動研究");
        }
        t.cash -= fee;
        self.active = Some(i as u8);
        Ok(())
    }

    fn speed(&self) -> u16 {
        1 + self.research_bonus
            + u16::from(self.done(24))
            + u16::from(self.done(28))
            + 2 * u16::from(self.done(32))
            + u16::from(self.specialty == Some(2))
    }

    fn record(&mut self, day: u32, text: String) {
        if self.history.len() >= 32 {
            self.history.remove(0);
        }
        self.history.push(format!("第 {day} 天　{text}"));
        self.ui.note = text;
    }

    /// Latch actual closing-day flows before the simulation changes its inventories.
    pub fn set_trade(&mut self, food_sales: i32, steel_used: i32) {
        self.pending_trade = Some([food_sales.max(0), steel_used.max(0)]);
    }

    pub fn set_riders(&mut self, riders: i32) {
        self.riders = riders.max(0);
    }

    pub(crate) fn budget(&self) -> [i8; 4] {
        self.budget
    }
    /// T294. More money widens the reach of a service, less money narrows it.
    pub(crate) fn fund(&mut self, service: usize, step: i8, t: &mut Town) {
        let level = &mut self.budget[service];
        *level = level.saturating_add(step).clamp(-5, 5);
        self.sync(t);
    }

    pub fn tick(&mut self, t: &mut Town, s: &Stats) {
        if self.last_day == t.day {
            return;
        }
        self.last_day = t.day;
        self.trade_today = self
            .pending_trade
            .take()
            .unwrap_or([s.food_sales.max(0), s.steel_used.max(0)]);
        self.population = s.pop;
        let mut admin = 0;
        self.research_bonus = 0;
        let mut homes = 0;
        let mut near_park = 0;
        let park_data = self.plans.contains_key(&12);
        for i in t.occupied() {
            if park_data && t.cells[i].kind == Kind::Home && t.cells[i].level > 0 {
                homes += 1;
                if s.coverage.get(&i).copied().unwrap_or_default() & 16 != 0 {
                    near_park += 1;
                }
            }
            let Kind::Project(key) = t.cells[i].kind else {
                continue;
            };
            let Some(entry) = catalog::ITEMS.get(usize::from(key)) else {
                continue;
            };
            match entry.id {
                "techpark" | "unicampus" | "megaproject" => self.research_bonus += 2,
                "institute" | "university" | "datacenter" => self.research_bonus += 1,
                "researchCampus" => self.research_bonus += 3,
                "adminCampus" => admin += 2,
                "civichall" | "civiccenter" => admin += 1,
                _ => {}
            }
            self.research_bonus = self.research_bonus.min(7);
            if !park_data && self.research_bonus == 7 && admin >= 4 {
                break;
            }
        }
        if let Some(id) = self.active {
            let i = usize::from(id);
            self.progress[i / 9][i % 9] = (self.points(i) + self.speed()).min(POINTS[i % 9]);
            if self.done(i) {
                self.active = None;
                self.record(t.day, format!("研究完成　{} {}", TECH[i].0, TECH[i].1));
            }
        }
        // Reference 92839 adds two points only to residences near parks.
        // The current city happiness statistic is rounded at city level.
        self.park_bonus = if homes > 0 {
            ((near_park * 2 + homes / 2) / homes) as u8
        } else {
            0
        };
        self.advance_plans(t, s, admin);
        self.settle(t, s);
        self.sync(t);
    }

    pub fn sync(&self, t: &mut Town) {
        let mut e = Effects::default();
        let mut joy = 0.0_f32;
        for (i, &(id, _, _)) in TECH.iter().enumerate() {
            if !self.done(i) {
                continue;
            }
            match id {
                "A1" => e.tax_i *= 1.04,
                "A2" => e.transit *= 1.12,
                "A3" | "D3" => e.tax_c *= 1.04,
                "A4a" => {
                    e.tax_i *= 1.08;
                    e.fire *= 1.10;
                }
                "A4b" => {
                    e.tax_i *= 0.98;
                    e.fire *= 0.85;
                }
                "A5" => e.growth *= 1.10,
                "A6" => e.tax_c *= 1.05,
                "A7" => e.industry_demand += 10,
                "A8" => e.tax_i *= 1.06,
                "B1" => joy += 1.0,
                "B2" => e.crime *= 0.92,
                "B3" => e.fire *= 0.90,
                "B4a" => {
                    joy += 2.0;
                    e.daily_cost += 10;
                }
                "B4b" => {
                    e.tax_c *= 1.05;
                    e.crime *= 1.05;
                }
                "B5" | "C8" => e.build *= 0.95,
                "B6" | "C7" => joy += 1.5,
                "B7" => e.crime *= 0.90,
                "B8" | "D6" => joy += 2.0,
                "C1" => e.education *= 1.05,
                "C2" => e.growth *= 1.08,
                "C3" => e.tax_c *= 1.03,
                "C4a" => {
                    e.education *= 1.15;
                    e.daily_cost += 8;
                }
                "C4b" => {
                    e.education *= 1.08;
                    joy += 1.0;
                }
                "C5" => e.transit *= 1.08,
                "D1" => e.points *= 1.05,
                "D4a" => e.build *= 0.90,
                "D4b" => e.points *= 1.10,
                "D7" => e.education *= 1.10,
                "D8" => joy += 3.0,
                _ => {} // Speed changes are applied when research advances.
            }
        }
        e.happy = joy.round() as i32;
        match self.specialty {
            Some(0) => {
                e.tax_i *= 1.06;
                e.shipyard *= 1.25;
                e.fire *= 1.08;
            }
            Some(1) => {
                e.fire *= 0.90;
                e.tourism *= 1.15;
                e.tax_i *= 0.92;
            }
            Some(2) => {
                e.education *= 1.08;
                e.daily_cost += (self.population.saturating_add(50) / 100).clamp(6, 40);
            }
            Some(3) => {
                e.transit *= 1.12;
                e.tax_c *= 1.03;
                e.build *= 1.05;
            }
            _ => {}
        }
        self.apply_plans(&mut e);
        e.budget = self.budget;
        for (slot, (&i, &settings)) in e.street_settings.iter_mut().zip(&self.junctions) {
            *slot = Some((i, settings));
        }
        if self.setting(12) != 0 {
            e.happy += i32::from(self.park_bonus);
        }
        t.policy = e;
    }

    pub fn valid(&self) -> bool {
        self.active.is_none_or(|v| {
            let i = usize::from(v);
            i < TECH.len() && !self.done(i) && self.prerequisite(i).is_ok()
        }) && self.specialty.is_none_or(|v| v < 4)
            && (0..TECH.len()).all(|i| {
                self.points(i) <= POINTS[i % 9]
                    && (self.points(i) == 0 || self.prerequisite(i).is_ok())
            })
            && self.park_bonus <= 2
            && self.research_bonus <= 7
            && self.population >= 0
            && self.riders >= 0
            && self.trade_today.iter().all(|&value| value >= 0)
            && self.budget.iter().all(|level| (-5..=5).contains(level))
            && self.valid_commission()
            && self.valid_plans()
            && self.history.len() <= 32
            && self.history.iter().all(|s| s.len() <= 512)
    }
}
