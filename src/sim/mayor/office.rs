//! The player's side of the desk: the work that waits for a word, and how
//! far the mayor may go alone.
use super::{daily::market, lines::METRO, sites::Atlas, *};

/// The emergency loan of T484. It stands for no building.
pub(super) const LOAN: &str = "loan484";
/// Days to pay it back.
const TERM: i32 = 30;

impl Proposal {
    pub fn title(&self) -> &'static str {
        if self.installment().is_some() {
            "緊急貸款"
        } else {
            label(kind_of(&self.tool))
        }
    }
    /// What a proposed loan takes from the town every day for a month. It
    /// costs a fifth more than it brings, as the bank's own loan does.
    pub fn installment(&self) -> Option<i32> {
        (self.tool == LOAN).then(|| (self.cost + 24) / 25)
    }
}

/// T484 (L75335–52). A mayor who may not act alone asks for help before the
/// town is lost: a loan against a debt, a farm against hunger.
pub(super) fn emergency(t: &mut Town, s: &Stats) {
    let m = &t.mayor;
    if t.sandbox || m.proposal.as_ref().is_some_and(|p| p.expires >= t.day) {
        return;
    }
    let farm = project("farm");
    let hungry = s.market.desk.wanted[market::FOOD] > 0. && s.market.supply[market::FOOD] < 0.25;
    let refused = |id: &str| m.denials.get(id).is_some_and(|&d| d > t.day);
    let lend = t.debt == 0 && !refused(LOAN);
    let price = farm.cost();
    if lend && (t.cash < 0 || hungry && t.cash < price) {
        let need = ((800 - t.cash.min(0) + 99) / 100 * 100).clamp(1000, 3000);
        t.propose(LOAN, 0, f64::from(need), 80.);
    } else if hungry
        && t.cash >= price
        && !refused("farm")
        && m.started()
        && let Some(i) = t.gateway_site(m.center, &Atlas::new(t), farm)
    {
        let score = t.mayor_prospect("farm", i, farm.size());
        t.propose("farm", i, f64::from(price), score);
    }
}
impl Mayor {
    /// Whether the mayor has looked at this town before.
    pub fn started(&self) -> bool {
        self.last_day > 0
    }
    /// Spent on the last day of work.
    pub fn outlay(&self) -> i32 {
        self.total().round() as i32
    }
}

/// The player allows the pending work. It starts at once if the plot and the
/// purse still fit. Otherwise the mayor may build one within 45 days.
/// Returns what happened.
pub(crate) fn approve(t: &mut Town, s: &Stats, life: &mut Life) -> Option<&'static str> {
    let p = t.mayor.proposal.take()?;
    let (day, k) = (t.day, kind_of(&p.tool));
    let (done, note) = if let Some(daily) = p.installment() {
        (t.lend(p.cost, TERM, daily), "緊急貸款已入帳")
    } else if p.tool == METRO {
        (lines::dig(t, s, life), "已核准並開工")
    } else if t.check_site(p.site, k, false).is_ok() {
        let cost = f64::from(t.cost_at(p.site, k));
        let done = t.mayor_place(p.site, k).is_ok();
        if done {
            t.mayor_record(k, cost);
        }
        (done, "已核准並開工")
    } else {
        t.mayor.approvals.insert(p.tool.clone(), day + 45);
        (true, "已核准，條件齊備就會動工")
    };
    let word = if done { "核准" } else { "條件不足" };
    t.mayor.log(day, format!("{word}：{}", p.title()));
    Some(if done {
        note
    } else {
        "條件不足，提案已撤下"
    })
}
/// The player puts the pending work off for ninety days.
pub(crate) fn decline(t: &mut Town) -> bool {
    let Some(p) = t.mayor.proposal.take() else {
        return false;
    };
    let day = t.day;
    t.mayor.log(day, format!("延後：{}", p.title()));
    t.mayor.denials.insert(p.tool, day + 90);
    true
}
