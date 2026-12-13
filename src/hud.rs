//! UI coordinates match the 1280×800 texture and the pointer hit tests.
use crate::{
    art::building,
    canvas::{Canvas, Type, mix},
    game::{Action, BUTTONS, Game, TOOLS, name},
    sim::{Kind::*, Stats},
    world::tint,
};
const INK: u32 = 0x162e3a;
const DARK: u32 = 0x102631;
const LIFT: u32 = 0x254654;
const TEXT: u32 = 0xfff5de;
const PALE: u32 = 0xbad9d7;
const GOLD: u32 = 0xffd273;
const MINT: u32 = 0x82ebbe;

fn box_at(p: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    p.panel(x, y + 4, w, h, 0x213d42);
    p.panel(x, y, w, h, INK);
}
fn price(n: i32) -> String {
    if n > 999999 {
        format!("${:.1}M", n as f32 / 1_000_000.)
    } else if n >= 10000 {
        format!("${:.1}k", n as f32 / 1000.)
    } else {
        format!("${n}")
    }
}
fn status(p: &mut Canvas, f: &mut Type, g: &Game, s: &Stats) {
    box_at(p, 16, 12, 1248, 70);
    // A lighthouse and its glimmer, hand inked at display resolution.
    p.ellipse(54, 47, 24, 24, 0x315566);
    p.poly(&[(42, 64), (47, 39), (60, 39), (65, 64)], TEXT);
    p.rect(46, 47, 15, 6, 0xed7455);
    p.rect(48, 32, 11, 9, GOLD);
    p.poly(&[(44, 33), (54, 25), (64, 33)], 0xff936e);
    p.rect(42, 40, 22, 3, 0x294452);
    p.line(36, 35, 43, 37, GOLD);
    p.line(63, 37, 70, 35, GOLD);
    f.draw(p, 89, 22, 23, TEXT, "微光小鎮");
    f.draw(p, 91, 51, 13, MINT, "GLIMMER  /  LAB");
    let mut cx = 215;
    for (label, val, col, w) in [
        ("金庫", price(g.town.cash), GOLD, 124),
        (
            "每日收支",
            format!("{:+}", s.income),
            if s.income >= 0 { MINT } else { 0xff9576 },
            113,
        ),
        ("人口", s.pop.to_string(), TEXT, 82),
        ("職缺總數", s.jobs.to_string(), TEXT, 95),
        ("幸福", format!("{}%", s.happy), MINT, 83),
        (
            "餘電",
            format!("{:+}", s.power),
            if s.power >= 0 { GOLD } else { 0xff896b },
            76,
        ),
        (
            "餘水",
            format!("{:+}", s.water),
            if s.water >= 0 { 0x8edaff } else { 0xff896b },
            83,
        ),
    ] {
        p.rect(cx - 13, 26, 1, 42, 0x365665);
        f.draw(p, cx, 22, 15, PALE, label);
        f.draw(p, cx, 42, 22, col, &val);
        cx += w;
    }
    p.rect(858, 26, 1, 42, 0x365665);
    let day = g.town.day;
    f.draw(p, 879, 22, 15, PALE, &format!("第 {day} 天"));
    let time = (g.hour * 60.) as i32;
    f.draw(
        p,
        879,
        42,
        22,
        TEXT,
        &format!("{:02}:{:02}", time / 60, time % 60),
    );
    let dark = !(6.0..18.5).contains(&g.hour);
    p.ellipse(974, 49, 10, 10, if dark { 0xd1e8ff } else { GOLD });
    if dark {
        p.ellipse(978, 45, 8, 8, INK);
    } else {
        for (x, y) in [(1, 0), (0, 1), (0, -1), (-1, 0)] {
            p.line(974 + 13 * x, 49 + 13 * y, 974 + 16 * x, 49 + 16 * y, GOLD);
        }
    }
    for (i, title) in ["II", "1×", "3×", "8×"].iter().enumerate() {
        let x = 1008 + i as i32 * 52;
        let sel = i == g.speed;
        p.panel(
            x,
            26,
            46,
            42,
            if sel {
                MINT
            } else if g.over == Some(Action::Speed(i)) {
                0x416271
            } else {
                LIFT
            },
        );
        f.draw(
            p,
            x + if i == 0 { 17 } else { 11 },
            36,
            18,
            if sel { DARK } else { TEXT },
            title,
        );
    }
    p.ellipse(
        1238,
        47,
        17,
        17,
        if g.over == Some(Action::Help) {
            GOLD
        } else {
            LIFT
        },
    );
    f.draw(p, 1233, 34, 21, TEXT, "?");
}

