//! T793's automatic mayor (T470–T475, T516). Once a day it reads the closing
//! figures, ranks the problems, sets a budget and builds. Every rule here is
//! deterministic, so a town and its mayor can be replayed from the seed.
use super::{daily::ClosingSurvey, *};
use crate::{council::Council, life::Life};

mod capital;
mod desk;
mod lines;
mod office;
mod pipes;
mod policy;
mod relief;
mod sites;
#[cfg(test)]
mod tests;
mod water;
mod works;

pub use desk::Issue;
use desk::{FLOOR, View};
pub(crate) use desk::{Junctions, Traffic};
pub(crate) use office::{approve, decline};
pub(crate) use policy::SERVICES;
pub(super) use water::evening_draw;
pub(crate) use water::shares as water_shares;

/// The closing figures that the mayor reads before any new construction.
pub(crate) struct Brief {
    /// City happiness, 0..1.
    pub happy: f64,
    /// Housing, commercial and industrial demand, −1..1.
    pub demand: [f64; 3],
    /// Happiness of each home.
    pub homes: HashMap<usize, f64>,
    /// Receipts minus costs of the day, before loans.
    pub net: f64,
    /// Waste made today, and how much the facilities take.
    pub waste: f64,
    pub waste_capacity: f64,
    pub waste_ratio: f64,
}

/// The six envelopes of the daily budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fund {
    Emergency,
    Infrastructure,
    Transit,
    Growth,
    Services,
    Culture,
}
impl Fund {
    pub const ALL: [Fund; 6] = [
        Fund::Emergency,
        Fund::Infrastructure,
        Fund::Transit,
        Fund::Growth,
        Fund::Services,
        Fund::Culture,
    ];
    pub fn name(self) -> &'static str {
        ["緊急", "基建", "交通", "成長", "民生", "文化"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Crisis,
    #[default]
    Stabilize,
    Growth,
    Prosperity,
}
impl Mode {
    pub fn name(self) -> &'static str {
        ["危機處置", "穩定城市", "成長建設", "繁榮治理"][self as usize]
    }
}

/// How far the mayor may go without asking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Autonomy {
    Advisor,
    Shared,
    #[default]
    Full,
}
impl Autonomy {
    pub fn name(self) -> &'static str {
        ["顧問", "共同市長", "完整自治"][self as usize]
    }
    pub fn next(self) -> Self {
        match self {
            Self::Advisor => Self::Shared,
            Self::Shared => Self::Full,
            Self::Full => Self::Advisor,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Profile {
    #[default]
    Balanced,
    Growth,
    Livability,
    Fiscal,
}
impl Profile {
    pub fn name(self) -> &'static str {
        ["均衡治理", "成長優先", "宜居優先", "財政審慎"][self as usize]
    }
    pub fn next(self) -> Self {
        match self {
            Self::Balanced => Self::Growth,
            Self::Growth => Self::Livability,
            Self::Livability => Self::Fiscal,
            Self::Fiscal => Self::Balanced,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Budget {
    pub total: i32,
    pub reserve: i32,
    pub caps: [i32; 6],
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            total: 0,
            reserve: 350,
            caps: [0; 6],
        }
    }
}

/// A work above the mayor's own authority, waiting for the player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub tool: String,
    pub site: usize,
    pub cost: i32,
    pub score: i32,
    pub expires: u32,
}

/// An issue that the mayor follows until the figures clear it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub code: String,
    pub since: u32,
    seen: u32,
    start: f64,
    /// 0..1, measured by how far the severity has fallen.
    pub progress: f64,
    pub done: bool,
}

/// One line of the mayor's journal. Equal works of one day share a line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub day: u32,
    pub text: String,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub cost: i32,
}

