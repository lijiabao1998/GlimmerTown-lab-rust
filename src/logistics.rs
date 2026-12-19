//! Temporary Lab experiments. The only city in this module is a private,
//! seeded sandbox. No live Town, random generator or save handle is accepted.
use crate::{
    archive::State,
    canvas::{Canvas, Type},
    catalog,
    game::{Game, Page},
    life::Life,
    sim::{Cell, Kind, Town},
};
use std::{collections::VecDeque, sync::OnceLock};

type Check<T> = Result<T, &'static str>;
const SEED: u32 = 20_261_104;
const QTY: [u8; 6] = [7, 8, 7, 8, 7, 8];
const NAMES: [&str; 6] = ["貨車", "貨列", "甲車", "乙車", "批次 A", "批次 B"];
const ROAD: usize = 0;
const TRAIN: usize = 1;
const FIRST: usize = 2;
const A: usize = 4;
const B: usize = 5;

#[derive(Default)]
pub struct Logistics {
    lab: OnceLock<Check<Lab>>,
    passenger: bool,
    page: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Stage {
    #[default]
    Ready,
    Road,
    Delivered,
    Queue,
    Rail,
    Arrived,
    Unloaded,
    Held,
}
use Stage::*;
impl Stage {
    fn name(self) -> &'static str {
        match self {
            Ready => "待發",
            Road => "道路配送",
            Delivered => "送達",
            Queue => "等待路權",
            Rail => "鐵路行駛",
            Arrived => "到站待卸",
            Unloaded => "卸貨完成",
            Held => "收貨方保管",
        }
    }
}
#[derive(Default, Clone, Copy)]
struct Cargo {
    stage: Stage,
    pos: usize,
}

#[derive(Default)]
struct Dispatch {
    loads: [Cargo; 6],
    waiting: VecDeque<usize>,
    owner: Option<usize>,
    steps: u32,
}
impl Dispatch {
    fn send(&mut self, k: usize) {
        if self.loads[k].stage != Ready {
            return;
        }
        if k == ROAD || k >= A {
            self.loads[k].stage = Road;
        } else {
            self.enqueue(k);
        }
    }
    fn enqueue(&mut self, k: usize) {
        self.loads[k] = Cargo {
            stage: Queue,
            pos: 0,
        };
        self.waiting.push_back(k);
        self.grant();
    }
    fn grant(&mut self) {
        if self.owner.is_none()
            && let Some(k) = self.waiting.pop_front()
        {
            self.loads[k].stage = Rail;
            self.owner = Some(k);
        }
    }
    fn step(&mut self, f: &Fixture) -> bool {
        let mut moved = false;
        // At most the current permit holder moves in a step. A blocked train
        // keeps the permit and its exact position, including on repeated steps.
        if let Some(k) = self.owner
            && f.open(true)
        {
            moved = true;
            let load = &mut self.loads[k];
            load.pos += 1;
            if load.pos + 1 >= f.rail.len() {
                load.stage = if k >= A { Held } else { Arrived };
                self.owner = None;
                self.grant();
            }
        }
        if f.open(false) {
            for k in [ROAD, A, B] {
                if self.loads[k].stage != Road {
                    continue;
                }
                moved = true;
                self.loads[k].pos += 1;
                if self.loads[k].pos + 1 >= f.road.len() {
                    if k == ROAD {
                        self.loads[k].stage = Delivered;
                    } else {
                        self.enqueue(k);
                    }
                }
            }
        }
        self.steps += u32::from(moved);
        moved
    }
    fn run(&mut self, f: &Fixture) {
        while self.step(f) {}
    }
    // Experimental food account starts with 20 units. The two numbered lots
    // share it. The four independent controls do not debit this account.
    fn balance(&self) -> [u8; 3] {
        let mut wallet = [20, 0, 0];
        for k in [A, B] {
            let stage = self.loads[k].stage;
            if stage != Ready {
                wallet[0] -= QTY[k];
                wallet[if stage == Held { 2 } else { 1 }] += QTY[k];
            }
        }
        wallet
    }
}

fn code(id: &str) -> Kind {
    Kind::Project(catalog::find(id).expect("QA requires the Lab catalogue"))
}

