//! Shared geometry for keyboard, pointer, touch and visual QA.
use crate::{
    canvas::{Canvas, Type, mix},
    catalog,
    game::{
        Action::{self, *},
        CATS, DIFF, Game, LAYERS, Page, SIZES, SPEEDS, name,
    },
    goals::{self, MISSIONS, Mode, NAMES, TRIALS},
    sim::Kind::{self, *},
};
const NAVY: u32 = 0x10172b;
const PAPER: u32 = 0xf3f4ff;
const SOFT: u32 = 0xb6c6e2;
const LINE: u32 = 0x394764;
const TILE: u32 = 0x202c48;
const GOLD: u32 = 0xffdb82;
const GREEN: u32 = 0x87ebc0;
const RED: u32 = 0xff9984;
#[path = "mobile.rs"]
mod mobile;
#[path = "office.rs"]
mod office;
pub fn compact(g: &Game) -> bool {
    g.narrow
}
pub fn map_area(x: i32, y: i32, narrow: bool) -> bool {
    if narrow {
        (66..770).contains(&y) && !(x >= 298 && y < 160) && !(x >= 332 && (344..500).contains(&y))
    } else {
        (76..681).contains(&y) && !(x >= 1112 && y < 246) && !(x >= 1220 && y >= 563)
    }
}
fn minimap_bounds(narrow: bool) -> (i32, i32, i32) {
    if narrow {
        (304, 72, 78)
    } else {
        (1124, 86, 144)
    }
}