fn objectives(p: &mut Canvas, f: &mut Type, g: &Game, s: &Stats) {
    box_at(p, 16, 100, 181, 121);
    f.draw(p, 31, 111, 16, TEXT, "分區需求");
    for (i, k) in [Home, Shop, Factory].into_iter().enumerate() {
        let y = 137 + i as i32 * 25;
        f.draw(p, 31, y, 15, tint(k), name(Some(k)));
        p.rect(74, y + 6, 105, 7, LIFT);
        p.rect(74, y + 6, s.demand[i] * 105 / 100, 7, tint(k));
    }
    let won = s.pop >= 100 && s.shops >= 4 && s.income > 0;
    box_at(p, 1060, 100, 204, 113);
    f.draw(
        p,
        1075,
        110,
        17,
        if won { MINT } else { GOLD },
        if won {
            "繁榮小鎮  ·  達成"
        } else {
            "目標  ·  盈利小鎮"
        },
    );
    f.draw(
        p,
        1075,
        140,
        15,
        TEXT,
        &format!("居民 {}/100   商店 {}/4", s.pop, s.shops),
    );
    p.rect(1075, 164, 172, 4, LIFT);
    p.rect(
        1075,
        164,
        (s.pop.min(100) * 86 / 100) + (s.shops.min(4) * 86 / 4),
        4,
        MINT,
    );
    let confirm = g.fresh_until > g.elapsed;
    p.panel(
        1068,
        177,
        188,
        30,
        if confirm {
            0x754f3c
        } else if g.over == Some(Action::Fresh) {
            0x416271
        } else {
            LIFT
        },
    );
    f.draw(
        p,
        1091,
        181,
        16,
        TEXT,
        if confirm {
            "再按確認  ·  N"
        } else {
            "建立空白新城  N"
        },
    );
}

fn toolbar(p: &mut Canvas, f: &mut Type, g: &Game, s: &Stats) {
    let tool = TOOLS[g.tool];
    let tip = match tool {
        None => "左鍵查看地塊     右鍵拖曳平移     滾輪縮放     H 說明",
        Some(Road) => "按住左鍵拖曳鋪路，連通水電與住商工分區",
        Some(Home) => "住宅緊鄰有水電的道路，居民就能入住",
        Some(Shop) => "住宅有人入住後，臨路商區就能開出第一間店",
        Some(Factory) => "工業區提供工作，每格消耗 3 電與 2 水",
        Some(Power) => "沿路建電廠，為同一路網供應 24 電力",
        Some(Tower) => "沿路建水塔，為同一路網供應 20 水量",
        Some(Park) => "沿路建造公園，提高居民幸福感",
        _ => "左鍵拆除，按 Z 可回到上次施工前",
    };
    let info = if g.until > g.elapsed {
        g.message.clone()
    } else {
        tip.to_string()
    };
    box_at(p, 16, 633, 1248, 40);
    f.draw(
        p,
        32,
        643,
        17,
        if g.until > g.elapsed { GOLD } else { TEXT },
        &info,
    );
    if let Some(i) = g.hover {
        f.draw(p, 760, 643, 16, PALE, &g.describe(i, s));
    }
    f.draw(
        p,
        1135,
        643,
        15,
        MINT,
        &format!("{}×    {}°", g.view.zoom, u16::from(g.view.turn) * 90),
    );
    for (i, k) in TOOLS.into_iter().enumerate() {
        let x = 16 + 98 * i as i32;
        let sel = i == g.tool;
        let hot = g.over == Some(Action::Select(i));
        let accent = k.map(tint).unwrap_or(MINT);
        let bg = if sel {
            mix(INK, accent, 70)
        } else if hot {
            LIFT
        } else {
            INK
        };
        p.panel(x, 690, 92, 98, 0x213d42);
        p.panel(x, 686, 92, 98, if sel { accent } else { bg });
        if sel {
            p.panel(x + 3, 689, 86, 92, bg);
        }
        f.draw(
            p,
            x + 9,
            691,
            14,
            if sel { accent } else { PALE },
            &(i + 1).to_string(),
        );
        let (a, b) = (x + 47, 724);
        match k {
            None => {
                p.ellipse(a - 3, b - 9, 11, 11, MINT);
                p.ellipse(a - 3, b - 9, 8, 8, LIFT);
                for j in -2..=2 {
                    p.line(a + 5 + j, b - 1, a + 15 + j, b + 9, MINT);
                }
            }
            Some(Road) => {
                p.poly(
                    &[
                        (a - 22, b - 6),
                        (a + 6, b - 20),
                        (a + 23, b - 11),
                        (a - 5, b + 3),
                    ],
                    0x9aaeb9,
                );
                p.poly(
                    &[
                        (a - 18, b - 6),
                        (a + 6, b - 18),
                        (a + 19, b - 11),
                        (a - 5, b + 1),
                    ],
                    0x536878,
                );
                for j in 0..3 {
                    p.line(
                        a - 11 + 8 * j,
                        b - 4 - 4 * j,
                        a - 7 + 8 * j,
                        b - 6 - 4 * j,
                        GOLD,
                    );
                }
            }
            Some(Power) => {
                p.ellipse(a, b - 8, 17, 17, LIFT);
                p.poly(
                    &[
                        (a + 1, b - 24),
                        (a - 11, b - 5),
                        (a - 2, b - 5),
                        (a - 6, b + 8),
                        (a + 12, b - 12),
                        (a + 3, b - 12),
                        (a + 8, b - 24),
                    ],
                    GOLD,
                );
            }
            Some(Clear) => {
                for i in -2..=2 {
                    p.line(a - 12 + i, b - 19, a + 12 + i, b + 5, accent);
                    p.line(a + 12 + i, b - 19, a - 12 + i, b + 5, accent);
                }
            }
            Some(k) => building(p, a, b + 5, k, 1, 38, 0, false),
        }
        f.draw(p, x + 29, 737, 17, TEXT, name(k));
        let desc = k.map(|v| price(v.cost())).unwrap_or_else(|| "免費".into());
        f.draw(
            p,
            x + if desc.len() == 4 { 27 } else { 32 },
            759,
            14,
            accent,
            &desc,
        );
    }
    for (i, (a, title)) in BUTTONS.iter().enumerate() {
        let (x, y) = (906 + (i % 3) as i32 * 120, 686 + (i / 3) as i32 * 52);
        let active = *a == Action::Mayor && g.mayor;
        p.panel(x, y + 3, 116, 46, DARK);
        p.panel(
            x,
            y,
            116,
            46,
            if active {
                MINT
            } else if g.over == Some(*a) {
                LIFT
            } else {
                INK
            },
        );
        let label = if active { "市長 開" } else { title };
        f.draw(
            p,
            x + 21,
            y + 12,
            17,
            if active { INK } else { TEXT },
            label,
        );
    }
}

