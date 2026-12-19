//! Import a local, player-supplied GlimmerTown Lab v1 city (T793 / 14.79).
//! Format references in the released index.html: 104002–104037 (sharing),
//! 105783–105909 (encoding), 106017–106078 (terrain and building roots).
//!
//! Rebuild the native city, service network and active scenario. Unsupported
//! data includes personal histories, non-zone upgrades, one-way direction,
//! custom paths, camera, non-native policy indicators and archival bookmarks.
//! Weather expires at load (106096). No browser storage is read.
mod civic;
mod extras;
mod records;
mod transit;
use crate::{
    archive::State,
    catalog,
    sim::{Cell, Kind, Town},
    terrain,
};
use serde::Deserialize;
use std::{fs, io::Read, path::Path};

const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// Called only from the manual import button. Build a separate candidate, never
/// write a slot or make a partially restored city visible to the player.
pub fn read(path: &Path) -> Result<State, String> {
    let meta = fs::symlink_metadata(path).map_err(|_| "請先將 Lab 匯出檔放在 saves/lab.json")?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err("請提供 64 MiB 以內的一般檔案".into());
    }
    let file = fs::File::open(path).map_err(|_| "無法開啟 Lab 匯出檔")?;
    let mut raw = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut raw)
        .map_err(|_| "無法讀取，請使用 UTF-8 文字檔")?;
    if raw.len() as u64 > MAX_BYTES {
        return Err("Lab 匯出檔超過 64 MiB".into());
    }
    parse(&raw)
}

// Enforce collection limits during decoding rather than after allocating an
// arbitrarily large vector of routes or building records.
struct Limited<T, const N: usize>(Vec<T>);

impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for Limited<T, N> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read<T, const N: usize>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const N: usize> serde::de::Visitor<'de> for Read<T, N> {
            type Value = Limited<T, N>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("bounded Lab array")
            }
            fn visit_seq<S: serde::de::SeqAccess<'de>>(
                self,
                mut seq: S,
            ) -> Result<Self::Value, S::Error> {
                let mut out = Vec::new();
                while let Some(v) = seq.next_element()? {
                    if out.len() >= N {
                        return Err(serde::de::Error::custom("Lab array exceeds limit"));
                    }
                    out.push(v);
                }
                Ok(Limited(out))
            }
        }
        d.deserialize_seq(Read::<T, N>(std::marker::PhantomData))
    }
}

// Read only fields consumed by this migration. Unknown ledgers are discarded
// by serde rather than materialized as an unbounded tree of JSON values.
#[derive(Deserialize)]
struct Lab {
    v: u8,
    #[serde(default)]
    z: u8,
    n: Option<usize>,
    seed: i64, // Web generation can retry a seed using signed 32-bit arithmetic.
    money: i32,
    day: u32,
    df: Option<u8>,
    rk: Option<u8>,
    ln: Option<[i32; 2]>,
    gds: Option<f64>,
    sup: Option<f64>,
    #[serde(rename = "shipCount")]
    ship_count: Option<i32>,
    #[serde(rename = "shipProgress")]
    ship_progress: Option<f64>,
    h488: Option<[f64; 4]>,
    c490: Option<records::Cycle>,
    rdep: Option<Limited<[usize; 2], 1_000_000>>,
    ach: Option<Limited<String, 128>>,
    hi: Option<records::History>,
    tech343: Option<civic::Tech>,
    cms385: Option<civic::Jobs>,
    spec386: Option<String>,
    pol: Option<transit::Table<civic::Setting, 128>>,
    p504: Option<civic::Policies>,
    rn: Option<String>,
    ctr: Option<String>,
    fl: Option<String>,
    cm: Option<String>,
    cmd: Option<String>,
    ab: Option<String>,
    sk: Option<String>,
    skd: Option<String>,
    dt: Option<String>,
    dtd: Option<String>,
    ter: String,
    tre: String,
    rd: String,
    zn: String,
    bl: Limited<Lot, 1_000_000>,
    nm: Option<String>,
    #[serde(rename = "msIdx")]
    milestones: Option<u8>,
    star: Option<u8>,
    fuel364: Option<f64>,
    steel364: Option<f64>,
    cev: Option<extras::Event>,
    aim: Option<u8>,
    #[serde(rename = "aiR")]
    reach: Option<usize>,
    aiv470: Option<extras::Mayor>,
    sb: Option<transit::Table<f64, 8>>,
    sc: Option<extras::Campaign>,
    egoal: Option<extras::Custom>,
    riot: Option<extras::Exposure>,
    plague: Option<extras::Exposure>,
    nl: Option<Limited<extras::Notice, 100>>,
    bus_rt: Option<Limited<Option<Limited<usize, 12>>, 8>>,
    bop468: Option<Limited<Option<transit::Bus>, 8>>,
    #[serde(default)]
    rln463: transit::Lines,
    #[serde(default)]
    tln463: transit::Lines,
    mln: Option<Limited<transit::Metro, 12>>,
    ops501: Option<transit::Operations>,
    el: Option<String>,
    rcl: Option<String>,
    of: Option<String>,
    rc: Option<String>,
    bs: Option<String>,
    tl: Option<String>,
    ow: Option<String>,
    bln: Option<String>,
    wp: Option<String>,
    rl: Option<String>,
    tr: Option<String>,
    dk: Option<String>,
    le: Option<String>,
    hvl471: Option<String>,
    ugc471: Option<String>,
    wmn472: Option<String>,
    smn472: Option<String>,
    lvl475: Option<String>,
    udl475: Option<String>,
    fly475: Option<String>,
    ix475: Option<String>,
    pwr471: Option<Charge>,
}

/// The services with a budget, in the order of the council's own list.
const SERVICES: [&str; 4] = ["fire", "police", "health", "edu"];

// [battery tile, stored energy]
#[derive(Deserialize)]
struct Charge {
    s: Limited<(usize, f64), 1_000_000>,
}

// [tile index, web building code, level, artwork, age, fire/size?, density?, wealth?]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lot {
    tile: usize,
    code: u16,
    level: u8,
    artwork: Option<f64>,
    age: Option<u32>,
    #[serde(default)]
    fire_or_size: Option<u8>,
    #[serde(default)]
    density: Option<u8>,
    #[serde(default)]
    wealth: Option<u8>,
}

pub(crate) fn parse(raw: &str) -> Result<State, String> {
    let text = raw.trim_start_matches('\u{feff}').trim();
    let decoded;
    let json = if text.starts_with('{') {
        text.as_bytes()
    } else {
        if text.len() > 2_000_000 {
            return Err("Lab 分享碼超過兩百萬字元，請改用 JSON 匯出檔".into());
        }
        decoded =
            share_bytes(text.strip_prefix("GVX1:").unwrap_or(text)).ok_or("Lab 分享碼格式錯誤")?;
        &decoded
    };
    let city: Lab = serde_json::from_slice(json).map_err(|e| {
        format!(
            "Lab JSON 格式錯誤（第 {} 行，第 {} 欄）",
            e.line(),
            e.column()
        )
    })?;
    city.restore()
}

// Standard padded Base64 emitted by btoa. Reject noncanonical tail bits and
// embedded padding, without constructing a second copy of the encoded input.
fn share_bytes(text: &str) -> Option<Vec<u8>> {
    fn digit(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    if text.is_empty() || !text.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for (i, block) in text.as_bytes().as_chunks::<4>().0.iter().enumerate() {
        let last = (i + 1) * 4 == text.len();
        let a = digit(block[0])?;
        let b = digit(block[1])?;
        out.push(a << 2 | b >> 4);
        if last && block[2] == b'=' && block[3] == b'=' && b & 15 == 0 {
            break;
        }
        let c = digit(block[2])?;
        out.push(b << 4 | c >> 2);
        if last && block[3] == b'=' && c & 3 == 0 {
            break;
        }
        out.push(c << 6 | digit(block[3])?);
    }
    Some(out)
}

// Each cell is one ASCII value offset by '0'. Trees extend to '=' (13)
// and crime clocks to '?' (15). A z=1 run is asterisk + count + comma + one encoded byte.
// Check each count before extending the output, including the final run.
fn expand(s: &str, len: usize, packed: bool, max: u8) -> Result<Vec<u8>, &'static str> {
    let mut bytes = s.bytes().peekable();
    let mut out = Vec::with_capacity(len);
    while let Some(mut c) = bytes.next() {
        let mut count = 1;
        if packed && c == b'*' {
            count = 0;
            while let Some(d) = bytes.next_if(u8::is_ascii_digit) {
                count = count * 10 + usize::from(d - b'0');
                if count == 0 || count > len {
                    return Err("Lab 壓縮長度超出地圖範圍");
                }
            }
            if count == 0 || bytes.next() != Some(b',') {
                return Err("Lab 壓縮格式錯誤");
            }
            c = bytes.next().ok_or("Lab 壓縮資料缺少地格")?;
        }
        if !(b'0'..=b'0' + max).contains(&c) || count > len - out.len() {
            return Err("Lab 地格值或長度錯誤");
        }
        out.resize(out.len() + count, c - b'0');
    }
    Ok(out)
}

