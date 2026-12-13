//! Portrait council for the 390 × 844 logical viewport.
//! Navigation and hit testing use the same rows. All decisions go through
//! the desktop panel's action helpers or the council simulation itself.
use super::*;

const TECH_TOP: i32 = 258;
const POLICY_TOP: i32 = 270;
const LIST_TOP: i32 = 237;
const OFFER_TOP: i32 = 267;
const SPECIALTY_TOP: i32 = 198;

impl Ui<'_> {
    fn tap(&mut self, x: i32, y: i32, w: i32, label: &str, selected: bool) {
        self.0
            .panel(x, y, w, 40, if selected { MINT } else { BUTTON });
        let units: i32 = label
            .chars()
            .map(|c| if c.is_ascii() { 8 } else { 15 })
            .sum();
        self.text(
            x + ((w - units) / 2).max(4),
            y + 10,
            15,
            if selected { INK } else { TEXT },
            label,
        );
    }

    fn lines(&mut self, x: i32, y: i32, color: u32, text: &str) {
        let mut line = String::new();
        let mut width = 0;
        let mut row = 0;
        for c in text.chars() {
            let advance = if c.is_ascii() { 9 } else { 14 };
            if width + advance > 348 {
                self.text(x, y + row * 20, 14, color, &line);
                line.clear();
                width = 0;
                row += 1;
                if row == 2 {
                    return;
                }
            }
            line.push(c);
            width += advance;
        }
        self.text(x, y + row * 20, 14, color, line);
    }
}

impl Council {
    pub fn click_phone(&mut self, x: i32, y: i32, t: &mut Town, s: &Stats) -> bool {
        let previous = self.ui.arm.take();
        if (6..94).contains(&x) && (6..55).contains(&y) {
            return true;
        }
        if let Some(row) = slot(y, 86, 44, 40, 2)
            && let Some(col) = slot(x, 10, 124, 120, 3)
        {
            self.select_tab(row * 3 + col);
            return false;
        }
        if !(10..380).contains(&x) || !(178..760).contains(&y) {
            return false;
        }
        match self.ui.tab {
            0 => {
                if (182..222).contains(&y)
                    && let Some(route) = slot(x, 10, 94, 88, 4)
                {
                    self.ui.route = route;
                } else if let Some(row) = slot(y, TECH_TOP, 55, 52, 9) {
                    self.choose_research(row, t);
                }
            }
            1 => {
                let (_, first, end) = SECTIONS[self.ui.page];
                if let Some(row) = slot(y, 181, 43, 40, 2)
                    && let Some(col) = slot(x, 10, 53, 50, 7)
                {
                    let section = row * 7 + col;
                    if section < SECTIONS.len() {
                        self.ui.page = section;
                        self.ui.note.clear();
                    }
                } else if let Some(i) = slot(y, POLICY_TOP, 49, 46, end - first) {
                    let key = (first + i) as u8;
                    let spec = &PROGRAMS[usize::from(key)];
                    if x < 278 {
                        self.ui.note = format!(
                            "{}　啟動 $ {}　全額日費 $ {}　執行 {} 個工作日，生效後第 {} 天初次覆核。",
                            spec.name, spec.fee, spec.daily, spec.days, spec.checks[0]
                        );
                    } else if (y - POLICY_TOP) % 49 >= 3 && (y - POLICY_TOP) % 49 < 43 && x < 376 {
                        let tax = key < 3 && self.plans.get(&key).is_none_or(|p| p.live != 0);
                        if !tax || !(325..329).contains(&x) {
                            self.commission_plan(key, if x < 325 { -10 } else { 10 }, t, s);
                        }
                    }
                }
            }
            2 | 5 => {
                let review = self.ui.tab == 2;
                let len = if review {
                    self.plans.len()
                } else {
                    self.history.len()
                };
                if (182..222).contains(&y) && x >= 258 && review {
                    self.ui.interactions = !self.ui.interactions;
                } else if !self.ui.interactions {
                    if (182..222).contains(&y) {
                        if x < 88 {
                            self.ui.review = self.ui.review.saturating_sub(1);
                        }
                        if (168..246).contains(&x) && (self.ui.review + 1) * 9 < len {
                            self.ui.review += 1;
                        }
                    } else if review
                        && let Some(i) = slot(y, LIST_TOP + 7, 57, 40, 9)
                        && let Some(a) = slot(x, 199, 60, 56, 3)
                        && let Some(&key) = self.plans.keys().nth(self.ui.review * 9 + i)
                    {
                        self.decide(key, a as u8, t.day);
                        self.ui.review = self.ui.review.min(self.plans.len().saturating_sub(1) / 9);
                    }
                }
            }
            3 => {
                if self.commission.is_some() {
                    if (184..363).contains(&x) && (439..479).contains(&y) {
                        self.abandon(previous, t.day);
                    }
                } else if (230..363).contains(&x)
                    && let Some(i) = slot(y, OFFER_TOP + 70, 149, 40, 3)
                {
                    self.accept(i, t, s);
                }
            }
            4 => {
                if (204..363).contains(&x)
                    && let Some(k) = slot(y, SPECIALTY_TOP + 77, 137, 40, 4)
                {
                    self.choose_specialty(k, previous, t, s);
                }
            }
            _ => {}
        }
        self.sync(t);
        false
    }

