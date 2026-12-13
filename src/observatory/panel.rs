use super::*;
const PAPER: u32 = 0xf3f4ff;
const DIM: u32 = 0xb6c6e2;
const MUTED: u32 = 0x8ea4c5;
const DEEP: u32 = 0x10172b;
const SURFACE: u32 = 0x172239;
const RAISED: u32 = 0x202e4a;
const RULE: u32 = 0x334767;
const GOLD: u32 = 0xffdb82;
const CORAL: u32 = 0xff9984;
const PLOT: (i32, i32, i32, i32) = (530, 318, 651, 206);
const TABS: [(&str, u32); TAB_COUNT] = [
    ("營運財政", GOLD),
    ("人口住宅", 0x87ebc0),
    ("交通服務", 0x80d9ff),
    ("企業產業", 0xb8abff),
    ("物資貿易", 0xffad83),
    ("資產用量", 0x89e6e5),
];
const METRICS: [[(&str, &str); ROWS]; TAB_COUNT] = [
    [
        ("期末現金", "元"),
        ("日結變動", "元"),
        ("營運預算", "元"),
        ("交通淨額", "元"),
        ("其餘異動", "元"),
        ("待償本息", "元"),
    ],
    [
        ("常住人口", "人"),
        ("人口淨增", "人"),
        ("工作機會", "個"),
        ("住宅建物", "棟"),
        ("居民幸福", "%"),
        ("教育覆蓋", "%"),
    ],
    [
        ("乘車人次", "人次"),
        ("交通負荷", "%"),
        ("到訪旅客", "人"),
        ("站牌與軌道", "處"),
        ("警消覆蓋", "%"),
        ("醫療覆蓋", "%"),
    ],
    [
        ("企業據點", "處"),
        ("水電接通率", "%"),
        ("商店", "間"),
        ("工農據點", "處"),
        ("研究據點", "處"),
        ("聯外物流", "處"),
    ],
    [
        ("糧食庫存", "單位"),
        ("工業品庫存", "單位"),
        ("燃料庫存", "單位"),
        ("鋼材庫存", "單位"),
        ("造船耗鋼", "單位"),
        ("出口入帳", "元"),
    ],
    [
        ("公共重置價", "元"),
        ("基礎日維護", "元"),
        ("電力餘額", "單位"),
        ("供水餘額", "單位"),
        ("垃圾積存", "單位"),
        ("缺水電建物", "棟"),
    ],
];
const NOTES: [&str; TAB_COUNT] = [
    "日結為收盤減開盤。其餘異動包含施工、獎勵與預算差額。",
    "人口淨增來自兩次人口統計。住宅以建物計，整棟高樓算一棟。",
    "乘車人次取自運行中的路線。站牌與軌道按已鋪設的設施格計。",
    "企業含商辦、工業與農牧。接通率只反映水電，未計雇用狀況。",
    "庫存以收盤為準。出口只計糧食與工業品，造船耗鋼單獨記錄。",
    "每 14 天按建造牌價盤點公共資產。日維護為估算，不會再次扣款。",
];
const SPANS: [&str; 4] = ["30 日", "7 日", "90 日", "60 週"];
fn inside(x: i32, y: i32, (l, t, w, h): (i32, i32, i32, i32)) -> bool {
    (l..l + w).contains(&x) && (t..t + h).contains(&y)
}
fn compact(n: i64) -> String {
    match n.unsigned_abs() {
        1_000_000_000_000.. => format!("{:.1}兆", n as f64 / 1e12),
        100_000_000.. => format!("{:.1}億", n as f64 / 1e8),
        100_000.. => format!("{:.1}萬", n as f64 / 1e4),
        _ => n.to_string(),
    }
}
fn value(n: i64, unit: &str) -> String {
    if n == UNKNOWN {
        return "—".into();
    }
    let v = compact(n);
    match unit {
        "元" => format!("${v}"),
        "%" => format!("{v}%"),
        _ => format!("{v} {unit}"),
    }
}
fn tag(
    p: &mut Canvas,
    f: &mut Type,
    (x, y, w, h): (i32, i32, i32, i32),
    label: &str,
    active: bool,
    accent: u32,
) {
    p.panel(x, y, w, h, if active { accent } else { RAISED });
    let width = label
        .chars()
        .map(|ch| if ch.is_ascii() { 10 } else { 18 })
        .sum::<i32>();
    f.draw(
        p,
        x + (w - width) / 2,
        y + (h - 19) / 2,
        18,
        if active { DEEP } else { PAPER },
        label,
    );
}
fn date(day: u32) -> String {
    format!("第 {day} 天")
}
fn chart_x(rows: &[&Frame], day: u32) -> i32 {
    let (x, _, width, _) = PLOT;
    let first = rows[0].day;
    let span = rows.last().unwrap().day - first;
    if span == 0 {
        x + width / 2
    } else {
        x + ((day.saturating_sub(first).min(span) as i64 * width as i64) / span as i64) as i32
    }
}
impl Observatory {
    pub fn click(&mut self, x: i32, y: i32) -> bool {
        if inside(x, y, (1108, 39, 102, 42)) {
            return true;
        }
        for i in 0..TAB_COUNT {
            if inside(x, y, (52 + 198 * i as i32, 108, 186, 46)) {
                self.ui.tab = i;
                self.ui.row = 0;
                return false;
            }
        }
        if self.daily.is_empty() {
            return false;
        }
        for i in 0..ROWS {
            if inside(x, y, (52, 188 + 72 * i as i32, 322, 62)) {
                self.ui.row = i;
                return false;
            }
        }
        for i in 0..4 {
            if inside(x, y, (814 + 96 * i as i32, 196, 88, 40)) {
                self.ui.window = i;
                self.ui.focus = None;
                return false;
            }
        }
        if inside(x, y, (PLOT.0 - 10, PLOT.1 - 10, PLOT.2 + 20, PLOT.3 + 20)) {
            let rows = self.series();
            self.ui.focus = rows
                .iter()
                .min_by_key(|q| (chart_x(&rows, q.day) - x).abs())
                .map(|q| q.day);
            return false;
        }
        if inside(x, y, (1042, 560, 154, 38)) {
            self.ui.focus = None;
            self.ui.compare = None;
        }
        if inside(x, y, (52, 667, 164, 48)) {
            self.toggle_bookmark();
        }
        if inside(x, y, (237, 667, 50, 48)) {
            self.ui.bookmarks_page = self.ui.bookmarks_page.saturating_sub(1);
        }
        if inside(x, y, (1168, 667, 50, 48)) {
            let last = self.bookmarks.len().saturating_sub(1) / 4;
            self.ui.bookmarks_page = (self.ui.bookmarks_page + 1).min(last);
        }
        for j in 0..4 {
            if inside(x, y, (302 + 216 * j as i32, 660, 204, 59)) {
                self.select_mark(j, x >= 465 + 216 * j as i32);
                break;
            }
        }
        false
    }

