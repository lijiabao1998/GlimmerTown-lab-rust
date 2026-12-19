use super::programs::{PROGRAMS, Program};
use super::*;

#[path = "reviews.rs"]
mod reviews;
#[path = "streets.rs"]
pub(crate) mod streets;
use reviews::{Baseline, family, shock_observed};

/// A pending change retains the previous setting until work has finished.
/// Daily work is recorded in thousandths to avoid save/load rounding drift.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Plan {
    pub old: i32,
    pub target: i32,
    pub work: u32,
    /// T504 keeps the actual final instalment, even when it overshoots.
    /// Older native saves contain only the capped progress above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_work: Option<u32>,
    pub started: u32,
    pub live: u32,
    pub next: u32,
    pub reviews: u8,
    pub baseline: i32,
    pub delta: i32,
    pub verdict: u8,
    pub shock: bool,
    pub retained: bool,
    #[serde(default)]
    sample: Option<Baseline>,
    #[serde(default)]
    pub confidence: u8,
    #[serde(default)]
    pub score: i16,
    /// T504 L107030 stores score and confidence to three decimal places.
    /// Earlier Rust saves have only the two display values above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_milli: Option<[i16; 2]>,
    #[serde(default)]
    pub breached: bool,
    #[serde(default)]
    road: Option<streets::Rollout>,
    /// Ordered by the mayor. A failed review restores the old setting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
}