    pub fn draw_phone(&self, p: &mut Canvas, f: &mut Type, t: &Town, s: &Stats) {
        p.rect(0, 0, 390, 844, INK);
        let mut u = Ui(p, f);
        u.tap(10, 10, 80, "返回", false);
        u.text(105, 17, 21, TEXT, "市政議會");
        u.text(226, 20, 15, GOLD, format!("第 {} 天", t.day));
        u.text(
            12,
            58,
            14,
            MUTED,
            format!("城市 {} 級　人口 {}　市庫 $ {}", s.rank, s.pop, t.cash),
        );
        for (i, label) in TABS.iter().enumerate() {
            u.tap(
                10 + 124 * (i % 3) as i32,
                86 + 44 * (i / 3) as i32,
                120,
                label,
                i == self.ui.tab,
            );
        }
        let policy_hint;
        let hint = match self.ui.tab {
            0 => {
                self.phone_research(&mut u, t);
                "點研究列啟動或切換。有進度可免費續研。每條路線第 4 階只能選一項。"
            }
            1 => {
                self.phone_plans(&mut u);
                policy_hint = format!(
                    "公職到位率 {:.1}%　政策日費 ${}。專案從 35% 起計費。點項目查看全額與覆核日。",
                    s.market.public_staff_fill.unwrap_or(0.78) * 100.,
                    t.policy.daily_cost
                );
                policy_hint.as_str()
            }
            2 if self.ui.interactions => {
                self.phone_pairs(&mut u);
                "兩項同時推行時會標為並行。提示只供參考，不重複計算效果。"
            }
            2 => {
                self.phone_records(&mut u, false);
                "保留會停止自動覆核。延長會在 30 天後再評估。撤回會恢復原設定。"
            }
            3 => {
                self.phone_commissions(&mut u, t, s);
                "一般模式城市 3 級且人口超過 50 人可接案。連續天數中斷歸零，庫存到期驗收。"
            }
            4 => {
                self.phone_specialties(&mut u, t, s);
                "一般模式城市 9 級可選。專精須按兩次確認，決定後無法更改。"
            }
            _ => {
                self.phone_records(&mut u, true);
                "議會保留最近 32 筆研究、政策和委託紀錄。"
            }
        };
        u.0.panel(10, 766, 370, 68, CARD);
        if self.ui.note.is_empty() {
            u.lines(21, 778, MUTED, hint);
        } else {
            u.lines(21, 778, GOLD, &self.ui.note);
        }
    }

