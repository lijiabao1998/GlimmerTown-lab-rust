//! Portrait controls share the action handlers and state of the desktop ledger.
use super::*;

fn tap(x: i32, y: i32, a: i32, b: i32, w: i32) -> bool {
    (a..a + w).contains(&x) && (b..b + 40).contains(&y)
}
fn short(value: &str, n: usize) -> String {
    if value.chars().count() <= n {
        value.into()
    } else {
        format!("{}…", value.chars().take(n - 1).collect::<String>())
    }
}
impl Ledger {
    pub fn click_phone(&mut self, x: i32, y: i32, l: &mut Life, t: &mut Town) -> bool {
        if tap(x, y, 10, 12, 86) {
            if self.tab <= 1 && self.person.is_some() {
                self.person = None;
                self.history = 0;
                return false;
            }
            return true;
        }
        if (60..103).contains(&y)
            && let Some(tab) = slot(x, 9, 94, 4)
        {
            self.open(tab as u8, None);
            return false;
        }
        if self.tab == 3 {
            if tap(x, y, 10, 794, 368) {
                return self.click(875, 114, l, t);
            }
            if self.journey.is_some() {
                return false;
            }
        }
        if self.tab == 2 {
            if (112..155).contains(&y)
                && let Some(i) = slot(x, 9, 94, 4)
            {
                return self.click(80 + 166 * i as i32, 173, l, t);
            }
            if tap(x, y, 232, 161, 148) {
                return self.click(1100, 169, l, t);
            }
            let n = l.network.lines.len();
            if n == 0 {
                return false;
            }
            if (161..201).contains(&y) && (9..223).contains(&x) {
                let dir = if x < 114 { n - 1 } else { 1 };
                l.network.focus = (l.network.focus + dir) % n;
                self.page = l.network.focus / ROWS;
                self.confirm = false;
                self.message.clear();
                return false;
            }
            if let (Some(row), Some(col)) = (slot(y, 399, 46, 8), slot(x, 9, 188, 2)) {
                let action = row * 2 + col;
                return self.click(
                    556 + (action % 4) as i32 * 166,
                    466 + (action / 4) as i32 * 47,
                    l,
                    t,
                );
            }
            return false;
        }
        if self.tab <= 1 && self.person.is_some() {
            if tap(x, y, 258, 116, 122) {
                return self.click(1138, 252, l, t);
            }
            if tap(x, y, 10, 733, 113) {
                return self.click(675, 660, l, t);
            }
            if tap(x, y, 264, 733, 115) {
                return self.click(986, 660, l, t);
            }
            if tap(x, y, 137, 733, 115) {
                return self.click(1150, 660, l, t);
            }
            return false;
        }
        if tap(x, y, 10, 743, 114) {
            return self.click(97, 660, l, t);
        }
        if tap(x, y, 267, 743, 114) {
            return self.click(399, 660, l, t);
        }
        if self.tab <= 1 {
            if (115..157).contains(&y) {
                if self.tab == 1 {
                    self.filter =
                        (self.filter + if x < 190 { FILTERS.len() - 1 } else { 1 }) % FILTERS.len();
                } else {
                    self.cell = None;
                }
                self.page = 0;
            } else if let Some(row) = slot(y, 177, 60, ROWS) {
                self.person = self.roster(l).get(self.page * ROWS + row).copied();
                self.history = 0;
            }
        }
        false
    }
    pub fn draw_phone(&self, p: &mut Canvas, f: &mut Type, l: &Life, t: &Town, s: &Stats) {
        p.rgb.fill(INK);
        let mut u = Ui(p, f);
        u.btn(10, 12, 86, "‹ 返回", false);
        u.text(113, 17, 21, TEXT, TABS[self.tab as usize]);
        u.text(260, 20, 15, MUTED, format!("第 {} 天", t.day));
        for (i, name) in ["市民", "事件", "交通", "設施"].iter().enumerate() {
            u.btn(9 + i as i32 * 94, 62, 89, name, self.tab as usize == i);
        }
        if self.tab == 3 {
            u.btn(
                10,
                794,
                368,
                if self.journey.is_some() {
                    "返回設施"
                } else {
                    "通勤與生活旅次"
                },
                self.journey.is_some(),
            );
            if let Some(report) = &self.journey {
                report.draw(&mut u, true);
                return;
            }
        }
        if self.tab == 2 {
            self.phone_lines(&mut u, l, t);
            return;
        }
        if self.tab <= 1
            && let Some(r) = l.people.iter().find(|p| Some(p.id) == self.person)
        {
            u.0.panel(9, 106, 372, 126, PANEL);
            u.text(20, 118, 22, TEXT, format!("{}  {} 歲", r.name, r.age));
            if r.departed.is_none() {
                let on = self.tracked == Some(r.id);
                u.btn(258, 116, 116, if on { "停止跟隨" } else { "跟隨市民" }, on);
            }
            u.text(
                20,
                160,
                16,
                MINT,
                format!(
                    "{}  {}    住宅 {}",
                    r.status(),
                    r.profession,
                    xy(r.home, t.n)
                ),
            );
            u.text(
                20,
                193,
                15,
                MUTED,
                if let Some(w) = r.work {
                    format!("工作 {}    通勤 {} 格", xy(w, t.n), r.commute.len())
                } else if let Some(day) = r.departed {
                    format!("第 {day} 天結束紀錄")
                } else {
                    "目前沒有工作地點".into()
                },
            );
            let page = self.history.min(r.log.len().saturating_sub(1) / 7);
            for (i, e) in r.log.iter().rev().skip(page * 7).take(7).enumerate() {
                let y = 240 + i as i32 * 68;
                u.0.panel(9, y, 372, 62, if i % 2 == 0 { PANEL } else { BUTTON });
                u.text(
                    20,
                    y + 5,
                    15,
                    GOLD,
                    format!("第 {} 天    {}", e.day, e.kind.label()),
                );
                u.text(20, y + 31, 16, TEXT, short(&e.detail, 21));
            }
            u.btn(10, 733, 113, "較新紀錄", false);
            u.btn(137, 733, 115, "回到清單", false);
            u.btn(264, 733, 115, "較早紀錄", false);
            u.text(
                18,
                791,
                16,
                MUTED,
                format!(
                    "履歷共 {} 筆    第 {} 頁   {}",
                    r.log.len(),
                    page + 1,
                    self.message
                ),
            );
            return;
        }
        let len = if self.tab == 3 {
            for (i, (name, v)) in [
                ("健康", s.health),
                ("教育", s.education),
                ("安全", s.safety),
                ("幸福", s.happy),
                ("污染", s.pollution),
                ("交通", s.traffic),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 15 + (i % 3) as i32 * 124;
                let y = 114 + (i / 3) as i32 * 55;
                u.text(x, y, 15, TEXT, format!("{name}   {v}%"));
                u.meter(x, y + 28, 105, v, if i >= 4 { GOLD } else { MINT });
            }
            u.text(
                15,
                225,
                15,
                MUTED,
                format!("糧食 {}    商品 {}    廢棄物 {}", t.food, t.goods, t.waste),
            );
            u.text(
                15,
                256,
                15,
                MUTED,
                "設施名稱                   連接／總數       第一處",
            );
            let items = facilities(t, s);
            for (i, (name, g)) in items.iter().skip(self.page * ROWS).take(ROWS).enumerate() {
                let y = 286 + i as i32 * 49;
                u.0.panel(9, y, 372, 44, PANEL);
                u.text(18, y + 10, 15, TEXT, short(name, 10));
                u.text(184, y + 10, 15, MINT, format!("{}/{}", g.linked, g.total));
                u.text(284, y + 10, 14, MUTED, xy(g.first, t.n));
            }
            items.len()
        } else {
            let ids = self.roster(l);
            if self.tab == 0 {
                let target = self.cell.map_or_else(|| "全城".into(), |i| xy(i, t.n));
                u.text(
                    16,
                    121,
                    17,
                    MINT,
                    format!("{target}   取樣 {} 人", ids.len()),
                );
                u.btn(262, 115, 117, "全部住宅", false);
            } else {
                u.btn(9, 115, 179, "‹  上一類", false);
                u.btn(
                    198,
                    115,
                    181,
                    format!(
                        "{}   ›",
                        FILTERS[self.filter].map_or("全部事件", Event::label)
                    ),
                    true,
                );
            }
            if ids.is_empty() {
                u.text(
                    17,
                    214,
                    17,
                    MUTED,
                    if self.tab == 1 {
                        "這個分類還沒有事件。"
                    } else {
                        "尚未取樣到居民。"
                    },
                );
            }
            let events: Vec<_> = l
                .feed
                .iter()
                .rev()
                .filter(|r| FILTERS[self.filter].is_none_or(|k| r.kind == k))
                .collect();
            for (j, &id) in ids.iter().enumerate().skip(self.page * ROWS).take(ROWS) {
                let Some(r) = l.people.iter().find(|p| p.id == id) else {
                    continue;
                };
                let y = 177 + (j % ROWS) as i32 * 60;
                u.0.panel(9, y, 372, 55, if j % 2 == 0 { PANEL } else { BUTTON });
                if self.tab == 1 {
                    let e = events[j];
                    u.text(
                        20,
                        y + 4,
                        16,
                        GOLD,
                        format!("第 {} 天   {}    {}", e.day, r.name, e.kind.label()),
                    );
                    u.text(20, y + 28, 15, TEXT, short(&e.detail, 22));
                } else {
                    u.text(
                        20,
                        y + 14,
                        18,
                        if self.tracked == Some(id) { GOLD } else { TEXT },
                        &r.name,
                    );
                    u.text(
                        108,
                        y + 14,
                        16,
                        MINT,
                        format!("{} 歲   {}", r.age, r.status()),
                    );
                    u.text(238, y + 14, 16, MUTED, xy(r.home, t.n));
                    u.text(357, y + 14, 16, TEXT, "›");
                }
            }
            ids.len()
        };
        u.btn(10, 743, 114, "上一頁", false);
        u.btn(267, 743, 114, "下一頁", false);
        u.text(
            152,
            750,
            17,
            TEXT,
            format!("{} / {} 頁", self.page + 1, len.div_ceil(ROWS).max(1)),
        );
        u.text(
            16,
            800,
            15,
            MUTED,
            if self.tab == 3 {
                ""
            } else {
                "點選姓名或事件開啟個人履歷"
            },
        );
    }
    fn phone_lines(&self, u: &mut Ui<'_>, l: &Life, t: &Town) {
        for (i, name) in ["＋公車", "＋輕軌", "＋鐵路", "＋地鐵"].iter().enumerate() {
            u.btn(9 + i as i32 * 94, 112, 89, name, false);
        }
        u.btn(9, 161, 99, "‹ 上一線", false);
        u.btn(118, 161, 102, "下一線 ›", false);
        u.btn(232, 161, 148, "自動規劃地鐵", false);
        if let Some(r) = l.network.lines.get(l.network.focus) {
            u.0.panel(9, 209, 372, 179, PANEL);
            u.text(
                20,
                218,
                17,
                GOLD,
                format!(
                    "{}   {}   {}   {} 站   收支 {:+}",
                    r.label(),
                    r.mode.name(),
                    r.status(),
                    r.stations.len(),
                    r.net
                ),
            );
            u.text(
                20,
                250,
                15,
                TEXT,
                format!(
                    "{} 輛   班距 {} 分   準點 {}%    機廠 {}/{}",
                    r.fleet, r.interval, r.punctuality, r.requested, r.depot
                ),
            );
            for (i, time) in TIMES.iter().enumerate() {
                let x = 18 + i as i32 * 91;
                u.text(x, 282, 14, MUTED, time);
                u.text(x, 304, 14, TEXT, format!("{}/{}", r.riders[i], r.cap[i]));
                u.meter(
                    x,
                    328,
                    78,
                    r.demand[i] * 100 / r.cap[i].max(1),
                    if r.demand[i] > r.cap[i] { RED } else { MINT },
                );
            }
            if let (Some(&a), Some(&b)) = (r.stops.first(), r.stops.last()) {
                u.text(
                    20,
                    349,
                    15,
                    MUTED,
                    format!("{} → {}    {} 格", xy(a, t.n), xy(b, t.n), r.path.len()),
                );
            }
            for (i, label) in self.route_labels(r).iter().enumerate() {
                u.btn(
                    9 + (i % 2) as i32 * 188,
                    399 + (i / 2) as i32 * 46,
                    181,
                    label,
                    (!r.built && i == 9) || (self.confirm && i == 15),
                );
            }
        } else {
            u.text(20, 238, 18, MUTED, "新增路線，再回地圖選站。");
        }
        let note = if self.message.is_empty() {
            "選好站點後，回到這裡調整班表及票價。"
        } else {
            &self.message
        };
        for (i, part) in note
            .chars()
            .collect::<Vec<_>>()
            .chunks(22)
            .take(2)
            .enumerate()
        {
            u.text(
                15,
                775 + i as i32 * 25,
                15,
                GOLD,
                part.iter().collect::<String>(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portrait_ledger_drills_down_then_tracks_and_manages_a_route() {
        let mut t = Town::new();
        let mut l = Life::default();
        l.tick(&t, &t.stats());
        let mut ui = Ledger::default();
        ui.click_phone(82, 198, &mut l, &mut t);
        assert_eq!(ui.person, Some(l.people[0].id));
        assert!(ui.click_phone(290, 124, &mut l, &mut t));
        assert!(ui.follow(&l, 0.).is_some());
        ui.open(2, None);
        ui.click_phone(320, 127, &mut l, &mut t);
        assert_eq!(l.network.lines[0].mode, Mode::Metro);
        assert!(ui.click_phone(38, 24, &mut l, &mut t));
    }
}