/// What the mayor keeps from one day to the next.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mayor {
    pub autonomy: Autonomy,
    pub profile: Profile,
    pub mode: Mode,
    pub budget: Budget,
    pub proposal: Option<Proposal>,
    pub projects: Vec<Task>,
    /// Newest last, at most forty lines.
    pub history: Vec<Note>,
    /// Reach of the building rounds around the centre of the town.
    radius: usize,
    last_day: u32,
    spent: [f64; 6],
    count: u8,
    /// Days until which the player allows or refuses a tool.
    approvals: BTreeMap<String, u32>,
    denials: BTreeMap<String, u32>,
    /// A city-scale work is watched for sixty days before the next one.
    locks: BTreeMap<String, u32>,
    /// The last day on which each service budget moved, and the last street
    /// programme.
    funded: [u32; 4],
    paved: u32,
    /// The last day on which a line of the public transport opened.
    routed: u32,
    /// People, net income and satisfaction of the last thirty days.
    trend: Vec<(u32, [f64; 3])>,
    /// Today's findings. They are read again every morning.
    #[serde(skip)]
    pub issues: Vec<Issue>,
    #[serde(skip)]
    options: Vec<(&'static str, i32)>,
    #[serde(skip)]
    center: (usize, usize),
    /// The best direction for growth.
    #[serde(skip)]
    lane: Option<(f64, f64)>,
    /// A single work that the capital desk has cleared, and its limit.
    #[serde(skip)]
    permit: Option<(&'static str, f64)>,
    /// Cash that the player wants to keep whatever happens.
    #[serde(skip)]
    floor: f64,
}
impl Default for Mayor {
    fn default() -> Self {
        Self {
            autonomy: Autonomy::default(),
            profile: Profile::default(),
            mode: Mode::default(),
            budget: Budget::default(),
            proposal: None,
            projects: Vec::new(),
            history: Vec::new(),
            radius: 6,
            last_day: 0,
            spent: [0.; 6],
            count: 0,
            approvals: BTreeMap::new(),
            denials: BTreeMap::new(),
            locks: BTreeMap::new(),
            funded: [0; 4],
            paved: 0,
            routed: 0,
            trend: Vec::new(),
            issues: Vec::new(),
            options: Vec::new(),
            center: (0, 0),
            lane: None,
            permit: None,
            floor: 0.,
        }
    }
}

/// Dates of an imported office that are still ahead, for the tools we have.
fn dates(list: Vec<(String, u32)>, day: u32) -> BTreeMap<String, u32> {
    list.into_iter()
        .filter_map(|(id, d)| {
            let id = match id.strip_prefix("tool:").unwrap_or(&id) {
                "metro-line" => lines::METRO,
                id => id,
            };
            let ahead = (day + 1..=day + 100).contains(&d);
            (ahead && known(id)).then(|| (id.to_owned(), d))
        })
        .collect()
}

/// Works outside the building round, counted together with it.
const LIMIT: u8 = 4;

impl Mayor {
    /// A loaded office must not be able to stop or distort the town.
    pub(super) fn valid(&self, day: u32, cells: usize) -> bool {
        let money = |v: f64| (-1e9..=1e9).contains(&v);
        let dated = |list: &BTreeMap<String, u32>| {
            list.len() <= 400
                && list
                    .iter()
                    .all(|(id, &d)| known(id) && d <= day.saturating_add(100))
        };
        let budget = &self.budget;
        (1..=1000).contains(&self.radius)
            && [self.last_day, self.paved, self.routed]
                .iter()
                .chain(&self.funded)
                .all(|&d| d <= day)
            && self.spent.iter().all(|&v| money(v))
            && budget
                .caps
                .iter()
                .chain([&budget.total, &budget.reserve])
                .all(|&v| money(v.into()))
            && self.proposal.as_ref().is_none_or(|p| {
                p.site < cells && known(&p.tool) && (0..=100_000_000).contains(&p.cost)
            })
            && [&self.approvals, &self.denials, &self.locks]
                .into_iter()
                .all(dated)
            && self.projects.len() <= 14
            && self.projects.iter().all(|q| {
                q.code.len() <= 64 && q.start.is_finite() && (0.0..=1.).contains(&q.progress)
            })
            && self.history.len() <= 40
            && self.history.iter().all(|q| q.text.len() <= 512)
            && self.trend.len() <= 30
            && self
                .trend
                .iter()
                .all(|q| q.0 <= day && q.1.iter().all(|&v| money(v)))
    }
    /// How far around the centre an imported city had been built.
    pub(crate) fn reach(&mut self, cells: usize) {
        self.radius = cells.clamp(6, 1000);
    }
    /// The tools that the player of an imported city has put off.
    pub(crate) fn refuse(&mut self, list: Vec<(String, u32)>, day: u32) {
        self.denials = dates(list, day);
    }
    /// The city-scale works that an imported city still watches.
    pub(crate) fn rest(&mut self, list: Vec<(String, u32)>, day: u32) {
        self.locks = dates(list, day);
    }
    /// The last day on which each service budget of an imported city moved.
    pub(crate) fn funded(&mut self, days: [u32; 4], day: u32) {
        self.funded = days.map(|d| d.min(day));
    }
    fn log(&mut self, day: u32, text: String) {
        self.add(day, text, 0, 0.);
    }
    fn add(&mut self, day: u32, text: String, count: u32, cost: f64) {
        let cost = cost.round() as i32;
        if count > 0
            && let Some(old) = self
                .history
                .iter_mut()
                .rev()
                .take_while(|q| q.day == day)
                .find(|q| q.count > 0 && q.text == text)
        {
            old.count += count;
            old.cost += cost;
            return;
        }
        self.history.push(Note {
            day,
            text,
            count,
            cost,
        });
        let extra = self.history.len().saturating_sub(40);
        self.history.drain(..extra);
    }
    fn book(&mut self, cost: f64, fund: Fund) {
        self.spent[fund as usize] += cost;
        self.count = self.count.saturating_add(1);
    }
    /// Work that is not one placed tool, such as a fire put out on the spot.
    fn direct(&mut self, label: &str, count: u32, cost: f64, fund: Fund, day: u32) {
        self.book(cost, fund);
        self.add(day, label.into(), count, cost);
    }
    /// The works of one day in a single line for the town's own journal.
    pub fn digest(&self, day: u32) -> Option<String> {
        let done: Vec<_> = self
            .history
            .iter()
            .rev()
            .take_while(|q| q.day == day)
            .filter(|q| q.count > 0)
            .map(|q| match q.count {
                1 => q.text.clone(),
                n => format!("{} ×{n}", q.text),
            })
            .collect();
        let more = if done.len() > 4 { "等" } else { "" };
        let list: Vec<_> = done.into_iter().rev().take(4).collect();
        (!list.is_empty()).then(|| format!("第 {day} 天 · 市長：{}{more}", list.join("、")))
    }
    fn approved(&self, tool: &str, day: u32) -> bool {
        self.approvals.get(tool).is_some_and(|&d| d >= day)
    }
    fn open(&mut self, day: u32) {
        self.last_day = day;
        self.count = 0;
        self.spent = [0.; 6];
        self.permit = None;
        self.approvals.retain(|_, d| *d >= day);
        self.denials.retain(|_, d| *d > day);
        self.locks.retain(|_, d| *d > day);
        if self.proposal.as_ref().is_some_and(|p| p.expires < day) {
            self.proposal = None;
        }
    }
}

/// One working day of the mayor, after the books are closed.
pub(crate) fn day(
    t: &mut Town,
    s: &ClosingSurvey,
    council: &mut Council,
    life: &mut Life,
    floor: i32,
) {
    let day = t.day;
    if t.mayor.last_day == day {
        return;
    }
    let traffic = &life.traffic(t, &s.census);
    t.mayor.open(day);
    t.mayor.floor = f64::from(floor);
    let before = s.brief.happy;
    let v = review(t, s, traffic);
    t.mayor.budget = v.now.budget(t.mayor.mode, t.mayor.profile);
    t.mayor.follow(day);
    if t.mayor.autonomy == Autonomy::Advisor {
        if let Some(q) = t.mayor.issues.first() {
            let text = format!("建議先處理：{}", q.title());
            t.mayor.log(day, text);
        }
        t.mayor.remember(&v.now);
        return;
    }
    policy::run(t, s, council, &v);
    relief::run(t, s, traffic, 3);
    let v = review(t, s, traffic);
    lines::run(t, s, life, &v);
    works::run(t, s);
    let v = View::new(t, s, traffic);
    if v.now.critical() || before < FLOOR {
        relief::run(t, s, traffic, 2);
    }
    capital::run(t, s, &v);
    let v = review(t, s, traffic);
    if t.mayor.count == 0
        && day.is_multiple_of(10)
        && let Some(q) = t.mayor.issues.first()
    {
        let text = format!("今天沒有施工：{}", q.title());
        t.mayor.log(day, text);
    }
    t.mayor.remember(&v.now);
}

/// The close of every day, whether the mayor built something or not. Repairs
/// and calls for help do not wait for the next round. After the council's own
/// day the mayor may start a street programme.
pub(crate) fn evening(t: &mut Town, council: &mut Council, s: &Stats) {
    let (day, full) = (t.day, t.mayor.autonomy == Autonomy::Full);
    if t.mayor.autonomy != Autonomy::Advisor {
        for k in t.order_repairs(full) {
            t.mayor.add(day, format!("批准搶修{}", label(k)), 1, 0.);
        }
    }
    if !full {
        office::emergency(t, s);
    } else if t.mayor.last_day == day {
        policy::streets(t, council, s);
    }
}

/// Read the town again and rank its issues.
fn review(t: &mut Town, s: &ClosingSurvey, traffic: &Traffic) -> View {
    let v = View::new(t, s, traffic);
    t.mayor.center = v.now.center;
    t.mayor.lane = desk::best_lane(t, v.now.center);
    let quarter = desk::Quarter::worst(t, s, &v);
    let issues = v.now.issues(&t.mayor, quarter.as_ref());
    let m = &mut t.mayor;
    m.mode = v.now.mode(&issues);
    m.options = issues
        .first()
        .map(|q| desk::options(&v.now, q.code, m.profile))
        .unwrap_or_default();
    m.issues = issues;
    v
}

impl Town {
    /// Build without the level lock. The day's published census stays.
    pub(crate) fn mayor_place(&mut self, i: usize, k: Kind) -> Result<(), &'static str> {
        let close = self.close.take();
        // T793 L89180. Taking a building down leaves its zone for the next
        // one. Only burnt ground loses both.
        let zone = self.cells[i].kind;
        let root = self.anchor(i);
        let lot: Vec<_> = if k == Clear && self.n != N && zone.zone().is_some() && built(self, i) {
            let size = self.towers.get(&root).copied().unwrap_or(1);
            footprint(root, self.n, size).collect()
        } else {
            Vec::new()
        };
        let done = self.place_ranked(i, k, false);
        if done.is_ok() {
            for j in lot {
                let base = self.cells[j];
                if base != Cell::flat(Grass) {
                    self.ground.insert(j, base);
                }
                self.cells[j] = Cell::flat(zone);
                self.sites.insert(j);
            }
        }
        self.close = close;
        done
    }
    fn mayor_record(&mut self, k: Kind, cost: f64) {
        let (id, day) = (tool(k), self.day);
        let m = &mut self.mayor;
        m.book(cost, desk::fund(id));
        m.add(day, label(k).into(), 1, cost);
        if desk::major(id, cost) {
            m.locks.insert(id.into(), day + 60);
        }
    }
}