fn edges(i: usize, n: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % n, i / n);
    [
        (x > 0).then(|| i - 1),
        (y > 0).then(|| i - n),
        (x + 1 < n).then_some(i + 1),
        (y + 1 < n).then_some(i + n),
    ]
    .into_iter()
    .flatten()
}
fn rail(t: &Town, i: usize) -> bool {
    t.layers(i).iter().any(|&id| catalog::get(id).id == "rail")
}
fn access(t: &Town, root: usize, on_track: bool) -> Vec<usize> {
    let size = if let Kind::Project(id) = t.cells[root].kind {
        catalog::get(id).size
    } else {
        1
    };
    let mut cells = Vec::new();
    for y in 0..size {
        for x in 0..size {
            cells.extend(edges(root + y * t.n + x, t.n).filter(|&j| {
                if on_track {
                    rail(t, j)
                } else {
                    t.cells[j].kind.is_road()
                }
            }));
        }
    }
    cells.sort_unstable();
    cells.dedup();
    cells
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    WrongFacility,
    NoAccess,
    Disconnected,
    NoInterchange,
}
use Failure::*;
fn path(t: &Town, a: usize, b: usize, track: bool) -> Result<Vec<usize>, Failure> {
    let starts = access(t, a, track);
    let goals = access(t, b, track);
    if starts.is_empty() || goals.is_empty() {
        return Err(NoAccess);
    }
    let mut queue = VecDeque::new();
    let mut prev = vec![usize::MAX; t.cells.len()];
    for i in starts {
        queue.push_back(i);
        prev[i] = i;
    }
    while let Some(i) = queue.pop_front() {
        if goals.contains(&i) {
            let mut k = i;
            let mut route = vec![k];
            while prev[k] != k {
                k = prev[k];
                route.push(k);
            }
            route.reverse();
            return Ok(route);
        }
        for j in edges(i, t.n) {
            if prev[j] == usize::MAX
                && if track {
                    rail(t, j)
                } else {
                    t.cells[j].kind.is_road()
                }
            {
                prev[j] = i;
                queue.push_back(j);
            }
        }
    }
    Err(Disconnected)
}

fn freight(t: &Town, a: usize, b: usize, track: bool) -> Result<Vec<usize>, Failure> {
    for i in [a, b] {
        let Kind::Project(id) = t.cells[i].kind else {
            return Err(WrongFacility);
        };
        let key = catalog::get(id).id;
        if key != "intermodalHub"
            && (track
                || !matches!(
                    key,
                    "containerLogistics"
                        | "coldStorage"
                        | "steelYard"
                        | "grainSilo"
                        | "distributionCenter"
                ))
        {
            return Err(WrongFacility);
        }
    }
    path(t, a, b, track)
}
fn handoff(
    t: &Town,
    o: usize,
    h: usize,
    station: usize,
    d: usize,
) -> Result<(Vec<usize>, Vec<usize>), Failure> {
    if station != h {
        return Err(NoInterchange);
    }
    Ok((freight(t, o, h, false)?, freight(t, station, d, true)?))
}

struct Fixture {
    town: Town,
    road: Vec<usize>,
    rail: Vec<usize>,
    controls: [bool; 9],
    visits: [u32; 4],
    walks: [Option<usize>; 4],
}
impl Fixture {
    fn new(mut town: Town) -> Check<Self> {
        town.sandbox = true;
        let n = town.n;
        // Reserve an empty part of the private QA copy. Never flatten a lot
        // or a utility installed by the mayor.
        let origin = [(2, 2), (n - 39, 2), (2, n - 30), (n - 39, n - 30)]
            .into_iter()
            .find(|&(x, y)| {
                (y..y + 27).all(|v| {
                    (x..x + 37).all(|u| {
                        let i = v * n + u;
                        matches!(
                            town.cells[i].kind,
                            Kind::Grass | Kind::Tree | Kind::Hill | Kind::Water
                        ) && town.layers(i).is_empty()
                    })
                })
            })
            .ok_or("找不到空白研究區")?;
        let at = |x: usize, y: usize| (origin.1 + y) * n + origin.0 + x;
        for y in 0..27 {
            for x in 0..37 {
                town.cells[at(x, y)] = Cell {
                    kind: Kind::Grass,
                    level: 0,
                };
            }
        }
        let (o, h, d, h3) = (at(2, 2), at(9, 1), at(20, 6), at(14, 1));
        for x in 9..=23 {
            town.place(at(x, 5), code("rail"))?;
        }
        for y in 1..=7 {
            town.place(at(30, y), code("rail"))?;
        }
        for x in 2..=6 {
            town.place(at(x, 16), code("rail"))?;
        }
        for (x, y, id) in [
            (2, 2, "coldStorage"),
            (9, 1, "intermodalHub"),
            (14, 1, "intermodalHub"),
            (20, 6, "intermodalHub"),
            (5, 1, "distributionCenter"),
            (5, 8, "grainSilo"),
            (11, 9, "steelYard"),
            (14, 6, "containerLogistics"),
            (25, 0, "intermodalHub"),
            (31, 1, "intermodalHub"),
            (3, 17, "station"),
            (6, 17, "bookshop"),
            (11, 17, "tearoom"),
            (16, 17, "chippy"),
            (12, 23, "bookshop"),
        ] {
            town.place(at(x, y), code(id))?;
        }
        town.place(at(1, 5), Kind::Park)?;
        for (lo, hi, y) in [(2, 8, 4), (10, 13, 8), (2, 17, 18), (10, 14, 24)] {
            for x in lo..=hi {
                town.place(at(x, y), Kind::Road)?;
            }
        }
        let (road, route) = handoff(&town, o, h, h, d).map_err(|_| "研究場地連接失敗")?;
        let controls = [
            freight(&town, at(5, 1), o, false).is_ok(),
            freight(&town, o, at(5, 8), false) == Err(NoAccess),
            freight(&town, o, at(11, 9), false) == Err(Disconnected),
            freight(&town, o, at(1, 5), false) == Err(WrongFacility),
            freight(&town, h, d, true).is_ok(),
            freight(&town, h, at(25, 0), true) == Err(NoAccess),
            freight(&town, h, at(31, 1), true) == Err(Disconnected),
            freight(&town, h, at(14, 6), true) == Err(WrongFacility),
            handoff(&town, o, h, h3, d) == Err(NoInterchange),
        ];
        let walks = [at(6, 17), at(11, 17), at(16, 17), at(12, 23)].map(|i| {
            path(&town, at(3, 17), i, false)
                .ok()
                .map(|p| p.len() + 1)
                .filter(|&n| n <= 18)
        });
        let weights = walks.map(|n| n.map_or(0, |d| 19 - d) as u32);
        let sum = weights.iter().sum::<u32>().max(1);
        let mut seen = 0;
        let visits = weights.map(|w| {
            let k = seen;
            seen += w;
            100 * seen / sum - 100 * k / sum
        });
        Ok(Self {
            town,
            road,
            rail: route,
            controls,
            walks,
            visits,
        })
    }
    fn open(&self, track: bool) -> bool {
        if track {
            self.rail.iter().all(|&i| rail(&self.town, i))
        } else {
            self.road.iter().all(|&i| self.town.cells[i].kind.is_road())
        }
    }
    fn toggle(&mut self, track: bool) -> Check<()> {
        let r = if track { &self.rail } else { &self.road };
        let k = if self.open(track) {
            Kind::Clear
        } else if track {
            code("rail")
        } else {
            Kind::Road
        };
        self.town.place(r[r.len() / 2], k)
    }
}

