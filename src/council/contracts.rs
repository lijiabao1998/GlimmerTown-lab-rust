use super::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Commission {
    pub index: u8,
    pub start: u32,
    pub progress: i32,
}

#[derive(Clone, Copy)]
pub(super) enum Goal {
    Steel,
    Trade,
    Transit(i32),
    Happy(i32),
    Academic,
    ReserveSteel,
    ReserveFuel,
}

use Goal::*;

pub(super) struct Job {
    pub name: &'static str,
    pub level: i32,
    pub goal: Goal,
    pub target: i32,
    pub term: u32,
    pub bonus: i32,
}

const fn job(
    name: &'static str,
    level: i32,
    goal: Goal,
    target: i32,
    term: u32,
    bonus: i32,
) -> Job {
    Job {
        name,
        level,
        goal,
        target,
        term,
        bonus,
    }
}

#[rustfmt::skip]
pub(super) const JOBS: [Job; 11] = [
    job("船廠累計使用 40 單位鋼材", 4, Steel, 40, 90, 1500),
    job("船廠累計使用 80 單位鋼材", 6, Steel, 80, 120, 2500),
    job("糧食出口收入累計 $1,200", 3, Trade, 1200, 90, 1200),
    job("糧食出口收入累計 $3,000", 5, Trade, 3000, 120, 2200),
    job("連續 30 天運量達 150 人次", 3, Transit(150), 30, 90, 1000),
    job("連續 45 天運量達 1,200 人次", 6, Transit(1200), 45, 150, 2000),
    job("連續 30 天幸福度達 70%", 2, Happy(70), 30, 90, 1000),
    job("連續 45 天幸福度達 78%", 5, Happy(78), 45, 150, 2000),
    job("完成 C6 學術協作網研究", 4, Academic, 1, 200, 1800),
    job("期限當天保有 60 單位鋼材", 6, ReserveSteel, 60, 120, 3200),
    job("期限當天保有 80 單位燃料", 5, ReserveFuel, 80, 120, 3000),
];

impl Council {
    pub(super) fn valid_commission(&self) -> bool {
        self.completed < (1 << JOBS.len())
            && self
                .commission
                .is_none_or(|v| usize::from(v.index) < JOBS.len() && v.progress >= 0 && v.start > 0)
    }

    pub(super) fn offers(&self, seed: u32, level: i32) -> Vec<u8> {
        let eligible: Vec<u8> = JOBS
            .iter()
            .enumerate()
            .filter(|&(i, j)| {
                level >= j.level && !(matches!(j.goal, Academic) && self.completed & (1 << i) != 0)
            })
            .map(|(i, _)| i as u8)
            .collect();
        if eligible.len() <= 3 {
            return eligible;
        }
        let mut offers = Vec::with_capacity(3);
        for attempt in 0..60 {
            // Preserve the double precision rounding of the initial sum.
            let a = f64::from(seed as i32) * 374_761_393.0;
            let b = (f64::from(self.round) * 31.0 + f64::from(attempt)) * 668_265_263.0;
            let mut h = (a + b + 3850.0 * 2_246_822_519.0).rem_euclid(4_294_967_296.0) as u32;
            h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
            h = (h ^ (h >> 13)).wrapping_mul(3_266_489_917);
            h ^= h >> 16;
            let index = ((u64::from(h) * eligible.len() as u64) >> 32) as usize;
            if !offers.contains(&eligible[index]) {
                offers.push(eligible[index]);
            }
            if offers.len() == 3 {
                break;
            }
        }
        offers
    }

    pub(super) fn accept(&mut self, slot: usize, t: &Town, s: &Stats) {
        if t.sandbox || self.commission.is_some() || s.rank < 3 || s.pop <= 50 {
            self.ui.note = "一般模式、城市 3 級且人口超過 50 人才能承接委託".into();
            return;
        }
        if let Some(&index) = self.offers(t.seed, s.rank).get(slot) {
            self.commission = Some(Commission {
                index,
                start: t.day,
                progress: 0,
            });
            self.record(t.day, format!("簽約　{}", JOBS[usize::from(index)].name));
        }
    }

    pub(super) fn finish(&mut self, day: u32, message: String) {
        self.commission = None;
        self.round = self.round.saturating_add(1);
        self.record(day, message);
    }

    pub(super) fn settle(&mut self, t: &mut Town, s: &Stats) {
        let Some(mut c) = self.commission else { return };
        if t.sandbox || t.day <= c.start {
            return;
        }
        let j = &JOBS[usize::from(c.index)];
        let due = t.day - c.start >= j.term;
        let streak = |ok: bool| if ok { c.progress.saturating_add(1) } else { 0 };
        c.progress = match j.goal {
            Steel => c.progress.saturating_add(self.trade_today[1]),
            Trade => c.progress.saturating_add(self.trade_today[0]),
            Transit(target) => streak(self.riders >= target),
            Happy(target) => streak(s.happy >= target),
            Academic => i32::from(self.done(24)),
            ReserveSteel => t.steel.max(0),
            ReserveFuel => t.fuel.max(0),
        };
        let stock = matches!(j.goal, ReserveSteel | ReserveFuel);
        if c.progress >= j.target && (!stock || due) {
            t.cash = t.cash.saturating_add(j.bonus);
            self.completed |= 1 << c.index;
            self.finish(t.day, format!("委託完成 +$ {}　{}", j.bonus, j.name));
        } else if due {
            self.finish(t.day, format!("委託到期　{}", j.name));
        } else {
            self.commission = Some(c);
        }
    }
}