/// The name of a tool in the mayor's tables.
fn tool(k: Kind) -> &'static str {
    match k {
        Road => "road",
        Home => "zr",
        Shop => "zc",
        Factory => "zi",
        Office => "office",
        Power => "plant",
        Tower => "water",
        Park => "park",
        Clear => "doze",
        Tree => "tree",
        Fill => "fill",
        _ => k.id(),
    }
}
fn kind_of(id: &str) -> Kind {
    match id {
        "road" => Road,
        "zr" => Home,
        "zc" => Shop,
        "zi" => Factory,
        "office" => Office,
        "plant" => Power,
        "water" => Tower,
        "park" => Park,
        "doze" => Clear,
        "tree" => Tree,
        "fill" => Fill,
        _ => project(id),
    }
}
fn project(id: &str) -> Kind {
    catalog::find(id).map_or(Grass, Project)
}
/// Whether the office can decide on something by this name.
fn known(id: &str) -> bool {
    id == office::LOAN || kind_of(id) != Grass
}
/// The name that the player sees.
fn label(k: Kind) -> &'static str {
    crate::game::name(Some(k))
}

/// A finished building, as opposed to terrain, a street or an empty zone.
fn built(t: &Town, i: usize) -> bool {
    let c = t.cells[i];
    !c.kind.terrain() && !c.kind.is_road() && (c.kind.zone().is_none() || c.level > 0)
}
/// A home of the ordinary kind. Merged towers have services of their own.
fn home(t: &Town, i: usize) -> bool {
    t.cells[i].kind == Home && t.cells[i].level > 0 && !t.towers.contains_key(&i)
}
/// Any finished housing.
fn dwelling(t: &Town, i: usize) -> bool {
    t.cells[i].kind == Home && t.cells[i].level > 0 || t.cells[i].kind.id() == "socialHousing"
}
/// The tool behind a finished building. Merged towers are never placed.
fn entry(t: &Town, i: usize) -> &'static str {
    if t.towers.contains_key(&i) {
        "tower"
    } else {
        tool(t.cells[i].kind)
    }
}
/// The four neighbours: up, right, down, left. The first free one is used.
fn beside(i: usize, n: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % n, i / n);
    [
        (y > 0).then(|| i - n),
        (x + 1 < n).then_some(i + 1),
        (y + 1 < n).then_some(i + n),
        (x > 0).then(|| i - 1),
    ]
    .into_iter()
    .flatten()
}
/// Math.round for the mean of some columns or rows.
fn mean(sum: usize, n: usize) -> usize {
    (sum as f64 / n as f64 + 0.5).floor() as usize
}

