//! Portrait geometry and short form labels. Actions are taken from the same
//! command list as desktop. The hit regions move together with the controls.
use super::*;

pub(super) fn uses(page: Page) -> bool {
    matches!(
        page,
        Page::Campaign
            | Page::Challenge
            | Page::Settings
            | Page::Budget
            | Page::Mayor
            | Page::Achievements
            | Page::History
            | Page::Slots
            | Page::Help
            | Page::Layers
            | Page::Inspect
            | Page::Goals
            | Page::Stats
            | Page::Disaster
    )
}
pub(super) fn place(g: &Game, buttons: &mut [Button]) {
    let (cols, top, step) = match g.page {
        Page::Campaign => (1, 85, 90),
        Page::Challenge => (1, 160, 130),
        Page::Settings => (1, 98, 75),
        Page::Mayor if office::open(g) => (2, 410, 70),
        Page::Mayor => (2, 302, 92),
        Page::Budget if office::open(g) => (2, 340, 70),
        Page::Budget => (2, 334, 93),
        Page::Achievements | Page::History => (2, 717, 70),
        Page::Layers => (3, 114, 97),
        Page::Goals => (2, 250, 76),
        Page::Stats => (1, 585, 80),
        Page::Disaster => (2, 105, 110),
        Page::Inspect => (1, 349, 66),
        Page::Slots => (2, 488, 74),
        _ => (1, 100, 73),
    };
    let mut item = 0;
    for b in buttons {
        if b.action == Back && b.y < 65 {
            continue;
        }
        let span = 368 / cols;
        b.w = span - 6;
        b.x = 14 + item % cols * span;
        b.y = top + item / cols * step;
        b.h = step - 11;
        if g.page == Page::Slots {
            match b.action {
                Namespace => {
                    b.x = 13;
                    b.y = 91;
                    b.w = 364;
                    b.h = 48;
                    continue;
                }
                Load(i) | Save(i) | Restore(i) => {
                    let j = if matches!(b.action, Save(_)) {
                        0
                    } else if matches!(b.action, Load(_)) {
                        1
                    } else {
                        2
                    };
                    b.x = 13 + j * 122;
                    b.y = 188 + 101 * i32::from(i);
                    b.w = 118;
                    b.h = 50;
                    continue;
                }
                Share => b.label = "匯出分享碼".into(),
                Receive => b.label = "匯入分享碼".into(),
                _ => {}
            }
        }
        item += 1;
    }
}
pub(super) fn notes(p: &mut Canvas, f: &mut Type, g: &Game) {
    let t = &g.state.town;
    let s = &g.stats;
    let mut lines: Vec<String> = match g.page {
        Page::Slots => {
            for (i, slot) in g.slots.iter().enumerate() {
                f.draw(
                    p,
                    16,
                    155 + i as i32 * 101,
                    16,
                    SOFT,
                    &format!("{}   {}", i + 1, shorten(slot, 23)),
                );
            }
            f.draw(p, 16, 659, 15, SOFT, "存檔放在 saves 資料夾。");
            f.draw(
                p,
                16,
                692,
                15,
                SOFT,
                "Lab 城市使用 lab.json，分享碼使用 import.txt。",
            );
            f.draw(
                p,
                16,
                725,
                15,
                SOFT,
                "匯出檔案為 export.txt。確認匯入後再另存。",
            );
            return;
        }
        Page::History => g
            .state
            .history
            .iter()
            .skip(g.page_no * 11)
            .take(11)
            .cloned()
            .collect(),
        Page::Achievements => g
            .state
            .awards
            .entries()
            .into_iter()
            .skip(g.page_no * 11)
            .take(11)
            .map(|(n, b)| format!("{}  {n}", if b { "達成" } else { "未達成" }))
            .collect(),
        Page::Mayor if office::open(g) => {
            office::draw_phone(p, f, g);
            return;
        }
        Page::Mayor => vec![
            format!("自治 {}    每 {} 日一次", on(g.mayor), g.pace),
            format!("預備金 ${}", g.reserve),
            format!(
                "需求    住 {}   商 {}   工 {}",
                s.demand[0], s.demand[1], s.demand[2]
            ),
        ],
        Page::Budget => {
            if office::open(g) {
                // Four services fit the width, but not the length of a note.
                f.draw(p, 18, 298, 16, PAPER, &office::budget_line(g));
            }
            vec![
                format!("金庫 ${}   日收支 {:+}", t.cash, s.income),
                format!("稅率倍率 {}%    債務 ${}", t.tax, t.debt),
                format!("交通收支 {:+}", g.state.life.revenue()),
                "一般貸款分 20 天償還。".into(),
            ]
        }
        Page::Inspect => {
            let Some(i) = g.selected else {
                return;
            };
            let c = t.cells[i];
            vec![
                format!("{}    ({}, {})", name(Some(c.kind)), i % t.n, i / t.n),
                format!(
                    "階段 {}    {}",
                    c.level,
                    if s.served[i] {
                        "已連通"
                    } else {
                        "未連通"
                    }
                ),
                format!(
                    "附屬  {}",
                    t.layers(i)
                        .iter()
                        .map(|&j| catalog::get(j).name)
                        .collect::<Vec<_>>()
                        .join("、")
                ),
                t.repair_status(t.anchor(i))
                    .unwrap_or_else(|| "無待修項目".to_owned()),
            ]
        }
        Page::Stats => {
            let mut r = vec![
                format!("{}   {} 日   {}²", g.state.name, t.day, t.n),
                format!("種子 {}   {}", t.seed, DIFF[t.difficulty as usize]),
                format!("人口 {}   工作 {}   幸福 {}%", s.pop, s.jobs, s.happy),
                format!(
                    "警力 {}%   醫療 {}%   教育 {}%",
                    s.safety, s.health, s.education
                ),
                format!("餘電 {:+}   餘水 {:+}", s.power, s.water),
                format!("糧食 {}   商品 {}   廢棄物 {}", t.food, t.goods, t.waste),
                format!(
                    "交通 {}    遊客 {}    污染 {}",
                    s.traffic, s.tourists, s.pollution
                ),
            ];
            r.extend(t.events.iter().rev().take(2).cloned());
            r
        }
        Page::Goals => {
            let q = &g.state.goal;
            vec![
                q.title(),
                format!("最佳星等 {}   連續幸福 {} 天", q.best, q.held),
                format!("期限 {} 天    起始 ${}  獎金 ${}", q.days, q.funds, q.prize),
            ]
        }
        Page::Help => [
            "先從建造目錄選道路，鋪設支路。",
            "沿路劃設住商工區，留空間給水電。",
            "蓋水塔與電廠，再接上配水管。",
            "點按單格施工，按住後拖曳可預覽。",
            "放開施工，第二指可取消預覽。",
            "雙指縮放，點小地圖跳轉。",
            "檢視時點地塊能開啟居民履歷。",
            "拆除高樓須在三秒內點同一格兩次。",
            "路線工具依序點站，交通頁可管理。",
            "更多選單可開啟市政或城市觀測台。",
            "想挑戰新目標，可從主選單開戰役。",
            "一般與沙盒城市分開存檔。",
        ]
        .map(str::to_owned)
        .to_vec(),
        _ => return,
    };
    if lines.is_empty() {
        lines.push("目前沒有紀錄".into());
    }
    let gap = if g.page == Page::Goals { 42 } else { 49 };
    for (i, l) in lines.iter().enumerate() {
        f.draw(
            p,
            18,
            102 + i as i32 * gap,
            16,
            if i == 0 { GOLD } else { PAPER },
            &shorten(l, 22),
        );
    }
}
// Five equal columns on a 390 px portrait canvas. The date and demand
// indicator each span two columns below the four statistics.
const CHIP: u32 = 0x141d32;
const INSET: u32 = 0x0b1120;

