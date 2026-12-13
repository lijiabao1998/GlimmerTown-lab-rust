use crate::{
    sim::{
        Kind::{self, *},
        N, Stats, Town,
    },
    world::View,
};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, fs, io::Write, path::Path};

pub const TOOLS: [Option<Kind>; 9] = [
    None,
    Some(Road),
    Some(Home),
    Some(Shop),
    Some(Factory),
    Some(Power),
    Some(Tower),
    Some(Park),
    Some(Clear),
];
pub const SPEEDS: [f32; 4] = [0., 1., 3., 8.];
pub fn name(k: Option<Kind>) -> &'static str {
    match k {
        None => "查看",
        Some(Grass) => "草地",
        Some(Water) => "河流",
        Some(Tree) => "樹林",
        Some(Road) => "道路",
        Some(Home) => "住宅",
        Some(Shop) => "商業",
        Some(Factory) => "工業",
        Some(Power) => "電廠",
        Some(Tower) => "水塔",
        Some(Park) => "公園",
        Some(Clear) => "拆除",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Select(usize),
    Speed(usize),
    Mayor,
    Rotate,
    Undo,
    Redo,
    Save,
    Load,
    Fresh,
    Help,
    Center,
}
pub const BUTTONS: [(Action, &str); 6] = [
    (Action::Undo, "撤銷  Z"),
    (Action::Redo, "重做  Y"),
    (Action::Rotate, "旋轉  R"),
    (Action::Save, "存檔  F5"),
    (Action::Load, "讀檔  F9"),
    (Action::Mayor, "市長  M"),
];

pub fn hit(x: i32, y: i32) -> Option<Action> {
    match (x, y) {
        (16..=897, 686..=783) => {
            let dx = x - 16;
            if dx % 98 < 92 {
                Some(Action::Select((dx / 98) as usize))
            } else {
                None
            }
        }
        (906..=1263, 686..=783) => {
            let idx = (x - 906) / 120 + 3 * ((y - 686) / 52);
            Some(BUTTONS[idx as usize].0)
        }
        (1008..=1215, 26..=67) => Some(Action::Speed(((x - 1008) / 52) as usize)),
        (1220..=1255, 26..=67) => Some(Action::Help),
        (1060..=1263, 178..=213) => Some(Action::Fresh),
        _ => None,
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Snapshot {
    town: Town,
    hour: f32,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u8,
    snapshot: Snapshot,
}

fn read_save(path: &Path) -> Result<Snapshot, &'static str> {
    let meta = fs::metadata(path).map_err(|_| "尚未找到存檔")?;
    if meta.len() > 100_000 {
        return Err("存檔過大");
    }
    let buf = fs::read(path).map_err(|_| "無法開啟存檔")?;
    let data: Saved = serde_json::from_slice(&buf).map_err(|_| "存檔格式錯誤")?;
    if data.version != 1
        || !data.snapshot.town.validate()
        || !(0.0..24.0).contains(&data.snapshot.hour)
    {
        return Err("存檔內容不符，保留原來的城市");
    }
    Ok(data.snapshot)
}

fn write_save(path: &Path, snapshot: Snapshot) -> std::io::Result<()> {
    let buf = serde_json::to_vec(&Saved {
        version: 1,
        snapshot,
    })?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    file.write_all(&buf)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, path)
}