/// Live service coverage. A new building counts as soon as it stands.
struct Cover {
    n: usize,
    bits: Vec<u16>,
}
impl Cover {
    const FIRE: u16 = 1;
    const POLICE: u16 = 1 << 1;
    const HOSPITAL: u16 = 1 << 2;
    const CLINIC: u16 = 1 << 3;
    const AMBULANCE: u16 = 1 << 4;
    const CENTER: u16 = 1 << 5;
    const SCHOOL: u16 = 1 << 6;
    const HIGH: u16 = 1 << 7;
    const UNIVERSITY: u16 = 1 << 8;
    const CAMPUS: u16 = 1 << 9;
    const LIBRARY: u16 = 1 << 10;
    const PARK: u16 = 1 << 11;
    /// The building round counts ambulances, the desk does not.
    const NURSE: u16 = Self::HOSPITAL | Self::CLINIC | Self::AMBULANCE;
    /// Fire, police, health, school and park as the desk counts them.
    const DESK: [u16; 5] = [
        Self::FIRE,
        Self::POLICE,
        Self::HOSPITAL | Self::CLINIC | Self::CENTER,
        Self::SCHOOL | Self::HIGH | Self::UNIVERSITY | Self::CAMPUS,
        Self::PARK,
    ];

    fn new(t: &Town) -> Self {
        let mut cover = Self {
            n: t.n,
            bits: Vec::new(),
        };
        cover.refresh(t);
        cover
    }
    fn refresh(&mut self, t: &Town) {
        self.bits.clear();
        self.bits.resize(t.cells.len(), 0);
        for i in t.occupied() {
            self.stamp(t, i, t.cells[i].kind);
        }
    }
    fn stamp(&mut self, t: &Town, i: usize, k: Kind) {
        let bit = match tool(k) {
            "fire" | "fireStation2" | "fireHQ" => Self::FIRE,
            "police" | "policeBox" => Self::POLICE,
            "hospital" => Self::HOSPITAL,
            "clinic" => Self::CLINIC,
            "ambulance" => Self::AMBULANCE,
            "megahosp" | "grandMedical" => Self::CENTER,
            "school" => Self::SCHOOL,
            "highschool" => Self::HIGH,
            "university" => Self::UNIVERSITY,
            "unicampus" => Self::CAMPUS,
            "library" => Self::LIBRARY,
            "park" | "basketballCourt" | "tennisCourt" | "playground" | "shelterPark"
            | "centralpark" | "grandPark" => Self::PARK,
            _ => return,
        };
        if let Some((_, radius)) = t.service_reach(k) {
            for j in around(i, self.n, 1, radius) {
                self.bits[j] |= bit;
            }
        }
    }
    fn has(&self, i: usize, bits: u16) -> bool {
        self.bits[i] & bits != 0
    }
}