pub(super) fn amount(value: i32) -> String {
    let n = value.unsigned_abs();
    let sign = if value < 0 { "-" } else { "" };
    match n {
        0..=999 => value.to_string(),
        1000..=999_999 => format!("{sign}{},{:03}", n / 1000, n % 1000),
        1_000_000..=999_999_999 => format!("{sign}{:.1}M", n as f64 / 1e6),
        _ => format!("{sign}{:.1}B", n as f64 / 1e9),
    }
}

pub(super) fn counter_icon(p: &mut Canvas, x: i32, y: i32, i: usize, happiness: i32) {
    match i {
        0 => {
            p.rect(x - 2, y - 5, 5, 2, GOLD);
            p.rect(x - 2, y - 3, 5, 1, 0xa8662d);
            p.ellipse(x, y + 1, 5, 4, 0xde9137);
            p.ellipse(x, y, 4, 3, 0xffcc61);
            p.rect(x, y - 2, 1, 6, 0x946019);
            p.rect(x - 1, y - 1, 3, 1, 0x946019);
            p.rect(x - 1, y + 2, 3, 1, 0x946019);
        }
        1 => {
            for (dx, color) in [(3, 0x65538f), (-2, 0xb294ee)] {
                p.ellipse(x + dx, y - 2, 2, 2, color);
                p.ellipse(x + dx, y + 3, 3, 2, color);
            }
        }
        2 => {
            let c = if happiness < 40 { 0xff916d } else { 0xffc35c };
            p.ellipse(x, y, 5, 5, c);
            for dx in [-2, 2] {
                p.rect(x + dx, y - 2, 1, 2, INSET);
            }
            let lip = if happiness < 40 { 1 } else { 3 };
            p.rect(x - 1, y + lip, 3, 1, INSET);
            if happiness >= 40 {
                p.rect(x - 1, y + 2, 3, 1, PAPER);
            }
            for dx in [-2, 2] {
                p.pixel(x + dx, y + 2, INSET);
            }
        }
        _ => {
            for (dy, half) in [0, 1, 1, 5, 4, 3, 2, 3, 3].into_iter().enumerate() {
                p.rect(x - half, y - 5 + dy as i32, half * 2 + 1, 1, 0xd4ae48);
            }
            p.rect(x - 1, y + 3, 3, 1, CHIP);
            p.pixel(x, y + 2, CHIP);
        }
    }
}

