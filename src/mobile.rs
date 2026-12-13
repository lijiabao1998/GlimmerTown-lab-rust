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
        Page::Mayor => (2, 302, 92),
        Page::Budget => (2, 334, 93),
        Page::Achievements | Page::History => (2, 717, 70),
        Page::Layers => (3, 114, 97),
        Page::Goals => (2, 250, 76),
        Page::Stats => (1, 585, 80),
        Page::Disaster => (2, 105, 110),
        Page::Inspect => (1, 391, 94),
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
        Page::Mayor => vec![
            format!("自治 {}    每 {} 日一次", on(g.mayor), g.pace),
            format!("預備金 ${}", g.reserve),
            format!(
                "需求    住 {}   商 {}   工 {}",
                s.demand[0], s.demand[1], s.demand[2]
            ),
        ],
        Page::Budget => vec![
            format!("金庫 ${}   日收支 {:+}", t.cash, s.income),
            format!("稅率倍率 {}%    債務 ${}", t.tax, t.debt),
            format!("交通收支 {:+}", g.state.life.revenue()),
            "一般貸款分 20 天償還。".into(),
        ],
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
                format!("修復剩餘 {} 天", t.incidents.get(&i).copied().unwrap_or(0)),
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn responsive_hit_boxes_fit_without_overlap() {
        let mut g = Game::default();
        g.narrow = true;
        g.apply(Start(Mode::Editor));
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