pub fn minimap_pick(x: i32, y: i32, n: usize, narrow: bool) -> Option<usize> {
    let (l, t, s) = minimap_bounds(narrow);
    ((l..l + s).contains(&x) && (t..t + s).contains(&y))
        .then(|| ((x - l) as usize * n / s as usize) + ((y - t) as usize * n / s as usize) * n)
}
pub struct Button {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub action: Action,
    label: String,
    active: bool,
}
impl Button {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}
fn on(f: bool) -> &'static str {
    if f { "開啟" } else { "關閉" }
}
fn shorten(s: &str, limit: usize) -> String {
    if s.chars().count() > limit {
        format!(
            "{}…",
            s.chars().take(limit.saturating_sub(1)).collect::<String>()
        )
    } else {
        s.into()
    }
}
fn text_width(s: &str, size: i32) -> i32 {
    s.chars()
        .map(|c| {
            if c.is_ascii() {
                (size * 6 + 5) / 10
            } else {
                size
            }
        })
        .sum()
}
fn center(p: &mut Canvas, f: &mut Type, x: i32, y: i32, sz: i32, color: u32, s: &str) {
    f.draw(p, x - text_width(s, sz) / 2, y, sz as u16, color, s);
}
fn panel(p: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    p.panel(x, y + 4, w, h, 0x0b1124);
    p.panel(x, y, w, h, LINE);
    p.panel(x + 1, y + 1, w - 2, h - 2, NAVY);
}
pub fn tool_info(g: &Game, k: Option<Kind>) -> String {
    let label = name(k);
    if let Some(Project(i)) = k {
        let e = catalog::get(i);
        if !g.state.town.sandbox && g.stats.rank < e.rank {
            return format!("{label} · Lv.{} 解鎖", e.rank);
        }
        if !g.state.town.sandbox && g.state.town.cash < e.cost {
            return format!("{label} · ${} 資金不足", e.cost);
        }
        return format!("{label} · {}×{} · {}", e.size, e.size, price(g, k));
    }
    format!("{label}  {}", price(g, k))
}
fn price(g: &Game, k: Option<Kind>) -> String {
    match k {
        None => String::new(),
        Some(k) => {
            let n = g.state.town.cost_at(g.hover.unwrap_or(0), k);
            if n == 0 {
                "免費".into()
            } else {
                format!("${n}")
            }
        }
    }
}
pub fn widgets(g: &Game) -> Vec<Button> {
    let mut b = vec![];
    let small = compact(g);
    macro_rules! btn {
        ($x:expr,$y:expr,$w:expr,$h:expr,$s:expr,$a:expr,$hot:expr) => {
            b.push(Button {
                x: $x,
                y: $y,
                w: $w,
                h: $h,
                label: ($s).to_string(),
                action: $a,
                active: $hot,
            })
        };
    }
    let t = &g.state.town;
    let common = [
        ("統計", Open(Page::Stats)),
        ("說明", Open(Page::Help)),
        ("撤銷", Undo),
        ("重做", Redo),
        ("歷史", Open(Page::History)),
        ("音效", Sound),
        ("存讀", Open(Page::Slots)),
        ("主選單", Open(Page::Home)),
        ("市長", Open(Page::Mayor)),
        ("新城", Open(Page::New)),
        ("圖層", Open(Page::Layers)),
        ("交通", Ledger(2)),
        ("市民", Ledger(0)),
        ("事件", Ledger(1)),
        ("設施", Ledger(3)),
        ("財政", Open(Page::Budget)),
        ("成就", Open(Page::Achievements)),
        ("旋轉", Rotate),
        ("設定", Open(Page::Settings)),
        ("目標", Open(Page::Goals)),
        ("市政", Open(Page::Council)),
        ("物流", Open(Page::Logistics)),
        ("觀測", Open(Page::Observation)),
        ("產業", Open(Page::Economy)),
    ];
    if !matches!(
        g.page,
        Page::Home
            | Page::City
            | Page::Ledger
            | Page::Council
            | Page::Logistics
            | Page::Economy
            | Page::Observation
    ) {
        if small {
            btn!(14, 16, 70, 40, "返回", Back, false);
        } else {
            btn!(1012, 104, 80, 40, "返回", Back, false);
        }
    }
    match g.page {
        Page::Home => {
            let (x, y, w) = if small {
                (29, 300, 332)
            } else {
                (435, 310, 410)
            };
            if g.active || g.slot_ready[g.prefs.slot as usize] {
                btn!(x, y, w, 55, "繼續上次的小鎮", Continue, true);
            }
            btn!(x, y + 65, w, 55, "開拓新城市", Open(Page::New), true);
            let half = w / 2 - 5;
            for (i, (s, a)) in [
                ("戰役", Open(Page::Campaign)),
                ("編輯器", Start(Mode::Editor)),
                ("挑戰", Open(Page::Challenge)),
                ("設定", Open(Page::Settings)),
                ("讀取存檔", Open(Page::Slots)),
                ("河畔示範鎮", Demo),
            ]
            .into_iter()
            .enumerate()
            {
                btn!(
                    x + i as i32 % 2 * (half + 10),
                    y + 132 + i as i32 / 2 * 56,
                    half,
                    46,
                    s,
                    a,
                    false
                );
            }
        }
        Page::New => {
            let (x, w) = if small { (20, 350) } else { (222, 836) };
            for (i, d) in DIFF.iter().enumerate() {
                btn!(
                    x + i as i32 * (w / 4),
                    204,
                    w / 4 - 5,
                    46,
                    d,
                    Difficulty(i as u8),
                    g.difficulty == i as u8
                );
            }
            for (i, n) in SIZES.iter().enumerate() {
                btn!(
                    x + i as i32 % 4 * (w / 4),
                    314 + i as i32 / 4 * 55,
                    w / 4 - 5,
                    48,
                    format!("{n}²"),
                    Size(i),
                    g.size == i
                );
            }
            btn!(x, 487, 55, 44, "-", Seed(-1), false);
            btn!(x + 64, 487, 55, 44, "+", Seed(1), false);
            btn!(
                x + 128,
                487,
                w - 134,
                44,
                format!("更換種子   {}", g.seed),
                Random,
                false
            );
            btn!(
                x,
                548,
                w - 6,
                42,
                format!("災害   {}", on(g.disasters)),
                Disasters,
                g.disasters
            );
            btn!(x, 620, w - 6, 58, "建立城市", Start(Mode::Free), true);
        }
        Page::Challenge => {
            for (i, label) in TRIALS.iter().enumerate() {
                btn!(
                    246,
                    218 + i as i32 * 106,
                    786,
                    80,
                    format!("{}    ·    達成獎金 ${}", label, [1500, 2000, 2500][i]),
                    Start(Mode::Challenge(i)),
                    false
                );
            }
        }
        Page::Campaign => {
            for i in 0..8 {
                btn!(
                    213 + (i % 2) as i32 * 435,
                    195 + (i / 2) as i32 * 114,
                    420,
                    99,
                    format!(
                        "{:02}   {}   {}\n{}",
                        i + 1,
                        NAMES[i],
                        if g.prefs.wins[i] {
                            "已通關"
                        } else if i > 0 && !g.prefs.wins[i - 1] {
                            "尚未解鎖"
                        } else {
                            ""
                        },
                        MISSIONS[i]
                    ),
                    Start(Mode::Campaign(i)),
                    g.prefs.wins[i]
                );
            }
        }
        Page::Settings => {
            let d = &g.draft;
            for (i, (title, val, a)) in [
                (
                    "音訊",
                    ["靜音", "音效", "音效與音樂"][d.sound as usize],
                    Sound,
                ),
                (
                    "動畫更新",
                    ["省電", "標準", "流暢"][d.quality as usize],
                    Quality,
                ),
                ("每 25 秒自動存檔", on(d.autosave), Autosave),
                ("地圖警示", on(d.alerts), Alerts),
                ("建設提示", on(d.hints), Hints),
                ("日夜循環", on(d.night), Night),
                ("隨機災害", on(d.disasters), Disasters),
            ]
            .into_iter()
            .enumerate()
            {
                btn!(
                    241,
                    169 + i as i32 * 63,
                    796,
                    53,
                    format!("{title}       {val}"),
                    a,
                    false
                );
            }
            btn!(241, 625, 382, 51, "取消", Back, false);
            btn!(642, 625, 395, 51, "套用", ApplySettings, true);
        }
        Page::City => {
            let speed = if g.speed == 0 {
                "暫停".to_string()
            } else {
                format!("{}x", SPEEDS[g.speed])
            };
            if small {
                btn!(312, 3, 74, 27, speed, Speed, true);
                btn!(312, 32, 74, 27, "更多", Open(Page::More), false);
                btn!(
                    300,
                    152,
                    84,
                    32,
                    LAYERS[g.layer as usize],
                    Open(Page::Layers),
                    false
                );
                btn!(341, 395, 44, 43, "+", Zoom(1), false);
                btn!(341, 441, 44, 43, "-", Zoom(-1), false);
                for (i, (label, act)) in [
                    ("檢視", Select(None)),
                    ("拆除", Select(Some(Clear))),
                    ("撤銷", Undo),
                    ("旋轉", Rotate),
                    ("建造", Open(Page::Catalog)),
                ]
                .into_iter()
                .enumerate()
                {
                    btn!(6 + i as i32 * 76, 779, 72, 56, label, act, i == 4);
                }
            } else {
                btn!(683, 6, 66, 30, speed, Speed, true);
                for (i, (s, a)) in common.iter().enumerate() {
                    let x = if i < 12 {
                        754 + i as i32 * 43
                    } else {
                        8 + (i - 12) as i32 * 44
                    };
                    let y = if i < 12 { 6 } else { 40 };
                    let label = if *a == Sound {
                        ["靜音", "音效", "音樂"][g.prefs.sound as usize]
                    } else {
                        s
                    };
                    btn!(
                        x,
                        y,
                        39,
                        30,
                        label,
                        *a,
                        (*a == Open(Page::Mayor) && g.mayor)
                            || (*a == Open(Page::Goals) && g.state.goal.mode != Mode::Free)
                    );
                }
                btn!(1226, 572, 42, 44, "+", Zoom(1), false);
                btn!(1226, 624, 42, 44, "-", Zoom(-1), false);
                for (i, (_, s)) in CATS.iter().enumerate() {
                    btn!(15 + i as i32 * 84, 686, 79, 33, s, Category(i), g.cat == i);
                }
                btn!(777, 686, 123, 33, "建造目錄", Open(Page::Catalog), false);
                btn!(906, 686, 109, 33, "最近使用", Filter(1), g.tab == 1);
                btn!(1021, 686, 98, 33, "收藏", Filter(2), g.tab == 2);
                btn!(1128, 686, 64, 33, "上頁", List(-1), false);
                btn!(1199, 686, 65, 33, "下頁", List(1), false);
                let tools = g.catalog();
                let cnt = tools.len().saturating_sub(g.page_no * 11).min(11) as i32;
                for (i, k) in tools.into_iter().skip(g.page_no * 11).take(11).enumerate() {
                    btn!(
                        640 - cnt * 57 + 3 + 114 * i as i32,
                        727,
                        108,
                        63,
                        format!("{}\n{}", shorten(name(k), 6), price(g, k)),
                        Select(k),
                        k == g.tool
                    );
                }
            }
        }
        Page::More => {
            for (i, (s, a)) in common.iter().enumerate() {
                let cols = if small { 3 } else { 5 };
                btn!(
                    if small { 12 } else { 204 } + i as i32 % cols * if small { 124 } else { 175 },
                    if small { 98 } else { 188 } + i as i32 / cols * if small { 84 } else { 100 },
                    if small { 116 } else { 164 },
                    70,
                    s,
                    *a,
                    false
                );
            }
        }
        Page::Catalog => {
            let (x, start, cell, cols, rows) = if small {
                (10, 297, 185, 2, 4)
            } else {
                (195, 301, 224, 4, 4)
            };
            for (i, s) in crate::game::SECTIONS.iter().enumerate() {
                let n = if small { 6 } else { 12 };
                let w = if small { 62 } else { 74 };
                btn!(
                    x + i as i32 % n * w,
                    if small { 77 + i as i32 / n * 43 } else { 163 },
                    w - 4,
                    38,
                    s,
                    Category(i),
                    g.tab == 0 && g.cat == i
                );
            }
            let w = if small { 93 } else { 222 };
            for (i, s) in ["分類", "最近", "收藏", "全部"].iter().enumerate() {
                btn!(
                    x + i as i32 * w,
                    if small { 166 } else { 207 },
                    w - 5,
                    36,
                    s,
                    Filter(i as u8),
                    g.tab == i as u8
                );
            }
            btn!(
                x + if small { 258 } else { 765 },
                if small { 216 } else { 253 },
                110,
                34,
                "清除搜尋",
                ClearSearch,
                false
            );
            let items = g.catalog();

            let count = (cols * rows) as usize;
            for (j, k) in items
                .into_iter()
                .skip(count * g.page_no)
                .take(count)
                .enumerate()
            {
                let (l, y) = (
                    x + j as i32 % cols * cell,
                    start + j as i32 / cols * if small { 97 } else { 81 },
                );
                let h = if small { 89 } else { 74 };
                let desc = match k {
                    Some(Project(i)) => {
                        let e = catalog::get(i);
                        if !g.state.town.sandbox && g.stats.rank < e.rank {
                            format!("{}  Lv.{} 解鎖", price(g, k), e.rank)
                        } else if !g.state.town.sandbox && g.state.town.cash < e.cost {
                            format!("{}  資金不足", price(g, k))
                        } else {
                            format!("{}  {}×{}  Lv.{}", price(g, k), e.size, e.size, e.rank)
                        }
                    }
                    _ => price(g, k),
                };
                btn!(
                    l,
                    y,
                    cell - 44,
                    h,
                    format!("{}\n{}", shorten(name(k), if small { 7 } else { 10 }), desc),
                    Select(k),
                    g.tool == k
                );
                if let Some(k) = k {
                    let fav = g.state.favorites.contains(&k);
                    btn!(
                        l + cell - 42,
                        y,
                        36,
                        h,
                        if fav { "★" } else { "☆" },
                        Favorite(k),
                        fav
                    );
                }
            }
            let y = if small { 705 } else { 630 };
            btn!(x, y, 115, 47, "上一頁", List(-1), false);
            btn!(
                x + if small { 247 } else { 770 },
                y,
                115,
                47,
                "下一頁",
                List(1),
                false
            );
        }
        Page::Slots => {
            btn!(
                224,
                176,
                820,
                45,
                if g.backup_mode {
                    "沙盒存檔 · 切到一般"
                } else {
                    "一般存檔 · 切到沙盒"
                },
                Namespace,
                false
            );
            for i in 0..3 {
                let y = 239 + i as i32 * 80;
                if g.active && g.backup_mode == t.sandbox {
                    btn!(537, y, 139, 57, "儲存至此槽", Save(i), false);
                }
                if g.slot_ready[i as usize] {
                    btn!(685, y, 139, 57, "載入", Load(i), true);
                    btn!(836, y, 208, 57, "讀取備份", Restore(i), false);
                }
            }
            if g.active {
                btn!(224, 536, 401, 46, "匯出分享碼  export.txt", Share, false);
            }
            btn!(649, 536, 395, 46, "匯入分享碼  import.txt", Receive, false);
            btn!(224, 480, 401, 46, "匯入 Lab 城市配置", LabSave, false);
            if g.legacy {
                btn!(649, 480, 395, 46, "讀取 Rust 0.1 舊檔", Legacy, false);
            }
        }
        Page::Budget => {
            btn!(254, 367, 186, 50, "稅率 −5%", Tax(-5), false);
            btn!(453, 367, 185, 50, "稅率 +5%", Tax(5), false);
            btn!(651, 367, 184, 50, "借貸", Loan, false);
            btn!(848, 367, 183, 50, "清償", Repay, false);
            if office::open(g) {
                b.extend(office::budget_buttons());
            }
        }
        Page::Mayor if office::open(g) => b.extend(office::buttons(g)),
        Page::Mayor => {
            btn!(
                223,
                366,
                400,
                56,
                if g.mayor {
                    "暫停自治"
                } else {
                    "啟動自治"
                },
                ToggleMayor,
                g.mayor
            );
            btn!(639, 366, 399, 56, "試行一次建設", Step, false);
            for (i, (s, a)) in [
                ("週期 −1", Pace(-1)),
                ("週期 +1", Pace(1)),
                ("預備金 −250", Reserve(-250)),
                ("預備金 +250", Reserve(250)),
            ]
            .into_iter()
            .enumerate()
            {
                btn!(223 + i as i32 * 206, 458, 196, 54, s, a, false);
            }
        }
        Page::History | Page::Achievements => {
            btn!(210, 634, 135, 42, "上一頁", List(-1), false);
            btn!(931, 634, 135, 42, "下一頁", List(1), false);
        }
        Page::Inspect => {
            if let Some(i) = g.selected {
                if g.state.town.damaged(g.state.town.anchor(i)) {
                    let highest = g.state.town.repair_priority(g.state.town.anchor(i)) == Some(0);
                    for (n, label) in [
                        "修復建物",
                        "進口零件",
                        "臨時搶修",
                        if highest {
                            "最高優先 P0"
                        } else {
                            "提至 P0"
                        },
                    ]
                    .iter()
                    .enumerate()
                    {
                        btn!(
                            224 + n as i32 * 206,
                            463,
                            194,
                            52,
                            label,
                            RestoreSite(n as u8),
                            n == 3 && highest
                        );
                    }
                }
                btn!(224, 537, 254, 52, "居民履歷", Ledger(0), false);
                btn!(500, 537, 254, 52, "地圖定位", Follow(i), false);
                btn!(776, 537, 254, 52, "交通營運", Ledger(2), false);
            }
        }
        Page::Council | Page::Logistics | Page::Economy | Page::Observation => {}
        Page::Disaster => {
            for (i, s) in crate::sim::DISASTERS.iter().enumerate() {
                btn!(
                    225 + i as i32 % 2 * 411,
                    185 + i as i32 / 2 * 94,
                    390,
                    75,
                    s,
                    Disaster(i),
                    false
                );
            }
        }
        Page::Layers => {
            for (i, label) in LAYERS.iter().enumerate() {
                btn!(
                    220 + (i % 4) as i32 * 214,
                    190 + i as i32 / 4 * 95,
                    199,
                    80,
                    label,
                    Layer(i as u8),
                    g.layer == i as u8
                );
            }
        }
        Page::Goals => {
            if g.state.goal.mode == Mode::Editor {
                btn!(
                    222,
                    278,
                    830,
                    46,
                    if g.state.goal.rule == 4 {
                        format!("切換目標  第 {} 天無貸款", g.state.goal.days)
                    } else {
                        format!(
                            "切換目標    {}    {}",
                            goals::RULES[g.state.goal.rule as usize],
                            g.state.goal.target
                        )
                    },
                    Rule,
                    true
                );
                for (i, (s, a)) in [
                    ("目標 −", Target(-1)),
                    ("目標 +", Target(1)),
                    ("期限 −10", Days(-10)),
                    ("期限 +10", Days(10)),
                    ("資金 −500", Funds(-500)),
                    ("資金 +500", Funds(500)),
                    ("獎金 −500", Prize(-500)),
                    ("獎金 +500", Prize(500)),
                ]
                .into_iter()
                .enumerate()
                {
                    if g.state.goal.rule == 4 && matches!(a, Target(_)) {
                        continue;
                    }
                    btn!(
                        222 + i as i32 % 4 * 211,
                        337 + i as i32 / 4 * 60,
                        202,
                        50,
                        s,
                        a,
                        false
                    );
                }
                btn!(222, 505, 258, 54, "匯出場景", Export, false);
                btn!(495, 505, 258, 54, "匯入場景", Import, false);
                btn!(768, 505, 258, 54, "開始試玩", PlayGoal, true);
            }
            if g.state.goal.mode != Mode::Editor {
                btn!(
                    222,
                    420,
                    832,
                    55,
                    if g.lab_copy() {
                        "離開臨時沙盒 · 返回原城市"
                    } else {
                        "以目前城市建立臨時沙盒"
                    },
                    LabCopy,
                    false
                );
            }
            if t.sandbox {
                btn!(
                    222,
                    614,
                    832,
                    55,
                    "手動觸發災害",
                    Open(Page::Disaster),
                    false
                );
            }
        }
        Page::Stats => {
            btn!(
                222,
                631,
                300,
                49,
                "物流研究室",
                Open(Page::Logistics),
                false
            );
            btn!(
                562,
                631,
                300,
                49,
                "城市觀測台",
                Open(Page::Observation),
                false
            );
        }
        Page::Help | Page::Ledger => {}
    }
    if small && mobile::uses(g.page) {
        mobile::place(g, &mut b);
    }
    b
}