    fn phone_research(&self, u: &mut Ui<'_>, t: &Town) {
        for (i, name) in ROUTES.iter().enumerate() {
            u.tap(10 + 94 * i as i32, 182, 88, name, self.ui.route == i);
        }
        let current = self.active.map_or("未指定", |i| TECH[usize::from(i)].0);
        u.text(
            14,
            230,
            14,
            GOLD,
            format!(
                "研究 {}　每日 +{} 點　已完成 {} / 32",
                current,
                self.speed(),
                self.learned()
            ),
        );
        for (j, &target) in POINTS.iter().enumerate() {
            let k = self.ui.route * 9 + j;
            let (id, name, effect) = TECH[k];
            let y = TECH_TOP + j as i32 * 55;
            let done = self.done(k);
            let active = self.active == Some(k as u8);
            let points = self.points(k);
            let status = if done {
                "已完成".into()
            } else if active {
                "研究中".into()
            } else if let Err(reason) = self.prerequisite(k) {
                reason.to_owned()
            } else if points > 0 {
                "續研".into()
            } else if t.sandbox {
                "免費".into()
            } else {
                format!("$ {}", COST[j])
            };
            u.0.panel(10, y, 370, 52, if active { BUTTON } else { CARD });
            u.text(
                19,
                y + 4,
                15,
                if done || active { MINT } else { TEXT },
                format!("{id}  {name}"),
            );
            u.text(164, y + 5, 13, MUTED, format!("{points}/{target}"));
            u.text(241, y + 4, 14, if done { MINT } else { GOLD }, status);
            u.text(19, y + 26, 13, MUTED, effect);
            if points > 0 {
                u.bar(10, y + 47, 370, points.into(), target.into());
            }
        }
    }

    fn phone_plans(&self, u: &mut Ui<'_>) {
        for (i, (name, _, _)) in SECTIONS.iter().enumerate() {
            u.tap(
                10 + 53 * (i % 7) as i32,
                181 + 43 * (i / 7) as i32,
                50,
                name,
                self.ui.page == i,
            );
        }
        let (_, first, end) = SECTIONS[self.ui.page];
        for (i, spec) in PROGRAMS[first..end].iter().enumerate() {
            let key = (first + i) as u8;
            let y = POLICY_TOP + 49 * i as i32;
            let plan = self.plans.get(&key);
            let pending = plan.is_some_and(|p| p.live == 0);
            let current = self.setting(key);
            u.0.panel(10, y, 370, 46, CARD);
            u.text(18, y + 3, 14, TEXT, spec.name);
            u.text(
                144,
                y + 4,
                12,
                GOLD,
                format!("$ {}　全額/日 {}", spec.fee, spec.daily),
            );
            let effect = if key < 3 {
                format!(
                    "現況 {current}%　提案 {}%",
                    plan.map_or(current, |p| p.target)
                )
            } else {
                plan.and_then(|p| p.deployment())
                    .unwrap_or_else(|| spec.benefit.to_owned())
            };
            u.text(18, y + 24, 13, MUTED, effect);
            if key < 3 && !pending {
                u.tap(278, y + 3, 47, "−10", false);
                u.tap(329, y + 3, 47, "+10", false);
            } else {
                let status = match plan {
                    Some(p) if pending => format!("取消 {}%", p.percent(spec)),
                    _ if current == 0 => "啟動".into(),
                    _ if key < 29 => "停用".into(),
                    _ => "撤回".into(),
                };
                u.tap(278, y + 3, 98, &status, current != 0);
            }
        }
    }

    fn phone_pairs(&self, u: &mut Ui<'_>) {
        u.text(15, 194, 15, MUTED, "配套與衝突");
        u.tap(258, 182, 122, "返回清單", true);
        for (i, &(a, b, kind, msg)) in INTERACTIONS.iter().enumerate() {
            let y = LIST_TOP + i as i32 * 57;
            let involved = |key| {
                self.plans
                    .get(&key)
                    .is_some_and(|p| p.target > 0 || self.setting(key) != 0)
            };
            let live = involved(a) && involved(b);
            let left = PROGRAMS[usize::from(a)].name;
            let right = PROGRAMS[usize::from(b)].name;
            u.0.panel(10, y, 370, 54, CARD);
            u.text(
                17,
                y + 4,
                14,
                if live { MINT } else { TEXT },
                format!("{left} × {right}"),
            );
            u.text(
                296,
                y + 4,
                13,
                GOLD,
                if live {
                    format!("並行 {kind}")
                } else {
                    kind.into()
                },
            );
            u.text(17, y + 28, 12, MUTED, msg);
        }
    }

