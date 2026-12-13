//! Read-only daily closes, weekly observations and infrastructure inventories.
//! Nothing here credits revenue or modifies the town. UI selection is transient.
use crate::canvas::{Canvas, Type};
use crate::catalog::{self, Class};
use crate::sim::{Kind, Stats, Town};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

mod panel;
#[cfg(test)]
mod tests;

const DAYS: usize = 180;
const WEEKS: usize = 60;
const BOOKMARKS: usize = 16;
const MAX_CLOSES: usize = 80;
const MAX_ASSETS: usize = 80;
const MAX_POSTED: usize = 120;
const TAB_COUNT: usize = 6;
const ROWS: usize = 6;
const UNKNOWN: i64 = i64::MIN;

fn push<T>(queue: &mut VecDeque<T>, value: T, max: usize) {
    if queue.len() >= max {
        queue.pop_front();
    }
    queue.push_back(value);
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Frame {
    day: u32,
    data: [[i64; ROWS]; TAB_COUNT],
}
impl Frame {
    fn valid(&self) -> bool {
        self.day > 0
            && i32::try_from(self.data[0][0]).is_ok()
            && (0..=i64::from(i32::MAX)).contains(&self.data[1][0])
            && self
                .data
                .iter()
                .flatten()
                .all(|n| *n == UNKNOWN || n.unsigned_abs() <= 10_000_000_000_000)
    }
}

#[derive(Clone, Copy)]
struct Open {
    day: u32,
    balance: i64,
    income: i64,
    people: i64,
    export: i64,
    steel_used: i64,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct Settlement {
    day: u32,
    opening: i64,
    closing: i64,
    transport: i64,
    population: i64,
    operating: i64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Ledger {
    // Only these five cadence markers expire on a T791 clock mismatch.
    // The immutable records are a separate part of the save.
    aggregate: u32,
    backlog: u32,
    settlement: u32,
    inventory: u32,
    completion: u32,
    history: VecDeque<Settlement>,
    closes: VecDeque<Settlement>,
    assets: VecDeque<Assets>,
    maintenance: i64,
    posted: VecDeque<u32>,
}
impl Ledger {
    fn expire(&mut self, day: u32) {
        if [
            self.aggregate,
            self.backlog,
            self.settlement,
            self.inventory,
            self.completion,
        ]
        .into_iter()
        .any(|clock| clock.saturating_sub(day) > 14)
        {
            self.aggregate = 0;
            self.backlog = 0;
            self.settlement = 0;
            self.inventory = 0;
            self.completion = 0;
        }
    }
    fn valid(&self) -> bool {
        self.history.len() <= DAYS
            && self.closes.len() <= MAX_CLOSES
            && self.assets.len() <= MAX_ASSETS
            && self.posted.len() <= MAX_POSTED
            && self.maintenance >= 0
            && self.history.iter().chain(&self.closes).all(|q| {
                q.day > 0
                    && [q.opening, q.closing, q.transport, q.population, q.operating]
                        .iter()
                        .all(|n| *n == UNKNOWN || n.unsigned_abs() <= i32::MAX as u64 + 1)
            })
            && self
                .assets
                .iter()
                .all(|a| a.day > 0 && a.value >= 0 && a.upkeep >= 0)
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct Assets {
    day: u32,
    count: i64,
    value: i64,
    upkeep: i64,
    roads: i64,
    layers: i64,
    failures: i64,
}

#[derive(Default)]
struct Census {
    assets: Assets,
    business: i64,
    open: i64,
    homes: i64,
    facilities: i64,
    gateways: i64,
    research: i64,
    lines: i64,
    unmet: i64,
}
impl Census {
    fn collect(t: &Town, s: &Stats, scan: bool) -> Self {
        let mut c = Self::default();
        let a = &mut c.assets;
        a.day = t.day;
        a.failures = t.incidents.len() as i64;
        let classic = t.n == crate::sim::N;
        let mut cents = 0_i64;
        for i in t.occupied() {
            let cell = t.cells[i];
            let k = cell.kind;
            let online = s.served.get(i).copied().unwrap_or(false);
            if k.is_road() {
                if scan {
                    a.roads += 1;
                    a.value += i64::from(k.cost())
                        + if t.under(i).kind == Kind::Water {
                            60
                        } else {
                            0
                        };
                    a.count += 1;
                    cents += if classic {
                        100
                    } else {
                        match k {
                            Kind::Project(id) => match catalog::get(id).id {
                                "alley" => 1,
                                "coll" => 5,
                                "art" => 12,
                                "hwy" => 35,
                                _ => 2,
                            },
                            _ => 2,
                        }
                    };
                }
                continue;
            }
            let mut public = false;
            let mut firm = false;
            match k {
                Kind::Home | Kind::Shop | Kind::Factory | Kind::Office => {
                    if cell.level == 0 {
                        continue;
                    }
                    if !online {
                        c.unmet += 1;
                    }
                    if k == Kind::Home {
                        c.homes += 1;
                    } else {
                        firm = true;
                    }
                }
                Kind::Tower | Kind::Park | Kind::Power => {
                    public = true;
                    if scan {
                        cents += match (k, classic) {
                            (Kind::Tower, true) => 400,
                            (Kind::Tower, false) => 300,
                            (Kind::Power, true) => 600,
                            (Kind::Power, false) => 400,
                            (_, true) => 200,
                            (_, false) => 50,
                        };
                    }
                }
                Kind::Project(id) => {
                    let Some(e) = catalog::ITEMS.get(usize::from(id)) else {
                        continue;
                    };
                    public = matches!(
                        e.class,
                        Class::Utility
                            | Class::Power
                            | Class::Water
                            | Class::Waste
                            | Class::Health
                            | Class::Safety
                            | Class::Education
                            | Class::Park
                            | Class::Transit
                            | Class::Culture
                    );
                    firm = matches!(
                        e.class,
                        Class::Commerce | Class::Industry | Class::Office | Class::Food
                    );
                    if e.class == Class::Housing {
                        c.homes += 1;
                    }
                    if scan && public {
                        cents += i64::from(e.upkeep) * 100;
                    }
                    if online {
                        if matches!(
                            e.id,
                            "tradepost"
                                | "port"
                                | "megaport"
                                | "containerPort"
                                | "bulkTerminal"
                                | "freight"
                        ) {
                            c.gateways += 1;
                        }
                        if matches!(
                            e.id,
                            "university"
                                | "techpark"
                                | "datacenter"
                                | "researchCampus"
                                | "institute"
                                | "unicampus"
                        ) {
                            c.research += 1;
                        }
                        if matches!(e.class, Class::Industry | Class::Food) {
                            c.facilities += 1;
                        }
                    }
                }
                _ => {}
            }
            if public && scan {
                a.count += 1;
                a.value += i64::from(k.cost());
            }
            if firm {
                c.business += 1;
                c.open += i64::from(online);
            }
            if k == Kind::Factory && online {
                c.facilities += 1;
            }
        }
        for i in t.layered_sites() {
            for &id in t.layers(i) {
                if let Some(e) = catalog::ITEMS.get(usize::from(id)) {
                    if scan {
                        a.layers += 1;
                        a.value += i64::from(e.cost);
                    }
                    if matches!(e.id, "bus" | "rail" | "tram") {
                        c.lines += 1;
                    }
                }
            }
        }
        a.upkeep = (cents + 50) / 100;
        c
    }
}

#[derive(Clone, Default)]
struct View {
    tab: usize,
    row: usize,
    window: usize,
    focus: Option<u32>,
    compare: Option<u32>,
    bookmarks_page: usize,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Observatory {
    daily: VecDeque<Frame>,
    weeks: VecDeque<Frame>,
    bookmarks: VecDeque<Frame>,
    fiscal: Ledger,
    #[serde(skip)]
    opening: Option<Open>,
    #[serde(skip)]
    ui: View,
}

impl Observatory {
    /// Capture the pre-tick balance, including player actions between days.
    /// Net cash change is measured independently of the operating projection.
    pub fn begin_day(&mut self, t: &Town, s: &Stats) {
        self.opening = Some(Open {
            day: t.day,
            balance: t.cash.into(),
            income: s.income.into(),
            people: s.pop.into(),
            export: s.export.into(),
            steel_used: s.steel_used.into(),
        });
    }
    pub fn tick(&mut self, t: &Town, s: &Stats, riders: i32, revenue: i32) {
        let day = t.day;
        if day == 0 {
            return;
        }
        let opening = self
            .opening
            .take()
            .filter(|o| o.day.checked_add(1) == Some(day));
        if self.daily.back().is_some_and(|last| last.day >= day) {
            return;
        }
        let prev = self
            .daily
            .back()
            .filter(|v| v.day.checked_add(1) == Some(day));
        let cash = i64::from(t.cash);
        let pop = i64::from(s.pop);
        let open = opening
            .map(|o| o.balance)
            .or_else(|| prev.map(|v| v.data[0][0]));
        let net = open.map_or(UNKNOWN, |v| cash - v);
        let operating = opening.map_or(UNKNOWN, |o| o.income);
        let transit = i64::from(if t.sandbox { 0 } else { revenue });
        let other = if operating == UNKNOWN || net == UNKNOWN {
            UNKNOWN
        } else {
            net - operating - transit
        };
        let arrivals = opening
            .map(|o| o.people)
            .or_else(|| prev.map(|v| v.data[1][0]))
            .map_or(UNKNOWN, |v| pop - v);

        let fiscal = &mut self.fiscal;
        let scan = fiscal.inventory == 0 || day.saturating_sub(fiscal.inventory) >= 14;
        let census = Census::collect(t, s, scan);
        if scan {
            fiscal.inventory = day;
            push(&mut fiscal.assets, census.assets, MAX_ASSETS);
        }
        let a = fiscal.assets.back().copied().unwrap_or_default();
        let receipt = Settlement {
            day,
            opening: open.unwrap_or(UNKNOWN),
            closing: cash,
            transport: transit,
            population: pop,
            operating,
        };
        // Preserve previously posted entries across stale clock recovery.
        // Receipts are evidence only. They never debit the player a second time.
        if day > fiscal.settlement {
            let posted = fiscal.posted.contains(&day);
            if !posted {
                push(&mut fiscal.history, receipt, DAYS);
                push(&mut fiscal.posted, day, MAX_POSTED);
            }
            fiscal.settlement = day;
            fiscal.completion = day;
            fiscal.maintenance = a.upkeep;
            fiscal.backlog = day;
            if fiscal.aggregate == 0 || day.saturating_sub(fiscal.aggregate) >= 7 {
                if !posted {
                    push(&mut fiscal.closes, receipt, MAX_CLOSES);
                }
                fiscal.aggregate = day;
            }
        }
        let share = if census.business > 0 {
            census.open * 100 / census.business
        } else {
            UNKNOWN
        };
        let current = Frame {
            day,
            data: [
                [cash, net, operating, transit, other, t.debt.into()],
                [
                    pop,
                    arrivals,
                    s.jobs.into(),
                    census.homes,
                    s.happy.into(),
                    s.education.into(),
                ],
                [
                    riders.into(),
                    s.traffic.into(),
                    s.tourists.into(),
                    census.lines,
                    s.safety.into(),
                    s.health.into(),
                ],
                [
                    census.business,
                    share,
                    s.shops.into(),
                    census.facilities,
                    census.research,
                    census.gateways,
                ],
                [
                    t.food.into(),
                    t.goods.into(),
                    t.fuel.into(),
                    t.steel.into(),
                    opening.map_or(UNKNOWN, |o| o.steel_used),
                    opening.map_or(UNKNOWN, |o| o.export),
                ],
                [
                    a.value,
                    a.upkeep,
                    s.power.into(),
                    s.water.into(),
                    t.waste.into(),
                    census.unmet,
                ],
            ],
        };
        push(&mut self.daily, current, DAYS);
        if self
            .weeks
            .back()
            .is_none_or(|v| day.saturating_sub(v.day) >= 7)
        {
            push(&mut self.weeks, current, WEEKS);
        }
        self.ui.focus = None;
    }

    /// T791 compares against the last weekly sample. Exactly fourteen days
    /// ahead is tolerated. The separate fiscal ledger retains its evidence.
    pub fn reset_stale(&mut self, day: u32) {
        self.opening = None;
        if self
            .weeks
            .back()
            .is_some_and(|v| v.day.saturating_sub(day) > 14)
        {
            self.daily.clear();
            self.weeks.clear();
            self.bookmarks.clear();
            self.ui = View::default();
        }
        self.fiscal.expire(day);
    }
    pub fn valid(&self) -> bool {
        fn ordered(v: &VecDeque<Frame>) -> bool {
            v.iter().all(Frame::valid) && v.iter().zip(v.iter().skip(1)).all(|(a, b)| a.day < b.day)
        }
        self.daily.len() <= DAYS
            && self.weeks.len() <= WEEKS
            && self.bookmarks.len() <= BOOKMARKS
            && ordered(&self.daily)
            && ordered(&self.weeks)
            && self
                .weeks
                .back()
                .is_none_or(|w| self.daily.back().is_some_and(|d| d.day >= w.day))
            && self
                .bookmarks
                .iter()
                .enumerate()
                .all(|(i, v)| v.valid() && self.bookmarks.iter().take(i).all(|p| p.day != v.day))
            && self.fiscal.valid()
    }

    fn series(&self) -> Vec<&Frame> {
        let mut v: Vec<_> = if self.ui.window == 3 {
            self.weeks.iter().collect()
        } else {
            let n = [30, 7, 90][self.ui.window];
            self.daily
                .iter()
                .skip(self.daily.len().saturating_sub(n))
                .collect()
        };
        if let Some(last) = self.daily.back()
            && v.last().is_none_or(|q| q.day != last.day)
        {
            v.push(last);
        }
        v
    }

    fn toggle_bookmark(&mut self) {
        let Some(point) = self.current().copied() else {
            return;
        };
        if let Some(pos) = self.bookmarks.iter().position(|v| v.day == point.day) {
            self.bookmarks.remove(pos);
            if self.ui.compare == Some(point.day) {
                self.ui.compare = None;
            }
            self.ui.bookmarks_page = self
                .ui
                .bookmarks_page
                .min(self.bookmarks.len().saturating_sub(1) / 4);
        } else {
            if self.bookmarks.len() == BOOKMARKS
                && self
                    .bookmarks
                    .front()
                    .is_some_and(|v| Some(v.day) == self.ui.compare)
            {
                self.ui.compare = None;
            }
            push(&mut self.bookmarks, point, BOOKMARKS);
            self.ui.bookmarks_page = (self.bookmarks.len() - 1) / 4;
        }
    }
    fn current(&self) -> Option<&Frame> {
        self.ui
            .focus
            .and_then(|d| {
                self.daily
                    .iter()
                    .chain(&self.weeks)
                    .chain(&self.bookmarks)
                    .find(|v| v.day == d)
            })
            .or_else(|| self.daily.back())
    }
}