fn draw_buttons(p: &mut Canvas, f: &mut Type, g: &Game) {
    let mut tip = None;
    for b in widgets(g) {
        if g.page == Page::City
            && (g.narrow || matches!(b.action, Speed | Zoom(_)))
            && mobile::city_button(p, f, g, &b)
        {
            continue;
        }
        let hot = g.pointer.is_some_and(|(x, y)| b.contains(x, y));
        let edge = if b.active {
            GOLD
        } else if hot {
            0x8ed2dd
        } else {
            LINE
        };
        let bg = if hot {
            0x384d71
        } else if b.active {
            0x38426b
        } else {
            TILE
        };
        if g.page == Page::City {
            let x = b.x + b.w / 2;
            let y = b.y + b.h / 2;
            let is_tool = matches!(b.action, Select(_));
            let is_command = b.y < 75;
            let inset = if is_tool {
                3
            } else if is_command {
                1
            } else {
                2
            };
            let border = if b.active && is_tool { 2 } else { 1 };
            let bg = if hot || b.active {
                bg
            } else if is_command {
                0x232c48
            } else {
                0x161f36
            };
            for (r, ink) in [(inset, edge), (inset + border, bg)] {
                p.panel(b.x + r, b.y + r, b.w - 2 * r, b.h - 2 * r, ink);
            }
            if is_command {
                crate::icons::small(p, x, y, b.action);
                if b.action == Sound && g.prefs.sound == 0 {
                    p.line(x - 7, y + 6, x + 6, y - 7, RED);
                    p.line(x - 6, y + 6, x + 7, y - 7, RED);
                }
                if b.action == Ledger(1) && !g.state.town.incidents.is_empty() {
                    p.ellipse(b.x + b.w - 5, b.y + 5, 8, 8, 0xd94e4e);
                    center(
                        p,
                        f,
                        b.x + b.w - 5,
                        b.y - 1,
                        10,
                        PAPER,
                        &g.state.town.incidents.len().min(99).to_string(),
                    );
                }
                if hot {
                    tip = Some((b.x, b.label));
                }
            } else if is_tool {
                crate::icons::icon(p, x, y - 13, b.action);
                let mut lines = b.label.lines();
                let title = lines.next().unwrap_or_default();
                let price = lines.next().unwrap_or_default();
                center(
                    p,
                    f,
                    x,
                    y + if price.is_empty() { 2 } else { -1 },
                    12,
                    if b.active { GOLD } else { PAPER },
                    title,
                );
                center(p, f, x, y + 13, 10, SOFT, price);
            } else {
                let offset = if matches!(b.action, Category(_)) {
                    0
                } else {
                    17
                };
                let font = 12;
                if offset > 0 {
                    crate::icons::small(
                        p,
                        x - (text_width(&b.label, font) + offset) / 2 + 6,
                        y,
                        b.action,
                    );
                }
                center(
                    p,
                    f,
                    x + offset / 2,
                    y - 7,
                    font,
                    if b.active { GOLD } else { PAPER },
                    &b.label,
                );
            }
            continue;
        }
        p.panel(b.x, b.y, b.w, b.h, edge);
        let r = if b.active { 2 } else { 1 };
        p.panel(b.x + r, b.y + r, b.w - 2 * r, b.h - 2 * r, bg);
        let with_icon = g.page == Page::More;
        if with_icon {
            crate::icons::icon(p, b.x + 15, b.y + b.h / 2, b.action);
        }
        let indent = if with_icon { 24 } else { 0 };
        let lines = b.label.lines().count() as i32;
        for (i, text) in b.label.lines().enumerate() {
            let mut sz = if b.h >= 80 {
                20
            } else if b.h >= 46 {
                18
            } else {
                15
            };
            if i == 1 {
                sz -= 2;
            }
            while sz > 10 && text_width(text, sz) > b.w - 10 - indent {
                sz -= 1;
            }
            let y = b.y
                + (b.h - sz) / 2
                + if lines == 2 {
                    if i == 0 { -11 } else { 12 }
                } else {
                    0
                }
                - 1;
            center(
                p,
                f,
                b.x + (b.w + indent) / 2,
                y,
                sz,
                if i == 1 {
                    SOFT
                } else if b.active {
                    GOLD
                } else {
                    PAPER
                },
                text,
            );
        }
    }
    if let Some((x, label)) = tip {
        let x = x.clamp(8, 1180);
        panel(p, x, 78, 92, 34);
        center(p, f, x + 46, 85, 15, GOLD, &label);
    }
}
fn minimap(p: &mut Canvas, g: &Game) {
    let (x, y, w) = minimap_bounds(g.narrow);
    p.panel(x - 3, y - 3, w + 6, w + 6, 0x111b26);
    p.panel(x - 2, y - 2, w + 4, w + 4, 0x24362e);
    let t = &g.state.town;
    for b in 0..w {
        for a in 0..w {
            let i = (a as usize * t.n / w as usize) + (b as usize * t.n / w as usize) * t.n;
            let color = match t.cells[i].kind {
                Water => 0x3778b8,
                Tree => 0x346933,
                Grass if t.cells[i].level == 1 => 0xd5c38e,
                Grass => 0x72b05b,
                Hill => 0x719541,
                Home => 0x8de790,
                Shop | Office => 0x91e3ff,
                Factory => 0xf4b755,
                v if v.is_road() => 0xfff7d3,
                _ => 0xcc7d61,
            };
            p.pixel(x + a, y + b, color);
        }
    }
    // View::pick takes coordinates in the desktop projection. The phone
    // crops a narrower rectangle about exactly the same centre as Game::point.
    // Clip each side independently so a pan near the coast doesn't hide
    // the whole outline when a single corner leaves the town.
    let l = 640 - p.w / 2;
    let top = 400 - p.h / 2;
    let right = l + p.w - 1;
    let bottom = top + p.h - 1;
    for (a, b, dx, dy) in [
        (l, top, right - l, 0),
        (right, top, 0, bottom - top),
        (l, bottom, right - l, 0),
        (l, top, 0, bottom - top),
    ] {
        let sample = |k: i32| {
            g.view.pick(a + dx * k / 128, b + dy * k / 128).map(|i| {
                let coord = |v: usize| (((2 * v + 1) * w as usize) / (2 * t.n)) as i32;
                (x + coord(i % t.n), y + coord(i / t.n))
            })
        };
        if let Some((x1, y1)) = (0..=128).find_map(sample)
            && let Some((x2, y2)) = (0..=128).rev().find_map(sample)
        {
            p.line(x1, y1, x2, y2, 0xe5f3dc);
        }
    }
    if let Some(i) = g.state.pin {
        let (l, r) = (
            x + ((i % t.n) * w as usize / t.n) as i32,
            y + ((i / t.n) * w as usize / t.n) as i32,
        );
        p.line(l, r, l, r - 8, PAPER);
        p.rect(l + 1, r - 8, 6, 4, RED);
    }
    if let Some(i) = g.view.pick(640, 400) {
        p.ellipse(
            x + ((i % t.n) * w as usize / t.n) as i32,
            y + ((i / t.n) * w as usize / t.n) as i32,
            2,
            2,
            GOLD,
        );
    }
}
fn city(p: &mut Canvas, f: &mut Type, g: &Game) {
    let t = &g.state.town;
    let s = &g.stats;
    let small = g.narrow;
    let day = t.day.saturating_sub(1);
    let calendar = format!("第{}年 第{}天", day / 360 + 1, day % 360 + 1);
    let cash = if t.sandbox {
        "沙盒".into()
    } else {
        mobile::amount(t.cash)
    };
    p.rect(0, 0, p.w, if small { 66 } else { 75 }, NAVY);
    if small {
        mobile::status(p, f, g, &cash, &calendar);
        panel(p, 3, 773, 384, 65);
    } else {
        let stars = goals::stars(s);
        let mut x = 8;
        for (id, label, c, minimum) in [
            (0, cash, if t.cash < 0 { RED } else { GOLD }, 74),
            (1, mobile::amount(s.pop), PAPER, 48),
            (4, mobile::amount(s.jobs), PAPER, 48),
            (2, format!("{}%", s.happy), PAPER, 67),
            (
                3,
                if stars == 0 {
                    "–".to_owned()
                } else {
                    stars.to_string()
                },
                PAPER,
                47,
            ),
        ] {
            let size = if label.len() > 6 { 12 } else { 14 };
            let tw = text_width(&label, size);
            let w = i32::max(minimum, tw + 31);
            p.panel(x, 6, w, 26, 0x313e60);
            p.panel(x + 1, 7, w - 2, 24, 0x181f36);
            let left = x + (w - tw - 18) / 2;
            if id == 4 {
                let h = left + 5;
                p.rect(h - 3, 14, 6, 4, 0xb28c82);
                p.rect(h - 2, 15, 4, 2, NAVY);
                p.rect(h - 6, 17, 12, 9, 0x955858);
                p.rect(h - 6, 17, 12, 4, 0xb97565);
                p.rect(h - 1, 20, 2, 3, GOLD);
            } else {
                mobile::counter_icon(p, left + 5, 19, id, s.happy);
            }
            f.draw(p, left + 18, 18 - size / 2, size as u16, c, &label);
            x += w + 6;
        }
        let width = (text_width(&calendar, 12) + 52).max(131);
        p.panel(x, 6, width, 26, 0x313e60);
        p.panel(x + 1, 7, width - 2, 24, 0x181f36);
        mobile::season_icon(
            p,
            x + 16,
            19,
            goals::season(t.day),
            t.weather,
            g.state.hour as i32,
        );
        f.draw(p, x + 44, 12, 12, PAPER, &calendar);
        x += width + 6;
        p.panel(x, 5, 34, 28, 0x313e60);
        p.panel(x + 1, 6, 32, 26, 0x171f37);
        for (i, c) in [0x58c470, 0x559be6, 0xe9b74e].into_iter().enumerate() {
            let l = x + 7 + i as i32 * 7;
            let fill = (s.demand[i].clamp(0, 100) * 24 + 50) / 100;
            p.rect(l, 7, 5, 24, 0x0b1120);
            p.rect(l, 31 - fill, 5, fill, c);
        }
        let status = format!(
            "{:02}:{:02}    電 {:+}    水 {:+}    日收支 {:+}",
            g.state.hour as i32,
            ((g.state.hour.fract() * 60.) as i32).min(59),
            s.power,
            s.water,
            s.income + g.state.life.revenue()
        );
        f.draw(
            p,
            563,
            47,
            12,
            if s.power < 0 || s.water < 0 {
                RED
            } else {
                SOFT
            },
            &status,
        );

        let n = g.catalog().len().saturating_sub(g.page_no * 11).min(11) as i32;
        if n > 0 {
            panel(p, 640 - n * 57 - 4, 722, n * 114 + 8, 68);
        }
        if let Some(i) = g.hover {
            let cell = t.cells[i];
            let coords = format!(
                "({}, {})  {}   Lv.{}   {}",
                i % t.n,
                i / t.n,
                name(Some(cell.kind)),
                cell.level,
                if s.served[i] {
                    "已連通"
                } else {
                    "未連通"
                }
            );
            panel(p, 12, 633, 367, 35);
            f.draw(p, 25, 641, 15, PAPER, &coords);
        }
        let v = format!(
            "{}   {:.2}×   {}    Lv.{}",
            ["南", "西", "北", "東"][g.view.turn as usize],
            g.view.zoom,
            LAYERS[g.layer as usize],
            s.rank
        );
        f.draw(p, 1024, 47, 12, SOFT, &v);
    }
    minimap(p, g);
    if !g.preview.is_empty() {
        for &i in &g.preview {
            let (mut x, mut y) = g.view.point(i);
            if small {
                x -= 445;
                y += 22;
            }
            let r = (32. * g.view.zoom) as i32;
            let c = if g.preview_cost <= t.cash || t.sandbox {
                GREEN
            } else {
                RED
            };
            for d in [-1, 1] {
                p.line(x - r, y, x, y + d * r / 2, c);
                p.line(x, y + d * r / 2, x + r, y, c);
            }
        }
        panel(p, p.w / 2 - 119, p.h - 185, 238, 40);
        center(
            p,
            f,
            p.w / 2,
            p.h - 176,
            17,
            GOLD,
            &format!("{} 格   預估 ${}", g.preview.len(), g.preview_cost),
        );
    }
    if t.day == 1
        && g.seconds >= g.expires
        && g.preview.is_empty()
        && g.tool.is_none()
        && !g.state.name.is_empty()
    {
        let greeting = format!("歡迎來到「{}」！", shorten(&g.state.name, 12));
        let size = if small { 11 } else { 13 };
        let width = text_width(&greeting, size) + 44;
        let top = if small { 700 } else { 656 };
        let left = (p.w - width) / 2;
        p.panel(left, top, width, 28, 0x876a3b);
        p.panel(left + 1, top + 1, width - 2, 26, 0x141e32);
        crate::icons::small(p, left + 17, top + 14, Category(4));
        center(
            p,
            f,
            p.w / 2 + 9,
            top + 13 - size / 2,
            size,
            GOLD,
            &greeting,
        );
    }
    if g.prefs.hints && g.seconds >= g.expires && g.preview.is_empty() {
        let hint = match g.tool {
            None if g.state.goal.mode != Mode::Free => g.state.goal.title(),
            None => guide(g),
            Some(Road) => "拖曳規劃道路，放開後施工".into(),
            Some(Home | Shop | Factory | Office) => "拖曳框選用地，確保附近有水電和道路".into(),
            Some(Clear) => "高樓需三秒內再點一次，框選會略過".into(),
            Some(Project(i)) => {
                let e = catalog::get(i);
                format!(
                    "{}  {}×{}   Lv.{}   維護 ${}/日",
                    e.name, e.size, e.size, e.rank, e.upkeep
                )
            }
            _ => format!("{}    {}", name(g.tool), price(g, g.tool)),
        };
        let width = if small {
            285
        } else {
            (text_width(&hint, 14) + 64).clamp(288, 510)
        };
        let top = if small { 69 } else { 80 };
        let x = if small { 7 } else { (p.w - width) / 2 };
        p.panel(x, top, width, 32, LINE);
        p.panel(x + 1, top + 1, width - 2, 30, 0x171f37);
        crate::icons::small(p, x + 16, top + 16, Select(None));
        center(
            p,
            f,
            x + width / 2 + 8,
            top + 8,
            if small { 13 } else { 14 },
            GOLD,
            &shorten(&hint, if small { 18 } else { 30 }),
        );
    }
}
fn guide(g: &Game) -> String {
    let t = &g.state.town;
    let mut roads = 0;
    let mut zones = 0;
    let mut plant = false;
    for i in t.occupied() {
        let k = t.cells[i].kind;
        roads += usize::from(k.is_road());
        zones += usize::from(matches!(k, Home | Shop | Factory | Office));
        plant |= matches!(k, Power)
            || matches!(k,Project(j) if catalog::get(j).class==catalog::Class::Power);
    }
    if roads < 3 {
        "先選「支路」，在草地上拖出幾條路"
    } else if zones < 4 {
        "沿路劃設住宅、商業和工業區"
    } else if !plant {
        "在道路旁蓋電廠，避開住宅"
    } else if g.stats.pop == 0 {
        "確認水塔與配水管已接通，再等居民入住"
    } else if g.stats.pop < 150 {
        "補足就業與公共服務，讓人口達到 150"
    } else if g.stats.pop < 400 {
        "觀察住商工需求，朝 400 人邁進"
    } else {
        "開啟市政，選擇科技與城市發展方向"
    }
    .into()
}
fn rows(p: &mut Canvas, f: &mut Type, y: i32, lines: &[String]) {
    for (i, v) in lines.iter().take(11).enumerate() {
        let row = y + i as i32 * 42;
        if row > 655 {
            break;
        }
        f.draw(
            p,
            228,
            row,
            18,
            if i == 0 { GOLD } else { PAPER },
            &shorten(v, 44),
        );
    }
}
fn overlay(p: &mut Canvas, f: &mut Type, g: &Game) {
    let t = &g.state.town;
    let s = &g.stats;
    let small = compact(g);
    if g.page == Page::Home {
        for (i, c) in p.rgb.iter_mut().enumerate() {
            let row = i / p.w as usize;
            let fade = if small { 100 } else { 63 };
            *c = mix(*c, 0x0e142d, (fade + row * 82 / p.h as usize) as u32);
        }
        let x = p.w / 2;
        let w = if small { 360 } else { 486 };
        panel(p, x - w / 2, 113, w, 556);
        for i in 0..24i32 {
            let dx = (i * 71 % 300) - 150;
            let y = 140 + ((i * 13) % 53);
            p.pixel(x + dx, y, GOLD);
            if i % 5 == 0 {
                p.line(x + dx - 2, y, x + dx + 2, y, GOLD);
                p.line(x + dx, y - 2, x + dx, y + 2, GOLD);
            }
        }
        for (j, (k, l)) in [
            (Tree, 0),
            (Home, 2),
            (Shop, 1),
            (Office, 3),
            (Park, 0),
            (Tower, 0),
            (Tree, 0),
        ]
        .into_iter()
        .enumerate()
        {
            let pos = x + (j as i32 - 3) * 30;
            crate::art::building(
                p,
                pos,
                183,
                k,
                l,
                14 + j as u32,
                (g.seconds * 10.) as u32,
                true,
            );
        }
        center(p, f, x, 207, 44, GOLD, "微光小鎮");
        center(p, f, x, 265, 15, SOFT, "GLIMMER TOWN  /  RUST");
        if !g.active && !g.slot_ready[g.prefs.slot as usize] {
            center(p, f, x, 326, 17, SOFT, "選擇一張地圖，開始你的小鎮");
        }
        center(
            p,
            f,
            x,
            633,
            14,
            SOFT,
            "LAB    /    v0.2    ·    目標版本 T793",
        );
        return;
    }
    if small {
        p.rect(0, 0, p.w, p.h, NAVY);
    } else {
        for c in &mut p.rgb {
            *c = mix(*c, 0x080e20, 125);
        }
        panel(p, 168, 81, 944, 630);
    }
    let title = match g.page {
        Page::New => "開拓新城市",
        Page::Campaign => "戰役",
        Page::Challenge => "挑戰",
        Page::Settings => "設定",
        Page::Catalog => "建造目錄",
        Page::Budget => "市政財政",
        Page::Mayor => "市長辦公室",
        Page::Achievements => "成就簿",
        Page::History => "最近施工",
        Page::Slots => "城市存檔",
        Page::Help => "市長手冊",
        Page::Layers => "地圖圖層",
        Page::Inspect => "地塊資訊",
        Page::Goals => "場景與目標",
        Page::Disaster => "防災演習",
        Page::Stats => "城市統計",
        Page::More => "城市功能",
        _ => "",
    };
    if small {
        center(p, f, p.w / 2, 20, 23, GOLD, title);
    } else {
        f.draw(p, 209, 104, 27, GOLD, title);
    }
    if small && mobile::uses(g.page) {
        mobile::notes(p, f, g);
        return;
    }
    match g.page {
        Page::New => {
            let x = if small { 20 } else { 222 };
            f.draw(p, x, 158, 19, PAPER, "難度");
            f.draw(p, x, 272, 19, PAPER, "地圖尺寸");
            let n = SIZES[g.size];
            f.draw(
                p,
                x,
                430,
                16,
                if n >= 432 { GOLD } else { SOFT },
                &format!(
                    "{} × {}   {} 格   開局 ${}",
                    n,
                    n,
                    n * n,
                    [5000, 3000, 1500, 3000][g.difficulty as usize]
                ),
            );
            if n >= 432 {
                f.draw(p, x, 458, 14, RED, "大型地圖的載入和存檔需時較長");
            }
        }
        Page::Catalog => {
            let count = g.catalog().len();
            let pages = count.div_ceil(g.page_size()).max(1);
            if count == 0 {
                let label = match (g.search.is_empty(), g.tab) {
                    (true, 1) => "尚未使用建造工具",
                    (true, 2) => "點選星號即可收藏工具",
                    _ => "查無結果，請嘗試其他關鍵字",
                };
                center(p, f, p.w / 2, 405, 17, SOFT, label);
            }
            let q = if g.search.is_empty() {
                "直接輸入工具名稱或代號"
            } else {
                g.search.as_str()
            };
            f.draw(
                p,
                if small { 12 } else { 210 },
                if small { 222 } else { 257 },
                16,
                SOFT,
                &shorten(q, if small { 14 } else { 38 }),
            );
            center(
                p,
                f,
                p.w / 2,
                if small { 718 } else { 643 },
                16,
                GOLD,
                &format!("{}/{}  ·  {}", g.page_no + 1, pages, count),
            );
        }
        Page::Slots => {
            for (i, slot) in g.slots.iter().enumerate() {
                f.draw(
                    p,
                    220,
                    255 + i as i32 * 80,
                    16,
                    SOFT,
                    &format!("{}  ·  {}", i + 1, shorten(slot, 20)),
                );
            }
            rows(
                p,
                f,
                600,
                &[
                    "把 Lab 的存檔放到 saves/lab.json。分享碼檔案放在 saves。".into(),
                    "匯入可能缺少部分資料，確認內容後請手動另存。".into(),
                ],
            );
        }
        Page::Budget => {
            if office::open(g) {
                office::draw_budget(p, f, g);
            }
            rows(
                p,
                f,
                191,
                &[
                    format!(
                        "金庫 ${}     每日預算 {:+}     交通 {:+}",
                        t.cash,
                        s.income,
                        g.state.life.revenue()
                    ),
                    format!("稅率倍率 {}%     未償本息 ${}", t.tax, t.debt),
                    "一般貸款 2,000，每日償還 120，為期 20 天。".into(),
                    "設有銀行可貸 5,000，每日償還 150，為期 40 天。".into(),
                ],
            );
        }
        Page::Mayor if office::open(g) => office::draw(p, f, g),
        Page::Mayor => rows(
            p,
            f,
            190,
            &[
                format!(
                    "自治 {}   ·   每 {} 日建設一次   ·   預備金 ${}",
                    on(g.mayor),
                    g.pace,
                    g.reserve
                ),
                format!(
                    "住宅需求 {}   商業需求 {}   工業需求 {}",
                    s.demand[0], s.demand[1], s.demand[2]
                ),
                format!(
                    "餘電 {:+}    餘水 {:+}    就業缺口 {}",
                    s.power,
                    s.water,
                    (s.pop - s.jobs).max(0)
                ),
                "先補道路與水電，再依分區需求選址。".into(),
            ],
        ),
        Page::History => rows(
            p,
            f,
            163,
            &g.state
                .history
                .iter()
                .skip(g.page_no * 11)
                .take(11)
                .cloned()
                .collect::<Vec<_>>(),
        ),
        Page::Achievements => rows(
            p,
            f,
            163,
            &g.state
                .awards
                .entries()
                .iter()
                .skip(g.page_no * 11)
                .take(11)
                .map(|(n, b)| format!("{}   {n}", if *b { "達成" } else { "未達成" }))
                .collect::<Vec<_>>(),
        ),
        Page::Goals => {
            rows(
                p,
                f,
                190,
                &[
                    g.state.goal.title(),
                    format!(
                        "最佳星等 {}   連續幸福 {} 天",
                        g.state.goal.best, g.state.goal.held
                    ),
                ],
            );
            if g.state.goal.mode == Mode::Editor {
                f.draw(
                    p,
                    230,
                    462,
                    19,
                    PAPER,
                    &format!(
                        "試玩期限 {} 天      起始金 ${}      獎金 ${}",
                        g.state.goal.days, g.state.goal.funds, g.state.goal.prize
                    ),
                );
                f.draw(p, 230, 572, 16, SOFT, "場景檔案   saves/scenario.json");
            }
        }
        Page::Inspect => {
            if let Some(i) = g.selected {
                let c = t.cells[i];
                let items = t
                    .layers(i)
                    .iter()
                    .map(|&j| catalog::get(j).name)
                    .collect::<Vec<_>>()
                    .join("、");
                let n = t.n;
                rows(
                    p,
                    f,
                    188,
                    &[
                        format!("{}     ({}, {})", name(Some(c.kind)), i % n, i / n),
                        format!(
                            "地塊階段 {}   服務連通 {}",
                            c.level,
                            if s.served[i] { "是" } else { "否" }
                        ),
                        format!("附屬設施  {}", if items.is_empty() { "無" } else { &items }),
                        format!(
                            "資源   {}",
                            match t.resources.get(i) {
                                Some(1) => "油氣",
                                Some(2) => "礦脈",
                                _ => "一般",
                            }
                        ),
                        t.repair_status(t.anchor(i))
                            .unwrap_or_else(|| "無待修項目".to_owned()),
                    ],
                );
            }
        }
        Page::Stats => {
            let mut r = vec![
                format!(
                    "{} · 第 {} 天  ·  {}  ·  {} × {}  ·  種子 {}",
                    g.state.name, t.day, DIFF[t.difficulty as usize], t.n, t.n, t.seed
                ),
                format!(
                    "人口 {}    工作 {}    商店 {}    幸福 {}%",
                    s.pop, s.jobs, s.shops, s.happy
                ),
                format!(
                    "警力 {}%    醫療 {}%    教育 {}%    都市等級 {}",
                    s.safety, s.health, s.education, s.rank
                ),
                format!(
                    "糧食 {}    商品 {}    垃圾 {}    污染 {}",
                    t.food, t.goods, t.waste, s.pollution
                ),
                format!(
                    "交通 {}    遊客 {}    天候 {}    受損地塊 {}",
                    s.traffic,
                    s.tourists,
                    ["晴", "雨", "雪", "暴風", "熱浪"][t.weather as usize],
                    t.incidents.len()
                ),
                "最近市政事件".into(),
            ];
            r.extend(t.events.iter().rev().take(4).cloned());
            rows(p, f, 174, &r);
        }
        Page::Help => rows(
            p,
            f,
            168,
            &[
                "先鋪支路與電廠，再蓋水塔、接上配水管，沿路劃分住商工。".into(),
                "1 檢視，2 至 6 道路，7 至 9 分區，0 公園，− 拆除，= 路飾。".into(),
                "B 公車，W 水塔，G 水管，J 警局，H 醫院，C 診所。".into(),
                "L 圖書館，O 郵局，M 墓園。目錄可輸入查詢，點星號收藏。".into(),
                "左鍵拖曳預覽，放開施工。高樓三秒內再點一次才拆除。".into(),
                "檢視時拖曳平移或點地塊。右鍵平移，滾輪縮放，R 旋轉。".into(),
                "空白鍵循環速度，Ctrl+Z 撤銷，Ctrl+Shift+Z 或 Ctrl+Y 重做。".into(),
                "F5 儲存、F9 續玩目前槽。沙盒和一般城市分開保存。".into(),
                "選路線後沿站點點選，地鐵控制點需進交通中心確認施工。".into(),
                "觸控長按檢視地塊，雙指縮放。Esc 返回。".into(),
            ],
        ),
        _ => {}
    }
}