#[derive(Clone, Copy)]
struct Trip {
    home: usize,
    work: Option<usize>,
    distance: usize,
    mode: usize,
}

fn trips(l: &Life) -> Vec<Trip> {
    l.trips()
        .map(|(home, work, distance)| Trip {
            home,
            work,
            distance,
            mode: match distance {
                0 => 3,
                1..=18 => 0,
                19..=36 => 1,
                _ => 2,
            },
        })
        .collect()
}

fn conserved(total: f32, values: [f32; 4], tolerance: f32) -> bool {
    values.iter().all(|&v| v >= 0.) && (total - values.iter().sum::<f32>()).abs() <= tolerance
}

#[derive(Clone, Copy)]
struct Snapshot {
    day: u32,
    pop: i32,
    jobs: i32,
    money: i32,
    same: bool,
}
fn snapshot(a: &Town, b: &Town) -> Check<Snapshot> {
    let stats = a.stats();
    let bytes = |t: &Town| serde_json::to_vec(t).map_err(|_| "比較城市資料時發生錯誤");
    Ok(Snapshot {
        day: a.day,
        pop: stats.pop,
        jobs: stats.jobs,
        money: a.cash,
        same: bytes(a)? == bytes(b)?,
    })
}
struct Survey {
    rows: Vec<Trip>,
    before: Snapshot,
    after: Snapshot,
}
/// Sixty days under the automatic mayor, in a game of its own. A default game
/// cannot reach the player's slots.
fn sixty_days() -> State {
    let mut state = State::new(Town::generate(108, SEED, 1));
    state.automation.on = true;
    let mut g = Game::default();
    g.replace(state);
    g.page = Page::City;
    for _ in 0..60 {
        g.tick(0.9);
    }
    g.state
}
impl Survey {
    fn run() -> Check<(Fixture, Self)> {
        let (study, control) = (sixty_days(), sixty_days());
        let rows = trips(&study.life);
        let before = snapshot(&study.town, &control.town)?;
        let mut test = Fixture::new(study.town)?;
        // The two city copies receive the same construction and track edits.
        // Only one dispatches any cargo. Compare complete serialized state.
        let mut other = test.town.clone();
        let mut dispatch = Dispatch::default();
        dispatch.send(A);
        while dispatch.loads[A].stage == Road {
            dispatch.step(&test);
        }
        let cut = test.rail[test.rail.len() / 2];
        test.toggle(true)?;
        other.place(cut, Kind::Clear)?;
        dispatch.step(&test);
        test.toggle(true)?;
        other.place(cut, code("rail"))?;
        dispatch.run(&test);
        if dispatch.loads[A].stage != Held || dispatch.balance() != [13, 0, 7] {
            return Err("貨物交接或數量檢查失敗");
        }
        let mut experiment = test.town.clone();
        for _ in 0..5 {
            experiment.tick();
            other.tick();
        }
        let after = snapshot(&experiment, &other)?;
        Ok((
            test,
            Self {
                rows,
                before,
                after,
            },
        ))
    }
}
struct Lab {
    map: Fixture,
    dispatch: Dispatch,
    survey: Survey,
    note: &'static str,
}
impl Lab {
    fn new() -> Check<Self> {
        let (map, survey) = Survey::run()?;
        Ok(Self {
            map,
            dispatch: Dispatch::default(),
            survey,
            note: "先派車，再按前進或運行。中斷期間保留貨物與路權，修復後可續行。",
        })
    }
    fn act(&mut self, action: usize) {
        let d = &mut self.dispatch;
        self.note = match action {
            0 => {
                if d.step(&self.map) {
                    "已前進一格"
                } else {
                    "目前無可通行的車輛。請檢查路網或派車。"
                }
            }
            1 => {
                d.run(&self.map);
                "已運行至全部到站或無法通行"
            }
            2 | 3 => match self.map.toggle(action == 3) {
                Ok(()) => "已變更研究城的道路或軌道，營運城市不受影響",
                Err(e) => e,
            },
            4 => {
                d.send(ROAD);
                "已檢查配送任務，車輛從冷藏庫出發"
            }
            5 => {
                d.send(TRAIN);
                "已檢查鐵路貨運任務"
            }
            6 => {
                if d.loads[TRAIN].stage == Arrived {
                    d.loads[TRAIN].stage = Unloaded;
                    "貨物已卸載，原數量不變"
                } else {
                    "請先讓貨列到站"
                }
            }
            7 => {
                d.send(FIRST);
                d.send(FIRST + 1);
                "兩車依序登記，同一時間只有一輛可進入區間"
            }
            8 | 9 => {
                d.send(A + action - 8);
                "已檢查批次。道路與鐵路必須在同一座聯運中心交貨。"
            }
            _ => "研究未寫入遊戲存檔",
        };
    }
}