// T390, index.html 105955–105985: tree 10 used to occupy two bytes. Prefer
// a single digit where either reading can satisfy all remaining terrain cells.
// Bound the search independently of compressed input size.
fn tree_channel(text: &str, ground: &[u8], packed: bool) -> Result<(Vec<u8>, bool), String> {
    let len = ground.len();
    let digits = expand(text, len * 2, packed, 13)?;
    if digits.len() == len {
        return Ok((digits, false));
    }
    let extra = digits.len().checked_sub(len).ok_or("Lab 樹木資料不完整")?;
    let width = extra + 1;
    if digits.iter().any(|&x| x > 9) || (len + 1).saturating_mul(width) > 8_000_000 {
        return Ok((vec![0; len], true));
    }
    let mut valid = vec![false; (len + 1) * width];
    valid[len * width + extra] = true;
    for i in (0..len).rev() {
        for offset in 0..width {
            let pos = i + offset;
            let next = (i + 1) * width + offset;
            valid[next - width] = (digits[pos] == 0 || ground[i] == 2) && valid[next]
                || (ground[i] == 2
                    && offset < extra
                    && digits[pos..].starts_with(&[1, 0])
                    && valid[next + 1]);
        }
    }
    if !valid[0] {
        return Ok((vec![0; len], true));
    }
    let mut out = Vec::with_capacity(len);
    let mut offset = 0;
    for i in 0..len {
        if valid[(i + 1) * width + offset] {
            out.push(digits[i + offset]);
        } else {
            out.push(10);
            offset += 1;
        }
    }
    Ok((out, false))
}

fn channel(s: &str, len: usize, packed: bool, max: u8) -> Result<Vec<u8>, &'static str> {
    let out = expand(s, len, packed, max)?;
    if out.len() != len {
        return Err("Lab 地圖資料不完整");
    }
    Ok(out)
}

fn project(id: &str) -> Result<Kind, String> {
    catalog::find(id)
        .map(Kind::Project)
        .ok_or_else(|| format!("Rust 目錄缺少建設項目 {id}"))
}

impl Lab {
    fn restore(&self) -> Result<State, String> {
        use Kind::*;
        let n = self.n.unwrap_or(72);
        let difficulty = self.df.unwrap_or(1);
        if self.v != 1 || self.z > 1 {
            return Err("僅支援 Lab v1 一般或壓縮存檔".into());
        }
        // Larger than the legacy 20×20 mode. Include the original 36×36
        // evaluation maps as well as the seven sizes on the T793 menu.
        if !(36..=1000).contains(&n) || self.bl.0.len() > n * n {
            return Err("地圖尺寸或建築數量不合法".into());
        }
        let goods = self.gds.unwrap_or_default();
        if self.milestones.unwrap_or_default() > 8
            || self.star.unwrap_or_default() > 5
            || difficulty > 3
            || self.rk.unwrap_or_default() > 25
            || !(1..=10_000_000).contains(&self.day)
            || !(i64::from(i32::MIN)..=i64::from(u32::MAX)).contains(&self.seed)
            || self.money.unsigned_abs() > 1_000_000_000
            || !(0.0..=100_000_000.0).contains(&goods)
        {
            return Err("Lab 日期、種子、資金或城市參數超出範圍".into());
        }
        let len = n * n;
        let packed = self.z == 1;
        let optional = |s: &Option<String>, max| match s {
            Some(s) => channel(s, len, packed, max),
            None => Ok(vec![0; len]),
        };
        let ground = channel(&self.ter, len, packed, 2)?;
        let (trees, tree_reset) = tree_channel(&self.tre, &ground, packed)?;
        let roads = channel(&self.rd, len, packed, 4)?;
        let zones = channel(&self.zn, len, packed, 3)?;
        let elevation = optional(&self.el, 1)?;
        let classes = optional(&self.rcl, 5)?;
        let offices = optional(&self.of, 1)?;
        let seed = self.seed as u32;
        let mut town = Town::generate(n, seed, difficulty);
        // The web save already contains the final seed. Never keep a new seed
        // chosen by the terrain generator's dry/wet map retry loop.
        town.seed = seed;
        town.day = self.day;
        town.sandbox = true; // Placement rebuilds indexes, without charging twice.
        for (i, cell) in town.cells.iter_mut().enumerate() {
            let (kind, level) = match ground[i] {
                0 => (Water, 0),
                1 => (Grass, 1),
                _ if trees[i] != 0 => (Tree, elevation[i]),
                _ if elevation[i] != 0 => (Hill, 0),
                _ => (Grass, 0),
            };
            *cell = Cell { kind, level };
        }
        town.resources = terrain::resources(n, seed, &town.cells);
        let streets = [
            Road,
            project("alley")?,
            Road,
            project("coll")?,
            project("art")?,
            project("hwy")?,
        ];
        for (i, &rd) in roads.iter().enumerate() {
            if rd == 0 {
                continue;
            }
            let class = match classes[i] {
                0 if rd >= 3 => 5,
                v => v,
            };
            town.place(i, streets[class as usize])?;
        }
        let skipped_layers = self.place_layers(&mut town)?;

        // Resolve catalog IDs once. Per-tile lookup must stay constant-time.
        let mut projects = [None; 294];
        for &(code, id) in PROJECTS {
            projects[code] = Some(project(id)?);
        }
        let mut taken = vec![false; len];
        let mut skipped = 0;
        let mut towers = 0;
        for &Lot {
            tile: i,
            code,
            level,
            age,
            artwork,
            density,
            wealth,
            ..
        } in &self.bl.0
        {
            if i >= len || level == 0 || level > 15 || (code <= 3 && level > 3) {
                return Err("Lab 建築座標或等級不合法".into());
            }
            let kind = match code {
                1 | 33 | 105 => Home,
                2 if offices[i] != 0 => Office,
                2 | 34 | 106 => Shop,
                3 => Factory,
                4 => Park,
                5 => Power,
                10 => Tower,
                // These historical one-tile shapes have larger footprints now.
                187..=189 => {
                    skipped += 1;
                    continue;
                }
                _ => projects
                    .get(code as usize)
                    .copied()
                    .flatten()
                    .ok_or("無法辨識的 Lab 建築編號")?,
            };
            let size = match (code, kind) {
                (33 | 34, _) => 2,
                (105 | 106, _) => 3,
                (_, Project(id)) => catalog::get(id).size,
                _ => 1,
            };
            if i % n + size > n || i / n + size > n {
                return Err("Lab 建築超出地圖邊界".into());
            }
            let zone = matches!(kind, Home | Shop | Factory | Office);
            let merged = zone && size > 1;
            let before = skipped;
            for y in 0..size {
                for x in 0..size {
                    let j = i + y * n + x;
                    if taken[j] || roads[j] != 0 {
                        return Err("Lab 建築占地重疊".into());
                    }
                    taken[j] = true;
                    if merged || j == i {
                        if town.place(j, kind).is_err() {
                            skipped += 1;
                        } else if zone {
                            town.cells[j].level = if merged { 3 } else { level };
                            town.restore_zone_age(j, age.unwrap_or_default());
                        }
                    }
                }
            }
            if merged {
                if skipped != before || !town.restore_tower(i, kind, size) {
                    return Err("高樓占地不完整或受阻，請檢查原版存檔".into());
                }
                town.restore_zone_age(i, age.unwrap_or_default());
                towers += 1;
            }
            // T793 105843–105854, 106060–106064. The sixth element is
            // fire (or stadium size), never density. Only placed k=1 homes
            // carry the two optional housing values, including zero wealth.
            if code == 1 && skipped == before {
                let plot = (density.unwrap_or(3), wealth.unwrap_or(1));
                if !(1..=5).contains(&plot.0) || plot.1 > 2 {
                    return Err("Lab 住宅密度或財富級別超出範圍".into());
                }
                town.market.plots.insert(i, plot);
            }
            if (zone || kind == Tower)
                && skipped == before
                && let Some(v) = artwork
                && (0.0..12.0).contains(&v)
                && (kind != Tower || v < 5.)
                && v.fract() == 0.0
            {
                town.styles.insert(i, v as u8);
            }
        }
        for (i, &z) in zones.iter().enumerate() {
            if taken[i] || z == 0 {
                continue;
            }
            let kind = match z {
                1 => Home,
                2 if offices[i] != 0 => Office,
                2 => Shop,
                _ => Factory,
            };
            if town.place(i, kind).is_err() {
                skipped += 1;
            }
        }
        // The native placement helper rolls a new tower style. A loaded
        // building already has its variant (L106065), so these temporary
        // draws must not advance the resumed L106030/96 weather stream.
        town.resume_lab();
        town.sandbox = difficulty == 3;
        town.cash = self.money;
        town.goods = goods.round() as i32;
        // T793 105858–105860 and 106088–106090. These are payout cursors,
        // not current population or rating. Keep them even after a decline.
        town.market.milestones = self.milestones.unwrap_or_default();
        town.market.best_stars = self.star.unwrap_or_default();
        town.restore_rank(i32::from(self.rk.unwrap_or_default()) + 1);
        if let Some([days, amount]) = self.ln {
            if matches!((days, amount), (1..=30, 40..=120) | (1..=40, 150)) {
                town.restore_loan(days, amount);
            } else {
                town.events.push("Lab 的特殊貸款未匯入".into());
            }
        }
        if let Some(saved) = &self.pwr471 {
            let sound = |q: &&(usize, f64)| q.0 < len && (0.0..=440.).contains(&q.1);
            town.batteries = saved.s.0.iter().filter(sound).copied().collect();
        }
        town.events.push(format!(
            "Lab 配置匯入：還原高樓 {towers} 棟，略過建設 {skipped} 項、附屬設施 {skipped_layers} 項"
        ));
        if tree_reset {
            town.events
                .push("歷史樹木欄位錯位且無法安全修復，已清除樹木。".into());
        }
        town.events
            .push("居民與服務重算，天氣重置。市政基準、施工及人物履歷未完整移轉。".into());
        if !town.validate() {
            return Err("匯入後的城市未通過驗證".into());
        }
        let mut state = State::new(town);
        extras::restore(self, &mut state)?;
        records::restore(self, &mut state)?;
        civic::restore(self, &mut state)?;
        transit::restore(self, &mut state)?;
        if !state.valid() {
            return Err("Lab 城市重建後驗證未通過".into());
        }
        Ok(state)
    }

