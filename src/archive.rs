//! Separate namespaces for sandbox and scored games. The original web game
//! uses browser storage. No code in this module reads or modifies that storage.
use crate::{
    goals::Goal,
    life::Life,
    sim::{Kind, Town},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub economy: crate::economy::Economy,
    #[serde(default)]
    pub observatory: crate::observatory::Observatory,
    #[serde(default)]
    pub council: crate::council::Council,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub pin: Option<usize>,
    #[serde(default)]
    pub automation: Automation,
    pub town: Town,
    pub hour: f32,
    #[serde(default)]
    pub awards: crate::awards::Awards,
    #[serde(default)]
    pub elapsed_day: f32,
    #[serde(default)]
    pub life: Life,
    #[serde(default)]
    pub goal: Goal,
    #[serde(default)]
    pub recent: Vec<Kind>,
    #[serde(default)]
    pub favorites: Vec<Kind>,
    #[serde(default)]
    pub history: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Automation {
    pub on: bool,
    pub pace: u32,
    pub reserve: i32,
}
impl Default for Automation {
    fn default() -> Self {
        Self {
            on: false,
            pace: 1,
            reserve: 250,
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Save {
    version: u8,
    snapshot: State,
}
impl State {
    pub fn new(town: Town) -> Self {
        let name = [
            "星河鎮",
            "白鷺港",
            "晴川市",
            "青松嶺",
            "金穗灣",
            "蒸泊洲",
            "月見里",
            "藍溪鎮",
        ][town.seed as usize % 8]
            .into();
        Self {
            town,
            economy: Default::default(),
            observatory: Default::default(),
            council: Default::default(),
            name,
            pin: None,
            automation: Default::default(),
            awards: Default::default(),
            hour: 9.12,
            elapsed_day: 0.,
            life: Life::default(),
            goal: Goal::default(),
            recent: vec![],
            favorites: vec![],
            history: vec![],
        }
    }
    pub(crate) fn valid(&self) -> bool {
        self.town.validate()
            && self.economy.valid()
            && self.observatory.valid()
            && self.name.len() <= 128
            && self.council.valid()
            && self.pin.is_none_or(|i| i < self.town.cells.len())
            && (1..=30).contains(&self.automation.pace)
            && (0..=100000).contains(&self.automation.reserve)
            && (0.0..24.).contains(&self.hour)
            && (0.0..0.901).contains(&self.elapsed_day)
            && self.life.validate(self.town.n)
            && self.goal.valid()
            && self.history.len() <= 40
            && self
                .recent
                .iter()
                .chain(&self.favorites)
                .all(|k| !matches!(k,Kind::Project(i) if *i as usize>=crate::catalog::ITEMS.len()))
    }
}

pub fn path(slot: u8, free: bool) -> PathBuf {
    Path::new("saves").join(format!(
        "{}-{}.json",
        if free { "sandbox" } else { "town" },
        slot + 1
    ))
}
pub fn load(path: &Path) -> Result<State, &'static str> {
    let meta = fs::metadata(path).map_err(|_| "找不到存檔")?;
    if meta.len() > 160_000_000 {
        return Err("存檔過大");
    }
    let f = io::BufReader::new(fs::File::open(path).map_err(|_| "無法開啟檔案")?);
    let saved: Save = serde_json::from_reader(f).map_err(|_| "存檔無法解析")?;
    if !matches!(saved.version, 1 | 2) || !saved.snapshot.valid() {
        return Err("存檔驗證未通過");
    }
    let mut s = saved.snapshot;
    s.council.sync(&mut s.town);
    Ok(s)
}
pub fn restore(path: &Path) -> Result<(State, bool), &'static str> {
    load(path)
        .map(|s| (s, false))
        .or_else(|_| load(&path.with_extension("bak")).map(|s| (s, true)))
}
pub fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(p) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(p)?;
    }
    let temp = path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut f = fs::File::create_new(&temp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(temp, path)
}
pub fn save(path: &Path, snapshot: State) -> io::Result<()> {
    if !snapshot.valid() {
        return Err(io::Error::other("invalid game state"));
    }
    let bytes = serde_json::to_vec(&Save {
        version: 2,
        snapshot,
    })?;
    if path.exists() && load(path).is_ok() {
        atomic(&path.with_extension("bak"), &fs::read(path)?)?;
    }
    atomic(path, &bytes)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub slot: u8,
    pub sandbox: bool,
    pub sound: u8,
    pub alerts: bool,
    pub autosave: bool,
    pub wins: [bool; 8],
    pub quality: u8,
    pub hints: bool,
    pub night: bool,
    pub disasters: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            slot: 0,
            sandbox: false,
            sound: 1,
            alerts: true,
            autosave: true,
            wins: [false; 8],
            quality: 1,
            hints: true,
            night: true,
            disasters: true,
        }
    }
}
impl Preferences {
    pub fn load() -> Self {
        let mut v: Self = fs::read("saves/preferences.json")
            .ok()
            .filter(|v| v.len() < 2048)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        v.slot %= 3;
        v.sound %= 3;
        v.quality %= 3;
        v
    }
    pub fn persist(&self) -> io::Result<()> {
        atomic(
            Path::new("saves/preferences.json"),
            &serde_json::to_vec(self)?,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_survives_corrupt_primary_and_wrong_input() {
        let path = Path::new("target").join(format!("restore-{}.json", std::process::id()));
        let mut s = State::new(Town::new());
        save(&path, s.clone()).unwrap();
        s.town.cash += 40;
        save(&path, s.clone()).unwrap();
        assert_eq!(load(&path).unwrap().town.cash, 1640);
        fs::write(&path, b"truncated").unwrap();
        let (old, bak) = restore(&path).unwrap();
        assert!(bak);
        assert_eq!(old.town.cash, 1600);
        s.hour = f32::NAN;
        assert!(save(&path, s).is_err());
        fs::remove_file(path.with_extension("bak")).unwrap();
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn score_and_sandbox_are_distinct() {
        assert_ne!(path(0, true), path(0, false));
        assert_ne!(path(0, true), path(2, true));
    }
}