pub(super) fn season_icon(p: &mut Canvas, x: i32, y: i32, season: usize, weather: u8, hour: i32) {
    let leaves = [0x82d57c, 0x3db685, 0xeaa349, 0xc6dff8][season];
    p.line(x, y + 4, x, y - 2, 0x9bba68);
    p.ellipse(x - 2, y - 3, 3, 1, leaves);
    p.ellipse(x + 2, y - 1, 2, 1, leaves);
    p.rect(x - 2, y + 4, 5, 1, 0xca9859);
    let x = x + 16;
    if matches!(weather, 1..=3) {
        p.ellipse(x, y - 2, 4, 3, 0xe1ecf9);
        p.rect(x - 6, y - 2, 12, 3, 0x9cafc9);
        for dx in [-3, 0, 3] {
            if weather == 2 {
                p.pixel(x + dx, y + 3, PAPER);
            } else {
                p.line(x + dx, y + 2, x + dx - 1, y + 4, 0x65b9f1);
            }
        }
    } else if (6..18).contains(&hour) {
        p.ellipse(x, y, 4, 4, 0xf69139);
        p.rect(x - 5, y, 11, 1, GOLD);
        p.rect(x, y - 5, 1, 11, GOLD);
        p.ellipse(x, y, 3, 3, GOLD);
    } else {
        p.ellipse(x, y, 4, 5, 0xf4e9ac);
        p.ellipse(x + 2, y - 2, 3, 4, CHIP);
    }
}