    fn place_layers(&self, town: &mut Town) -> Result<usize, String> {
        let mut skipped = 0;
        let mut count = 0;
        for (data, id, max) in [
            (&self.rl, "rail", 1),
            (&self.tr, "tram", 1),
            (&self.wp, "wpipe", 1),
            (&self.dk, "dock", 1),
            (&self.le, "levee", 1),
            (&self.hvl471, "hvline", 1),
            (&self.ugc471, "ugcable", 1),
            (&self.wmn472, "waterMain", 1),
            (&self.smn472, "sewerMain", 1),
            (&self.lvl475, "lvline", 1),
            (&self.udl475, "udline", 1),
            (&self.fly475, "flyover", 1),
            (&self.ix475, "interchange", 3),
            (&self.rc, "rdec", 1),
            (&self.bs, "bus", 1),
            (&self.tl, "light", 1),
            (&self.ow, "oneway", 4),
            (&self.bln, "busLane", 1),
        ] {
            let Some(s) = data else { continue };
            let kind = project(id)?;
            for (i, v) in channel(s, town.cells.len(), self.z == 1, max)?
                .into_iter()
                .enumerate()
            {
                if v == 0 {
                    continue;
                }
                count += 1;
                if count > 2_000_000 {
                    return Err("Lab 附屬設施數量過大".into());
                }
                if town.place(i, kind).is_err() {
                    skipped += 1;
                }
            }
        }
        Ok(skipped)
    }
}

/// The buildings with a number in the original's saves.
pub(crate) fn numbered() -> impl Iterator<Item = (usize, &'static str)> {
    PROJECTS.iter().copied()
}