pub struct Game {
    pub town: Town,
    pub hour: f32,
    pub speed: usize,
    pub view: View,
    pub tool: usize,
    pub mayor: bool,
    pub help: bool,
    pub hover: Option<usize>,
    pub over: Option<Action>,
    pub elapsed: f32,
    pub message: String,
    pub until: f32,
    pub fresh_until: f32,
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    last_tile: Option<usize>,
    painting: bool,
    previous_speed: usize,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            town: Town::new(),
            hour: 9.,
            speed: 1,
            view: View::default(),
            tool: 0,
            mayor: false,
            help: false,
            hover: None,
            over: None,
            elapsed: 0.,
            message: String::new(),
            until: 0.,
            fresh_until: 0.,
            undo: VecDeque::new(),
            redo: Vec::new(),
            last_tile: None,
            painting: false,
            previous_speed: 1,
        }
    }
}
impl Game {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            town: self.town.clone(),
            hour: self.hour,
        }
    }
    fn restore(&mut self, s: Snapshot) {
        self.town = s.town;
        self.hour = s.hour;
        self.mayor = false;
    }
    fn record(&mut self, before: Snapshot) {
        if self.undo.len() >= 64 {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.redo.clear();
    }
    pub fn say(&mut self, s: impl Into<String>) {
        self.message = s.into();
        self.until = self.elapsed + 3.2;
    }
    pub fn tick(&mut self, dt: f32) {
        self.elapsed += dt;
        if self.help {
            return;
        }
        self.hour += dt * SPEEDS[self.speed] * 1.5;
        while self.hour >= 24.0 {
            self.hour -= 24.0;
            self.town.tick();
            if self.mayor {
                let before = self.snapshot();
                if let Some(i) = self.town.mayor() {
                    self.record(before);
                    self.say(format!(
                        "市長新建了{}  ·  ({}, {})",
                        name(Some(self.town.cells[i].kind)),
                        i % N + 1,
                        i / N + 1
                    ));
                } else {
                    self.mayor = false;
                    self.say("市長已停工，請檢查預算與道路空間");
                }
            }
        }
    }
    pub fn pause(&mut self) {
        self.apply(Action::Speed(if self.speed == 0 {
            self.previous_speed
        } else {
            0
        }));
    }
    pub fn apply(&mut self, action: Action) {
        self.perform(action, Path::new("town-v1.json"));
    }
    fn perform(&mut self, action: Action, path: &Path) {
        self.end_stroke();
        if self.help && action != Action::Help {
            return;
        }
        if action != Action::Fresh {
            self.fresh_until = 0.;
        }
        match action {
            Action::Select(t) => {
                self.tool = t;
                self.until = 0.;
            }
            Action::Speed(n) => {
                self.speed = n;
                if n > 0 {
                    self.previous_speed = n;
                }
            }
            Action::Mayor => {
                self.mayor = !self.mayor;
                self.say(if self.mayor {
                    "市長接手，每天自動建設一格"
                } else {
                    "市長已暫停建設"
                });
            }
            Action::Rotate => {
                self.view.turn = (self.view.turn + 1) % 4;
                self.view.pan = (0, 0);
            }
            Action::Center => self.view = View::default(),
            Action::Help => self.help = !self.help,
            Action::Undo => {
                if let Some(old) = self.undo.pop_back() {
                    self.redo.push(self.snapshot());
                    self.restore(old);
                    self.say("已回到上次施工前，市長已關閉");
                } else {
                    self.say("尚無可撤銷的操作");
                }
            }
            Action::Redo => {
                if let Some(next) = self.redo.pop() {
                    self.undo.push_back(self.snapshot());
                    self.restore(next);
                    self.say("已重做");
                } else {
                    self.say("尚無可重做的操作");
                }
            }
            Action::Save => {
                if write_save(path, self.snapshot()).is_ok() {
                    self.say("城市已儲存至 town-v1.json");
                } else {
                    self.say("儲存失敗，請檢查目錄權限");
                }
            }
            Action::Load => match read_save(path) {
                Ok(s) => {
                    self.record(self.snapshot());
                    self.restore(s);
                    self.say("已載入城市，按 Z 可復原");
                }
                Err(e) => self.say(e),
            },
            Action::Fresh => {
                if self.fresh_until > self.elapsed {
                    self.record(self.snapshot());
                    self.town = Town::blank();
                    self.hour = 8.;
                    self.mayor = false;
                    self.view = View::default();
                    self.tool = 1;
                    self.fresh_until = 0.;
                    self.say("先鋪道路，再沿路建電廠、水塔與住宅。按 Z 可復原");
                } else {
                    self.fresh_until = self.elapsed + 4.;
                    self.say("再按一次「新城」或 N 確認。原有存檔仍保留");
                }
            }
        }
    }

    pub fn move_cursor(&mut self, cursor: Option<(i32, i32)>) {
        self.over = cursor.and_then(|(x, y)| hit(x, y));
        self.hover = cursor.and_then(|(x, y)| {
            if (86..634).contains(&y) && !(x < 204 && y < 231) && !(x >= 1055 && y < 219) {
                self.view.pick(x, y)
            } else {
                None
            }
        });
    }
    pub fn end_stroke(&mut self) {
        self.painting = false;
        self.last_tile = None;
    }
    pub fn cursor_down(&mut self) {
        if self.help {
            self.apply(Action::Help);
            return;
        }
        if let Some(a) = self.over {
            self.apply(a);
            return;
        }
        if let Some(i) = self.hover {
            if self.tool == 0 {
                let s = self.describe(i, &self.town.stats());
                self.say(s);
                return;
            }
            self.painting = true;
            self.drag();
        }
    }
    pub fn drag(&mut self) {
        if !self.painting {
            return;
        }
        let (Some(i), Some(k)) = (self.hover, TOOLS[self.tool]) else {
            return;
        };
        if self.last_tile == Some(i) {
            return;
        }
        let previous = self.last_tile;
        let before = self.snapshot();
        let mut route = Vec::new();
        if let Some(prev) = previous
            && k == Road
        {
            // Fast diagonal swipes still need a four-connected route.
            let (mut x, mut y) = (prev % N, prev / N);
            while (x, y) != (i % N, i / N) {
                if x.abs_diff(i % N) > y.abs_diff(i / N) {
                    x = if x < i % N { x + 1 } else { x - 1 };
                } else {
                    y = if y < i / N { y + 1 } else { y - 1 };
                }
                route.push(y * N + x);
            }
        } else {
            route.push(i);
        }
        let mut changed = false;
        for idx in route {
            if k == Road && self.town.cells[idx].kind == Road {
                self.last_tile = Some(idx);
                continue;
            }
            match self.town.place(idx, k) {
                Ok(()) => {
                    changed = true;
                    self.last_tile = Some(idx);
                    self.until = 0.;
                }
                Err(e) => {
                    self.say(e);
                    break;
                }
            }
        }
        if changed {
            self.record(before);
        }
    }
    pub fn describe(&self, i: usize, s: &Stats) -> String {
        let c = self.town.cells[i];
        let note = match c.kind {
            Home | Shop | Factory if !s.served[i] => "未通路或水電不足",
            Home | Shop | Factory if c.level == 0 => "等待需求與施工",
            Home | Shop | Factory => "水電正常",
            Power | Tower | Park if !s.served[i] => "需緊鄰道路",
            Power => "供電 +24",
            Tower => "供水 +20",
            Park => "提升幸福",
            Road => "輸送水電",
            Grass | Tree => "可建設",
            Water => "河道保留",
            Clear => "",
        };
        let level = if c.level > 0 {
            format!(" Lv.{}", c.level)
        } else {
            String::new()
        };
        format!(
            "({:02},{:02})  {}{}  ·  {}",
            i % N + 1,
            i / N + 1,
            name(Some(c.kind)),
            level,
            note
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_and_history_use_the_same_screen_controls() {
        let mut g = Game::default();
        g.move_cursor(Some((160, 740)));
        g.cursor_down();
        assert_eq!(g.tool, 1);
        let start = 8 * N + 7;
        let end = 8 * N + 8;
        g.move_cursor(Some(g.view.point(start)));
        g.cursor_down();
        g.move_cursor(Some(g.view.point(end)));
        g.drag();
        g.end_stroke();
        assert_eq!(g.town.cells[end].kind, Road);
        assert_eq!(g.town.cash, 1580);
        g.apply(Action::Undo);
        assert_eq!(g.town.cash, 1590);
        g.apply(Action::Redo);
        assert_eq!(g.town.cash, 1580);
        g.apply(Action::Fresh);
        g.apply(Action::Fresh);
        assert_eq!(g.town.stats().pop, 0);
        g.apply(Action::Undo);
        assert_eq!(g.town.cash, 1580);
    }
    #[test]
    fn time_controls_pause_and_mayor() {
        let mut g = Game::default();
        g.pause();
        g.tick(20.);
        assert_eq!(g.town.day, 1);
        g.apply(Action::Speed(3));
        g.apply(Action::Mayor);
        let before = g.town.cells.clone();
        g.tick(2.);
        assert_eq!(g.town.day, 2);
        assert_ne!(before, g.town.cells);
        g.apply(Action::Help);
        g.tick(40.);
        assert_eq!(g.town.day, 2);
    }
    #[test]
    fn real_file_load_rejects_corruption_without_destroying_current_town() {
        let path = Path::new("target").join(format!(
            "glimmer-test-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut g = Game::default();
        g.perform(Action::Save, &path);
        g.town.cash = 77;
        g.perform(Action::Load, &path);
        assert_eq!(g.town.cash, 1600);
        fs::write(&path, b"broken").unwrap();
        g.town.cash = 33;
        g.perform(Action::Load, &path);
        assert_eq!(g.town.cash, 33);
        fs::remove_file(path).unwrap();
    }
}