    fn select_mark(&mut self, position: usize, remove: bool) {
        let index = 4 * self.ui.bookmarks_page + position;
        let Some(day) = self.bookmarks.get(index).map(|q| q.day) else {
            return;
        };
        if remove {
            self.bookmarks.remove(index);
            if self.ui.compare == Some(day) {
                self.ui.compare = None;
            }
            self.ui.bookmarks_page = self
                .ui
                .bookmarks_page
                .min(self.bookmarks.len().saturating_sub(1) / 4);
        } else {
            self.ui.compare = if self.ui.compare == Some(day) {
                None
            } else {
                Some(day)
            };
        }
    }
    pub fn draw(&self, p: &mut Canvas, f: &mut Type) {
        let u = &self.ui;
        let accent = TABS[u.tab].1;
        p.rect(0, 0, 1280, 800, DEEP);
        p.panel(52, 35, 52, 52, RAISED);
        for (j, h) in [12, 22, 17, 32].into_iter().enumerate() {
            p.rect(61 + j as i32 * 9, 76 - h, 6, h, accent);
        }
        f.draw(p, 122, 40, 32, PAPER, "市政觀測台");
        f.draw(p, 318, 51, 18, DIM, "日結紀錄與長期趨勢");
        if let Some(last) = self.daily.back() {
            f.draw(
                p,
                740,
                50,
                18,
                DIM,
                &format!("{} 收盤　共 {} 筆週樣本", date(last.day), self.weeks.len()),
            );
        }
        tag(p, f, (1108, 39, 102, 42), "返回", false, accent);
        for (i, &(name, color)) in TABS.iter().enumerate() {
            tag(
                p,
                f,
                (52 + 198 * i as i32, 108, 186, 46),
                name,
                u.tab == i,
                color,
            );
        }
        let Some(q) = self.current() else {
            p.panel(52, 188, 1176, 534, SURFACE);
            for (i, len) in [82, 134, 104, 182, 141].into_iter().enumerate() {
                p.panel(
                    547 + 39 * i as i32,
                    431 - len,
                    29,
                    len,
                    if i == 3 { accent } else { RULE },
                );
            }
            f.draw(p, 539, 473, 27, PAPER, "等待第一筆日結");
            f.draw(
                p,
                430,
                527,
                19,
                DIM,
                "返回城市並推進一天，即可查看本城的營運紀錄。",
            );
            return;
        };
        let metrics = &METRICS[u.tab];
        for (j, &(label, unit)) in metrics.iter().enumerate() {
            let y = 188 + 72 * j as i32;
            let selected = u.row == j;
            p.panel(52, y, 322, 62, if selected { RAISED } else { SURFACE });
            if selected {
                p.rect(52, y + 11, 5, 40, accent);
            }
            f.draw(
                p,
                72,
                y + 20,
                18,
                if selected { accent } else { DIM },
                label,
            );
            let num = q.data[u.tab][j];
            f.draw(
                p,
                191,
                y + 18,
                21,
                if num < 0 && num != UNKNOWN {
                    CORAL
                } else {
                    PAPER
                },
                &value(num, unit),
            );
        }
        p.panel(394, 178, 834, 436, SURFACE);
        let (label, unit) = metrics[u.row];
        f.draw(p, 422, 199, 23, PAPER, label);
        f.draw(p, 575, 202, 18, DIM, &date(q.day));
        for (i, name) in SPANS.iter().enumerate() {
            tag(
                p,
                f,
                (814 + 96 * i as i32, 196, 88, 40),
                name,
                u.window == i,
                accent,
            );
        }
        let rows = self.series();
        let current = q.data[u.tab][u.row];
        let comparison = u
            .compare
            .and_then(|d| self.bookmarks.iter().find(|v| v.day == d));
        let base = comparison.or_else(|| rows.iter().rev().copied().find(|v| v.day < q.day));
        f.draw(p, 422, 251, 30, accent, &value(current, unit));
        if let Some(other) = base {
            let old = other.data[u.tab][u.row];
            if current != UNKNOWN && old != UNKNOWN {
                let delta = current - old;
                let prefix = if delta > 0 { "+" } else { "" };
                let dif = if unit == "%" {
                    format!("{delta} 百分點")
                } else {
                    value(delta, unit)
                };
                let s = format!(
                    "較{} {prefix}{dif}　基準 {}",
                    date(other.day),
                    value(old, unit)
                );
                f.draw(p, 705, 262, 16, DIM, &s);
            }
        }
        self.chart(p, f, &rows, q, comparison);
        f.draw(
            p,
            422,
            570,
            16,
            DIM,
            if u.window == 3 {
                "每七天取樣，另列最近收盤。點曲線選日期。"
            } else {
                "每日收盤取樣。點曲線回看，再加入書籤作比較。"
            },
        );
        tag(p, f, (1042, 560, 154, 38), "回到最新", false, accent);
        let saved = self.bookmarks.iter().any(|v| v.day == q.day);
        f.draw(
            p,
            52,
            626,
            17,
            DIM,
            &format!(
                "書籤  {}/16　　點選日期作比較，再點取消。超過 16 筆會取代最舊的一筆。",
                self.bookmarks.len()
            ),
        );
        tag(
            p,
            f,
            (52, 667, 164, 48),
            if saved {
                "移除本日書籤"
            } else {
                "加入本日書籤"
            },
            false,
            accent,
        );
        tag(p, f, (237, 667, 50, 48), "<", false, accent);
        tag(p, f, (1168, 667, 50, 48), ">", false, accent);
        for j in 0..4 {
            let x = 302 + 216 * j as i32;
            let Some(mark) = self.bookmarks.get(u.bookmarks_page * 4 + j) else {
                p.panel(x, 660, 204, 59, SURFACE);
                f.draw(p, x + 84, 680, 15, MUTED, "空位");
                continue;
            };
            let active = u.compare == Some(mark.day);
            p.panel(x, 660, 204, 59, if active { accent } else { RAISED });
            let color = if active { DEEP } else { PAPER };
            f.draw(p, x + 12, 666, 16, color, &date(mark.day));
            f.draw(
                p,
                x + 12,
                691,
                15,
                color,
                &value(mark.data[u.tab][u.row], unit),
            );
            p.rect(x + 162, 670, 1, 39, if active { DEEP } else { RULE });
            p.line(x + 178, 684, x + 189, 695, color);
            p.line(x + 189, 684, x + 178, 695, color);
        }
        p.rect(52, 736, 1176, 1, RULE);
        f.draw(p, 52, 752, 17, DIM, NOTES[u.tab]);
        if let Some(a) = self.fiscal.assets.back() {
            f.draw(
                p,
                830,
                752,
                15,
                MUTED,
                &format!(
                    "{} 盤點　{} 項資產　{} 處附屬設施",
                    date(a.day),
                    compact(a.count),
                    compact(a.layers)
                ),
            );
        }
    }