const TEXT: u32 = 0xe8f4ef;
const MINT: u32 = 0x85e0c7;
const GOLD: u32 = 0xffd287;
const RED: u32 = 0xff927d;
const DARK: u32 = 0x102130;
const CARD: u32 = 0x1d3544;
const MUTED: u32 = 0xb0c8cd;

struct Ui<'a>(&'a mut Canvas, &'a mut Type);
impl Ui<'_> {
    fn label(&mut self, x: i32, y: i32, size: u16, color: u32, value: impl AsRef<str>) {
        self.1.draw(self.0, x, y, size, color, value.as_ref());
    }
    fn button(&mut self, x: i32, y: i32, w: i32, name: &str, on: bool) {
        self.0.panel(x, y, w, 36, if on { MINT } else { 0x325164 });
        self.label(x + 12, y + 7, 16, if on { DARK } else { TEXT }, name);
    }
    fn lane(&mut self, x: i32, y: i32, k: usize, lab: &Lab) {
        let load = lab.dispatch.loads[k];
        let on_track = k > ROAD && (k < A || !matches!(load.stage, Road | Ready));
        let broken = matches!(load.stage, Rail | Road) && !lab.map.open(on_track);
        let color = if broken {
            RED
        } else if load.stage == Queue {
            GOLD
        } else {
            MINT
        };
        let state = if broken { "中斷" } else { load.stage.name() };
        self.label(
            x,
            y,
            16,
            color,
            format!("{}  {} 件   {state}", NAMES[k], QTY[k]),
        );
        let route = if on_track {
            &lab.map.rail
        } else {
            &lab.map.road
        };
        let x = x + 244;
        let gap = 280 / (route.len() as i32 - 1).max(1);
        self.0.rect(
            x,
            y + 11,
            280,
            3,
            if on_track { 0x626e78 } else { 0x647265 },
        );
        for j in 0..route.len() {
            let cut = j == route.len() / 2 && !lab.map.open(on_track);
            self.0.rect(
                x + j as i32 * gap - 3,
                y + 8,
                7,
                9,
                if cut { RED } else { MUTED },
            );
        }
        if load.stage != Ready {
            let at = x + load.pos as i32 * gap;
            self.0.rect(at - 10, y - 1, 21, 14, color);
            self.0.rect(at - 9, y + 12, 6, 5, DARK);
            self.0.rect(at + 4, y + 12, 6, 5, DARK);
            self.0.rect(at + 3, y + 1, 6, 6, DARK);
        }
    }
}
fn hit(x: i32, y: i32, left: i32, top: i32, width: i32) -> bool {
    (left..left + width).contains(&x) && (top..top + 36).contains(&y)
}
const ACTIONS: [(i32, i32, i32, &str); 10] = [
    (60, 113, 110, "前進一步"),
    (185, 113, 140, "運行至停點"),
    (340, 113, 142, "拆除道路"),
    (497, 113, 142, "拆除軌道"),
    (80, 344, 152, "派出貨車"),
    (686, 344, 145, "派出貨列"),
    (843, 344, 132, "到站卸貨"),
    (80, 580, 181, "兩車依序發車"),
    (686, 580, 145, "送出批次 A"),
    (843, 580, 145, "送出批次 B"),
];
impl Logistics {
    fn init(&self) -> &Check<Lab> {
        self.lab.get_or_init(Lab::new)
    }
    pub fn click(&mut self, x: i32, y: i32) -> bool {
        if hit(x, y, 1095, 53, 123) {
            return true;
        }
        if hit(x, y, 943, 53, 140) {
            *self = Self::default();
            return false;
        }
        if hit(x, y, 497, 53, 190) || hit(x, y, 702, 53, 216) {
            self.passenger = x >= 702;
            return false;
        }
        let _ = self.init();
        let Some(Ok(l)) = self.lab.get_mut() else {
            return false;
        };
        if self.passenger {
            if hit(x, y, 60, 113, 110) {
                self.page = self.page.saturating_sub(1);
            }
            if hit(x, y, 185, 113, 140) {
                self.page = (self.page + 1).min(l.survey.rows.len().saturating_sub(1) / 8);
            }
        } else if let Some(action) = ACTIONS.iter().position(|&(a, b, w, _)| hit(x, y, a, b, w)) {
            l.act(action);
        }
        false
    }
    pub fn draw(&self, p: &mut Canvas, f: &mut Type) {
        let mut u = Ui(p, f);
        u.0.panel(30, 24, 1220, 750, DARK);
        u.label(59, 44, 26, TEXT, "物流研究室");
        u.label(60, 80, 15, GOLD, "獨立測試城    不會存檔    種子 20261104");
        u.button(497, 53, 190, "貨運與區間路權", !self.passenger);
        u.button(702, 53, 216, "通勤、高街與城鎮比對", self.passenger);
        u.button(943, 53, 140, "重設實驗", false);
        u.button(1095, 53, 123, "返回地圖", false);
        match self.init() {
            Err(note) => u.label(60, 192, 19, RED, note),
            Ok(l) if self.passenger => self.draw_passenger(&mut u, l),
            Ok(l) => self.draw_cargo(&mut u, l),
        }
    }
    fn draw_cargo(&self, u: &mut Ui<'_>, l: &Lab) {
        let d = &l.dispatch;
        for (x, y, name) in [
            (55, 164, "053   道路配送"),
            (661, 164, "054   鐵路貨運"),
            (55, 400, "055   區間路權"),
            (661, 400, "057   冷鏈聯運"),
        ] {
            u.0.panel(x, y, 564, 228, CARD);
            u.label(x + 24, y + 15, 21, TEXT, name);
        }
        for (i, &(x, y, w, name)) in ACTIONS.iter().enumerate() {
            let title = match i {
                2 if !l.map.open(false) => "修復道路",
                3 if !l.map.open(true) => "重鋪軌道",
                _ => name,
            };
            u.button(x, y, w, title, matches!(i, 0 | 1) || title != name);
        }
        let check = l.map.controls.into_iter().filter(|p| *p).count();
        u.label(
            667,
            120,
            17,
            if check == 9 { MINT } else { RED },
            format!("連通與反例驗證 {check}/9     研究步數 {}", d.steps),
        );
        u.label(
            80,
            224,
            17,
            MUTED,
            format!("冷藏庫 → 聯運一站     道路 {} 格", l.map.road.len()),
        );
        u.label(
            686,
            224,
            17,
            MUTED,
            format!("聯運一站 → 聯運二站     軌道 {} 格", l.map.rail.len()),
        );
        u.lane(80, 266, ROAD, l);
        u.lane(686, 266, TRAIN, l);
        u.label(80, 305, 15, MUTED, "對照組包含無前接、道路不通與非物流設施");
        u.label(
            686,
            305,
            15,
            MUTED,
            "對照組包含靠近未貼軌、支線不通與非車站設施",
        );
        let holder = d.owner.map_or("無", |i| NAMES[i]);
        u.label(
            80,
            453,
            17,
            GOLD,
            format!("持有路權   {holder}       等候  {} 列", d.waiting.len()),
        );
        u.lane(80, 496, FIRST, l);
        u.lane(80, 536, FIRST + 1, l);
        u.label(
            686,
            453,
            16,
            MUTED,
            "冷藏庫 → 公路 → 聯運一站 → 鐵路 → 聯運二站",
        );
        u.lane(686, 496, A, l);
        u.lane(686, 536, B, l);
        let [src, moving, held] = d.balance();
        u.0.panel(55, 643, 1170, 54, CARD);
        u.label(80,656,19,MINT,format!("052   食物帳     來源 {src}      在途 {moving}      已保管 {held}       合計 {} / 20",src+moving+held));
        u.label(60, 718, 17, GOLD, l.note);
    }