// The serialized building numbers are stable identifiers, not catalog offsets.
// Only the current Rust catalog's own tool names are stored here.
#[rustfmt::skip]
const PROJECTS: &[(usize, &str)] = &[
    (6, "fire"), (7, "school"), (8, "dump"), (9, "stad"), (11, "police"), (12, "hospital"),
    (13, "clinic"), (14, "library"), (15, "post"), (16, "cemetery"), (17, "station"),
    (18, "port"), (19, "airport"), (20, "parking"), (21, "tramStation"), (22, "farm"),
    (23, "ranch"), (24, "landmark"), (25, "solar"), (26, "wind"), (27, "sewage"),
    (28, "ambulance"), (29, "recycling"), (30, "fireStation2"), (31, "prison"),
    (32, "university"), (35, "museum"), (36, "theater"), (37, "aquarium"), (38, "zoo"),
    (39, "amuse"), (40, "cinema"), (41, "grandlib"), (42, "civichall"), (43, "court"),
    (44, "convention"), (45, "institute"), (46, "wstation"), (47, "botanical"), (48, "megahosp"),
    (49, "oilwell"), (50, "mine"), (51, "megaproject"), (52, "policeBox"), (53, "bigFarm"),
    (54, "bigCemetery"), (55, "grandStation"), (56, "sportsComplex"), (57, "foodPlant"),
    (58, "nuclear"), (59, "hydro"), (60, "geo"), (61, "fireHQ"), (62, "wasteIncinerator"),
    (63, "greenhouse"), (64, "warehouse"), (65, "grandMall"), (66, "faithCenter"),
    (67, "clockTower"), (68, "observatory"), (69, "lighthouse"), (70, "windmill"),
    (71, "fountain"), (72, "monument"), (73, "skytower"), (74, "pavilion"), (75, "archway"),
    (76, "ferriswheel"), (77, "watertowerlm"), (78, "ancienttree"), (79, "harborlm"),
    (80, "carousel"), (81, "guesthouse"), (82, "hotel"), (83, "resort"), (84, "kindergarten"),
    (85, "seniorCenter"), (86, "bank"), (87, "market"), (88, "compost"), (89, "tvtower"),
    (90, "marina"), (91, "tradepost"), (92, "dogpark"), (93, "icerink"), (94, "skatepark"),
    (95, "firewatch"), (96, "pool"), (97, "fishpier"), (98, "hostel"), (99, "chapel"),
    (100, "brewery"), (101, "waterpark"), (102, "vetclinic"), (103, "skyrest"), (104, "cgarden"),
    (107, "crematorium"), (108, "highschool"), (109, "techpark"), (110, "freight"),
    (111, "upcycle"), (112, "centralpark"), (113, "unicampus"), (114, "megaport"),
    (115, "civiccenter"), (116, "datacenter"), (117, "gaswell"), (118, "fertplant"),
    (119, "kitchen"), (120, "fishfarm"), (121, "refinery"), (122, "steelMill"), (123, "shipyard"),
    (124, "basketballCourt"), (125, "tennisCourt"), (126, "playground"), (127, "socialHousing"),
    (128, "substation"), (129, "desalination"), (130, "pumpStation"), (131, "disasterCenter"),
    (132, "shelterPark"), (133, "disasterRadar"), (134, "grandPark"), (135, "grandMedical"),
    (136, "cultureComplex"), (137, "adminCampus"), (138, "researchCampus"), (139, "hsrStation"),
    (140, "ccgt"), (141, "peaker"), (142, "biomass"), (143, "solarFarm"), (144, "offshoreWind"),
    (145, "smr"), (146, "bess"), (147, "pumpedStorage"), (148, "hvSubstation"),
    (149, "gridControl"), (150, "microgrid"), (151, "riverIntake"), (152, "groundwater"),
    (153, "waterTreatment"), (154, "serviceReservoir"), (155, "boosterStation"),
    (156, "advancedSewage"), (157, "sewerLift"), (158, "reclaimedWater"), (159, "detentionBasin"),
    (160, "constructedWetland"), (161, "distSubstation"), (162, "switchingStation"),
    (163, "valveStation"), (164, "utilityPortal"), (165, "containerLogistics"),
    (166, "intermodalHub"), (167, "distributionCenter"), (168, "coldStorage"), (169, "grainSilo"),
    (170, "fuelDepot"), (171, "gasDepot"), (172, "steelYard"), (173, "bulkTerminal"),
    (174, "containerPort"), (175, "busDepot"), (176, "tramDepot"), (177, "railYard"),
    (178, "metroDepot"), (179, "skyLantern"), (180, "balloonBase"), (181, "dolphinarium"),
    (182, "glampsite"), (183, "aquaShow"), (184, "festivalMarket"), (185, "whaleWatch"),
    (186, "glowGarden"), (190, "bigBen"), (191, "westminster"), (192, "battersea"),
    (193, "albertHall"), (194, "georgeInn"), (195, "chippy"), (196, "tearoom"),
    (197, "cornerPub"), (198, "bookshop"), (199, "cathedral"), (200, "keep"),
    (201, "westminsterAbbey"), (202, "londonEye"), (203, "buckingham"), (204, "trafalgar"),
    (205, "britishMuseum"), (206, "nhm"), (207, "stPancras"), (208, "greenwich"), (209, "shard"),
    (210, "gherkin"), (211, "radcliffe"), (212, "kingsChapel"), (213, "royalPavilion"),
    (214, "stonehenge"), (215, "romanBaths"), (216, "royalCrescent"), (217, "windsor"),
    (218, "edinburgh"), (219, "britishTerrace"), (220, "foxFinchPub"), (221, "edwardianLibrary"),
    (238, "coOpStores"), (239, "stoneBakehouse"), (240, "coveredMarket"), (241, "boardSchool"),
    (242, "cottageSurgery"), (243, "highStreetPost"), (244, "municipalBaths"),
    (245, "villageHall"), (246, "georgianRow"), (247, "georgianCorner"), (248, "georgianEnd"),
    (249, "georgianArea"), (250, "victorianGabledSemi"), (251, "victorianBayVilla"),
    (252, "victorianGardenVilla"), (253, "victorianGothicVilla"), (254, "stoneCottagePair"),
    (255, "brickCatslideCottage"), (256, "courtyardCottages"), (257, "thatchedLongCottage"),
    (258, "workersNarrowRow"), (259, "workersYardTerrace"), (260, "workersCourt"),
    (261, "workersCornerShop"), (262, "historicTownHall"), (263, "magistratesCourt"),
    (264, "boroughPolice"), (265, "edwardianFireStation"), (266, "technicalInstitute"),
    (267, "grammarSchool"), (268, "flintParishChurch"), (269, "nonconformistChapel"),
    (270, "cricketPavilion"), (271, "bowlsClub"), (272, "ironBandstand"),
    (273, "seasideConcertHall"), (274, "stationHotel009"), (275, "refreshmentCafe009"),
    (276, "stationNewsstand009"), (277, "regionalNaturalHistory010"), (278, "riversideArcade012"),
    (279, "flowerStall012"), (280, "produceStall012"), (281, "edwardianTheatre013"),
    (282, "collegiateQuad014"), (283, "collegeLibrary014"), (284, "collegeResidentialCourt014"),
    (285, "heritageCountryManor014"), (286, "manorConservatory014"), (287, "manorStableCourt014"),
    (288, "victorianBathsComplex014"), (289, "bathsSwimmingHall014"), (290, "publicWashhouse014"),
    (291, "centralBrigadeHQ014"), (292, "fireApplianceGarage014"),
    (293, "firefightersResidentialCourt014"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn city() -> serde_json::Value {
        json!({
            "v":1,"gameVer":"14.79","n":72,"z":1,"df":1,"seed":-1,"day":87,
            "money":3210,"rk":4,"ln":[12,120],"gds":17,
            "ter":"*22,20*5161,2", "tre":":*5183,0", "el":"1*5183,0",
            "rd":"*20,011213*5159,0", "rcl":"*20,012345*5159,0",
            "zn":"00012*7,02*5171,0", "of":"*4,01*5179,0",
            "bs":"*21,01*5162,0",
            "bl":[[1,5,1,0,0],[2,10,1,0,0],[3,1,2,1,30,0,2,1],
                  [4,2,1,0,3],[5,7,1,0,3],[6,19,1,0,4]],
            "nm":"測試城市","egoal":{"goal":{"type":"pop"}}
        })
    }

    #[test]
    fn imports_web_layout_without_charging_or_changing_seed() {
        let mut town = parse(&city().to_string()).unwrap().town;
        assert!(!town.sandbox);
        assert_eq!((town.n, town.seed, town.day), (72, u32::MAX, 87));
        assert_eq!((town.cash, town.debt, town.goods), (3210, 1440, 17));
        assert_eq!(
            town.cells[0],
            Cell {
                kind: Kind::Tree,
                level: 1
            }
        );
        assert_eq!(town.cells[1].kind, Kind::Power);
        assert_eq!(town.cells[2].kind, Kind::Tower);
        assert_eq!(
            town.cells[3],
            Cell {
                kind: Kind::Home,
                level: 2
            }
        );
        assert_eq!(town.cells[4].kind, Kind::Office);
        assert_eq!(town.cells[5].kind, project("school").unwrap());
        assert_eq!(town.anchor(6 + 3 * 72 + 3), 6);
        assert_eq!(
            town.cells[12],
            Cell {
                kind: Kind::Shop,
                level: 0
            }
        );
        assert_eq!(town.cells[20].kind, project("alley").unwrap());
        assert_eq!(town.cells[21].kind, Kind::Road);
        assert!(town.layers(21).contains(&catalog::find("bus").unwrap()));
        assert_eq!(town.cells[24].kind, project("hwy").unwrap());
        town.place(22, Kind::Clear).unwrap();
        assert_eq!(town.cells[22].kind, Kind::Water);
        assert!(town.validate());
    }

    #[test]
    fn a_small_loan_comes_along_and_an_unknown_one_is_reported() {
        let load = |days: i32, amount: i32| {
            let mut input = city();
            input["ln"] = json!([days, amount]);
            let t = parse(&input.to_string()).unwrap().town;
            (t.debt, t.events.iter().any(|e| e.contains("特殊貸款")))
        };
        assert_eq!(load(30, 40), (1200, false));
        assert_eq!(load(7, 52), (364, false));
        assert_eq!(load(40, 150), (6000, false));
        // Longer than a month, or an amount that no loan has.
        for (days, amount) in [(31, 40), (41, 150), (12, 130), (12, 39)] {
            assert_eq!(load(days, amount), (0, true), "{days} × {amount}");
        }
    }

    #[test]
    fn reads_inflated_v1_and_reconstructs_merged_housing() {
        let mut input = json!({
            "v":1, "seed":77, "money":-20, "day":83,
            "ter":"2".repeat(5184), "tre":"0".repeat(5184),
            "rd":"0".repeat(5184), "zn":"0".repeat(5184),
            "bl":[[0,33,1,0,11]]
        });
        let town = parse(&input.to_string()).unwrap().town;
        assert_eq!(town.cash, -20);
        assert_eq!(town.towers.get(&0), Some(&2));
        assert_eq!(town.anchor(73), 0);
        for i in [0, 1, 72, 73] {
            assert_eq!(
                town.cells[i],
                Cell {
                    kind: Kind::Home,
                    level: 3
                }
            );
        }
        input["bl"] = json!([[0, 33, 1, 0, 11], [73, 10, 1, 0, 0]]);
        assert!(parse(&input.to_string()).is_err());
    }

    #[test]
    fn imported_towers_fit_the_corner_and_demolish_from_the_last_tile() {
        let mut input = json!({
            "v":1, "seed":4, "money":2000, "day":73,
            "ter":"2".repeat(5184), "tre":"0".repeat(5184),
            "rd":"0".repeat(5184), "zn":"0".repeat(5184)
        });
        for (code, kind, size) in [
            (33, Kind::Home, 2usize),
            (34, Kind::Shop, 2),
            (105, Kind::Home, 3),
            (106, Kind::Shop, 3),
        ] {
            let root = (72 - size) * 73;
            input["bl"] = json!([[root, code, 1, 0, 17, size]]);
            let mut town = parse(&input.to_string()).unwrap().town;
            assert_eq!(town.towers.get(&root), Some(&size));
            assert_eq!(town.anchor(5183), root);
            assert_eq!(town.cells[5183], Cell { kind, level: 3 });
            town.place(5183, Kind::Clear).unwrap();
            assert!(town.towers.is_empty());
            assert!(town.cells.iter().all(|cell| cell.kind == Kind::Grass));
            assert!(town.validate());
            input["bl"] = json!([[root + 1, code, 1, 0, 17, size]]);
            assert!(parse(&input.to_string()).is_err());
        }
    }

    #[test]
    fn accepts_share_code_with_and_without_editor_prefix() {
        const CODE: &str = "eyJ2IjoxLCJ6IjoxLCJuIjo3Miwic2VlZCI6NDIsIm1vbmV5IjozMzMzLCJkYXkiOjIsImRmIjozLCJ0ZXIiOiIqNTE4NCwyIiwidHJlIjoiKjUxODQsMCIsInJkIjoiKjUxODQsMCIsInpuIjoiKjUxODQsMCIsImJsIjpbXX0=";
        for text in [CODE.to_owned(), format!("\u{feff}GVX1:{CODE}\r\n")] {
            let town = parse(&text).unwrap().town;
            assert_eq!((town.day, town.cash, town.sandbox), (2, 3333, true));
        }
        for invalid in ["", "GVX1:", "?", "Zg=", "Zg==Zm9v", "=AAA", "Zm9="] {
            assert!(share_bytes(invalid).is_none());
        }
    }

    #[test]
    fn malformed_exports_do_not_expand_or_create_partial_cities() {
        for text in [
            "*999999999999999,2",
            "*0,0",
            "*4",
            "*4,",
            "*3,0",
            "*4,01",
            "0009",
        ] {
            assert!(channel(text, 4, true, 2).is_err());
        }
        assert!(channel("*4,1", 4, false, 2).is_err());
        assert_eq!(channel("01111", 5, true, 1).unwrap(), [0, 1, 1, 1, 1]);
        assert_eq!(channel("0*4,1", 5, true, 1).unwrap(), [0, 1, 1, 1, 1]);
        for (field, value) in [
            ("n", json!(1001)),
            ("z", json!(2)),
            ("v", json!(2)),
            ("day", json!(0)),
            ("df", json!(4)),
            ("msIdx", json!(9)),
            ("star", json!(6)),
            ("bl", json!([[3, 1, 1, 0, 1, 0, 0]])),
            ("bl", json!([[3, 1, 1, 0, 1, 0, 6]])),
            ("bl", json!([[3, 1, 1, 0, 1, 0, 3, 3]])),
            ("bl", json!([[5184, 1, 1, 0, 0]])),
            ("bl", json!([[71, 19, 1, 0, 0]])),
            ("bl", json!([[3, 1, 4, 1, 0]])),
            ("bl", json!([[3, 1, 1, 0, 0], [3, 2, 1, 0, 0]])),
            ("bl", json!([[0, 65535, 1, 0, 0]])),
            ("wp", json!("*5184,2")),
            ("tre", json!("*5184,>")),
        ] {
            let mut value_to_import = city();
            value_to_import[field] = value;
            assert!(parse(&value_to_import.to_string()).is_err(), "{field}");
        }
    }

    #[test]
    fn lab_reward_cursors_survive_city_decline_and_reload() {
        let mut raw = city();
        let old = parse(&raw.to_string()).unwrap();
        assert_eq!(
            (old.town.market.milestones, old.town.market.best_stars),
            (0, 0)
        );
        for (milestones, best) in [(1, 1), (4, 3), (8, 5)] {
            raw["msIdx"] = json!(milestones);
            raw["star"] = json!(best);
            let state = parse(&raw.to_string()).unwrap();
            assert_eq!(state.town.cash, 3210);
            assert_eq!(state.goal.best, best);
            let bytes = serde_json::to_vec(&state).unwrap();
            let saved: State = serde_json::from_slice(&bytes).unwrap();
            assert!(saved.valid());
            assert_eq!(saved.town.market.milestones, milestones);
            assert_eq!(saved.town.market.best_stars, best);
        }
    }

    #[test]
    fn lab_housing_preserves_density_wealth_and_fire_positions() {
        let raw = json!({
            "v":1, "n":36, "z":1, "day":90, "money":500, "seed":17,
            "ter":"*7,20*1288,2", "tre":"*1296,0", "rd":"*1296,0", "zn":"*1296,0",
            "bl":[[1,1,1,0,4,0,1,0],[2,1,1,0,4,0,5,2],[3,1,1,0,4],
                  [4,1,1,0,4,2,2],[5,2,1,0,4],[7,1,1,0,4,0,2,2],[36,33,1,0,4]]
        });
        let town = parse(&raw.to_string()).unwrap().town;
        let plots = &town.market.plots;
        assert_eq!(plots.get(&1), Some(&(1, 0)));
        assert_eq!(plots.get(&2), Some(&(5, 2)));
        assert_eq!(plots.get(&3), Some(&(3, 1)));
        assert_eq!(plots.get(&4), Some(&(2, 1)));
        assert_eq!(town.incidents.get(&4), Some(&3));
        // A shop, an impossible site on water and a merged tower have no plot.
        assert_eq!(plots.len(), 4);
        assert_eq!(town.cells[7].kind, Kind::Water);
        assert!(town.validate());
    }

    #[test]
    fn imported_tower_preserves_variant_and_weather_rng() {
        let mut v = city();
        v["day"] = json!(7);
        v["seed"] = json!(777);
        v["bl"][1][3] = json!(4);
        let tower = parse(&v.to_string()).unwrap().town;
        assert_eq!(tower.styles.get(&2), Some(&4));
        v["bl"] = json!([]);
        let bare = parse(&v.to_string()).unwrap().town;
        for t in [tower, bare] {
            // First Mulberry32 sample after 777 ^ 7 is 0.1940457...
            assert_eq!(t.sequence.state, 1_831_566_595);
            let sequence = serde_json::to_value(t.sequence).unwrap();
            assert_eq!(sequence["remaining"], 3);
        }
    }

    #[test]
    fn imported_insurance_preserves_only_valid_completed_work() {
        let mut city = city();
        let key = crate::council::policy_index("insurance")
            .unwrap()
            .to_string();
        for (reported, expected) in [
            (None, None),
            (Some(9.989), None),
            (Some(9.990), Some(9990)),
            (Some(10.517), Some(10517)),
            (Some(11.), Some(11000)),
            (Some(11.001), None),
        ] {
            city["p504"] = json!({"v":1,"programs":[{
                "kind":"policy","key":"insurance","old":false,"target":true,
                "status":"active","created":5,"activated":18,"work":reported
            }]});
            let state = parse(&city.to_string()).unwrap();
            let restored = serde_json::to_value(state.council).unwrap();
            let plan = &restored["plans"][&key];
            assert_eq!(plan["work"], 10000);
            assert_eq!(plan["completed_work"].as_u64(), expected);
        }
    }

    #[test]
    fn policy_cooldown_uses_the_effective_change_not_approval() {
        let mut v = city();
        v["p504"] = json!({"v":1,"programs":[
            {"kind":"policy","key":"taxR","old":1.1,"target":1.4,"work":1.625,
             "created":85,"activated":0,"status":"implementing"},
            {"kind":"policy","key":"insurance","old":false,"target":true,
             "created":5,"activated":18,"status":"active","nextReview":108}
        ]});
        let insurance = crate::council::policy_index("insurance")
            .unwrap()
            .to_string();
        let changes = |v: &serde_json::Value| {
            let s = parse(&v.to_string()).unwrap();
            assert!(s.valid());
            serde_json::to_value(s.council).unwrap()["last_changes"].clone()
        };
        let initial = changes(&v);
        assert_eq!(initial[&insurance], 18);
        assert!(initial.get("0").is_none());
        v["aiv470"] = json!({"pl":{"insurance":32,"taxR":44,"taxI":-999,
            "taxC":300,"unknown":10,"completeStreets":0}});
        let recorded = changes(&v);
        assert_eq!(recorded[&insurance], 32);
        assert_eq!(recorded["0"], 44);
        assert_eq!(recorded.as_object().unwrap().len(), 2);
    }

    #[test]
    fn the_mayor_of_a_web_city_keeps_the_orders_of_the_player() {
        use crate::sim::mayor::{Autonomy, Profile};
        let mut v = city();
        let office = |v: &serde_json::Value| {
            let s = parse(&v.to_string()).unwrap();
            assert!(s.valid());
            let m = &s.town.mayor;
            let desk = serde_json::to_value(m).unwrap();
            let budget = s.council.budget();
            (s.automation.on, m.autonomy, m.profile, budget, desk)
        };
        let (on, level, profile, budget, _) = office(&v);
        assert!(!on);
        assert_eq!((level, profile), (Autonomy::Full, Profile::Balanced));
        assert_eq!(budget, [0; 4]);
        v["aim"] = json!(1);
        v["aiR"] = json!(24);
        v["sb"] = json!({"police":1.2,"fire":0.9,"health":1,"edu":9.5});
        v["aiv470"] = json!({"a":"co","p":"livability","m":"growth",
            "dn":{"metro-line":150,"smr":120,"stadium":70,"nothing":130},
            "bl":{"edu":80,"fire":999},"fb":{"l":{"tool:nuclear":101,"policy:curfew":95}}});
        let (on, level, profile, budget, desk) = office(&v);
        assert!(on);
        assert_eq!((level, profile), (Autonomy::Shared, Profile::Livability));
        assert_eq!(budget, [-1, 2, 0, 5]);
        assert_eq!(desk["radius"], 24);
        assert_eq!(desk["denials"], json!({"metrort":150,"smr":120}));
        assert_eq!(desk["locks"], json!({"nuclear":101}));
        assert_eq!(desk["funded"], json!([87, 0, 0, 80]));
        for (code, want) in [
            ("advisor", Autonomy::Advisor),
            ("auto", Autonomy::Full),
            ("later", Autonomy::Advisor),
        ] {
            v["aiv470"] = json!({"a":code});
            assert_eq!(office(&v).1, want);
        }
    }

    #[test]
    fn web_programs_keep_pending_work_and_research_without_new_spending() {
        let mut v = city();
        v["spec386"] = json!("green");
        v["pol"] = json!({"insurance":true,"taxR":1.1});
        v["p504"] = json!({"v":1,"programs":[
            {"id":"P7","kind":"policy","key":"taxR","old":1.1,"target":1.4,"work":1.625,
             "created":85,"activated":0,"status":"implementing"},
            {"id":"P8","kind":"policy","key":"insurance","old":false,"target":true,
             "created":40,"activated":50,"status":"active","nextReview":110,"reviewIndex":1}
        ],"ledger":[{"d":85,"text":"核准調整"}]});
        v["tech343"] = json!({"done":["A1"],"prog":{"A2":21},"act":"A2"});
        v["cms385"] = json!({"done":["techC6"],"act":"transit400","st":83,"hold":4,"n":2});
        let mut s = parse(&v.to_string()).unwrap();
        assert_eq!(s.town.cash, 3210);
        assert!(s.town.policy.insurance);
        assert!((s.town.policy.tax_r - 1.1).abs() < 0.0001);
        let c = serde_json::to_value(&s.council).unwrap();
        assert_eq!(c["plans"]["0"]["work"], 1625);
        assert_eq!(c["plans"]["0"]["live"], 0);
        assert_eq!(c["progress"][0][1], 21);
        assert_eq!(c["active"], 1);
        assert_eq!(c["specialty"], 1);
        assert_eq!(c["commission"]["index"], 5);
        assert_eq!(c["commission"]["progress"], 4);
        assert_eq!(c["completed"], 256);
        let data = serde_json::to_string(&s).unwrap();
        s = serde_json::from_str(&data).unwrap();
        s.council.sync(&mut s.town);
        assert!(s.valid() && s.town.policy.insurance);
        assert_eq!(s.town.cash, 3210);
    }

    #[test]
    fn web_accounts_keep_history_separate_from_income_and_awards() {
        let mut v = city();
        v["ach"] = json!(["bridge", "fake", "bridge"]);
        v["hi"] = json!({"d0":86,"m":[3060,3210],"n":[4.5,-17.8],"p":[11,14],"h":[0.51,0.63]});
        v["sup"] = json!(4.5);
        v["shipCount"] = json!(7);
        v["shipProgress"] = json!(3.25);
        v["rdep"] = json!([[57, 300]]);
        v["h488"] = json!([0.65, 0.85, 1., 0.5]);
        v["c490"] = json!({"s":4,"c":5,"cd":3,"g":0,"h":[[87,4,200,500,600,700,300,200,100,0]]});
        let s = parse(&v.to_string()).unwrap();
        let o = serde_json::to_value(&s.observatory).unwrap();
        assert_eq!(
            o["daily"][1]["data"][0],
            json!([3210, 150, -18, i64::MIN, i64::MIN, i64::MIN])
        );
        assert_eq!(o["daily"][1]["data"][1][4], 63);
        assert_eq!(o["fiscal"]["posted"], json!([86, 87]));
        let m = serde_json::to_value(&s.town.market).unwrap();
        assert_eq!(m["supplies"], 4.5);
        assert_eq!(m["extracted"]["57"], 240);
        assert_eq!(m["ships"], 7);
        assert_eq!(m["progress"], 3.25);
        assert_eq!(m["history"], json!([0.6]));
        assert_eq!(m["cycle"], 4);
        assert_eq!(m["occ"], v["h488"]);
        assert_eq!(s.awards.entries().iter().filter(|(_, got)| *got).count(), 1);
        assert!(s.town.market.plots.contains_key(&3));
        v["hi"]["p"] = json!([1]);
        assert!(parse(&v.to_string()).is_err());
    }

    #[test]
    fn t299_lab_event_restores_only_remaining_days_and_survives_native_save() {
        let mut v = city();
        for off in [json!(0), json!({"i":-1,"d":2}), json!({"i":61,"d":1})] {
            v["cev"] = off;
            let t = parse(&v.to_string()).unwrap().town;
            assert_eq!(t.event_happy(), 0.);
            assert_eq!(t.event_income(10.25), 10.25);
        }
        v["cev"] = json!({"i":18,"d":2});
        let s = parse(&v.to_string()).unwrap();
        let raw = serde_json::to_vec(&s).unwrap();
        let mut restored: State = serde_json::from_slice(&raw).unwrap();
        assert!(restored.valid());
        let t = &mut restored.town;
        assert_eq!(t.event_happy(), 0.05);
        assert_eq!(t.event_food(), 1.6);
        assert_eq!(t.event_income(15.5), 19.);
        t.step_event(0);
        assert_eq!(t.event_happy(), 0.05);
        t.day += 1;
        t.step_event(0);
        assert_eq!(t.event_happy(), 0.);
        v["cev"] = json!({"i":37});
        let mut t = parse(&v.to_string()).unwrap().town;
        assert_eq!(t.event_happy(), -0.03);
        t.step_event(0);
        assert_eq!(t.event_happy(), 0.);
    }

    #[test]
    fn t71_crime_clocks_and_abandonment_round_trip_independently() {
        let v = json!({
            "v":1,"z":1,"n":36,"seed":777,"day":31,"money":1500,
            "ter":"*1296,2","tre":"*1296,0","rd":"*1296,0","zn":"000001*1290,0",
            "bl":[[0,1,1,0,20],[1,2,2,0,20],[2,3,1,0,20],[3,1,1,0,20],
                  [4,5,1,0,20],[6,33,1,0,20],[8,1,1,0,20]],
            "cm":"1110*1292,1","cmd":":>??*1292,?","ab":"0011*4,10*1287,1"
        });
        let loaded = parse(&v.to_string()).unwrap();
        let saved = serde_json::to_vec(&loaded).unwrap();
        let restored: State = serde_json::from_slice(&saved).unwrap();
        assert!(restored.valid());
        let r = &restored.town.recovery;
        // Only occupied residential, shop and factory roots qualify.
        // Ignore a power plant, empty zoning and all merged tower cells.
        assert_eq!(r.crime.iter().copied().collect::<Vec<_>>(), [0, 1, 2, 8]);
        assert_eq!(r.crime_days.len(), 4);
        for (i, days) in [(0, 10), (1, 14), (2, 15), (8, 15)] {
            assert_eq!(r.crime_days.get(&i), Some(&days));
        }
        // Tile 3 was cleared after abandonment. Tile 8 reached the
        // threshold but has not yet failed its daily probability check.
        assert_eq!(r.abandoned.iter().copied().collect::<Vec<_>>(), [2, 3]);
    }

    #[test]
    fn t71_legacy_and_uncompressed_channels_are_bounded() {
        let mut v = city();
        v["cm"] = json!("0001*5180,0");
        let legacy = parse(&v.to_string()).unwrap();
        let r = &legacy.town.recovery;
        assert!(r.crime.contains(&3));
        assert!(r.crime_days.is_empty() && r.abandoned.is_empty());
        let v = json!({
            "v":1,"z":0,"n":72,"seed":777,"day":31,"money":1500,
            "ter":"2".repeat(5184),"tre":"0".repeat(5184),
            "rd":"0".repeat(5184),"zn":"0".repeat(5184),
            "bl":[[3,1,2,0,20],[4,2,1,0,20]],
            "cm":format!("00011{}", "0".repeat(5179)),
            "cmd":format!("000?{}", "0".repeat(5180)),
            "ab":format!("0001{}", "0".repeat(5180))
        });
        let loaded = parse(&v.to_string()).unwrap();
        assert_eq!(loaded.town.recovery.crime_days.get(&3), Some(&15));
        assert!(loaded.town.recovery.abandoned.contains(&3));
        assert!(loaded.town.recovery.crime.contains(&4));
        assert!(!loaded.town.recovery.crime_days.contains_key(&4));
        for (key, bad) in [("cmd", "*5184,@"), ("cmd", "*5183,0"), ("ab", "*5184,2")] {
            let mut malformed = city();
            malformed[key] = json!(bad);
            assert!(parse(&malformed.to_string()).is_err());
        }
    }

    #[test]
    fn web_disasters_and_household_clocks_round_trip_separately() {
        let mut v = city();
        v["bl"][2] = json!([3, 1, 2, 1, 30, 2, 2, 1]);
        v["bl"]
            .as_array_mut()
            .unwrap()
            .push(json!([15, 1, 1, 1, 5]));
        v["cm"] = json!("0001*5180,0");
        v["sk"] = json!("0001*5180,0");
        v["skd"] = json!("0007*5180,0");
        v["dt"] = json!("*15,01*5168,0");
        v["dtd"] = json!("*15,04*5168,0");
        v["rn"] = json!("*12,01*5171,0");
        v["plague"] = json!({"cells":[3,4],"days":7});
        v["riot"] = json!({"cells":[15],"days":5});
        let s = parse(&v.to_string()).unwrap();
        let q: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(q.valid());
        let t = &q.town;
        assert_eq!(t.sick_days[&3], 7);
        assert_eq!(t.deaths[&15], 4);
        assert!(t.recovery.crime.contains(&3));
        assert_eq!(t.recovery.fires[&3], 2);
        assert!(t.recovery.sick.contains(&3) && !t.recovery.sick.contains(&4));
        assert!(t.recovery.riots.contains(&15));
        assert!(t.recovery.ruins.contains(&12));
    }

    #[test]
    fn bus_eight_preserves_partial_timetable_and_unbuilt_routes() {
        let mut v = city();
        v["bus_rt"] = json!([[], [], [], [], [], [], [], [21]]);
        v["bop468"] = json!([null,null,null,null,null,null,null,{"f":5,"s":"dense"}]);
        v["ops501"] = json!({"v":1,"l":{"bus:8":{"s":"night"},"bus:5":{"s":"commuter"}}});
        let s = parse(&v.to_string()).unwrap();
        let data = serde_json::to_value(&s.life).unwrap();
        let rows = data["network"]["lines"].as_array().unwrap();
        let bus = rows.iter().find(|r| r["slot"] == 8).unwrap();
        assert_eq!(bus["schedule"], 3);
        assert_eq!(bus["fleet"], 5);
        assert_eq!(bus["policy"], 2);
        assert!(rows.iter().any(|r| r["slot"] == 5 && r["schedule"] == 1));
    }

    // The ignored fixture is exactly GV.save()'s slot text from a new QA
    // profile. Keep the web controls in lockstep with qa/save-probe.mjs.
    fn load_isolated_d7() -> crate::game::Game {
        use crate::{
            game::{Action, Game, Page},
            goals::Mode,
        };

        let mut g = Game::default();
        assert!(!g.allow_disk);
        g.apply(Action::Open(Page::New));
        g.apply(Action::Size(0));
        g.apply(Action::Difficulty(1));
        g.seed = 777;
        g.apply(Action::Start(Mode::Free));
        assert_eq!(g.page, Page::City);
        assert_eq!(g.speed, 1);
        g.state = read(Path::new("target/reference/lab-t793-seed777-day7.json"))
            .expect("Generate the isolated D7 fixture with node qa/save-probe.mjs");
        g.refresh();
        assert_eq!(g.state.town.n, 72);
        assert_eq!(g.state.town.seed, 777);
        g
    }

    #[test]
    #[ignore = "Run node qa/save-probe.mjs against T793 first"]
    fn lab_t793_raw_d7_to_d8() {
        let mut g = load_isolated_d7();
        let policy = crate::council::policy_index("insurance")
            .unwrap()
            .to_string();

        for (day, cash, work) in [(7_u32, 2598, 1618_i64), (8, 2597, 2427)] {
            if day == 8 {
                g.tick(0.9);
            }
            let t = &g.state.town;
            let state = serde_json::to_value(&g.state).unwrap();
            let line = state["life"]["network"]["lines"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["mode"] == "Bus" && r["slot"] == 2)
                .expect("Bus 2");
            let plan = &state["council"]["plans"][&policy];
            let actual_work = plan["work"].as_i64().expect("pending insurance");
            let ledger = state["council"]["history"].as_array().unwrap();
            let daily = state["observatory"]["daily"].as_array().unwrap();
            let last = daily.last().expect("daily closes");
            println!(
                "Rust D{} cash={} bus2={} insurance_work={:.3} live={} ledger={} history={} D{}..D{} close={} | Lab D{day} cash={cash} bus2=[2689,2699] insurance_work={:.3} live=false ledger=1 history={} D2..D{day} close={cash}",
                t.day,
                t.cash,
                line["stops"],
                actual_work as f64 / 1000.,
                t.policy.insurance,
                ledger.len(),
                daily.len(),
                daily[0]["day"],
                last["day"],
                last["data"][0][0],
                work as f64 / 1000.,
                day - 1
            );
            assert!(!g.allow_disk && g.state.valid());
            assert_eq!(t.day, day);
            assert_eq!(line["stops"], json!([2689, 2699]));
            assert_eq!(plan["started"], 5);
            assert_eq!(plan["live"], 0);
            assert!(!t.policy.insurance);
            assert_eq!(ledger.len(), 1);
            assert_eq!(daily.len(), day as usize - 1);
            for (i, record) in daily.iter().enumerate() {
                assert_eq!(record["day"], i + 2);
            }
            for (record, expected) in daily.iter().zip([2629, 2619, 2610, 2604, 2599, 2598]) {
                assert_eq!(record["data"][0][0], expected);
            }
            assert_eq!(last["data"][0][0], t.cash);
            assert_eq!((t.cash, actual_work), (cash, work), "T793 day {day}");
        }
    }

    // T793 L107031/34 saves accumulated work even after reaching 100%.
    // Compare raw milli-days, including the final implementation increment.
    #[test]
    #[ignore = "Generate the D7 fixture and daily closes with node qa/save-probe.mjs"]
    fn lab_t793_continuation_through_day60() {
        use std::fmt::Write as _;

        // Only synthetic counters and station indices leave this test.
        fn numeric(v: &serde_json::Value) -> String {
            match v {
                serde_json::Value::Array(stops) => stops
                    .iter()
                    .map(|i| i.as_u64().unwrap().to_string())
                    .collect::<Vec<_>>()
                    .join("/"),
                serde_json::Value::Bool(value) => u8::from(*value).to_string(),
                _ => v.as_i64().unwrap().to_string(),
            }
        }
        const FIELDS: [&str; 18] = [
            "day",
            "cash",
            "bus",
            "insurance",
            "work",
            "started",
            "activated",
            "lastChange",
            "next",
            "review",
            "verdict",
            "ledger",
            "days",
            "first",
            "last",
            "close",
            "pop",
            "happy",
        ];
        let mut csv = String::new();
        for field in FIELDS {
            write!(csv, "lab_{field},rust_{field},").unwrap();
        }
        csv.push_str("matched_fields\n");
        let mut g = load_isolated_d7();
        let policy = crate::council::policy_index("insurance")
            .unwrap()
            .to_string();
        let trace: Vec<serde_json::Value> = serde_json::from_slice(
            &fs::read("target/reference/lab-t793-seed777-closes.json")
                .expect("Generate daily closes with node qa/save-probe.mjs"),
        )
        .expect("T793 daily closes");
        assert_eq!(trace.len(), 54);
        let mut first = None;
        let mut matches = 0;
        for (i, lab) in trace.iter().enumerate() {
            let day = i as u32 + 7;
            if i != 0 {
                g.tick(0.9);
            }
            assert_eq!(lab["day"], day);
            assert!(!g.allow_disk && g.state.valid());
            let s = &g.state;
            if day == 7 {
                assert_eq!(s.town.sequence.state, 1_831_566_595);
            }
            let life = serde_json::to_value(&s.life).unwrap();
            let line = life["network"]["lines"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["mode"] == "Bus" && r["slot"] == 2)
                .expect("Bus 2");
            let council = serde_json::to_value(&s.council).unwrap();
            let plan = &council["plans"][&policy];
            let history = serde_json::to_value(&s.observatory).unwrap();
            let daily = history["daily"].as_array().unwrap();
            let close = &daily.last().unwrap()["data"];
            let work = (lab["policy"][2].as_f64().unwrap() * 1000.).round() as u64;
            let raw_work = plan["completed_work"]
                .as_u64()
                .unwrap_or_else(|| plan["work"].as_u64().unwrap());
            let verdict = match lab["verdict"].as_str().unwrap() {
                "" => 0,
                "indeterminate" => 4,
                other => panic!("unexpected insurance verdict {other}"),
            };
            let expected = json!({
                "day":lab["day"], "cash":lab["money"], "bus":lab["bus"],
                "insurance":lab["policy"][3], "work":work,
                "started":lab["policy"][1], "activated":lab["activated"],
                "lastChange":lab["lastChange"],
                "next":lab["next"], "review":lab["review"], "verdict":verdict,
                "ledger":lab["ledger"], "days":lab["days"], "first":lab["first"],
                "last":lab["day"], "close":lab["history"][0], "pop":lab["history"][1],
                "happy":(lab["history"][3].as_f64().unwrap()*100.).round() as i64
            });
            let actual = json!({
                "day":s.town.day, "cash":s.town.cash, "bus":line["stops"],
                "insurance":s.town.policy.insurance, "work":raw_work,
                "started":plan["started"], "activated":plan["live"],
                "lastChange":council["last_changes"][&policy].as_u64().unwrap_or(0),
                "next":plan["next"], "review":plan["reviews"], "verdict":plan["verdict"],
                "ledger":council["history"].as_array().unwrap().len(),
                "days":daily.len(), "first":daily[0]["day"], "last":daily.last().unwrap()["day"],
                "close":close[0][0], "pop":close[1][0], "happy":close[1][4]
            });
            let diff: Vec<_> = expected
                .as_object()
                .unwrap()
                .iter()
                .filter(|(k, v)| actual[*k] != **v)
                .map(|(k, v)| format!("{k} Rust={} Lab={v}", actual[k]))
                .collect();
            for field in FIELDS {
                write!(
                    csv,
                    "{},{},",
                    numeric(&expected[field]),
                    numeric(&actual[field])
                )
                .unwrap();
            }
            writeln!(csv, "{}", FIELDS.len() - diff.len()).unwrap();
            if diff.is_empty() {
                matches += 1;
            } else if first.is_none() {
                let details = format!("D{day} {}", diff.join(", "));
                println!("First difference: {details}");
                first = Some(details);
            }
            println!(
                "D{day} {actual} mismatches=[{}] shock={} hazards={:?} rng={}",
                diff.join(", "),
                plan["shock"],
                s.town.hazard_days,
                s.town.sequence.state
            );
        }
        let dir = Path::new("target/aligned");
        fs::create_dir_all(dir).unwrap();
        let out = dir.join("continuation.csv");
        if let Ok(meta) = fs::symlink_metadata(&out) {
            assert!(meta.is_file());
        }
        fs::write(out, csv).unwrap();
        println!("T793 D7-60 matched={matches}/54 first={first:?}");
        assert_eq!(matches, trace.len(), "{first:?}");
    }

    // Reproduce the observables measured by qa/save-probe.mjs without a
    // web save. Empty terrain, historical balances and labels are synthetic.
    #[test]
    fn t793_day_seven_probe_preserves_bus_policy_and_statement() {
        let v = json!({
            "v":1,"z":1,"n":72,"seed":777,"df":1,"day":7,"money":2598,
            "ter":"*5184,2","tre":"*5184,0","zn":"*5184,0","bl":[],
            "rd":"*2688,0*13,1*2483,0","bs":"*2689,01*9,01*2484,0",
            "bus_rt":[[],[2689,2699],[],[],[],[],[],[]],
            "h488":[1,1,1,1],
            "hi":{"d0":2,"m":vec![2598;6],"p":vec![0;6],"n":vec![-1.4;6],"h":vec![0.6;6]},
            "pol":{"insurance":false},
            "p504":{"v":1,"programs":[{"id":"P1","kind":"policy","key":"insurance",
                "status":"implementing","target":true,"old":false,"created":5,"work":1.618}],
                "ledger":[{"d":5,"text":"保險申請"}]}
        });
        let mut s = parse(&v.to_string()).unwrap();
        let policy = crate::council::policy_index("insurance")
            .unwrap()
            .to_string();
        let restored = serde_json::to_value(&s).unwrap();
        let lines = restored["life"]["network"]["lines"].as_array().unwrap();
        assert!(
            lines
                .iter()
                .any(|r| r["mode"] == "Bus" && r["slot"] == 2 && r["stops"] == json!([2689, 2699]))
        );
        assert_eq!(restored["council"]["plans"][&policy]["work"], 1618);
        assert_eq!(restored["council"]["history"].as_array().unwrap().len(), 1);
        assert_eq!(
            restored["observatory"]["daily"].as_array().unwrap().len(),
            6
        );
        assert_eq!(restored["observatory"]["daily"][5]["data"][0][0], 2598);
        assert!(!s.town.policy.insurance);
        let stats = s.town.stats();
        s.council.tick(&mut s.town, &stats);
        assert_eq!(s.town.cash, 2598);
        s.town.day += 1;
        s.council.tick(&mut s.town, &stats);
        let advanced = serde_json::to_value(&s.council).unwrap();
        assert!(advanced["plans"][&policy]["work"].as_u64().unwrap() > 1618);
        assert!(!s.town.policy.insurance);
    }
    #[test]
    fn mapped_project_ids_are_unique_and_available() {
        let mut seen = std::collections::BTreeSet::new();
        for &(code, id) in PROJECTS {
            assert!(code < 294 && seen.insert(code));
            assert!(catalog::find(id).is_some(), "{id}");
        }
    }
}