    fn phone_records(&self, u: &mut Ui<'_>, history: bool) {
        let len = if history {
            self.history.len()
        } else {
            self.plans.len()
        };
        u.tap(10, 182, 78, "上頁", false);
        u.tap(168, 182, 78, "下頁", false);
        u.text(
            99,
            193,
            14,
            TEXT,
            format!("{} / {}", self.ui.review + 1, len.div_ceil(9).max(1)),
        );
        if !history {
            u.tap(258, 182, 122, "相互影響", false);
        }
        if len == 0 {
            u.text(16, 260, 16, MUTED, "目前沒有紀錄");
        }
        let start = self.ui.review * 9;
        if history {
            for (i, msg) in self.history.iter().rev().skip(start).take(9).enumerate() {
                let y = LIST_TOP + i as i32 * 57;
                u.0.panel(10, y, 370, 54, CARD);
                u.lines(19, y + 6, TEXT, msg);
            }
            return;
        }
        for (i, (&key, plan)) in self.plans.iter().skip(start).take(9).enumerate() {
            let y = LIST_TOP + 57 * i as i32;
            let spec = &PROGRAMS[usize::from(key)];
            u.0.panel(10, y, 370, 54, CARD);
            u.text(16, y + 4, 14, TEXT, spec.name);
            if plan.live == 0 {
                u.text(16, y + 27, 13, MINT, plan.status(spec));
                u.bar(130, y + 32, 145, plan.percent(spec), 100);
                u.tap(319, y + 7, 56, "取消", false);
            } else {
                let status = if plan.next > 0 {
                    format!("{}　日 {}", plan.status(spec), plan.next)
                } else {
                    format!(
                        "{}　{}{:+}",
                        plan.status(spec),
                        spec.metric.label(),
                        plan.delta
                    )
                };
                u.text(16, y + 27, 12, MINT, status);
                for (j, label) in ["保留", "延長", "撤回"].iter().enumerate() {
                    u.tap(199 + 60 * j as i32, y + 7, 56, label, false);
                }
            }
        }
    }

    fn phone_commissions(&self, u: &mut Ui<'_>, t: &Town, s: &Stats) {
        u.text(
            14,
            183,
            15,
            TEXT,
            format!(
                "第 {} 輪　已完成 {} / 11 種",
                self.round.saturating_add(1),
                self.completed.count_ones()
            ),
        );
        u.text(
            14,
            209,
            14,
            MUTED,
            format!("運量 {}　糧食出口 $ {}", self.riders, self.trade_today[0]),
        );
        u.text(
            14,
            231,
            14,
            MUTED,
            format!(
                "造船用鋼 {}　鋼材 {}　燃料 {}",
                self.trade_today[1], t.steel, t.fuel
            ),
        );
        if let Some(c) = self.commission {
            let job = &JOBS[usize::from(c.index)];
            let due = c.start.saturating_add(job.term);
            u.0.panel(10, OFFER_TOP, 370, 233, CARD);
            u.text(21, 284, 17, TEXT, job.name);
            u.text(
                21,
                321,
                15,
                GOLD,
                format!(
                    "獎勵 $ {}　到期日 {}　還有 {} 天",
                    job.bonus,
                    due,
                    due.saturating_sub(t.day)
                ),
            );
            u.text(
                21,
                364,
                16,
                MINT,
                format!("進度 {} / {}", c.progress, job.target),
            );
            u.bar(21, 401, 338, c.progress, job.target);
            u.tap(
                184,
                439,
                179,
                if self.ui.arm == Some(10) {
                    "確認放棄"
                } else {
                    "放棄委託"
                },
                false,
            );
            return;
        }
        let eligible = !t.sandbox && s.rank >= 3 && s.pop > 50;
        for (i, index) in self.offers(t.seed, s.rank).into_iter().enumerate() {
            let y = OFFER_TOP + i as i32 * 149;
            let job = &JOBS[usize::from(index)];
            u.0.panel(10, y, 370, 132, CARD);
            u.text(21, y + 15, 17, TEXT, job.name);
            u.text(21, y + 48, 15, MUTED, format!("須在 {} 天內完成", job.term));
            u.text(21, y + 80, 17, GOLD, format!("獎勵 $ {}", job.bonus));
            u.tap(
                230,
                y + 70,
                133,
                if eligible {
                    "承接委託"
                } else {
                    "尚未開放"
                },
                eligible,
            );
        }
    }