    fn draw_passenger(&self, u: &mut Ui<'_>, l: &Lab) {
        let rows = &l.survey.rows;
        let mut totals = [0u32; 4];
        let mut balanced = true;
        for row in rows {
            totals[row.mode] += 1;
            let mut demand = [0.; 4];
            demand[row.mode] = 1.;
            balanced &= conserved(1., demand, 0.3);
        }
        u.button(60, 113, 110, "上一頁", false);
        u.button(185, 113, 140, "下一頁", false);
        u.label(
            344,
            120,
            17,
            MINT,
            format!(
                "第 {} / {} 頁     步行 {}     單車 {}     汽車 {}     未服務 {}",
                self.page + 1,
                rows.len().div_ceil(8).max(1),
                totals[0],
                totals[1],
                totals[2],
                totals[3]
            ),
        );
        u.0.panel(55, 166, 586, 468, CARD);
        u.label(77, 182, 21, TEXT, "056   通勤起訖");
        u.label(
            77,
            218,
            16,
            MUTED,
            "住宅座標                工作座標                 路程             運具估計",
        );
        let xy = |i: usize| format!("({},{})", i % l.map.town.n + 1, i / l.map.town.n + 1);
        for (j, row) in rows.iter().skip(self.page * 8).take(8).enumerate() {
            let y = 256 + j as i32 * 41;
            u.label(77, y, 17, TEXT, xy(row.home));
            u.label(224, y, 17, TEXT, row.work.map_or_else(|| "待業".into(), xy));
            u.label(372, y, 17, MUTED, format!("{} 格", row.distance));
            u.label(
                483,
                y,
                17,
                if row.mode == 3 { GOLD } else { MINT },
                ["步行", "單車", "汽車", "未服務"][row.mode],
            );
        }
        if rows.is_empty() {
            u.label(77, 275, 18, GOLD, "這次自治尚未產生工作年齡樣本。");
        }
        u.label(
            77,
            586,
            16,
            MINT,
            format!(
                "{} 筆居民樣本    逐列容差 0.3    {}",
                rows.len(),
                if rows.is_empty() {
                    "無資料"
                } else if balanced {
                    "守恆"
                } else {
                    "有差異"
                }
            ),
        );
        u.0.panel(657, 166, 567, 226, CARD);
        u.label(680, 182, 21, TEXT, "高街步行圈    半徑 18");
        u.label(
            680,
            215,
            16,
            GOLD,
            "每站 100 人為合成需求，實際步行距離決定分配",
        );
        for (i, name) in ["書店", "茶室", "炸魚薯條店", "孤立書店"]
            .iter()
            .enumerate()
        {
            let y = 248 + 32 * i as i32;
            u.label(680, y, 16, TEXT, name);
            u.label(
                806,
                y,
                16,
                MUTED,
                l.map.walks[i].map_or_else(|| "未連通".into(), |d| format!("{d} 格")),
            );
            u.0.rect(894, y + 6, 220, 8, DARK);
            u.0.rect(894, y + 6, 220 * l.map.visits[i] as i32 / 100, 8, MINT);
            u.label(1120, y, 16, MINT, format!("{} 人", l.map.visits[i]));
        }
        u.0.panel(657, 407, 567, 227, CARD);
        u.label(680, 423, 21, TEXT, "城市狀態對照");
        u.label(
            680,
            458,
            16,
            MUTED,
            "日數        人口       職缺         金庫           儲存資料",
        );
        for (i, s) in [l.survey.before, l.survey.after].iter().enumerate() {
            let y = 496 + i as i32 * 41;
            u.label(680, y, 17, TEXT, s.day.to_string());
            u.label(760, y, 17, TEXT, s.pop.to_string());
            u.label(847, y, 17, TEXT, s.jobs.to_string());
            u.label(938, y, 17, TEXT, s.money.to_string());
            u.label(
                1045,
                y,
                17,
                if s.same { MINT } else { RED },
                if s.same {
                    "逐位元相同"
                } else {
                    "有差異"
                },
            );
        }
        u.label(
            680,
            586,
            15,
            MUTED,
            "比對記憶體中的城鎮序列化結果，不含即時車流。",
        );
        u.label(60,660,17,TEXT,"市長自治 60 天後，從 Rust 居民樣本讀取住處、工作地與實際通勤路徑。缺少工作或可行路徑時列為未服務。");
        u.label(60,701,17,MUTED,"估計以 18 格內步行、19 至 36 格騎單車、更遠搭車計算。兩組城市相同施工，僅一組派送貨物，再推進 5 天。");
    }
}