impl Plan {
    pub fn deployment(&self) -> Option<String> {
        self.road.as_ref().map(|q| {
            let (done, total, control) = q.counts();
            format!("路口 {done}/{total}　對照 {control}")
        })
    }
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

impl Council {
    pub(super) fn valid_plans(&self) -> bool {
        self.last_changes
            .iter()
            .all(|(&key, &day)| key < 29 && day > 0)
            && self.plans.iter().all(|(&key, p)| {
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
                    && p.target != p.old
                    && (key < 29 || (p.old == 0 && p.target == 1))
                    && p.road
                        .as_ref()
                        .is_none_or(|r| (29..35).contains(&key) && r.valid())
                    && p.review_milli.is_none_or(|[score, confidence]| {
                        p.reviews > 0
                            && (-2000..=2000).contains(&score)
                            && (0..=1000).contains(&confidence)
                            && score.abs_diff(p.score.saturating_mul(10)) <= 5
                            && (confidence - i16::from(p.confidence) * 10).abs() <= 5
                    })
                    && p.confidence <= 100
                    && (-200..=200).contains(&p.score)
                    && (!p.retained || p.next == 0)
                    && (p.live > 0
                        || (p.work < spec.days * 1000
                            && p.verdict == 0
                            && p.reviews == 0
                            && !p.retained))
                    && p.completed_work.is_none_or(|v| {
                        p.live > 0 && (spec.days * 999..=spec.days * 1000 + 1000).contains(&v)
                    })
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
        let Some(spec) = PROGRAMS.get(usize::from(key)) else {
            return;
        };
        let old = self.setting(key);
        if self
            .plans
            .get(&key)
            .is_some_and(|p| p.live == 0 || key >= 29)
        {
            self.decide(key, 2, t.day);
            return;
        }
        // Changing a setting starts the cooldown. Merely proposing an
        // implementation does not. Older saves only have an activation day.
        let changed = self
            .last_changes
            .get(&key)
            .copied()
            .or_else(|| self.plans.get(&key).map(|p| p.live));
        if let Some(day) = changed {
            let remaining = day.saturating_add(spec.cooldown).saturating_sub(t.day);
            if remaining > 0 {
                self.ui.note = format!("冷卻中，還需等候 {remaining} 天");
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
        let road = if (29..35).contains(&key) {
            let Some(group) = streets::Rollout::new(key, t, s, &self.junctions) else {
                self.ui.note = match key {
                    31 => "路口四格內須有學校或幼兒園",
                    32 => "路口兩格內須有工業或公用設施",
                    34 => "路口兩格內須有已入住的住宅",
                    _ => "未找到可套用的目標路口",
                }
                .into();
                return;
            };
            Some(group)
        } else {
            None
        };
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
        let plan = self.plan(key, [old, target], road, t, s);
        self.plans.insert(key, plan);
        self.record(
            t.day,
            format!("已核准　{}　預計需要 {} 個工作日", spec.name, spec.days),
        );
    }

    fn plan(
        &self,
        key: u8,
        [old, target]: [i32; 2],
        road: Option<streets::Rollout>,
        t: &Town,
        s: &Stats,
    ) -> Plan {
        let spec = &PROGRAMS[usize::from(key)];
        Plan {
            old,
            target,
            work: 0,
            completed_work: None,
            started: t.day,
            live: 0,
            next: 0,
            reviews: 0,
            baseline: spec.metric.read(s, self.riders),
            delta: 0,
            verdict: 0,
            shock: false,
            retained: false,
            sample: Some(Baseline::capture(t, s, self.riders)),
            confidence: 0,
            score: 0,
            review_milli: None,
            breached: false,
            road,
            auto: false,
        }
    }

    /// T504 L107017. The mayor leaves every programme alone that is under way
    /// or in force, and waits until the last change has settled.
    pub(crate) fn open_to(&self, key: u8, day: u32) -> bool {
        !self.plans.contains_key(&key)
            && self
                .last_changes
                .get(&key)
                .is_none_or(|&last| day >= last.saturating_add(PROGRAMS[usize::from(key)].cooldown))
    }

    /// T504 L107019. An order of the mayor: a city policy, or one step of a
    /// tax. The offices close their day before the mayor decides (L107060),
    /// so the first instalment counts tomorrow.
    pub(crate) fn order(&mut self, key: u8, change: i32, t: &Town, s: &Stats) -> &'static str {
        let old = if key < 3 { 100 } else { 0 };
        let target = if key < 3 { old + change } else { 1 };
        let plan = Plan {
            auto: true,
            ..self.plan(key, [old, target], None, t, s)
        };
        self.approve(key, plan, t.day)
    }
    fn approve(&mut self, key: u8, plan: Plan, day: u32) -> &'static str {
        let spec = &PROGRAMS[usize::from(key)];
        self.plans.insert(key, plan);
        self.record(
            day,
            format!("市長核准　{}　預計需要 {} 個工作日", spec.name, spec.days),
        );
        spec.name
    }

    /// T504 L107023. A street programme that the mayor starts on its own.
    pub(crate) fn launch(&mut self, key: u8, t: &mut Town, s: &Stats) -> Option<&'static str> {
        let spec = &PROGRAMS[usize::from(key)];
        if self.plans.contains_key(&key) || !t.sandbox && t.cash < spec.fee {
            return None;
        }
        let road = streets::Rollout::new(key, t, s, &self.junctions)?;
        if !t.sandbox {
            t.cash -= spec.fee;
        }
        let plan = Plan {
            auto: true,
            ..self.plan(key, [0, 1], Some(road), t, s)
        };
        let name = self.approve(key, plan, t.day);
        self.sync(t);
        Some(name)
    }

    pub(super) fn advance_plans(&mut self, t: &Town, s: &Stats, admin: u32) {
        // T793 L103402–11, L106993. Only an unavailable public payroll
        // uses 78%. A fully staffed city can work faster, even without a hall.
        let staff = s.market.public_staff_fill.unwrap_or(0.78).clamp(0., 1.);
        let fiscal = if t.cash < 0 {
            0.55
        } else if f64::from(s.income) + s.market.transport_balance < 0. {
            0.82
        } else {
            1.
        };
        let capacity = ((0.34 + 0.42 * staff + f64::from(admin.min(4)) * 0.045 + fiscal * 0.06)
            * 1000.)
            .round() as u32;
        let mut messages = Vec::new();
        // Reuse the city snapshot if several programmes are reviewed together.
        let mut current = None;
        let mut families = [0_u8; 32];
        for &key in self.plans.keys() {
            families[family(key)] += 1;
        }
        for (&key, p) in &mut self.plans {
            let spec = &PROGRAMS[usize::from(key)];
            if t.day <= p.started {
                continue;
            }
            p.shock |= shock_observed(spec.id, t, s);
            // Retaining a policy stops automatic reviews but event
            // observations are still available if the player extends it.
            if p.retained {
                continue;
            }
            if p.live == 0 {
                p.work += capacity;
                if let Some(r) = &mut p.road {
                    r.apply(
                        t,
                        &mut self.junctions,
                        key,
                        p.work.min(spec.days * 1000),
                        spec.days,
                    );
                }
                // T793 accepts a programme when it reaches 99.9% progress.
                if p.work >= spec.days * 999 {
                    p.completed_work = Some(p.work);
                    p.work = spec.days * 1000;
                    p.live = t.day;
                    p.next = t.day.saturating_add(spec.checks[0]);
                    if key < 29 {
                        self.last_changes.insert(key, t.day);
                    }
                    messages.push(format!("{}　調整生效", spec.name));
                }
            } else if p.next != 0 && t.day >= p.next {
                let sample = current.get_or_insert_with(|| Baseline::capture(t, s, self.riders));
                p.delta = spec.metric.read(s, self.riders).saturating_sub(p.baseline);
                let junction = p
                    .road
                    .as_ref()
                    .map(|q| q.outcome(key, t, s, &self.junctions));
                p.review(
                    key,
                    sample,
                    t.day,
                    capacity,
                    families[family(key)] - 1,
                    junction,
                );
                p.reviews = p.reviews.saturating_add(1);
                p.next = spec
                    .checks
                    .get(usize::from(p.reviews))
                    .map_or(0, |d| p.live.saturating_add(*d));
                if p.next == 0 && p.verdict == 4 {
                    p.next = t.day.saturating_add(30);
                }
                messages.push(format!(
                    "覆核　{}　{}　分數 {:+.2}　信心 {}%{}",
                    spec.name,
                    p.status(spec),
                    f32::from(p.score) / 100.,
                    p.confidence,
                    if p.breached {
                        "　超過風險門檻"
                    } else {
                        ""
                    }
                ));
            }
        }
        for text in messages {
            self.record(t.day, text);
        }
        // T504 L107030. The mayor takes back what its review rejects.
        let failed: Vec<_> = self
            .plans
            .iter()
            .filter(|(_, p)| p.auto && p.verdict == 3)
            .map(|(&key, _)| key)
            .collect();
        for key in failed {
            self.decide(key, 2, t.day);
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
                p.verdict = 0;
                p.next = 0;
                "保留現況"
            }
            1 if p.live != 0 => {
                p.retained = false;
                p.verdict = 0;
                p.next = day.saturating_add(30);
                "延長觀察 30 天"
            }
            2 => {
                let pending = p.live == 0;
                if let Some(r) = &p.road {
                    r.restore(&mut self.junctions);
                }
                if !pending && key < 29 {
                    self.last_changes.insert(key, day);
                }
                if p.old == if key < 3 { 100 } else { 0 } {
                    self.plans.remove(&key);
                } else {
                    p.target = p.old;
                    p.old = if key < 3 { 100 } else { 0 };
                    p.retained = true;
                    p.live = self.last_changes.get(&key).copied().unwrap_or(day);
                    p.started = p.live;
                    p.verdict = 0;
                    p.completed_work = None;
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
        // Package fees are rounded once per programme group. City toggles
        // have a flat daily cost and keep their old state while changing.
        let mut fees = [0.0_f64; 10];
        for (&key, p) in &self.plans {
            let spec = &PROGRAMS[usize::from(key)];
            let current = self.setting(key);
            match key {
                0 => e.tax_r *= current as f32 / 100.0,
                1 => e.tax_c *= current as f32 / 100.0,
                2 => e.tax_i *= current as f32 / 100.0,
                3..=28 => {
                    if current == 1 {
                        (spec.apply)(e);
                        e.daily_cost += spec.daily;
                    }
                }
                _ => {
                    let group = [35, 41, 50, 60, 70, 80, 90, 96, 102]
                        .partition_point(|&start| key >= start);
                    let progress = f64::from(p.work) / f64::from(spec.days * 1000);
                    fees[group] += f64::from(spec.daily) * (0.35 + 0.65 * progress);
                    if p.live > 0 {
                        (spec.apply)(e);
                    } else if key >= 35 {
                        // T505–509 scale linearly. T510/512/513/515 also
                        // discount implementation by 0.55 + 0.45 × 0.72.
                        let scale = if key < 80 { 1. } else { 0.874 };
                        phase_in(e, spec, (progress * scale) as f32);
                    }
                }
            }
        }
        e.daily_cost += fees.iter().map(|v| v.round() as i32).sum::<i32>();
    }
}

// Apply a fraction of the same effects shown in the catalogue. Traffic
// packages target discrete junctions in T793 and are not linear programmes.
fn phase_in(e: &mut Effects, spec: &Program, strength: f32) {
    let mut full = *e;
    (spec.apply)(&mut full);
    macro_rules! interpolate {
        ($($field:ident),+) => { $(
            e.$field += (full.$field - e.$field) * strength;
        )+ };
    }
    interpolate!(
        tax_r, tax_c, tax_i, build, education, transit, growth, points, pollution, power, fire,
        crime, shipyard
    );
    e.happy += ((full.happy - e.happy) as f32 * strength).round() as i32;
}