    fn phone_specialties(&self, u: &mut Ui<'_>, t: &Town, s: &Stats) {
        for (i, &(name, effect)) in SPECIALTIES.iter().enumerate() {
            let y = SPECIALTY_TOP + 137 * i as i32;
            let selected = self.specialty == Some(i as u8);
            let armed = self.ui.arm == Some(i as u8);
            u.0.panel(10, y, 370, 127, CARD);
            u.text(21, y + 8, 17, if selected { MINT } else { TEXT }, name);
            u.lines(21, y + 32, MUTED, effect);
            let caption = if selected {
                "已選定"
            } else if self.specialty.is_some() {
                "已鎖定"
            } else if armed {
                "確認永久選定"
            } else if t.sandbox || s.rank < 9 {
                "尚未開放"
            } else {
                "選擇此方向"
            };
            u.tap(204, y + 77, 159, caption, armed || selected);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_declarations_and_pair_view_hit_testing() {
        let mut t = Town::blank();
        let s = t.stats();
        let mut c = Council::default();
        assert!(!c.click_phone(84, TECH_TOP + 15, &mut t, &s));
        assert_eq!(c.active, Some(0));
        c.click_phone(194, 106, &mut t, &s);
        c.click_phone(355, POLICY_TOP + 22, &mut t, &s);
        assert_eq!(c.plans[&0].target, 110);
        c.click_phone(318, 106, &mut t, &s);
        c.click_phone(312, 207, &mut t, &s);
        c.click_phone(346, LIST_TOP + 23, &mut t, &s);
        assert!(c.plans.contains_key(&0));
        c.click_phone(312, 207, &mut t, &s);
        c.click_phone(346, LIST_TOP + 23, &mut t, &s);
        assert!(c.plans.is_empty());
        assert!(c.click_phone(45, 29, &mut t, &s));
    }

    #[test]
    fn portrait_confirmations_and_last_programme_are_accessible() {
        let mut t = Town::blank();
        let mut s = t.stats();
        s.pop = 101;
        s.rank = 9;
        t.cash = 15_000;
        let mut c = Council::default();
        c.click_phone(194, 106, &mut t, &s);
        c.click_phone(302, 245, &mut t, &s);
        assert_eq!(c.ui.page, 12);
        c.click_phone(323, POLICY_TOP + 5 * 49 + 22, &mut t, &s);
        assert!(c.plans.contains_key(&107));
        c.click_phone(70, 150, &mut t, &s);
        c.click_phone(287, OFFER_TOP + 90, &mut t, &s);
        assert!(c.commission.is_some());
        c.click_phone(270, 459, &mut t, &s);
        assert!(c.commission.is_some());
        c.click_phone(270, 459, &mut t, &s);
        assert!(c.commission.is_none());
        c.click_phone(194, 150, &mut t, &s);
        c.click_phone(250, SPECIALTY_TOP + 3 * 137 + 90, &mut t, &s);
        assert!(c.specialty.is_none());
        c.click_phone(250, SPECIALTY_TOP + 3 * 137 + 90, &mut t, &s);
        assert_eq!(c.specialty, Some(3));
        c.click_phone(318, 150, &mut t, &s);
        assert_eq!(c.ui.tab, 5);
        assert!(c.valid());
    }
}
