use super::programs::{PROGRAMS, Program};
use super::*;

/// A pending change retains the previous setting until work has finished.
/// Daily work is recorded in thousandths to avoid save/load rounding drift.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Plan {
    pub old: i32,
    pub target: i32,
    pub work: u32,
    pub started: u32,
    pub live: u32,
    pub next: u32,
    pub reviews: u8,
    pub baseline: i32,
    pub delta: i32,
    pub verdict: u8,
    pub shock: bool,
    pub retained: bool,
}

impl Plan {
    pub fn percent(&self, spec: &Program) -> i32 {
        (self.work / (10 * spec.days)).min(100) as i32
    }

    pub fn status(&self, spec: &Program) -> String {
        if self.live == 0 {
            return format!("執行 {}%", self.percent(spec));
        }
        if self.retained {
            return "已保留".into();
        }
        match self.verdict {
            1 => "達標".into(),
            2 => "部分達標".into(),
            3 => "待調整".into(),
            4 => "資料不足".into(),
            _ => "觀察中".into(),
        }
    }
}

fn has_junction(t: &Town) -> bool {
    t.occupied().any(|i| {
        if !t.cells[i].kind.is_road() {
            return false;
        }
        let (x, y) = (i % t.n, i / t.n);
        [
            x > 0 && t.cells[i - 1].kind.is_road(),
            x + 1 < t.n && t.cells[i + 1].kind.is_road(),
            y > 0 && t.cells[i - t.n].kind.is_road(),
            y + 1 < t.n && t.cells[i + t.n].kind.is_road(),
        ]
        .into_iter()
        .filter(|v| *v)
        .count()
            >= 3
    })
}

impl Council {
    pub(super) fn valid_plans(&self) -> bool {
        self.plans.iter().all(|(&key, p)| {
            let Some(spec) = PROGRAMS.get(usize::from(key)) else {
                return false;
            };
            let valid = |v: i32| {
                if key < 3 {
                    (50..=200).contains(&v) && v % 10 == 0
                } else {
                    matches!(v, 0 | 1)
                }
            };
            valid(p.old)
                && valid(p.target)
                && p.work <= spec.days * 1000
                && p.started > 0
                && p.verdict <= 4
                && (p.live == 0 || (p.live >= p.started && p.work == spec.days * 1000))
                && (p.next == 0 || (p.live > 0 && p.next >= p.live))
        })
    }

    pub(super) fn setting(&self, key: u8) -> i32 {
        self.plans
            .get(&key)
            .map_or(if key < 3 { 100 } else { 0 }, |p| {
                if p.live == 0 { p.old } else { p.target }
            })
    }

    pub(super) fn commission_plan(&mut self, key: u8, change: i32, t: &mut Town, s: &Stats) {
        let spec = &PROGRAMS[usize::from(key)];
        let old = self.setting(key);
        if let Some(p) = self.plans.get(&key) {
            if p.live == 0 {
                self.decide(key, 2, t.day);
                return;
            }
            let remaining = p
                .started
                .saturating_add(spec.cooldown)
                .saturating_sub(t.day);
            if remaining > 0 {
                self.ui.note = format!("冷卻中，還需等候 {remaining} 天");
                return;
            }
            if key >= 29 {
                self.decide(key, 2, t.day);
                return;
            }
        }
        let target = if key < 3 {
            (old + change).clamp(50, 200)
        } else {
            1 - old
        };
        if old == target {
            self.ui.note = "稅率倍率只能在 50% 到 200% 之間調整".into();
            return;
        }
        if (29..35).contains(&key) && !has_junction(t) {
            self.ui.note = "道路方案至少需要一個三向或四向路口".into();
            return;
        }
        if (96..102).contains(&key) && self.plans.keys().all(|k| (96..102).contains(k)) {
            self.ui.note = "請先提出一項非參與類政策，才能啟動公民參與".into();
            return;
        }
        if !t.sandbox && spec.fee > 0 {
            if t.cash < spec.fee {
                self.ui.note = "市庫不足，無法支付啟動費".into();
                return;
            }
            t.cash -= spec.fee;
        }
        self.plans.insert(
            key,
            Plan {
                old,
                target,
                work: 0,
                started: t.day,
                live: 0,
                next: 0,
                reviews: 0,
                baseline: spec.metric.read(s, self.riders),
                delta: 0,
                verdict: 0,
                shock: false,
                retained: false,
            },
        );
        self.record(
            t.day,
            format!("已核准　{}　預計需要 {} 個工作日", spec.name, spec.days),
        );
    }

