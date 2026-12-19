//! T475. The automatic mayor's office: today's worries, the latest works and
//! the large work that waits for the player's word.
use super::*;
use crate::sim::mayor::{Autonomy, Fund, SERVICES};

/// The classic town keeps its simple mayor and needs none of this.
pub(super) fn open(g: &Game) -> bool {
    g.state.town.n != 20
}

pub(super) fn buttons(g: &Game) -> Vec<Button> {
    let m = &g.state.town.mayor;
    let toggle = if g.mayor {
        "暫停自治"
    } else {
        "啟動自治"
    };
    let mut list = Vec::new();
    let mut add = |x: i32, y: i32, h: i32, label: &str, action: Action, active: bool| {
        list.push(Button {
            x: 223 + x * 206,
            y,
            w: 196,
            h,
            action,
            label: label.into(),
            active,
        });
    };
    if let Some(p) = &m.proposal {
        let loan = p.installment().is_some();
        let word = if loan { "核准貸款" } else { "核准施工" };
        add(2, 440, 44, word, Approve, true);
        add(3, 440, 44, "延後 90 天", Decline, false);
    }
    add(0, 502, 52, toggle, ToggleMayor, g.mayor);
    add(1, 502, 52, "試行一日", Step, false);
    add(2, 502, 52, m.autonomy.name(), Mandate, false);
    add(3, 502, 52, m.profile.name(), Priority, false);
    add(0, 564, 52, "週期 −1", Pace(-1), false);
    add(1, 564, 52, "週期 +1", Pace(1), false);
    add(2, 564, 52, "預備金 −250", Reserve(-250), false);
    add(3, 564, 52, "預備金 +250", Reserve(250), false);
    list
}

/// What each service gets, as a multiple of its normal budget.
fn funds(g: &Game) -> impl Iterator<Item = String> {
    SERVICES
        .iter()
        .zip(g.state.council.budget())
        .map(|(name, level)| format!("{name} {:.1}", 1. + f32::from(level) / 10.))
}
pub(super) fn budget_buttons() -> Vec<Button> {
    let mut list = Vec::new();
    for (i, name) in SERVICES.iter().enumerate() {
        for (row, step, sign) in [(0, -1, "−"), (1, 1, "+")] {
            list.push(Button {
                x: 223 + i as i32 * 206,
                y: 512 + row * 56,
                w: 196,
                h: 46,
                action: Funding(i as u8, step),
                label: format!("{name} {sign}10%"),
                active: false,
            });
        }
    }
    list
}
pub(super) fn draw_budget(p: &mut Canvas, f: &mut Type, g: &Game) {
    let text = "服務經費決定各服務的涵蓋範圍、人手和維護費。";
    f.draw(p, 228, 446, 16, SOFT, text);
    for (i, text) in funds(g).enumerate() {
        let x = 223 + 98 + i as i32 * 206;
        center(p, f, x, 480, 17, GOLD, &format!("{text} 倍"));
    }
}
pub(super) fn budget_line(g: &Game) -> String {
    funds(g).collect::<Vec<_>>().join("  ")
}