pub(super) fn status(p: &mut Canvas, f: &mut Type, g: &Game, cash: &str, date: &str) {
    let t = &g.state.town;
    let stats = &g.stats;
    p.rect(0, 0, p.w, 61, INSET);
    p.rect(0, 61, p.w, 1, LINE);
    let rating = goals::stars(stats);
    let bank = cash.to_owned();
    for (i, (label, color)) in [
        (bank, if t.cash < 0 { RED } else { GOLD }),
        (amount(stats.pop), PAPER),
        (format!("{}%", stats.happy), PAPER),
        (
            if rating == 0 {
                "–".to_owned()
            } else {
                rating.to_string()
            },
            SOFT,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 4 + i as i32 * 77;
        p.panel(x, 4, 74, 24, CHIP);
        let mut size = 11;
        while size > 9 && text_width(&label, size) > 52 {
            size -= 1;
        }
        let left = x + (74 - text_width(&label, size) - 15) / 2;
        counter_icon(p, left + 5, 16, i, stats.happy);
        f.draw(p, left + 15, 15 - size / 2, size as u16, color, &label);
    }

    p.panel(4, 33, 151, 24, CHIP);
    let hour = g.state.hour as i32;
    let left = 4 + (151 - text_width(date, 10) - 32) / 2;
    season_icon(p, left + 5, 45, goals::season(t.day), t.weather, hour);
    f.draw(p, left + 32, 39, 10, PAPER, date);
    p.panel(158, 33, 151, 24, 0x334263);
    p.panel(159, 34, 149, 22, 0x182137);
    for (i, color) in [0x58c470, 0x559be6, 0xe9b74e].into_iter().enumerate() {
        let x = 226 + i as i32 * 6;
        p.rect(x, 35, 4, 18, INSET);
        let fill = (stats.demand[i].clamp(0, 100) * 18 + 50) / 100;
        p.rect(x, 53 - fill, 4, fill, color);
    }
    // Keep the selected tool visible while placing. Inspect mode leaves
    // just the compact demand bars, as in the portrait reference.
    if g.tool.is_some() {
        f.draw(p, 164, 39, 10, GOLD, &shorten(name(g.tool), 5));
        f.draw(p, 260, 39, 10, SOFT, &format!("{hour:02}時"));
    }
}

fn zoom_button(p: &mut Canvas, b: &Button, direction: i32, hot: bool) {
    // Keep a little of the map visible beneath the two zoom controls.
    for dy in 0..b.h {
        let edge = dy.min(b.h - 1 - dy);
        let gap = [7, 4, 2, 1, 1].get(edge as usize).copied().unwrap_or(0);
        let y = b.y + dy;
        if !(0..p.h).contains(&y) {
            continue;
        }
        for x in (b.x + gap).max(0)..(b.x + b.w - gap).min(p.w) {
            let pixel = &mut p.rgb[(y * p.w + x) as usize];
            *pixel = mix(*pixel, 0x10192d, if hot { 215 } else { 153 });
        }
    }
    let (x, y) = (b.x + b.w / 2, b.y + b.h / 2);
    p.rect(x - 7, y, 15, 2, 0xe3eaf6);
    if direction > 0 {
        p.rect(x, y - 7, 2, 15, 0xe3eaf6);
    }
}

/// Keep actions and bounds from the common widget list. Only the artwork changes.
pub(super) fn city_button(p: &mut Canvas, f: &mut Type, g: &Game, b: &Button) -> bool {
    let hot = g.pointer.is_some_and(|(x, y)| b.contains(x, y));
    let (x, y) = (b.x + b.w / 2, b.y + b.h / 2);
    match b.action {
        Zoom(direction) => zoom_button(p, b, direction, hot),
        Speed | Open(Page::More) => {
            p.panel(b.x, b.y, b.w, b.h, if hot { SOFT } else { 0x3d4e76 });
            p.panel(
                b.x + 1,
                b.y + 1,
                b.w - 2,
                b.h - 2,
                if hot { 0x354564 } else { 0x232f4c },
            );
            if b.action == Speed {
                if g.speed == 0 {
                    for dx in [-17, -12] {
                        p.rect(x + dx, y - 4, 3, 9, GOLD);
                    }
                } else {
                    p.poly(&[(x - 12, y - 5), (x - 12, y + 6), (x - 3, y)], PAPER);
                }
                center(p, f, x + 9, y - 7, 12, PAPER, &b.label);
            } else {
                for dx in [-7, 0, 7] {
                    p.ellipse(x + dx, y, 2, 1, PAPER);
                }
                let alerts = g.state.town.incidents.len();
                if alerts > 0 {
                    p.ellipse(b.x + b.w - 9, b.y + 5, 10, 8, 0xd94e4e);
                    center(
                        p,
                        f,
                        b.x + b.w - 9,
                        b.y,
                        10,
                        PAPER,
                        &alerts.min(99).to_string(),
                    );
                }
            }
        }
        Open(Page::Layers) => {
            p.panel(
                b.x + 2,
                b.y + 2,
                b.w - 4,
                b.h - 4,
                if hot { BUTTON_BG } else { NAVY },
            );
            crate::icons::small(p, b.x + 16, y, b.action);
            center(p, f, x + 10, y - 6, 11, PAPER, &shorten(&b.label, 4));
        }
        Select(None) | Select(Some(Clear)) | Undo | Rotate | Open(Page::Catalog) => {
            let build = b.action == Open(Page::Catalog);
            let selected = match b.action {
                Select(k) => k == g.tool,
                _ => build && g.tool.is_some() && g.tool != Some(Clear),
            };
            let accent = if build {
                GOLD
            } else if selected {
                GREEN
            } else {
                PAPER
            };
            let active = hot || build;
            let w = if build { 56 } else { 50 };
            let bg = if active { BUTTON_BG } else { 0x1b263d };
            if build {
                p.panel(x - w / 2 - 1, y - 27, w + 2, 54, mix(NAVY, accent, 145));
            }
            p.panel(x - w / 2, y - 26, w, 52, bg);
            if build {
                p.rect(x - 7, y - 11, 15, 3, GOLD);
                p.rect(x - 1, y - 17, 3, 15, GOLD);
            } else {
                crate::icons::icon(p, x, y - 11, b.action);
            }
            if b.action == Select(None) {
                center(p, f, x, y + 1, 10, accent, &b.label);
                center(p, f, x, y + 12, 9, GOLD, "拖曳平移");
            } else {
                center(p, f, x, y + 4, 11, accent, &b.label);
            }
        }
        _ => return false,
    }
    true
}

const BUTTON_BG: u32 = 0x2d3956;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_prices_fit_four_stat_columns() {
        assert_eq!(amount(3000), "3,000");
        assert_eq!(amount(-12345), "-12,345");
        assert_eq!(amount(1_000_000), "1.0M");
        assert_eq!(amount(i32::MIN), "-2.1B");
        for n in [0, 390, 3_000, -999_999, i32::MAX] {
            assert!(text_width(&amount(n), 9) + 15 < 74);
        }
    }

    #[test]
    fn minimap_frame_matches_phone_crop_and_desktop_picks() {
        let mut g = Game::default();
        let n = g.state.town.n;
        g.view.n = n;
        g.view.zoom = 3.;
        g.view.pan = (0, 0);
        g.state.pin = None;
        for (narrow, width, height) in [(true, 390, 844), (false, 1280, 800)] {
            g.narrow = narrow;
            let (left, top, side) = minimap_bounds(narrow);
            assert_eq!(minimap_pick(left, top, n, narrow), Some(0));
            assert_eq!(minimap_pick(left + side, top, n, narrow), None);
            assert_eq!(minimap_pick(left, top + side, n, narrow), None);
            assert_eq!(
                minimap_pick(left + side / 2, top + side / 2, n, narrow),
                Some(n / 2 * n + n / 2)
            );
            let mut canvas = Canvas::new(width, height);
            for turn in 0..4 {
                g.view.turn = turn;
                minimap(&mut canvas, &g);
                let i = g
                    .view
                    .pick(640 - width / 2, 400 - height / 2)
                    .expect("centred viewport corner");
                let cx = left + (((2 * (i % n) + 1) * side as usize) / (2 * n)) as i32;
                let cy = top + (((2 * (i / n) + 1) * side as usize) / (2 * n)) as i32;
                assert_eq!(canvas.rgb[(cy * width + cx) as usize], 0xe5f3dc);
            }
        }
    }

    #[test]
    fn responsive_hit_boxes_fit_without_overlap() {
        let mut g = Game::default();
        g.narrow = true;
        g.apply(Start(Mode::Editor));
        hit_boxes(g);
        // A mapped town whose mayor waits for an answer.
        let mut g = office::asking();
        g.narrow = true;
        hit_boxes(g);
    }
    fn hit_boxes(mut g: Game) {
        g.slot_ready = [true; 3];
        g.legacy = true;
        for page in [
            Page::Home,
            Page::New,
            Page::Campaign,
            Page::Challenge,
            Page::Settings,
            Page::City,
            Page::More,
            Page::Catalog,
            Page::Budget,
            Page::Mayor,
            Page::Achievements,
            Page::History,
            Page::Slots,
            Page::Help,
            Page::Layers,
            Page::Inspect,
            Page::Goals,
            Page::Stats,
            Page::Disaster,
        ] {
            g.page = page;
            g.selected = Some(1);
            let b = widgets(&g);
            for (i, x) in b.iter().enumerate() {
                assert!(
                    x.x >= 0 && x.y >= 0 && x.x + x.w <= 390 && x.y + x.h <= 844,
                    "{page:?} {:?}",
                    x.action
                );
                for y in &b[i + 1..] {
                    assert!(
                        x.x >= y.x + y.w
                            || y.x >= x.x + x.w
                            || x.y >= y.y + y.h
                            || y.y >= x.y + x.h,
                        "{page:?} {:?} overlaps {:?}",
                        x.action,
                        y.action
                    );
                }
            }
        }
    }
}