pub fn hud(p: &mut Canvas, f: &mut Type, g: &Game, s: &Stats) {
    status(p, f, g, s);
    objectives(p, f, g, s);
    toolbar(p, f, g, s);
    if !g.help {
        return;
    }
    for c in &mut p.rgb {
        *c = mix(*c, DARK, 145);
    }
    box_at(p, 254, 118, 772, 564);
    f.draw(p, 296, 150, 30, GOLD, "市長手冊");
    f.draw(
        p,
        296,
        207,
        19,
        TEXT,
        "讓小鎮維持盈餘，達到 100 位居民與 4 家商店。達標後可繼續擴建。",
    );
    for (i, (key, value)) in [
        ("01  連通", "鋪設相連道路，電廠和水塔都要緊鄰同一路網。"),
        (
            "02  分區",
            "沿路劃住宅、商業和工業區。居民帶動商店，工廠提供職缺。",
        ),
        (
            "03  觀察",
            "紅色驚嘆號表示缺路或水電。每到午夜結算，最多升到三級。",
        ),
        (
            "1 – 9",
            "查看、道路、住宅、商業、工業、電廠、水塔、公園、拆除",
        ),
        (
            "移動畫面",
            "右鍵拖曳或方向鍵平移，滾輪縮放，R 旋轉，Home 回中心。",
        ),
        (
            "時間",
            "空白鍵暫停或恢復。M 切換自動市長，每日最多施工一次。",
        ),
        (
            "管理",
            "Z 撤銷，Y 重做，F5 覆寫存檔，F9 讀取，N 按兩次開空城。",
        ),
        ("返回", "Esc 收起手冊或切換查看工具，關閉視窗前請記得存檔。"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 261 + i as i32 * 45;
        f.draw(p, 296, y, 18, MINT, key);
        f.draw(p, 420, y, 17, TEXT, value);
    }
    f.draw(p, 515, 633, 18, PALE, "點擊任意位置繼續遊戲");
}