pub fn draw(p: &mut Canvas, f: &mut Type, g: &Game) {
    if g.page == Page::Economy {
        g.state.economy.draw(p, f, g.narrow);
        return;
    }
    if g.page == Page::Observation {
        if g.narrow {
            g.state.observatory.draw_phone(p, f);
        } else {
            g.state.observatory.draw(p, f);
        }
        return;
    }
    if g.page == Page::Logistics {
        if g.narrow {
            g.research.draw_phone(p, f);
        } else {
            g.research.draw(p, f);
        }
        return;
    }
    if g.page == Page::Council {
        if g.narrow {
            g.state.council.draw_phone(p, f, &g.state.town, &g.stats);
        } else {
            g.state.council.draw(p, f, &g.state.town, &g.stats);
        }
        return;
    }
    if g.page == Page::Ledger {
        if g.narrow {
            g.ledger
                .draw_phone(p, f, &g.state.life, &g.state.town, &g.stats);
        } else {
            g.ledger.draw(p, f, &g.state.life, &g.state.town, &g.stats);
        }
        return;
    }
    if g.page == Page::City {
        city(p, f, g);
    } else {
        overlay(p, f, g);
    }
    draw_buttons(p, f, g);
    if g.seconds < g.expires {
        let s = shorten(&g.message, if compact(g) { 21 } else { 46 });
        let w = (text_width(&s, 16) + 44).min(p.w - 12);
        let y = if g.page == Page::City {
            if g.narrow { 720 } else { 584 }
        } else {
            p.h - 64
        };
        panel(p, p.w / 2 - w / 2, y, w, 40);
        center(p, f, p.w / 2, y + 9, 16, GOLD, &s);
    }
}
