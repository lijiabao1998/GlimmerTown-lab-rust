use crate::{
    archive::{self, Preferences, State},
    catalog,
    goals::{self, Mode},
    hud,
    life::Ledger,
    sim::{
        Kind::{self, *},
        Stats, Town,
    },
    terrain,
    world::View,
};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
};

pub const SIZES: [usize; 7] = [72, 108, 144, 216, 432, 648, 1000];
pub const SPEEDS: [u8; 5] = [0, 1, 2, 3, 5];
pub const CATS: [(&str, &str); 9] = [
    ("base", "基本"),
    ("road", "道路"),
    ("zone", "分區"),
    ("svc", "服務"),
    ("mega", "大型"),
    ("culture", "文化"),
    ("civic", "民生"),
    ("resource", "資源"),
    ("terra", "地形"),
];
pub const DIFF: [&str; 4] = ["簡單", "標準", "困難", "沙盒"];
pub const LAYERS: [&str; 18] = [
    "地形",
    "電力",
    "給水",
    "污染",
    "交通估計",
    "地價估計",
    "公共服務",
    "軌道",
    "資源",
    "犯罪估計",
    "清運估計",
    "排水",
    "住房",
    "防災估計",
    "事故",
    "教育",
    "醫療",
    "消防",
];
pub const CORE: [Option<Kind>; 15] = [
    None,
    Some(Clear),
    Some(Road),
    Some(Home),
    Some(Shop),
    Some(Factory),
    Some(Office),
    Some(Tree),
    Some(Fill),
    Some(Park),
    Some(Power),
    Some(Tower),
    Some(Dig),
    Some(Land),
    Some(Raise),
];
pub fn name(k: Option<Kind>) -> &'static str {
    match k {
        None => "檢視",
        Some(Project(id)) => catalog::get(id).name,
        Some(Grass) => "草地",
        Some(Tree) => "種樹",
        Some(Hill) => "高地",
        Some(Water) => "河海",
        Some(Road) => "支路",
        Some(Home) => "住宅區",
        Some(Shop) => "商業區",
        Some(Factory) => "工業區",
        Some(Office) => "辦公區",
        Some(Power) => "電廠",
        Some(Tower) => "水塔",
        Some(Park) => "公園",
        Some(Clear) => "拆除",
        Some(Dig) => "挖水",
        Some(Land) => "填土",
        Some(Fill) => "填草",
        Some(Raise) => "抬升削平",
    }
}
pub fn category(k: Option<Kind>) -> usize {
    match k {
        Some(Project(id)) => CATS
            .iter()
            .position(|c| c.0 == catalog::get(id).cat)
            .unwrap_or(0),
        None | Some(Clear) => 0,
        Some(Road) => 1,
        Some(Home | Shop | Factory | Office | Tree | Fill) => 2,
        Some(Dig | Land | Raise) => 8,
        _ => 3,
    }
}
/// The toolbar groups projects by type. The full directory groups them by use.
pub const SECTIONS: [&str; 12] = [
    "基本",
    "路網",
    "大眾運輸",
    "分區綠化",
    "基建",
    "緊急",
    "醫療",
    "教育",
    "產業",
    "休閒",
    "市政",
    "地形",
];
fn section(k: Option<Kind>) -> usize {
    use catalog::Class as C;
    match k {
        None | Some(Clear) => 0,
        Some(Road) => 1,
        Some(Home | Shop | Office | Factory | Tree | Fill) => 3,
        Some(Power | Tower) => 4,
        Some(Park) => 9,
        Some(Project(id)) => {
            let e = catalog::get(id);
            match e.id {
                "levee" => 11,
                "interchange" | "flyover" | "oneway" | "light" | "rdec" | "lvline" | "udline"
                | "hvline" | "ugcable" | "wpipe" | "waterMain" | "sewerMain" => 1,
                "intermodalHub" | "bulkTerminal" | "containerPort" | "megaport" | "airport"
                | "port" | "dock" | "marina" | "freight" | "parking" => 2,
                "ambulance" | "shelterPark" => 5,
                "crematorium" | "cemetery" | "bigCemetery" | "vetclinic" | "seniorCenter" => 6,
                "institute" | "researchCampus" | "edwardianLibrary" => 7,
                "techpark" | "datacenter" | "tradepost" | "warehouse" | "distributionCenter"
                | "containerLogistics" | "coldStorage" | "grainSilo" | "fuelDepot" | "gasDepot"
                | "steelYard" => 8,
                "socialHousing" | "adminCampus" | "convention" | "resort" | "guesthouse"
                | "hostel" | "hotel" | "market" | "foxFinchPub" | "civichall" | "court"
                | "grandMall" | "post" | "civiccenter" | "bank" => 10,
                _ => match e.class {
                    C::Road => 1,
                    C::Transit => 2,
                    C::Housing => 3,
                    C::Utility | C::Water | C::Power | C::Waste => 4,
                    C::Safety => 5,
                    C::Health => 6,
                    C::Education => 7,
                    C::Food | C::Industry => 8,
                    C::Park | C::Tourism | C::Culture | C::Decor => 9,
                    C::Office | C::Commerce => 10,
                },
            }
        }
        _ => 11,
    }
}
fn matches_search(k: Option<Kind>, q: &str) -> bool {
    if name(k).contains(q) || SECTIONS[section(k)].contains(q) || CATS[category(k)].1.contains(q) {
        return true;
    }
    let Some(Project(i)) = k else { return false };
    let e = catalog::get(i);
    let aliases = match e.id {
        "station" | "grandStation" => "火車 鐵路 車站",
        "hsrStation" => "火車 高鐵 新幹線 城際",
        "police" | "policeBox" => "警察 治安",
        "fire" | "fireStation2" | "fireHQ" => "消防 火警",
        "ambulance" => "醫療 救護",
        "wpipe" => "給水 配水管 水管",
        "udline" | "ugcable" => "地下 電纜",
        "hvline" | "lvline" => "電線 電塔 架空",
        "centralpark" | "grandPark" => "綠地 都會公園",
        "intermodalHub" => "貨運 聯運 轉運",
        "coldStorage" => "冷鏈 冷藏 物流",
        _ => "",
    };
    e.id.to_ascii_lowercase().contains(q)
        || aliases.contains(q)
        || (q.contains('x') && q == format!("{}x{}", e.size, e.size))
}
pub fn route_tool(k: Kind) -> Option<&'static str> {
    if let Project(id) = k {
        let id = catalog::get(id).id;
        if matches!(id, "busrt" | "tramrt" | "railrt" | "metrort") {
            return Some(id);
        }
    }
    None
}
fn roads(a: usize, b: usize, n: usize) -> Vec<usize> {
    let mut result = vec![a];
    let (mut x, mut y) = (a % n, a / n);
    let (tx, ty) = (b % n, b / n);
    let horizontal = x.abs_diff(tx) >= y.abs_diff(ty);
    while (x, y) != (tx, ty) {
        if (horizontal && x != tx) || y == ty {
            x = if x < tx { x + 1 } else { x - 1 };
        } else {
            y = if y < ty { y + 1 } else { y - 1 };
        }
        result.push(y * n + x);
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Economy,
    Observation,
    Logistics,
    Council,
    Disaster,
    Home,
    New,
    Campaign,
    Challenge,
    Settings,
    City,
    Catalog,
    Budget,
    Mayor,
    Achievements,
    History,
    Slots,
    Help,
    Layers,
    Inspect,
    Ledger,
    Goals,
    Stats,
    More,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    LabCopy,
    Open(Page),
    Rule,
    Funds(i32),
    Prize(i32),
    Night,
    ApplySettings,
    Disaster(usize),
    Back,
    Continue,
    Start(Mode),
    Difficulty(u8),
    Size(usize),
    Seed(i32),
    Random,
    Disasters,
    Select(Option<Kind>),
    Category(usize),
    Filter(u8),
    List(i32),
    Favorite(Kind),
    ClearSearch,
    Undo,
    Redo,
    Speed,
    Rotate,
    Zoom(i32),
    Layer(u8),
    Sound,
    Quality,
    Autosave,
    Hints,
    Alerts,
    Save(u8),
    Load(u8),
    Restore(u8),
    Legacy,
    LabSave,
    Share,
    Receive,
    Namespace,
    ToggleMayor,
    Reserve(i32),
    Pace(i32),
    Step,
    Mandate,
    Priority,
    Approve,
    Decline,
    /// One of the four services, and the change in tenths.
    Funding(u8, i8),
    Loan,
    Repay,
    Tax(i32),
    Ledger(u8),
    Follow(usize),
    RestoreSite(u8),
    Target(i32),
    Days(i32),
    PlayGoal,
    Export,
    Import,
    Demo,
}
pub struct Game {
    pub state: State,
    pub stats: Stats,
    pub view: View,
    pub prefs: Preferences,
    pub draft: Preferences,
    pub page: Page,
    pub active: bool,
    pub settings_return: Page,
    pub tool: Option<Kind>,
    pub cat: usize,
    pub tab: u8,
    pub page_no: usize,
    pub search: String,
    pub hover: Option<usize>,
    pub selected: Option<usize>,
    pub pointer: Option<(i32, i32)>,
    pub stroke: Option<usize>,
    pub preview: Vec<usize>,
    pub preview_cost: i32,
    pub size: usize,
    pub difficulty: u8,
    pub seed: u32,
    pub disasters: bool,
    pub mayor: bool,
    pub pace: u32,
    pub reserve: i32,
    pub speed: usize,
    pub layer: u8,
    pub seconds: f32,
    pub message: String,
    pub expires: f32,
    pub cue: u8,
    pub seq: u16,
    original: Option<Box<State>>,
    pub research: crate::logistics::Logistics,
    pub ledger: Ledger,
    pub narrow: bool,
    pub allow_disk: bool,
    pub pending: bool,
    pub backup_mode: bool,
    pub last_save: f32,
    pub dirty: bool,
    pub slots: [String; 3],
    pub slot_ready: [bool; 3],
    pub legacy: bool,
    undo: VecDeque<State>,
    redo: Vec<State>,
    confirm: Option<(usize, f32)>,
}
impl Default for Game {
    fn default() -> Self {
        let town = Town::new();
        let stats = town.stats();
        Self {
            state: State::new(town),
            stats,
            view: View::default(),
            prefs: Preferences::default(),
            draft: Preferences::default(),
            page: Page::Home,
            active: false,
            settings_return: Page::Home,
            tool: None,
            cat: 0,
            tab: 0,
            page_no: 0,
            search: String::new(),
            hover: None,
            selected: None,
            pointer: None,
            stroke: None,
            preview: vec![],
            preview_cost: 0,
            size: 0,
            difficulty: 1,
            seed: 777,
            disasters: true,
            mayor: false,
            pace: 1,
            reserve: 250,
            speed: 1,
            layer: 0,
            seconds: 0.,
            message: String::new(),
            expires: 0.,
            cue: 0,
            seq: 0,
            original: None,
            research: Default::default(),
            ledger: Ledger::default(),
            narrow: false,
            allow_disk: false,
            pending: false,
            backup_mode: false,
            last_save: 0.,
            dirty: false,
            slots: Default::default(),
            slot_ready: [false; 3],
            legacy: false,
            undo: VecDeque::new(),
            redo: vec![],
            confirm: None,
        }
    }
}
impl Game {
    pub fn desktop() -> Self {
        let prefs = Preferences::load();
        let mut g = Self {
            allow_disk: true,
            backup_mode: prefs.sandbox,
            disasters: prefs.disasters,
            prefs,
            legacy: Path::new("town-v1.json").exists(),
            ..Default::default()
        };
        g.scan();
        g
    }
    fn scan(&mut self) {
        if self.allow_disk {
            self.slot_ready = std::array::from_fn(|i| {
                let p = archive::path(i as u8, self.backup_mode);
                p.is_file() || p.with_extension("bak").is_file()
            });
        }
    }
    fn slot_info(&mut self) {
        if self.allow_disk {
            self.slots = std::array::from_fn(|i| {
                if !self.slot_ready[i] {
                    return "空白".into();
                }
                match archive::restore(&archive::path(i as u8, self.backup_mode)) {
                    Ok((s, bak)) => format!(
                        "{} {}日 {}人{}",
                        s.name,
                        s.town.day,
                        s.town.reported_stats().pop,
                        if bak { " 備份" } else { "" }
                    ),
                    Err(_) => "無法讀取".into(),
                }
            });
        }
    }
    fn sound(&mut self, cue: u8) {
        self.seq = self.seq.wrapping_add(1).max(1);
        self.cue = cue;
    }
    pub fn say(&mut self, s: impl Into<String>) {
        self.message = s.into();
        self.expires = self.seconds + 3.5;
    }
    fn error(&mut self, e: &str) {
        self.sound(3);
        self.say(e);
    }
    pub fn refresh(&mut self) {
        self.stats = self.state.town.reported_stats();
        self.state.life.refresh(&self.state.town, &self.stats);
        self.dirty = true;
    }
    pub fn catalog(&self) -> Vec<Option<Kind>> {
        let q = self.search.trim().to_lowercase();
        let mut tools = match if q.is_empty() { self.tab } else { 3 } {
            1 => self.state.recent.iter().copied().map(Some).collect(),
            2 => self.state.favorites.iter().copied().map(Some).collect(),
            _ => CORE
                .iter()
                .copied()
                .chain((0..catalog::ITEMS.len()).map(|i| Some(Project(i as u16))))
                .collect::<Vec<_>>(),
        };
        tools.retain(|&k| {
            if !q.is_empty() {
                matches_search(k, &q)
            } else if self.tab != 0 {
                true
            } else if self.page == Page::Catalog {
                section(k) == self.cat
            } else {
                category(k) == self.cat
            }
        });
        if self.cat == 1 && self.tab == 0 && q.is_empty() {
            tools.sort_by_key(|&k| match k {
                Some(Road) => 1,
                Some(Project(i)) => match catalog::get(i).id {
                    "alley" => 0,
                    "coll" => 2,
                    "art" => 3,
                    "hwy" => 4,
                    "wpipe" => 5,
                    _ => 6,
                },
                _ => 7,
            });
        }
        tools
    }
    pub fn page_size(&self) -> usize {
        if self.page == Page::Catalog {
            if self.narrow { 8 } else { 16 }
        } else if self.narrow && self.page == Page::City {
            3
        } else {
            11
        }
    }
    pub fn cancel(&mut self) {
        self.stroke = None;
        self.preview.clear();
        self.preview_cost = 0;
    }
    fn change_page(&mut self, page: Page) {
        if page == Page::Economy {
            self.state.economy.refresh(&self.state.town, &self.stats);
        }
        self.cancel();
        self.page_no = 0;
        self.tab = 0;
        self.search.clear();
        self.hover = None;
        if matches!(
            page,
            Page::Help
                | Page::Settings
                | Page::Slots
                | Page::New
                | Page::Challenge
                | Page::Campaign
        ) {
            self.settings_return = if self.page == Page::Home {
                Page::Home
            } else if self.active {
                Page::City
            } else {
                Page::Home
            };
        }
        if page == Page::Settings {
            self.draft = self.prefs.clone();
            self.draft.disasters = self.disasters;
        }
        if page == Page::Slots {
            self.backup_mode = if self.active {
                self.state.town.sandbox
            } else {
                self.prefs.sandbox
            };
            self.scan();
            self.slot_info();
        }

        if page == Page::Catalog {
            self.cat = section(self.tool);
        } else if self.page == Page::Catalog {
            self.cat = category(self.tool);
        }
        self.page = page;
    }
    pub fn lab_copy(&self) -> bool {
        self.original.is_some()
    }
    pub fn select(&mut self, k: Option<Kind>) {
        self.change_page(Page::City);
        self.tool = k;
        self.cat = category(k);
        self.expires = 0.;
        if let Some(kind) = k {
            self.state.recent.retain(|&v| v != kind);
            self.state.recent.insert(0, kind);
            self.state.recent.truncate(18);
            if let Some(id) = route_tool(kind) {
                self.say(if id == "metrort" {
                    "點選地鐵控制點，再到交通中心確認施工"
                } else {
                    "依序點選同類車站，至交通中心管理路線"
                });
            }
        }
    }
    pub fn choose_id(&mut self, id: &str) {
        if let Some(i) = catalog::find(id) {
            self.select(Some(Project(i)));
        }
    }
    fn snapshot(&mut self, before: State, entry: String) {
        let max = (3_000_000 / self.state.town.cells.len()).clamp(2, 40);
        while self.undo.len() >= max {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.redo.clear();
        self.state.history.insert(0, entry);
        self.state.history.truncate(40);
        self.refresh();
    }
    pub(crate) fn replace(&mut self, mut state: State) {
        self.original = None;
        state.observatory.reset_stale(state.town.day);
        state.council.sync(&mut state.town);
        self.pace = state.automation.pace;
        self.reserve = state.automation.reserve;
        self.mayor = state.automation.on;
        self.disasters = state.town.disasters;
        let t = &state.town;
        self.view = View {
            n: t.n,
            zoom: if t.n == 20 { 1.5 } else { 1. },
            ..Default::default()
        };
        if t.n != 20 {
            self.view.center_on(terrain::spawn(&t.cells, t.n, t.seed));
        }
        self.pending = false;
        self.state = state;
        self.active = true;
        self.speed = 1;
        self.layer = 0;
        self.selected = None;
        self.confirm = None;
        self.undo.clear();
        self.redo.clear();
        self.ledger = Ledger::default();
        self.research = Default::default();
        self.select(None);
        self.refresh();
        self.last_save = self.seconds;
    }
    fn start(&mut self, mode: Mode) {
        if let Mode::Campaign(i) = mode
            && i > 0
            && !self.prefs.wins[i - 1]
        {
            self.error("請先完成前一關");
            return;
        }
        self.auto();
        if let Mode::Campaign(i) = mode {
            self.seed = 20260701 + i as u32;
        }
        let diff = match mode {
            Mode::Campaign(_) | Mode::Challenge(_) => 1,
            Mode::Editor => 3,
            _ => self.difficulty,
        };
        let n = if matches!(mode, Mode::Campaign(_)) {
            72
        } else {
            SIZES[self.size]
        };
        let mut town = Town::generate(n, self.seed, diff);
        town.disasters = self.disasters;
        if let Mode::Campaign(i) = mode {
            town.cash = goals::START[i];
        }
        let mut s = State::new(town);
        s.goal.mode = mode;
        self.replace(s);
        if mode == Mode::Editor {
            self.speed = 0;
        }
        self.prefs.sandbox = self.state.town.sandbox;
        self.backup_mode = self.prefs.sandbox;
        self.scan();
        self.free_slot();
        if !self.pending {
            self.say(self.state.goal.title());
        }
    }
    fn free_slot(&mut self) {
        self.backup_mode = self.state.town.sandbox;
        self.scan();
        if self.slot_ready[self.prefs.slot as usize] {
            if let Some(i) = self.slot_ready.iter().position(|x| !*x) {
                self.prefs.slot = i as u8;
            } else {
                self.pending = true;
                self.say("存檔槽已滿，請選擇儲存位置");
            }
        }
    }
    fn remember(&mut self) {
        if self.allow_disk && self.prefs.persist().is_err() {
            self.error("偏好設定寫入失敗");
        }
    }
    fn write_slot(&mut self, slot: u8, manual: bool) {
        if self.original.is_some() || self.state.goal.mode == Mode::Editor {
            if manual {
                self.say("臨時副本不寫入城鎮槽位");
            }
            return;
        }
        if !self.allow_disk || !self.active {
            return;
        }
        let sandbox = self.state.town.sandbox;
        let path = archive::path(slot, sandbox);
        match archive::save(&path, self.state.clone()) {
            Ok(()) => {
                self.pending = false;
                self.prefs.slot = slot;
                self.prefs.sandbox = sandbox;
                self.backup_mode = sandbox;
                self.scan();
                if self.page == Page::Slots {
                    self.slot_info();
                }
                self.remember();
                self.dirty = false;
                if manual {
                    self.say(format!("城市已存到第 {} 槽", slot + 1));
                }
            }
            Err(_) => self.error("存檔失敗，原有存檔已保留"),
        }
        self.last_save = self.seconds;
    }
    pub fn auto(&mut self) {
        if self.active
            && !self.pending
            && self.prefs.autosave
            && self.dirty
            && self.state.goal.mode != Mode::Editor
        {
            self.write_slot(self.prefs.slot, false);
        }
    }
    fn read_slot(&mut self, path: PathBuf, slot: u8) {
        if !self.allow_disk {
            return;
        }
        match archive::restore(&path) {
            Ok((s, bak)) => {
                self.prefs.slot = slot;
                self.prefs.sandbox = s.town.sandbox;
                self.backup_mode = self.prefs.sandbox;
                self.replace(s);
                self.remember();
                self.dirty = false;
                self.say(if bak {
                    "主檔受損，已從備份恢復"
                } else {
                    "已載入城市"
                });
            }
            Err(e) => self.error(e),
        }
    }
    /// T793's mayor runs every mapped town. The player's reserve only binds
    /// the mayor once it is raised above the default.
    fn mayor_day(&mut self, survey: &crate::sim::ClosingSurvey) {
        let s = &mut self.state;
        let floor = if self.reserve > 250 { self.reserve } else { 0 };
        crate::sim::mayor::day(&mut s.town, survey, &mut s.council, &mut s.life, floor);
        if let Some(text) = s.town.mayor.digest(s.town.day) {
            s.history.insert(0, text);
            s.history.truncate(40);
        }
    }
    /// One day under the mayor, whatever the switch and the interval say.
    /// Undo takes it back.
    fn mayor_trial(&mut self) {
        let before = self.state.clone();
        let terms = (self.mayor, self.pace);
        (self.mayor, self.pace) = (true, 1);
        self.day();
        (self.mayor, self.pace) = terms;
        let day = self.state.town.day;
        let works = self.state.town.mayor.digest(day).is_some();
        self.snapshot(before, format!("第 {day} 天 · 市長試行一日"));
        self.say(if works {
            "市長已試行一日"
        } else {
            "市長試行一日，沒有施工"
        });
    }
    /// The classic 20×20 town keeps its own simple mayor.
    fn mayor_step(&mut self) {
        let before = self.state.town.clone();
        if let Some(i) = self.state.town.mayor() {
            if !self.state.town.sandbox && self.state.town.cash < self.reserve {
                self.state.town = before;
                self.say("市長保留預備金");
                return;
            }
            let t = &self.state.town;
            let event = format!("第 {} 天 · 市長施工 ({},{})", t.day, i % t.n, i / t.n);
            self.state.history.insert(0, event);
            self.state.history.truncate(40);
            self.refresh();
        }
    }
    fn day(&mut self) {
        let asked = self.state.town.mayor.proposal.as_ref().map(|p| p.expires);
        self.state
            .observatory
            .begin_day(&self.state.town, &self.stats);
        self.state
            .council
            .set_trade(self.stats.food_sales, self.stats.steel_used);
        let pop = self.stats.pop;
        // T141, T491: commute is a four-day sample of the previous
        // opportunity map. Today's hiring must not change it retroactively.
        if self.state.town.n != 20 && self.state.town.day.saturating_add(1).is_multiple_of(4) {
            self.state.town.commute = self.state.life.commute_penalties(&self.state.town);
        }
        let survey = self.state.town.tick_before_survey();
        let office = self.mayor && self.state.town.day.is_multiple_of(self.pace);
        if office && survey.is_none() {
            self.mayor_step();
        }
        self.stats = self.state.town.reported_stats();
        if self.state.town.sequence.thunder {
            self.sound(6);
        } else if self.stats.pop > pop {
            self.sound(5);
        }
        self.state.life.tick(&self.state.town, &self.stats);
        if self.state.town.n != 20 {
            let t = &mut self.state.town;
            t.access_jobs = self.state.life.labor_access(t, &self.stats);
            // T491 L92909: people's ways are surveyed in the morning. What
            // the mayor builds today counts from tomorrow.
            if office && let Some(survey) = &survey {
                self.mayor_day(survey);
                self.stats = self.state.town.reported_stats();
                // People on foot take the new streets at once.
                let life = &mut self.state.life;
                life.reroute(&self.state.town, &self.stats);
            }
            let t = &mut self.state.town;
            t.opportunity_scores = self.state.life.opportunity_scores(t);
            if let Some(survey) = survey {
                t.finish_survey(
                    survey,
                    self.state.life.take_district_scores(),
                    self.state.life.district_parking(),
                    self.state.life.take_district_places(),
                );
                self.state.life.apply_work_access(t);
            }
            // Initial network build and first day each consume one grace step.
            let steps = if t.day == 2 && t.mobility_grace == 14 {
                2
            } else {
                1
            };
            t.mobility_grace = t.mobility_grace.saturating_sub(steps);
        }
        let t = &mut self.state.town;
        let transport = self.state.life.settlement(t);
        let posted = t.book_transport(transport);
        self.stats.market.transport_balance = if t.sandbox { 0. } else { transport };
        self.state.council.set_riders(self.state.life.riders());
        self.state.council.tick(t, &self.stats);
        if self.mayor && t.n != 20 {
            crate::sim::mayor::evening(t, &mut self.state.council, &self.stats);
            // A proposal waits in the office. Tell the player once.
            let pending = t.mayor.proposal.as_ref();
            if let Some(p) = pending.filter(|p| Some(p.expires) != asked) {
                self.message = format!("市長提案：{}，請到市長辦公室決定", p.title());
                self.expires = self.seconds + 3.;
            }
        }
        if let Some(info) =
            self.state
                .awards
                .update(t, &self.stats, goals::stars(&self.stats), &self.prefs.wins)
        {
            self.message = info;
            self.expires = self.seconds + 3.;
        }
        if let Some(info) = self.state.goal.settle(t, &self.stats) {
            if let Mode::Campaign(i) = self.state.goal.mode
                && self.state.goal.outcome == 1
            {
                self.prefs.wins[i] = true;
                self.remember();
            }
            self.say(info);
            self.sound(4);
        }
        self.state.economy.tick(&mut self.state.town, &self.stats);
        self.state.observatory.tick(
            &self.state.town,
            &self.stats,
            self.state.life.riders(),
            posted,
        );
        self.dirty = true;
    }
    pub fn tick(&mut self, dt: f32) {
        self.seconds += dt;
        if self.page != Page::City || !self.active {
            return;
        }
        self.state.hour = (self.state.hour + dt.min(2.) * 24. / 110.) % 24.;
        if self.stroke.is_none() {
            self.state.elapsed_day =
                (self.state.elapsed_day + dt * SPEEDS[self.speed] as f32).min(7.2);
            while self.state.elapsed_day >= 0.9 {
                self.state.elapsed_day -= 0.9;
                // What the rescue vehicles still settle today no longer
                // weighs on the evening, however long a frame takes.
                self.state.town.rescue_until(0.9, &self.stats);
                self.day();
            }
            // The paused dispatcher may reserve a vehicle. Its position
            // changes only when the daily clock advances.
            self.state
                .town
                .rescue_until(self.state.elapsed_day, &self.stats);
            if self.seconds - self.last_save >= 25. {
                self.auto();
            }
        }
        self.state
            .life
            .advance_with(dt, self.state.hour, &self.state.town, &self.stats);
    }

    pub fn apply(&mut self, a: Action) {
        self.cancel();
        self.sound(1);
        use Action::*;
        match a {
            LabCopy => {
                if let Some(original) = self.original.take() {
                    self.replace(*original);
                    self.say("已返回原城市");
                } else {
                    let copy = Box::new(self.state.clone());
                    self.state.town.sandbox = true;
                    self.state.town.difficulty = 3;
                    self.state.goal = Default::default();
                    self.pending = true;
                    self.undo.clear();
                    self.redo.clear();
                    self.mayor = false;
                    self.speed = 0;
                    self.original = Some(copy);
                    self.refresh();
                    self.change_page(Page::City);
                    self.say("臨時沙盒 · 目標頁返回原城");
                }
            }
            Open(p) => {
                if p == Page::Home {
                    self.auto();
                }
                self.change_page(p);
            }
            Back => {
                let page = match self.page {
                    Page::City => {
                        self.select(None);
                        return;
                    }
                    Page::Home => {
                        if self.active {
                            Page::City
                        } else {
                            Page::Home
                        }
                    }
                    Page::Settings
                    | Page::Help
                    | Page::Slots
                    | Page::Campaign
                    | Page::New
                    | Page::Challenge => self.settings_return,
                    _ => Page::City,
                };
                self.change_page(page);
            }
            Continue => {
                if self.active {
                    self.change_page(Page::City);
                } else {
                    self.read_slot(
                        archive::path(self.prefs.slot, self.prefs.sandbox),
                        self.prefs.slot,
                    );
                }
            }
            Start(mode) => self.start(mode),
            Difficulty(i) => self.difficulty = i,
            Size(i) => self.size = i,
            Seed(d) => self.seed = self.seed.wrapping_add_signed(d),
            Random => {
                self.seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .subsec_nanos()
            }
            Disasters => {
                if self.page == Page::Settings {
                    self.draft.disasters = !self.draft.disasters;
                } else {
                    self.disasters = !self.disasters;
                }
            }
            Demo => {
                self.auto();
                self.replace(State::new(Town::new()));
                self.free_slot();
                self.say("河畔示範鎮 · 保留第一版地形");
            }
            Select(k) => self.select(k),
            Category(i) => {
                self.cat = i;
                self.tab = 0;
                self.page_no = 0;
                self.search.clear();
            }
            Filter(n) => {
                self.tab = n;
                self.page_no = 0;
                self.search.clear();
            }
            List(delta) => {
                let count = if self.page == Page::History {
                    self.state.history.len()
                } else if self.page == Page::Achievements {
                    self.state.awards.entries().len()
                } else {
                    self.catalog().len()
                };
                let pages = count.div_ceil(self.page_size()).max(1);
                self.page_no = (self.page_no as i32 + delta).rem_euclid(pages as i32) as usize;
            }
            Favorite(k) => {
                if self.state.favorites.contains(&k) {
                    self.state.favorites.retain(|&v| v != k);
                } else {
                    self.state.favorites.push(k);
                }
                self.dirty = true;
            }
            ClearSearch => {
                self.search.clear();
                self.page_no = 0;
            }
            Undo | Redo => {
                let old = if a == Undo {
                    self.undo.pop_back()
                } else {
                    self.redo.pop()
                };
                if let Some(s) = old {
                    let prev = std::mem::replace(&mut self.state, s);
                    if a == Undo {
                        self.redo.push(prev);
                    } else {
                        self.undo.push_back(prev);
                    }
                    self.refresh();
                    self.mayor = false;
                    self.say(if a == Undo {
                        "已撤銷施工"
                    } else {
                        "已重做施工"
                    });
                } else {
                    self.error("沒有可還原的紀錄");
                }
            }
            Speed => self.speed = (self.speed + 1) % SPEEDS.len(),
            Rotate => {
                let old = self.view.pick(640, 400);
                self.view.turn = (self.view.turn + 1) % 4;
                if let Some(i) = old {
                    self.view.center_on(i);
                }
            }
            Zoom(d) => self.view.zoom_by(d, 640, 400),
            Layer(i) => {
                self.layer = i;
                self.change_page(Page::City);
            }
            Sound => {
                if self.page == Page::Settings {
                    self.draft.sound = (self.draft.sound + 1) % 3;
                } else {
                    self.prefs.sound = (self.prefs.sound + 1) % 3;
                    self.remember();
                }
            }
            Quality => self.draft.quality = (self.draft.quality + 1) % 3,
            Autosave => self.draft.autosave = !self.draft.autosave,
            Hints => self.draft.hints = !self.draft.hints,
            Alerts => self.draft.alerts = !self.draft.alerts,
            Night => self.draft.night = !self.draft.night,
            ApplySettings => {
                self.prefs = self.draft.clone();
                self.disasters = self.prefs.disasters;
                self.state.town.disasters = self.disasters;
                self.dirty = true;
                self.remember();
                self.change_page(self.settings_return);
            }
            Disaster(i) => {
                if self.state.town.trigger(i) {
                    self.refresh();
                    self.change_page(Page::City);
                    self.say(crate::sim::DISASTERS[i]);
                } else {
                    self.say("沒有災害可影響的地塊");
                }
            }
            Save(i) => self.write_slot(i, true),
            Load(i) => self.read_slot(archive::path(i, self.backup_mode), i),
            Restore(i) => {
                self.read_slot(archive::path(i, self.backup_mode).with_extension("bak"), i)
            }
            Share => {
                if self.allow_disk && self.active {
                    match crate::share::export(Path::new("saves/export.txt"), &self.state) {
                        Ok(()) => self.say("已驗證分享碼，檔案在 saves/export.txt"),
                        Err(e) => self.error(&e),
                    }
                }
            }
            Receive => {
                if self.allow_disk {
                    match crate::share::read(Path::new("saves/import.txt")) {
                        Ok(s) => {
                            self.replace(s);
                            self.pending = true;
                            self.speed = 0;
                            self.say("已開啟分享碼，請檢查後另存");
                        }
                        Err(e) => self.error(&e),
                    }
                }
            }
            LabSave => {
                if self.allow_disk {
                    match crate::import::read(Path::new("saves/lab.json")) {
                        Ok(s) => {
                            self.replace(s);
                            self.pending = true;
                            self.speed = 0;
                            self.say("已遷移可識別內容，請檢查後另存");
                        }
                        Err(e) => self.error(&e),
                    }
                }
            }
            Legacy => self.read_slot(PathBuf::from("town-v1.json"), self.prefs.slot),
            Namespace => {
                self.backup_mode = !self.backup_mode;
                self.scan();
                self.slot_info();
            }
            ToggleMayor => self.mayor = !self.mayor,
            Pace(d) => self.pace = self.pace.saturating_add_signed(d).clamp(1, 30),
            Reserve(d) => self.reserve = (self.reserve + d).clamp(0, 100_000),
            Step if self.state.town.n == 20 => self.mayor_step(),
            Step => self.mayor_trial(),
            Mandate => {
                let m = &mut self.state.town.mayor;
                m.autonomy = m.autonomy.next();
            }
            Priority => {
                let m = &mut self.state.town.mayor;
                m.profile = m.profile.next();
            }
            Approve => {
                let before = self.state.clone();
                let s = &mut self.state;
                match crate::sim::mayor::approve(&mut s.town, &self.stats, &mut s.life) {
                    Some(note) => {
                        let entry = format!("第 {} 天 · {note}", s.town.day);
                        self.snapshot(before, entry);
                        self.say(note);
                    }
                    None => self.error("目前沒有等待核准的提案"),
                }
            }
            Decline => {
                if crate::sim::mayor::decline(&mut self.state.town) {
                    self.say("提案延後 90 天");
                } else {
                    self.error("目前沒有等待核准的提案");
                }
            }
            Funding(service, step) => {
                let s = &mut self.state;
                s.council.fund(usize::from(service), step, &mut s.town);
                self.refresh();
            }
            Loan | Repay => {
                let ok = if a == Loan {
                    self.state.town.borrow()
                } else {
                    self.state.town.repay()
                };
                if ok {
                    self.refresh();
                    self.say("貸款餘額已更新");
                } else {
                    self.error("請檢查貸款資格與現金");
                }
            }
            Tax(d) => {
                self.state.town.tax = (self.state.town.tax.saturating_add(d)).clamp(50, 200);
                self.refresh();
            }
            Ledger(tab) => {
                if tab == 2 {
                    self.state.town.survey_roads();
                }
                self.state.life.refresh(&self.state.town, &self.stats);
                self.ledger.open(
                    tab,
                    if self.page == Page::Inspect {
                        self.selected
                    } else {
                        None
                    },
                );
                self.change_page(Page::Ledger);
            }
            RestoreSite(action) => {
                if self.page != Page::Inspect {
                    return;
                }
                let Some(i) = self.selected else {
                    return;
                };
                let idx = self.state.town.anchor(i);
                let before = self.state.clone();
                let (ok, name) = match action {
                    0 => (self.state.town.repair(idx), "建物修復"),
                    1 => (self.state.town.import_parts(idx), "進口零件"),
                    2 => (self.state.town.temporary(idx), "臨時搶修"),
                    3 => (self.state.town.prioritize_repair(idx), "提至最高優先序"),
                    _ => return,
                };
                if ok {
                    self.snapshot(before, format!("第 {} 天 · {name}", self.state.town.day));
                    self.say(format!("已執行{name}"));
                    self.sound(2);
                } else {
                    self.state = before;
                    self.error("目前無法施工，請檢查資金、零件及損壞情況");
                }
            }
            Follow(i) => {
                self.view.center_on(i);
                self.change_page(Page::City);
            }
            Rule => {
                let q = &mut self.state.goal;
                q.rule = (q.rule + 1) % 7;
                q.target = [500, 5000, 3, 20, 150, 60, 50][q.rule as usize];
            }
            Funds(d) => self.state.goal.funds = (self.state.goal.funds + d).clamp(0, 1000000),
            Prize(d) => self.state.goal.prize = (self.state.goal.prize + d).clamp(0, 1000000),
            Target(_) if self.state.goal.rule == 4 => {}
            Target(d) => {
                let q = &mut self.state.goal;
                let step = [50, 500, 1, 1, 10, 5, 5][q.rule as usize];
                let max = [1000000, 1000000, 5, 3600, 3600, 100, 100][q.rule as usize];
                q.target = q.target.saturating_add(d * step).clamp(1, max);
            }
            Days(d) => {
                self.state.goal.days = self
                    .state
                    .goal
                    .days
                    .saturating_add_signed(d)
                    .clamp(10, 3600)
            }
            PlayGoal => {
                self.state.goal.mode = Mode::Custom;
                self.state.goal.start = self.state.town.day;
                self.state.town.cash = self.state.goal.funds;
                self.state.goal.best = 0;
                self.state.town.sandbox = false;
                self.state.town.difficulty = 1;
                self.state.goal.outcome = 0;
                self.state.goal.held = 0;
                self.state.goal.held_day = None;
                self.speed = 1;
                self.free_slot();
                self.undo.clear();
                self.redo.clear();
                self.refresh();
                self.change_page(Page::City);
            }
            Export => {
                if self.allow_disk
                    && archive::save(Path::new("saves/scenario.json"), self.state.clone()).is_ok()
                {
                    self.say("已匯出至 saves/scenario.json");
                } else {
                    self.error("匯出失敗");
                }
            }
            Import => {
                if self.allow_disk {
                    match archive::load(Path::new("saves/scenario.json")) {
                        Ok(mut s) => {
                            s.goal.mode = Mode::Editor;
                            s.town.sandbox = true;
                            self.replace(s);
                            self.speed = 0;
                            self.say("場景已匯入");
                        }
                        Err(e) => self.error(e),
                    }
                }
            }
        }
        self.state.automation = archive::Automation {
            on: self.mayor,
            pace: self.pace,
            reserve: self.reserve,
        };
        if matches!(
            a,
            ToggleMayor | Pace(_) | Reserve(_) | Mandate | Priority | Decline
        ) {
            self.dirty = true;
        }
    }
    pub fn map_point(&self, x: i32, y: i32) -> (i32, i32) {
        if self.narrow {
            (x + 445, y - 22)
        } else {
            (x, y)
        }
    }
    pub fn area_tool(&self) -> bool {
        matches!(
            self.tool,
            Some(Home | Shop | Factory | Office | Clear | Tree | Dig | Land | Raise | Fill)
        )
    }
    pub fn point(&mut self, pos: Option<(i32, i32)>) {
        self.pointer = pos;
        self.hover = pos.and_then(|(x, y)| {
            if self.page == Page::City && hud::map_area(x, y, self.narrow) {
                let (x, y) = self.map_point(x, y);
                self.view.pick(x, y)
            } else {
                None
            }
        });
        if let (Some(a), Some(b), Some(k)) = (self.stroke, self.hover, self.tool) {
            let t = &self.state.town;
            let n = t.n;
            self.preview = if self.area_tool() {
                let (x0, x1) = ((a % n).min(b % n), (a % n).max(b % n));
                let (y0, y1) = ((a / n).min(b / n), (a / n).max(b / n));
                (y0..=y1)
                    .flat_map(|y| (x0..=x1).map(move |x| y * n + x))
                    .take(4097)
                    .collect()
            } else if k.is_road()
                || matches!(k,Project(id) if matches!(catalog::get(id).id,"rail"|"tram"|"wpipe"|"waterMain"|"sewerMain"|"hvline"|"udline"|"lvline"|"ugcable"|"flyover"|"busLane"|"rdec"))
            {
                roads(a, b, n)
            } else {
                vec![b]
            };
            self.preview_cost = self
                .preview
                .iter()
                .map(|&i| t.cost_at(i, k))
                .fold(0, i32::saturating_add);
        }
    }
    pub fn down(&mut self, pos: (i32, i32)) {
        self.point(Some(pos));
        let (x, y) = pos;
        if self.page == Page::Economy {
            let close = self
                .state
                .economy
                .click(x, y, &mut self.state.town, self.narrow);
            self.refresh();
            if close {
                self.change_page(Page::City);
            }
            return;
        }
        if self.page == Page::Observation {
            self.dirty = true;
            let close = if self.narrow {
                self.state.observatory.click_phone(x, y)
            } else {
                self.state.observatory.click(x, y)
            };
            if close {
                self.change_page(Page::City);
            }
            return;
        }
        if self.page == Page::Logistics {
            let close = if self.narrow {
                self.research.click_phone(x, y)
            } else {
                self.research.click(x, y)
            };
            if close {
                self.change_page(Page::City);
            }
            return;
        }
        if self.page == Page::Council {
            let closed = if self.narrow {
                self.state
                    .council
                    .click_phone(x, y, &mut self.state.town, &self.stats)
            } else {
                self.state
                    .council
                    .click(x, y, &mut self.state.town, &self.stats)
            };
            self.refresh();
            if closed {
                self.change_page(Page::City);
            }
            return;
        }
        if self.page == Page::Ledger {
            let closed = if self.narrow {
                self.ledger
                    .click_phone(x, y, &mut self.state.life, &mut self.state.town)
            } else {
                self.ledger
                    .click(x, y, &mut self.state.life, &mut self.state.town)
            };
            self.refresh();
            if closed {
                self.change_page(Page::City);
            }
            return;
        }
        if let Some(button) = hud::widgets(self)
            .into_iter()
            .rev()
            .find(|b| b.contains(x, y))
        {
            self.apply(button.action);
            return;
        }
        if self.page != Page::City {
            return;
        }
        if let Some(i) = hud::minimap_pick(x, y, self.state.town.n, self.narrow) {
            self.view.center_on(i);
            return;
        }
        let Some(i) = self.hover else {
            return;
        };
        if self.tool.is_some() {
            self.stroke = Some(i);
            self.point(Some(pos));
        }
    }
    pub fn inspect(&mut self, i: usize) {
        self.selected = Some(i);
        self.change_page(Page::Inspect);
    }
    pub fn up(&mut self) {
        if self.stroke.take().is_none() {
            return;
        }
        let Some(k) = self.tool else {
            return;
        };
        let positions = std::mem::take(&mut self.preview);
        self.preview_cost = 0;
        if self.hover.is_none() || positions.is_empty() {
            return;
        }
        if positions.len() > 4096 {
            self.error("一次最多選取 4096 格");
            return;
        }
        let i = positions[0];
        if let Some(id) = route_tool(k) {
            let before = self.state.clone();
            match self.state.life.route_point(id, i, &self.state.town) {
                Ok(s) => {
                    self.snapshot(before, s.clone());
                    self.say(s);
                }
                Err(e) => self.error(&e),
            }
            return;
        }
        let batch = positions.len() > 1;
        let c = self.state.town.cells[i];
        if k == Clear
            && !batch
            && matches!(c.kind, Home | Shop | Factory | Office)
            && c.level >= 2
            && !self
                .confirm
                .is_some_and(|(j, until)| i == j && until >= self.seconds)
        {
            self.confirm = Some((i, self.seconds + 3.));
            self.say("等級二以上，請於三秒內再點同一格拆除");
            return;
        }
        self.confirm = None;
        let before = self.state.clone();
        let mut count = 0;
        let mut cause = "沒有可施工的格子";
        for pos in positions {
            let cell = self.state.town.cells[pos];
            if k == Clear
                && batch
                && cell.level >= 2
                && matches!(cell.kind, Home | Shop | Factory | Office)
            {
                continue;
            }
            match self.state.town.place(pos, k) {
                Ok(()) => count += 1,
                Err(e) if e.contains("預算") || e.contains("資金") || e.contains("餘額") => {
                    self.state = before;
                    self.error("資金不足，整批取消");
                    return;
                }
                Err(e) => cause = e,
            }
        }
        if count == 0 {
            self.error(cause);
            return;
        }
        let price = before.town.cash - self.state.town.cash;
        let text = format!(
            "第 {} 天 · {} ×{}  -${}",
            self.state.town.day,
            name(Some(k)),
            count,
            price
        );
        self.snapshot(before, text.clone());
        self.sound(2);
        self.say(text);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_is_atomic_and_history_is_bounded() {
        let mut g = Game::default();
        g.apply(Action::Demo);
        g.select(Some(Road));
        let a = g.view.point(8 * 20 + 7);
        let b = g.view.point(8 * 20 + 8);
        g.state.town.cash = 15;
        g.down(a);
        g.point(Some(b));
        g.up();
        assert_eq!(g.state.town.cash, 15);
        g.state.town.cash = 100;
        g.down(a);
        g.point(Some(b));
        g.up();
        assert_eq!(g.state.town.cash, 80);
        g.apply(Action::Undo);
        assert_eq!(g.state.town.cash, 100);
        g.apply(Action::Redo);
        assert_eq!(g.state.town.cash, 80);
    }
    #[test]
    fn demolition_confirmation_expires() {
        let mut g = Game::default();
        g.apply(Action::Demo);
        g.select(Some(Clear));
        let i = 9 * 20 + 7;
        let p = g.view.point(i);
        g.down(p);
        g.up();
        assert_eq!(g.state.town.cells[i].kind, Home);
        g.seconds += 4.;
        g.down(p);
        g.up();
        assert_eq!(g.state.town.cells[i].kind, Home);
        g.down(p);
        g.up();
        assert_eq!(g.state.town.cells[i].kind, Grass);
    }
    #[test]
    fn two_clocks_and_speed_cycle() {
        let mut g = Game::default();
        g.apply(Action::Demo);
        let hour = g.state.hour;
        g.tick(0.91);
        assert_eq!(g.state.town.day, 2);
        for _ in 0..4 {
            g.apply(Action::Speed);
        }
        assert_eq!(g.speed, 0);
        g.tick(10.);
        assert_eq!(g.state.town.day, 2);
        assert_ne!(g.state.hour, hour);
    }
}