    fn chart(
        &self,
        p: &mut Canvas,
        f: &mut Type,
        rows: &[&Frame],
        selected: &Frame,
        compare: Option<&Frame>,
    ) {
        let u = &self.ui;
        let (x, y, w, h) = PLOT;
        let accent = TABS[u.tab].1;
        let get = |q: &Frame| q.data[u.tab][u.row];
        let values = rows
            .iter()
            .copied()
            .chain(compare)
            .map(get)
            .filter(|&v| v != UNKNOWN);
        let Some(min) = values.clone().min() else {
            f.draw(p, 550, 400, 20, DIM, "尚無完整的開盤與收盤資料");
            return;
        };
        let max = values.max().unwrap();
        let span = max - min;
        let lo = if span == 0 { min - 1 } else { min };
        let hi = if span == 0 { max + 1 } else { max };
        let sy = |n: i64| y + h - ((n - lo) * i64::from(h) / (hi - lo)) as i32;
        let mut prev = None;
        for tick in 0..=4 {
            let v = lo + (hi - lo) * tick / 4;
            if prev == Some(v) {
                continue;
            }
            prev = Some(v);
            let r = sy(v);
            p.rect(x, r, w, 1, RULE);
            f.draw(p, 418, r - 9, 15, MUTED, &compact(v));
        }
        if lo < 0 && hi > 0 {
            p.rect(x, sy(0), w, 1, MUTED);
        }
        if let Some(mark) = compare
            && get(mark) != UNKNOWN
        {
            let yy = sy(get(mark));
            for xx in (x..x + w).step_by(11) {
                p.rect(xx, yy, 6, 2, GOLD);
            }
        }
        let mut last = None;
        for q in rows {
            let n = get(q);
            if n == UNKNOWN {
                last = None;
                continue;
            }
            let (cx, cy) = (chart_x(rows, q.day), sy(n));
            if let Some((px, py)) = last {
                for d in -1..=1 {
                    p.line(px, py + d, cx, cy + d, accent);
                }
            }
            if rows.len() <= 30 {
                p.ellipse(cx, cy, 3, 3, accent);
            }
            last = Some((cx, cy));
        }
        if get(selected) != UNKNOWN {
            let (cx, cy) = (chart_x(rows, selected.day), sy(get(selected)));
            p.rect(cx, y, 1, h, DIM);
            p.ellipse(cx, cy, 7, 7, PAPER);
            p.ellipse(cx, cy, 4, 4, accent);
        }
        let first = rows[0].day;
        let end = rows.last().unwrap().day;
        if first == end {
            f.draw(p, x + w / 2 - 33, y + h + 9, 15, MUTED, &date(end));
        } else {
            f.draw(p, x - 8, y + h + 9, 15, MUTED, &date(first));
            f.draw(p, x + w - 104, y + h + 9, 15, MUTED, &date(end));
        }
    }
}

