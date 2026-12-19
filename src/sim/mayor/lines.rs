//! T470. Public transport. Idle stops get a line, the most crowded line gets
//! a vehicle, and a prosperous town may join the high-speed railway or dig a
//! metro.
use super::{desk::*, sites::Atlas, *};
use crate::life::Life;

/// The metro has no plot of its own. This tool stands for a whole line.
pub(super) const METRO: &str = "metrort";
const HIGH_SPEED: &str = "hsrStation";

pub(super) fn run(t: &mut Town, s: &ClosingSurvey, life: &mut Life, v: &View) {
    let day = t.day;
    if day.saturating_sub(t.mayor.routed) >= 12 || t.mayor.routed == 0 {
        let opened = life.open_lines(t, &s.census);
        if opened > 0 {
            t.mayor.routed = day;
            t.mayor
                .direct("開設公共運輸路線", opened as u32, 0., Fund::Transit, day);
        }
    }
    if t.mayor.count < LIMIT && day.is_multiple_of(3) {
        relieve(t, s, life);
    }
    if t.mayor.count < LIMIT
        && day.is_multiple_of(20)
        && v.now.happy >= FLOOR
        && t.mayor.mode == Mode::Prosperity
        && t.mayor.proposal.is_none()
    {
        expand(t, s, life, v);
    }
}

fn relieve(t: &mut Town, s: &ClosingSurvey, life: &mut Life) {
    let Some(need) = life.bottleneck() else {
        return;
    };
    let cost = f64::from(need.price);
    if !t.mayor.may_spend(Fund::Transit, cost, false, t.purse()) {
        return;
    }
    t.pay(need.price);
    life.relieve(&need, t, &s.census);
    let day = t.day;
    t.mayor.direct(&need.text, 1, cost, Fund::Transit, day);
}

fn expand(t: &mut Town, s: &ClosingSurvey, life: &mut Life, v: &View) {
    let (pop, money) = (v.now.pop, t.purse());
    let gate = kind_of(HIGH_SPEED);
    let cost = f64::from(gate.cost());
    if v.now.roots.of(HIGH_SPEED) == 0.
        && life.lines_of("railrt") > 0
        && pop > 5000.
        && v.now.rank >= 20
        && money > cost + f64::from(t.mayor.budget.reserve) + 1800.
        && let Some(i) = t.gateway_site(v.now.center, &Atlas::new(t), gate)
    {
        let cost = f64::from(t.cost_at(i, gate));
        if t.mayor.autonomy == Autonomy::Shared && !t.mayor.approved(HIGH_SPEED, t.day) {
            t.propose(HIGH_SPEED, i, cost, 70.);
            return;
        }
        if t.mayor_allows(s, i, gate, cost, false) && t.mayor_place(i, gate).is_ok() {
            t.mayor_record(gate, cost);
            return;
        }
    }
    let q = &v.now.traffic;
    let most = (pop / 700.).floor().clamp(1., 10.) as usize;
    if q.car <= 0.63 * q.trips || pop <= 1200. || life.lines_of(METRO) >= most || money <= 2200. {
        return;
    }
    if t.mayor.autonomy == Autonomy::Shared {
        let (x, y) = v.now.center;
        t.propose(METRO, y * t.n + x, 1600., 70.);
    } else if t.mayor.may_spend(Fund::Transit, 1600., false, money) {
        dig(t, &s.census, life);
    }
}

/// Plan, pay for and open one metro line.
pub(super) fn dig(t: &mut Town, s: &Stats, life: &mut Life) -> bool {
    let Some(cost) = life.dig_metro(t, s, t.purse()) else {
        return false;
    };
    t.pay(cost);
    let day = t.day;
    t.mayor
        .direct("新建地鐵線", 1, f64::from(cost), Fund::Transit, day);
    true
}

impl Town {
    fn pay(&mut self, cost: i32) {
        if !self.sandbox {
            self.cash -= cost;
        }
    }
}