    pub(super) fn advance_plans(&mut self, t: &Town, s: &Stats, admin: u32) {
        // Without an individual staffing model, use the reference 78% staffing
        // assumption. Administrative buildings and deficits alter daily capacity.
        let capacity = 668
            + 45 * admin.min(4)
            + if t.cash < 0 {
                33
            } else if s.income < 0 {
                49
            } else {
                60
            };
        let mut messages = Vec::new();
        for (&key, p) in &mut self.plans {
            let spec = &PROGRAMS[usize::from(key)];
            if p.retained || t.day <= p.started {
                continue;
            }
            p.shock |= match spec.id {
                "insurance" => !t.incidents.is_empty(),
                "emergencyStockpile492" => t.food <= 0 || t.fuel <= 0,
                _ => true,
            };
            if p.live == 0 {
                let needed = spec.days * 1000;
                p.work = (p.work + capacity).min(needed);
                if p.work == needed {
                    p.live = t.day;
                    p.next = t.day.saturating_add(spec.checks[0]);
                    messages.push(format!("{}　調整生效", spec.name));
                }
            } else if p.next != 0 && t.day >= p.next {
                p.delta = spec.metric.read(s, self.riders).saturating_sub(p.baseline);
                let margin = (p.baseline.saturating_abs() / 50).max(1);
                p.verdict = if !p.shock {
                    4
                } else if p.delta >= margin {
                    1
                } else if p.delta <= -margin {
                    3
                } else {
                    2
                };
                p.reviews = p.reviews.saturating_add(1);
                p.next = spec
                    .checks
                    .get(usize::from(p.reviews))
                    .map_or(0, |d| p.live.saturating_add(*d));
                messages.push(format!(
                    "覆核　{}　{} {:+}　{}",
                    spec.name,
                    spec.metric.label(),
                    p.delta,
                    p.status(spec)
                ));
            }
        }
        for text in messages {
            self.record(t.day, text);
        }
    }

    pub(super) fn decide(&mut self, key: u8, action: u8, day: u32) {
        let Some(p) = self.plans.get_mut(&key) else {
            return;
        };
        let spec = &PROGRAMS[usize::from(key)];
        let note = match action {
            0 if p.live != 0 => {
                p.retained = true;
                p.next = 0;
                "保留現況"
            }
            1 if p.live != 0 => {
                p.retained = false;
                p.next = day.saturating_add(30);
                p.reviews = spec.checks.len() as u8;
                "延長觀察 30 天"
            }
            2 => {
                let pending = p.live == 0;
                if p.old == if key < 3 { 100 } else { 0 } {
                    self.plans.remove(&key);
                } else {
                    p.target = p.old;
                    p.old = if key < 3 { 100 } else { 0 };
                    p.retained = true;
                    p.live = day;
                    p.work = spec.days * 1000;
                    p.next = 0;
                }
                if pending {
                    "取消執行"
                } else {
                    "恢復原設定"
                }
            }
            _ => return,
        };
        self.record(day, format!("{}　{note}", spec.name));
    }

    pub(super) fn apply_plans(&self, e: &mut Effects) {
        let mut fees = 0.0_f32;
        for (&key, p) in &self.plans {
            let spec = &PROGRAMS[usize::from(key)];
            let current = self.setting(key);
            match key {
                0 => e.tax_r *= current as f32 / 100.0,
                1 => e.tax_c *= current as f32 / 100.0,
                2 => e.tax_i *= current as f32 / 100.0,
                _ if current != 0 => {
                    (spec.apply)(e);
                    fees += spec.daily as f32;
                }
                _ if key >= 29 && p.live == 0 => {
                    let progress = p.work as f32 / (spec.days * 1000) as f32;
                    fees += spec.daily as f32 * (0.35 + 0.65 * progress);
                }
                _ => {}
            }
        }
        e.daily_cost += fees.round() as i32;
    }
}
