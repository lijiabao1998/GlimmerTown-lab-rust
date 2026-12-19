//! Progress is part of the city. Clock and simulation rates are independent.
use crate::sim::{Kind, Stats, Town};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Mode {
    #[default]
    Free,
    Campaign(usize),
    Challenge(usize),
    Editor,
    Custom,
}
pub const NAMES: [&str; 8] = [
    "拓荒立鎮",
    "黃金寶庫",
    "星耀之城",
    "幸福家園",
    "量入為出",
    "廢墟重生",
    "安全社區",
    "醫療健全",
];
pub const START: [i32; 8] = [3000, 2000, 3500, 3200, 1200, 1800, 3000, 3000];
pub const MISSIONS: [&str; 8] = [
    "人口 600 · 150 天",
    "金庫 15,000 · 220 天",
    "四星評鑑 · 300 天",
    "幸福 78% 連續 20 天 · 260 天",
    "150 天無欠債",
    "安置 500 人 · 180 天",
    "警力覆蓋 60% · 200 天",
    "醫療覆蓋 50% · 220 天",
];
const LIMITS: [u32; 8] = [170, 240, 320, 260, 151, 200, 220, 240];
const PRIZES: [i32; 8] = [1200, 1500, 2000, 1600, 1400, 1800, 1500, 1500];
pub const TRIALS: [&str; 3] = ["人口突破 1,000 人", "第 200 天起金庫達 5,000", "評鑑達三星"];
pub fn season(day: u32) -> usize {
    match day.saturating_sub(1) % 360 {
        0..100 => 0,
        100..200 => 1,
        200..300 => 2,
        _ => 3,
    }
}
pub fn stars(s: &Stats) -> u8 {
    if let Some(rating) = s.market.rating {
        return rating;
    }
    if s.pop == 0 {
        return 0;
    }
    let score = s.pop.min(2000) / 50 + s.happy / 3 + (s.health + s.education + s.safety) / 10
        - (s.pollution + s.traffic) / 12;
    [0, 25, 42, 59, 77].iter().filter(|&&n| score >= n).count() as u8
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Goal {
    pub mode: Mode,
    pub start: u32,
    pub held: u32,
    #[serde(default)]
    pub held_day: Option<u32>,
    pub best: u8,
    pub outcome: i8,
    pub target: i32,
    pub days: u32,
    #[serde(default)]
    pub rule: u8,
    #[serde(default = "funds")]
    pub funds: i32,
    #[serde(default = "prize")]
    pub prize: i32,
}
pub const RULES: [&str; 7] = [
    "人口",
    "金庫",
    "星級",
    "幸福 78% 連續天數",
    "到期零負債",
    "警力覆蓋 %",
    "醫療覆蓋 %",
];
fn funds() -> i32 {
    3000
}
fn prize() -> i32 {
    1000
}
impl Default for Goal {
    fn default() -> Self {
        Self {
            mode: Mode::Free,
            start: 1,
            held: 0,
            held_day: None,
            best: 0,
            outcome: 0,
            target: 500,
            days: 200,
            rule: 0,
            funds: funds(),
            prize: prize(),
        }
    }
}
// T793 scenarioCoverage counts residential zone tiles, including undeveloped
// lots and each tile in a merged building. The city safety score mixes services.
fn residential_percent(town: &Town, s: &Stats, service: u32) -> i32 {
    let mut total = 0;
    let mut covered = 0;
    for i in town
        .occupied()
        .filter(|&i| town.cells[i].kind == Kind::Home)
    {
        let side = town.towers.get(&i).copied().unwrap_or(1);
        for dy in 0..side {
            for dx in 0..side {
                total += 1;
                let tile = i + dy * town.n + dx;
                if s.coverage
                    .get(&tile)
                    .is_some_and(|mask| mask & service != 0)
                {
                    covered += 1;
                }
            }
        }
    }
    covered * 100 / total.max(1)
}

impl Goal {
    fn happiness(&mut self, day: u32, happy: i32) -> i32 {
        if self.held_day != Some(day) {
            if self
                .held_day
                .is_some_and(|last| last.checked_add(1) != Some(day))
            {
                self.held = 0;
            }
            self.held = if happy >= 78 {
                self.held.saturating_add(1)
            } else {
                0
            };
            self.held_day = Some(day);
        }
        self.held as i32
    }

    pub fn valid(&self) -> bool {
        !matches!(self.mode, Mode::Campaign(8..) | Mode::Challenge(3..))
            && self.target > 0
            && self.rule < 7
            && (0..=1000000).contains(&self.prize)
            && (0..=1000000).contains(&self.funds)
            && self.days > 0
            && self.best <= 5
            && self.held < 1_000_000
            && (-1..=1).contains(&self.outcome)
    }
    pub fn title(&self) -> String {
        let prefix = match self.outcome {
            1 => "完成 · ",
            -1 => "未達成 · ",
            _ => "",
        };
        let detail = match self.mode {
            Mode::Free => "自由建設".into(),
            Mode::Editor => "編輯器 · 設定目標再試玩".into(),
            Mode::Campaign(i) => format!("{} · {}", NAMES[i], MISSIONS[i]),
            Mode::Challenge(i) => TRIALS[i].into(),
            Mode::Custom if self.rule == 4 => format!("{} 天內不破產，到期零負債", self.days),
            Mode::Custom => format!(
                "{} 天內{}達 {}",
                self.days, RULES[self.rule as usize], self.target
            ),
        };
        format!("{prefix}{detail}")
    }
    pub fn settle(&mut self, town: &mut Town, s: &Stats) -> Option<String> {
        if town.sandbox {
            return None;
        }
        self.best = self.best.max(stars(s));
        if self.outcome != 0 {
            return None;
        }
        let days = town.day.saturating_sub(self.start);
        let (won, lost, bonus) = match self.mode {
            Mode::Free | Mode::Editor => return None,
            Mode::Custom if self.rule == 4 => (
                days >= self.days && town.cash >= 0 && town.debt == 0,
                days >= self.days || town.cash < 0,
                self.prize,
            ),
            Mode::Custom => {
                let value = match self.rule {
                    0 => s.pop,
                    1 => town.cash,
                    2 => i32::from(self.best),
                    3 => self.happiness(town.day, s.happy),
                    5 => residential_percent(town, s, 1),
                    _ => residential_percent(town, s, 8),
                };
                (value >= self.target, days >= self.days, self.prize)
            }
            Mode::Challenge(i) => (
                [
                    s.pop >= 1000,
                    town.day >= 200 && town.cash >= 5000,
                    self.best >= 3,
                ][i],
                false,
                [1500, 2000, 2500][i],
            ),
            Mode::Campaign(i) => {
                let won = match i {
                    0 => s.pop >= 600,
                    1 => town.cash >= 15000,
                    2 => self.best >= 4,
                    3 => self.happiness(town.day, s.happy) >= 20,
                    4 => days >= 150 && town.cash >= 0 && town.debt == 0,
                    5 => s.pop >= 500,
                    6 => residential_percent(town, s, 1) >= 60,
                    _ => residential_percent(town, s, 8) >= 50,
                };
                (
                    won,
                    days >= LIMITS[i] || (i == 4 && town.cash < 0),
                    PRIZES[i],
                )
            }
        };
        if won {
            self.outcome = 1;
            town.cash = town.cash.saturating_add(bonus);
            Some(format!("{}   獎金 +{bonus}", self.title()))
        } else if lost {
            self.outcome = -1;
            Some(self.title())
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_season_boundaries() {
        assert_eq!(
            [1, 100, 101, 200, 201, 300, 301, 360, 361].map(season),
            [0, 0, 1, 1, 2, 2, 3, 3, 0]
        );
    }
    #[test]
    fn payout_once_and_loss_deadline() {
        let mut t = Town::new();
        let mut s = t.stats();
        s.pop = 600;
        let mut g = Goal {
            mode: Mode::Campaign(0),
            ..Default::default()
        };
        let cash = t.cash;
        assert!(g.settle(&mut t, &s).is_some());
        assert!(g.settle(&mut t, &s).is_none());
        assert_eq!(t.cash, cash + 1200);
        g = Goal {
            mode: Mode::Campaign(1),
            ..Default::default()
        };
        t.day = 241;
        g.settle(&mut t, &s);
        assert_eq!(g.outcome, -1);
    }
    #[test]
    fn happiness_must_be_consecutive() {
        let mut t = Town::new();
        let mut s = t.stats();
        s.happy = 78;
        let mut g = Goal {
            mode: Mode::Campaign(3),
            ..Default::default()
        };
        for _ in 0..19 {
            t.day += 1;
            g.settle(&mut t, &s);
        }
        s.happy = 77;
        t.day += 1;
        g.settle(&mut t, &s);
        assert_eq!(g.held, 0);
        s.happy = 78;
        for _ in 0..20 {
            t.day += 1;
            g.settle(&mut t, &s);
        }
        assert_eq!(g.outcome, 1);
    }

    fn paid_once(g: &mut Goal, t: &mut Town, s: &Stats, bonus: i32) {
        let before = t.cash;
        assert!(g.settle(t, s).is_some());
        assert_eq!((g.outcome, t.cash), (1, before + bonus));
        let mut loaded: Goal = serde_json::from_str(&serde_json::to_string(g).unwrap()).unwrap();
        assert!(loaded.settle(t, s).is_none());
        assert_eq!(t.cash, before + bonus);
    }

    #[test]
    fn challenge_thresholds_and_single_payout_after_reload() {
        for (i, bonus) in [1500, 2000, 2500].into_iter().enumerate() {
            let mut t = Town::new();
            let mut s = t.stats();
            s.pop = if i == 0 { 999 } else { 0 };
            let mut g = Goal {
                mode: Mode::Challenge(i),
                best: 2,
                ..Default::default()
            };
            t.day = 199;
            t.cash = 5000;
            assert!(g.settle(&mut t, &s).is_none());
            assert_eq!(t.cash, 5000);
            match i {
                0 => s.pop = 1000,
                1 => {
                    t.day = 200;
                    t.cash = 4999;
                    assert!(g.settle(&mut t, &s).is_none());
                    t.cash = 5000;
                }
                _ => g.best = 3,
            }
            t.sandbox = true;
            assert!(g.settle(&mut t, &s).is_none());
            t.sandbox = false;
            paid_once(&mut g, &mut t, &s, bonus);
        }
    }

    #[test]
    fn eight_campaign_deadlines_success_first_and_loss_is_final() {
        let limits = [170, 240, 320, 260, 151, 200, 220, 240];
        let bonuses = [1200, 1500, 2000, 1600, 1400, 1800, 1500, 1500];
        for (i, limit) in limits.into_iter().enumerate() {
            let mut t = Town::blank();
            for c in &mut t.cells[..10] {
                c.kind = Kind::Home;
            }
            let mut s = t.stats();
            let mut g = Goal {
                mode: Mode::Campaign(i),
                start: 19,
                ..Default::default()
            };
            t.day = g.start + limit - 1;
            t.debt = 120;
            s.pop = if i == 0 { 599 } else { 499 };
            s.happy = 0;
            s.health = 0;
            s.education = 0;
            s.safety = 0;
            t.cash = 14999;
            assert!(g.settle(&mut t, &s).is_none());
            t.day += 1;
            let mut lost = g.clone();
            assert!(lost.settle(&mut t, &s).is_some());
            assert_eq!((lost.outcome, t.cash), (-1, 14999));
            match i {
                0 => s.pop = 600,
                1 => t.cash = 15000,
                2 => g.best = 4,
                3 => {
                    g.held = 19;
                    s.happy = 78;
                }
                4 => {
                    t.debt = 0;
                    t.cash = 0;
                }
                5 => s.pop = 500,
                6 => s.coverage.extend((0..6).map(|j| (j, 1))),
                _ => s.coverage.extend((0..5).map(|j| (j, 8))),
            }
            assert!(lost.settle(&mut t, &s).is_none());
            paid_once(&mut g, &mut t, &s, bonuses[i]);
        }
    }

    #[test]
    fn debt_cash_floor_and_inclusive_due_day() {
        for (mode, due) in [(Mode::Campaign(4), 150), (Mode::Custom, 10)] {
            let mut t = Town::new();
            let s = t.stats();
            let mut g = Goal {
                mode,
                rule: 4,
                days: 10,
                ..Default::default()
            };
            t.cash = -1;
            let mut insolvent = g.clone();
            insolvent.settle(&mut t, &s);
            assert_eq!(insolvent.outcome, -1);
            t.cash = 0;
            t.day = g.start + due - 1;
            assert!(g.settle(&mut t, &s).is_none());
            t.day += 1;
            t.debt = 120;
            let mut owing = g.clone();
            owing.settle(&mut t, &s);
            assert_eq!(owing.outcome, if due == 10 { -1 } else { 0 });
            t.debt = 0;
            paid_once(&mut g, &mut t, &s, if due == 10 { 1000 } else { 1400 });
        }
    }

    #[test]
    fn custom_goals_use_residential_tiles_and_own_prize() {
        for rule in [0, 1, 2, 5, 6] {
            let mut t = Town::blank();
            let mut s = t.stats();
            let mut g = Goal {
                mode: Mode::Custom,
                rule,
                days: 10,
                target: 3,
                prize: 37,
                ..Default::default()
            };
            s.pop = 0;
            t.cash = 2;
            g.best = 2;
            s.safety = 100;
            s.health = 100;
            t.day = 10;
            assert!(g.settle(&mut t, &s).is_none());
            match rule {
                0 => s.pop = 3,
                1 => t.cash = 3,
                2 => g.best = 3,
                _ => {
                    g.target = 50;
                    t.cells[0].kind = Kind::Home;
                    t.cells[1].kind = Kind::Home;
                    s.coverage.insert(0, 2); // Fire coverage alone cannot satisfy police.
                    assert!(g.settle(&mut t, &s).is_none());
                    s.coverage.insert(0, if rule == 5 { 1 } else { 8 });
                }
            }
            t.day += 1;
            paid_once(&mut g, &mut t, &s, 37);
        }
    }

    #[test]
    fn custom_happiness_counts_distinct_consecutive_days() {
        let mut t = Town::new();
        let mut s = t.stats();
        let mut g = Goal {
            mode: Mode::Custom,
            rule: 3,
            target: 2,
            ..Default::default()
        };
        s.happy = 78;
        for day in [2, 2, 4] {
            t.day = day;
            assert!(g.settle(&mut t, &s).is_none());
            assert_eq!(g.held, 1);
        }
        t.day = 5;
        paid_once(&mut g, &mut t, &s, 1000);
    }
}