fn headline(g: &Game) -> String {
    let m = &g.state.town.mayor;
    let state = if g.mayor {
        "自治中"
    } else {
        "自治未啟用"
    };
    if m.started() {
        format!("{state}  ·  {}", m.mode.name())
    } else {
        format!("{state}  ·  尚未評估城市")
    }
}
fn terms(g: &Game) -> String {
    let keep = if g.reserve > 250 {
        format!("至少保留 ${}", g.reserve)
    } else {
        "預備金由市長決定".into()
    };
    format!("每 {} 日施工一次  ·  {keep}", g.pace)
}
fn spending(g: &Game) -> String {
    let m = &g.state.town.mayor;
    format!(
        "單日預算 ${}  ·  已用 ${}  ·  保留 ${}",
        m.budget.total,
        m.outlay(),
        m.budget.reserve
    )
}
fn pending(g: &Game) -> Option<[String; 2]> {
    let p = g.state.town.mayor.proposal.as_ref()?;
    let terms = match p.installment() {
        Some(daily) => format!("分 30 天還，每天 ${daily}"),
        None => format!("效益 {}/100", p.score),
    };
    Some([
        format!("提案  {}  ${}", p.title(), p.cost),
        format!("{terms}，第 {} 天前有效", p.expires),
    ])
}
fn journal(g: &Game, most: usize) -> Vec<String> {
    g.state
        .town
        .mayor
        .history
        .iter()
        .rev()
        .take(most)
        .map(|q| {
            let many = if q.count > 1 {
                format!(" ×{}", q.count)
            } else {
                String::new()
            };
            let cost = if q.cost > 0 {
                format!("  ${}", q.cost)
            } else {
                String::new()
            };
            format!("{} 日  {}{many}{cost}", q.day, q.text)
        })
        .collect()
}
fn alarm(level: u8) -> u32 {
    match level {
        0 | 1 => RED,
        2 | 3 => GOLD,
        _ => SOFT,
    }
}
fn fit(s: &str, size: i32, width: i32) -> String {
    let mut text = s.to_owned();
    let mut n = s.chars().count();
    while n > 1 && text_width(&text, size) > width {
        n -= 1;
        text = shorten(s, n);
    }
    text
}

pub(super) fn draw(p: &mut Canvas, f: &mut Type, g: &Game) {
    let m = &g.state.town.mayor;
    let mut text = |x: i32, y: i32, size: i32, ink: u32, s: &str, width: i32| {
        f.draw(p, x, y, size as u16, ink, &fit(s, size, width));
    };
    text(223, 162, 18, GOLD, &headline(g), 400);
    text(640, 164, 15, SOFT, &terms(g), 400);
    if m.started() {
        text(223, 194, 15, PAPER, &spending(g), 400);
        let caps: Vec<_> = Fund::ALL
            .iter()
            .zip(m.budget.caps)
            .map(|(fund, cap)| format!("{} {cap}", fund.name()))
            .collect();
        text(640, 195, 14, SOFT, &caps.join("  "), 400);
    }
    text(223, 230, 15, SOFT, "優先事項", 200);
    text(640, 230, 15, SOFT, "近期紀錄", 200);
    if m.issues.is_empty() {
        text(223, 258, 15, PAPER, "下一個施工日會評估城市。", 390);
    }
    for (i, q) in m.issues.iter().take(4).enumerate() {
        let y = 256 + i as i32 * 43;
        text(223, y, 16, alarm(q.level), q.title(), 390);
        text(223, y + 21, 13, SOFT, &q.reason, 390);
    }
    let lines = journal(g, 8);
    if lines.is_empty() {
        text(640, 258, 15, PAPER, "目前沒有紀錄", 390);
    }
    for (i, line) in lines.iter().enumerate() {
        text(640, 257 + i as i32 * 21, 14, PAPER, line, 398);
    }
    if let Some([title, detail]) = pending(g) {
        text(223, 442, 16, GOLD, &title, 400);
        text(223, 465, 13, SOFT, &detail, 400);
    }
    let help = match m.autonomy {
        Autonomy::Advisor => "顧問只列出建議，不會動工或花錢。",
        Autonomy::Shared => "共同市長照常施工，城市級工程先提案，由你核准。",
        Autonomy::Full => "完整自治會自行施工、推行政策並調整服務經費。",
    };
    text(223, 634, 15, SOFT, help, 810);
}