// Portrait controls share all selections with the desktop. The chart and the
// four bookmarks reflow without scaling a desktop bitmap or hiding controls.
fn pair(i: usize, top: i32, height: i32) -> (i32, i32, i32, i32) {
    (
        10 + 188 * (i as i32 % 2),
        top + (height + 6) * (i as i32 / 2),
        182,
        height,
    )
}
fn category(i: usize) -> (i32, i32, i32, i32) {
    (10 + 125 * (i as i32 % 3), 70 + 48 * (i as i32 / 3), 120, 42)
}
fn period(i: usize) -> (i32, i32, i32, i32) {
    (10 + 94 * i as i32, 362, 88, 40)
}
fn phone_x(rows: &[&Frame], day: u32) -> i32 {
    72 + (chart_x(rows, day) - PLOT.0) * 288 / PLOT.2
}

impl Observatory {
    pub fn click_phone(&mut self, x: i32, y: i32) -> bool {
        if inside(x, y, (10, 12, 76, 44)) {
            return true;
        }
        for i in 0..TAB_COUNT {
            if inside(x, y, category(i)) {
                self.ui.tab = i;
                self.ui.row = 0;
                return false;
            }
        }
        if self.daily.is_empty() {
            return false;
        }
        for i in 0..ROWS {
            if inside(x, y, pair(i, 172, 56)) {
                self.ui.row = i;
                return false;
            }
        }
        for i in 0..4 {
            if inside(x, y, period(i)) {
                self.ui.window = i;
                self.ui.focus = None;
                return false;
            }
        }
        if inside(x, y, (52, 466, 326, 128)) {
            let rows = self.series();
            self.ui.focus = rows
                .iter()
                .min_by_key(|q| (phone_x(&rows, q.day) - x).abs())
                .map(|q| q.day);
        } else if inside(x, y, (10, 625, 132, 44)) {
            self.toggle_bookmark();
        } else if inside(x, y, (148, 625, 120, 44)) {
            self.ui.focus = None;
            self.ui.compare = None;
        } else if inside(x, y, (274, 625, 50, 44)) {
            self.ui.bookmarks_page = self.ui.bookmarks_page.saturating_sub(1);
        } else if inside(x, y, (330, 625, 50, 44)) {
            self.ui.bookmarks_page =
                (self.ui.bookmarks_page + 1).min(self.bookmarks.len().saturating_sub(1) / 4);
        }
        for j in 0..4 {
            let r = pair(j, 680, 52);
            if inside(x, y, r) {
                self.select_mark(j, x >= r.0 + 140);
                break;
            }
        }
        false
    }
    pub fn draw_phone(&self, p: &mut Canvas, f: &mut Type) {
        let u = &self.ui;
        let accent = TABS[u.tab].1;
        p.rect(0, 0, 390, 844, DEEP);
        tag(p, f, (10, 12, 76, 44), "返回", false, accent);
        f.draw(p, 102, 19, 23, PAPER, "市政觀測台");
        for (i, &(label, c)) in TABS.iter().enumerate() {
            tag(p, f, category(i), label, u.tab == i, c);
        }
        let Some(q) = self.current() else {
            p.panel(10, 172, 370, 390, SURFACE);
            for (i, h) in [45, 81, 53, 110, 87].into_iter().enumerate() {
                p.panel(
                    113 + i as i32 * 34,
                    356 - h,
                    24,
                    h,
                    if i == 3 { accent } else { RULE },
                );
            }
            f.draw(p, 109, 398, 23, PAPER, "等待第一筆日結");
            f.draw(
                p,
                38,
                445,
                16,
                DIM,
                "返回城市並推進一天，即可查看營運紀錄。",
            );
            return;
        };
        f.draw(p, 243, 24, 15, DIM, &date(q.day));
        for (j, &(name, unit)) in METRICS[u.tab].iter().enumerate() {
            let (x, y, w, h) = pair(j, 172, 56);
            let selected = u.row == j;
            let number = q.data[u.tab][j];
            p.panel(x, y, w, h, if selected { RAISED } else { SURFACE });
            if selected {
                p.rect(x, y + 9, 4, 38, accent);
            }
            f.draw(
                p,
                x + 13,
                y + 4,
                14,
                if selected { accent } else { DIM },
                name,
            );
            f.draw(
                p,
                x + 13,
                y + 24,
                20,
                if number < 0 && number != UNKNOWN {
                    CORAL
                } else {
                    PAPER
                },
                &value(number, unit),
            );
        }
        for (i, name) in SPANS.iter().enumerate() {
            tag(p, f, period(i), name, i == u.window, accent);
        }
        p.panel(10, 413, 370, 201, SURFACE);
        let (label, unit) = METRICS[u.tab][u.row];
        let get = |q: &Frame| q.data[u.tab][u.row];
        let rows = self.series();
        let mark = u
            .compare
            .and_then(|d| self.bookmarks.iter().find(|v| v.day == d));
        let base = mark.or_else(|| rows.iter().rev().copied().find(|v| v.day < q.day));
        f.draw(
            p,
            23,
            422,
            17,
            PAPER,
            &format!("{label}　{}", value(get(q), unit)),
        );
        if let Some(other) = base
            && get(q) != UNKNOWN
            && get(other) != UNKNOWN
        {
            let delta = get(q) - get(other);
            let unit = if unit == "%" { "百分點" } else { unit };
            f.draw(
                p,
                23,
                447,
                14,
                DIM,
                &format!(
                    "較{} {}{}",
                    date(other.day),
                    if delta > 0 { "+" } else { "" },
                    value(delta, unit)
                ),
            );
        }
        let values = rows
            .iter()
            .copied()
            .chain(mark)
            .map(get)
            .filter(|&v| v != UNKNOWN);
        if let Some(min) = values.clone().min() {
            let max = values.max().unwrap();
            let sy = |v: i64| {
                if max == min {
                    530
                } else {
                    581 - ((v - min) * 103 / (max - min)) as i32
                }
            };
            for n in [min, max] {
                let y = sy(n);
                p.rect(72, y, 288, 1, RULE);
                f.draw(p, 17, y - 7, 12, MUTED, &compact(n));
            }
            if min < 0 && max > 0 {
                p.rect(72, sy(0), 288, 1, MUTED);
            }
            if let Some(a) = mark
                && get(a) != UNKNOWN
            {
                for x in (72..360).step_by(10) {
                    p.rect(x, sy(get(a)), 5, 2, GOLD);
                }
            }
            let mut prior = None;
            for row in &rows {
                let v = get(row);
                if v == UNKNOWN {
                    prior = None;
                    continue;
                }
                let (x, y) = (phone_x(&rows, row.day), sy(v));
                if let Some((px, py)) = prior {
                    p.line(px, py, x, y, accent);
                    p.line(px, py + 1, x, y + 1, accent);
                }
                if rows.len() <= 30 {
                    p.ellipse(x, y, 2, 2, accent);
                }
                prior = Some((x, y));
            }
            if get(q) != UNKNOWN {
                let x = phone_x(&rows, q.day);
                p.rect(x, 474, 1, 110, DIM);
                p.ellipse(x, sy(get(q)), 5, 5, PAPER);
            }
            f.draw(p, 72, 590, 12, MUTED, &date(rows[0].day));
            if rows.len() > 1 {
                f.draw(p, 266, 590, 12, MUTED, &date(rows.last().unwrap().day));
            }
        } else {
            f.draw(p, 86, 514, 16, DIM, "尚無完整的開盤與收盤資料");
        }
        let saved = self.bookmarks.iter().any(|v| v.day == q.day);
        tag(
            p,
            f,
            (10, 625, 132, 44),
            if saved {
                "移除書籤"
            } else {
                "新增書籤"
            },
            false,
            accent,
        );
        tag(p, f, (148, 625, 120, 44), "回到最新", false, accent);
        tag(p, f, (274, 625, 50, 44), "<", false, accent);
        tag(p, f, (330, 625, 50, 44), ">", false, accent);
        for j in 0..4 {
            let (x, y, w, h) = pair(j, 680, 52);
            let Some(mark) = self.bookmarks.get(4 * u.bookmarks_page + j) else {
                p.panel(x, y, w, h, SURFACE);
                f.draw(p, x + 73, y + 17, 14, MUTED, "空位");
                continue;
            };
            let active = u.compare == Some(mark.day);
            let c = if active { DEEP } else { PAPER };
            p.panel(x, y, w, h, if active { accent } else { RAISED });
            f.draw(p, x + 10, y + 4, 14, c, &date(mark.day));
            f.draw(p, x + 10, y + 26, 14, c, &value(get(mark), unit));
            p.rect(x + 139, y + 7, 1, 38, if active { DEEP } else { RULE });
            p.line(x + 155, y + 20, x + 167, y + 32, c);
            p.line(x + 167, y + 20, x + 155, y + 32, c);
        }
        f.draw(
            p,
            11,
            800,
            14,
            DIM,
            &format!(
                "書籤 {}/16　點曲線選日，點書籤與該日比較",
                self.bookmarks.len()
            ),
        );
        f.draw(
            p,
            11,
            822,
            12,
            MUTED,
            [
                "日結含施工、獎勵與預算差額。",
                "住宅按建物計數。",
                "乘車人次取自運行中的路線。",
                "企業接通率僅計水電。",
                "出口僅計糧食與工業品。",
                "重置價每 14 天盤點，日維護為估算。",
            ][u.tab],
        );
    }
}