impl Logistics {
    pub fn click_phone(&mut self, x: i32, y: i32) -> bool {
        if hit(x, y, 9, 12, 85) {
            return true;
        }
        if hit(x, y, 280, 12, 101) {
            *self = Self::default();
            return false;
        }
        if (59..100).contains(&y) {
            self.passenger = x >= 195;
            return false;
        }
        let _ = self.init();
        let Some(Ok(l)) = self.lab.get_mut() else {
            return false;
        };
        if self.passenger {
            if hit(x, y, 9, 109, 114) {
                self.page = self.page.saturating_sub(1);
            }
            if hit(x, y, 265, 109, 116) {
                self.page = (self.page + 1).min(l.survey.rows.len().saturating_sub(1) / 8);
            }
            return false;
        }
        let action = if (107..150).contains(&y) && (8..382).contains(&x) {
            Some(((x - 8) / 94) as usize)
        } else {
            [
                (265, 214, 110),
                (151, 330, 109),
                (265, 330, 110),
                (248, 447, 127),
                (151, 571, 109),
                (265, 571, 110),
            ]
            .iter()
            .position(|&(a, b, w)| hit(x, y, a, b, w))
            .map(|i| i + 4)
        };
        if let Some(i) = action {
            l.act(i);
        }
        false
    }