pub(super) fn draw_phone(p: &mut Canvas, f: &mut Type, g: &Game) {
    let m = &g.state.town.mayor;
    let mut text = |x: i32, y: i32, size: i32, ink: u32, s: &str, width: i32| {
        f.draw(p, x, y, size as u16, ink, &fit(s, size, width));
    };
    text(18, 92, 16, GOLD, &headline(g), 354);
    text(18, 118, 13, SOFT, &terms(g), 354);
    if m.started() {
        text(18, 139, 13, PAPER, &spending(g), 354);
    }
    text(18, 166, 13, SOFT, "優先事項", 354);
    if m.issues.is_empty() {
        text(18, 187, 14, PAPER, "下一個施工日會評估城市。", 354);
    }
    for (i, q) in m.issues.iter().take(3).enumerate() {
        let y = 187 + i as i32 * 22;
        let name = q.title();
        text(18, y, 14, alarm(q.level), name, 170);
        let x = 18 + text_width(name, 14).min(170) + 10;
        text(x, y + 1, 12, SOFT, &q.reason, 372 - x);
    }
    text(18, 259, 13, SOFT, "近期紀錄", 354);
    let lines = journal(g, 4);
    if lines.is_empty() {
        text(18, 280, 14, PAPER, "目前沒有紀錄", 354);
    }
    for (i, line) in lines.iter().enumerate() {
        text(18, 280 + i as i32 * 20, 13, PAPER, line, 354);
    }
    if let Some([title, detail]) = pending(g) {
        text(18, 364, 14, GOLD, &title, 354);
        text(18, 383, 12, SOFT, &detail, 354);
    }
}

/// A mapped town with a large work on the table.
#[cfg(test)]
pub(super) fn asking() -> Game {
    let mut g = Game::default();
    g.apply(Open(Page::New));
    g.apply(Start(crate::goals::Mode::Free));
    g.state.town.mayor.proposal = Some(crate::sim::mayor::Proposal {
        tool: "grandMedical".into(),
        site: 0,
        cost: 12_000,
        score: 64,
        expires: 99,
    });
    assert!(open(&g));
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_office_and_the_budget_keep_their_buttons_apart() {
        let mut g = asking();
        for page in [Page::Mayor, Page::Budget] {
            g.page = page;
            // The window without its frame and the close button.
            let inside = |b: &Button| b.y >= 360 && b.y < 640 && b.x >= 200;
            let list: Vec<_> = widgets(&g).into_iter().filter(inside).collect();
            assert!(list.len() >= 10, "{page:?}");
            for (i, a) in list.iter().enumerate() {
                assert!(
                    a.x + a.w <= 1050 && a.y + a.h <= 630,
                    "{page:?} {:?}",
                    a.action
                );
                for b in &list[i + 1..] {
                    let apart = a.x + a.w <= b.x
                        || b.x + b.w <= a.x
                        || a.y + a.h <= b.y
                        || b.y + b.h <= a.y;
                    assert!(apart, "{page:?} {:?} {:?}", a.action, b.action);
                }
            }
            let keys: Vec<_> = list.iter().map(|b| b.action).collect();
            assert_eq!(keys.contains(&Approve), page == Page::Mayor);
            assert_eq!(keys.contains(&Funding(3, 1)), page == Page::Budget);
        }
        // Without a proposal there is nothing to answer.
        g.page = Page::Mayor;
        g.state.town.mayor.proposal = None;
        assert!(!widgets(&g).iter().any(|b| b.action == Approve));
    }

    #[test]
    fn a_loan_names_its_installment_and_a_building_its_benefit() {
        let mut g = asking();
        let answer = |g: &Game| {
            let list = buttons(g);
            let b = list.iter().find(|b| b.action == Approve).unwrap();
            b.label.clone()
        };
        let [title, terms] = pending(&g).unwrap();
        assert!(title.ends_with("$12000"));
        assert_eq!(terms, "效益 64/100，第 99 天前有效");
        assert_eq!(answer(&g), "核准施工");
        let p = g.state.town.mayor.proposal.as_mut().unwrap();
        (p.tool, p.cost) = ("loan484".into(), 1_300);
        let [title, terms] = pending(&g).unwrap();
        assert_eq!(title, "提案  緊急貸款  $1300");
        assert_eq!(terms, "分 30 天還，每天 $52，第 99 天前有效");
        assert_eq!(answer(&g), "核准貸款");
    }
}