    pub fn draw_phone(&self, p: &mut Canvas, f: &mut Type) {
        p.rgb.fill(DARK);
        let mut u = Ui(p, f);
        u.button(9, 12, 85, "‹ 返回", false);
        u.label(121, 16, 21, TEXT, "物流研究室");
        u.button(280, 12, 101, "重設研究", false);
        u.button(9, 61, 181, "四項貨運實驗", !self.passenger);
        u.button(199, 61, 182, "旅次及城市比對", self.passenger);
        let l = match self.init() {
            Ok(l) => l,
            Err(e) => {
                u.label(12, 153, 15, RED, e);
                return;
            }
        };
        if self.passenger {
            self.phone_survey(&mut u, l);
            return;
        }
        let d = &l.dispatch;
        let road = l.map.open(false);
        let rail = l.map.open(true);
        let labels = [
            "一步",
            "運行",
            if road { "拆道路" } else { "修道路" },
            if rail { "拆鐵軌" } else { "鋪鐵軌" },
        ];
        for (i, label) in labels.iter().enumerate() {
            u.button(
                9 + 94 * i as i32,
                109,
                88,
                label,
                i < 2 || i == 2 && !road || i == 3 && !rail,
            );
        }
        for (y, title) in [
            (156, "053  道路配送"),
            (272, "054  鐵路貨運"),
            (389, "055  區間路權"),
            (513, "057  冷鏈聯運"),
        ] {
            u.0.panel(9, y, 372, 108, CARD);
            u.label(20, y + 10, 17, TEXT, title);
        }
        u.label(
            180,
            165,
            14,
            MUTED,
            format!("冷藏庫至聯運站   {} 格", l.map.road.len()),
        );
        u.label(
            180,
            281,
            14,
            MUTED,
            format!("聯運站間   {} 格", l.map.rail.len()),
        );
        let holder = d.owner.map_or("無", |i| NAMES[i]);
        u.label(
            178,
            398,
            14,
            GOLD,
            format!("路權 {holder}    等候 {} 列", d.waiting.len()),
        );
        u.label(179, 522, 14, MUTED, "來源 → 中轉 → 收貨");
        for (k, (x, y)) in [
            (20, 206),
            (20, 322),
            (20, 425),
            (20, 458),
            (20, 547),
            (20, 582),
        ]
        .into_iter()
        .enumerate()
        {
            let c = d.loads[k];
            let train = k > ROAD && (k < A || !matches!(c.stage, Road | Ready));
            let stopped = matches!(c.stage, Road | Rail) && !l.map.open(train);
            let status = if stopped { "中斷" } else { c.stage.name() };
            let color = if stopped {
                RED
            } else if c.stage == Queue {
                GOLD
            } else {
                MINT
            };
            let n = if train {
                l.map.rail.len()
            } else {
                l.map.road.len()
            };
            if k <= TRAIN {
                u.label(x, y - 8, 15, color, format!("{} 件   {status}", QTY[k]));
                u.label(x, y + 18, 15, MUTED, format!("里程 {} / {}", c.pos, n - 1));
            } else {
                u.label(x, y, 14, color, format!("{}  {status}", NAMES[k]));
                let w = if k >= A { 104 } else { 192 };
                let by = y + 21;
                u.0.rect(x, by, w, 4, DARK);
                u.0.rect(
                    x,
                    by,
                    (w * c.pos as i32 / (n - 1) as i32).clamp(0, w),
                    4,
                    color,
                );
            }
        }
        for (x, y, w, label) in [
            (265, 214, 110, "貨車發車"),
            (151, 330, 109, "貨列發車"),
            (265, 330, 110, "卸載"),
            (248, 447, 127, "兩車發車"),
            (151, 571, 109, "派批次 A"),
            (265, 571, 110, "派批次 B"),
        ] {
            u.button(x, y, w, label, false);
        }
        let [src, moving, held] = d.balance();
        u.0.panel(9, 637, 372, 76, CARD);
        u.label(
            19,
            647,
            16,
            MINT,
            format!(
                "來源 {src}    在途 {moving}    保管 {held}    共 {} 件",
                src + moving + held
            ),
        );
        u.label(
            19,
            679,
            15,
            TEXT,
            format!(
                "路網檢查 {}/9      第 {} 步",
                l.map.controls.iter().filter(|&&v| v).count(),
                d.steps
            ),
        );
        for (i, msg) in l
            .note
            .chars()
            .collect::<Vec<_>>()
            .chunks(22)
            .take(2)
            .enumerate()
        {
            u.label(
                14,
                729 + 25 * i as i32,
                15,
                GOLD,
                msg.iter().collect::<String>(),
            );
        }
        u.label(
            15,
            802,
            14,
            MUTED,
            "獨立測試城    不會存檔    種子 20261104",
        );
    }
    fn phone_survey(&self, u: &mut Ui<'_>, l: &Lab) {
        let rows = &l.survey.rows;
        u.button(9, 109, 114, "上一頁", false);
        u.button(265, 109, 116, "下一頁", false);
        u.label(
            150,
            116,
            16,
            TEXT,
            format!("{} / {} 頁", self.page + 1, rows.len().div_ceil(8).max(1)),
        );
        u.0.panel(9, 156, 372, 293, CARD);
        u.label(
            20,
            167,
            16,
            GOLD,
            "住處              工作地          距離      估計運具",
        );
        let xy = |i: usize| format!("{},{}", i % l.map.town.n + 1, i / l.map.town.n + 1);
        if rows.is_empty() {
            u.label(20, 211, 16, MUTED, "未取樣到工作年齡居民。");
        }
        for (j, r) in rows.iter().skip(self.page * 8).take(8).enumerate() {
            let y = 201 + 30 * j as i32;
            u.label(20, y, 15, TEXT, xy(r.home));
            u.label(120, y, 15, TEXT, r.work.map_or_else(|| "待業".into(), xy));
            u.label(212, y, 15, MUTED, r.distance.to_string());
            u.label(288, y, 15, MINT, ["步行", "單車", "汽車", "未服務"][r.mode]);
        }
        u.0.panel(9, 461, 372, 161, CARD);
        u.label(20, 472, 16, GOLD, "高街步行圈   半徑 18   合成 100 人");
        for (i, name) in ["書店", "茶室", "炸魚薯條店", "孤立書店"]
            .iter()
            .enumerate()
        {
            let y = 505 + i as i32 * 27;
            u.label(20, y, 15, TEXT, name);
            u.label(
                157,
                y,
                15,
                MUTED,
                l.map.walks[i].map_or_else(|| "未連通".into(), |d| format!("{d} 格")),
            );
            u.label(281, y, 15, MINT, format!("{} 人", l.map.visits[i]));
        }
        u.0.panel(9, 634, 372, 113, CARD);
        u.label(20, 644, 16, GOLD, "城市資料對照    不含即時車流");
        for (i, s) in [l.survey.before, l.survey.after].into_iter().enumerate() {
            u.label(
                20,
                677 + 30 * i as i32,
                15,
                if s.same { MINT } else { RED },
                format!(
                    "第 {} 天    人口 {}    金庫 {}    {}",
                    s.day,
                    s.pop,
                    s.money,
                    if s.same { "相同" } else { "有差異" }
                ),
            );
        }
        u.label(
            14,
            764,
            14,
            MUTED,
            "市長自治 60 日。取樣居民的實際住處與工作地，",
        );
        u.label(
            14,
            789,
            14,
            MUTED,
            "以通勤路徑長度估算運具。未接通者列為未服務。",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Fixture {
        Fixture::new(Town::generate(108, SEED, 3)).unwrap()
    }
    #[test]
    fn road_and_rail_require_the_correct_terminal_and_connection() {
        let mut map = fixture();
        assert_eq!(map.controls, [true; 9]);
        let mut d = Dispatch::default();
        d.send(ROAD);
        d.send(TRAIN);
        map.toggle(false).unwrap();
        d.run(&map);
        assert_eq!((d.loads[ROAD].stage, d.loads[ROAD].pos), (Road, 0));
        assert_eq!(d.loads[TRAIN].stage, Arrived);
        map.toggle(false).unwrap();
        d.run(&map);
        assert_eq!(d.loads[ROAD].stage, Delivered);
    }
    #[test]
    fn section_is_exclusive_and_held_through_repairs() {
        let mut map = fixture();
        let mut d = Dispatch::default();
        d.send(FIRST);
        d.send(FIRST + 1);
        assert_eq!(d.owner, Some(FIRST));
        d.step(&map);
        assert_eq!(d.loads[FIRST + 1].stage, Queue);
        map.toggle(true).unwrap();
        let pos = d.loads[FIRST].pos;
        assert!(!d.step(&map));
        assert_eq!(d.loads[FIRST].pos, pos);
        assert_eq!(d.owner, Some(FIRST));
        map.toggle(true).unwrap();
        while d.owner == Some(FIRST) {
            assert!(d.step(&map));
        }
        assert_eq!(d.owner, Some(FIRST + 1));
        assert_eq!(d.loads[FIRST + 1].pos, 0);
        d.run(&map);
        assert!(d.owner.is_none());
        assert!(
            d.loads[FIRST..=FIRST + 1]
                .iter()
                .all(|c| c.stage == Arrived)
        );
    }
    #[test]
    fn cold_chain_handoff_balances_and_can_be_cancelled() {
        let mut map = fixture();
        let mut d = Dispatch::default();
        d.send(A);
        d.send(B);
        assert_eq!(d.balance(), [5, 15, 0]);
        while d.loads[A].stage == Road {
            assert!(d.step(&map));
        }
        map.toggle(true).unwrap();
        d.run(&map);
        assert_eq!(d.balance(), [5, 15, 0]);
        map.toggle(true).unwrap();
        while d.step(&map) {
            assert_eq!(d.balance().iter().sum::<u8>(), 20);
        }
        assert_eq!(d.balance(), [5, 0, 15]);
        assert_eq!(Dispatch::default().balance(), [20, 0, 0]);
    }
    #[test]
    fn passenger_study_is_read_only_and_uses_a_real_network() {
        let (map, s) = Survey::run().unwrap();
        assert_eq!((s.before.day, s.after.day), (61, 66));
        assert!(s.before.same && s.after.same);
        assert!(s.before.pop > 0 && s.rows.iter().any(|r| r.work.is_some() && r.distance > 0));
        println!(
            "OD day={} population={} rows={} served={}",
            s.before.day,
            s.before.pop,
            s.rows.len(),
            s.rows.iter().filter(|r| r.mode != 3).count()
        );
        assert!(map.visits[..3].iter().all(|&count| count > 0));
        assert_eq!(map.visits[3], 0);
        assert_eq!(map.visits.iter().sum::<u32>(), 100);
        assert!(conserved(1., [0.2, 0.4, 0.1, 0.1], 0.3));
        assert!(!conserved(1., [0.2, 0.4, 0.1, 0.1], 0.));
    }
    #[test]
    fn controls_reopen_and_reset_without_persistence() {
        let mut panel = Logistics::default();
        for (x, y) in [(700, 597), (190, 122)] {
            assert!(!panel.click(x, y));
        }
        assert_eq!(
            panel.init().as_ref().unwrap().dispatch.balance(),
            [13, 0, 7]
        );
        panel.click(950, 62);
        assert!(panel.lab.get().is_none());
        assert!(panel.click(1101, 66));
    }
}
