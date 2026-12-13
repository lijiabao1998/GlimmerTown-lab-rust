use super::contracts::JOBS;
use super::programs::{PROGRAMS, SECTIONS};
use super::*;
use crate::canvas::{Canvas, Type, mix};

const INK: u32 = 0x101b32;
const CARD: u32 = 0x1b2c47;
const BUTTON: u32 = 0x2c4361;
const TEXT: u32 = 0xf3f5f4;
const MUTED: u32 = 0xb0c6dd;
const MINT: u32 = 0x73e1c5;
const GOLD: u32 = 0xffd585;
const TABS: [&str; 6] = [
    "科技研究",
    "政策提案",
    "執行與覆核",
    "市政委託",
    "城市專精",
    "議事紀錄",
];

// T793 policy pairs are advisory. Do not count their effects twice.
const INTERACTIONS: [(u8, u8, &str, &str); 9] = [
    (
        25,
        26,
        "相輔",
        "步行環境和停車管理一起改善，可減少汽車依賴。",
    ),
    (7, 14, "相輔", "減免車資並簡化轉乘，可吸引更多人搭車。"),
    (7, 30, "配套", "搭車人數增加，需檢查公車走廊與車隊運能。"),
    (11, 3, "抵觸", "夜市的營業時間會受到宵禁限制。"),
    (15, 16, "相輔", "兼顧房租負擔和住宅供給。"),
    (25, 34, "相輔", "路面減速與安全街道可共同保護行人。"),
    (29, 30, "取捨", "公車號誌和行人穿越需要分配路口通行時間。"),
    (32, 12, "抵觸", "公園夜間人流與貨車通行可能互相干擾。"),
    (27, 28, "相輔", "同時備妥能源與物資，降低中斷風險。"),
];

struct Ui<'a>(&'a mut Canvas, &'a mut Type);

impl Ui<'_> {
    fn text(&mut self, x: i32, y: i32, size: u16, color: u32, value: impl AsRef<str>) {
        self.1.draw(self.0, x, y, size, color, value.as_ref());
    }
    fn button(&mut self, x: i32, y: i32, w: i32, label: impl AsRef<str>, active: bool) {
        self.0
            .panel(x, y, w, 34, if active { MINT } else { BUTTON });
        self.text(x + 11, y + 7, 16, if active { INK } else { TEXT }, label);
    }
    fn bar(&mut self, x: i32, y: i32, w: i32, value: i32, goal: i32) {
        self.0.rect(x, y, w, 5, BUTTON);
        self.0.rect(x, y, w * value.clamp(0, goal) / goal, 5, MINT);
    }
}

fn slot(pos: i32, first: i32, pitch: i32, extent: i32, count: usize) -> Option<usize> {
    let d = pos - first;
    (d >= 0 && d < pitch * count as i32 && d % pitch < extent).then_some((d / pitch) as usize)
}

#[path = "phone.rs"]
mod phone;

impl Council {
    fn select_tab(&mut self, tab: usize) {
        self.ui.tab = tab;
        self.ui.review = 0;
        self.ui.interactions = false;
        self.ui.note.clear();
    }

    fn choose_research(&mut self, i: usize, t: &mut Town) {
        let k = self.ui.route * 9 + i;
        let (id, name, _) = TECH[k];
        self.ui.note = match self.start(k, t) {
            Ok(()) => format!("研究中　{id} {name}"),
            Err(msg) => msg.into(),
        };
    }

    fn abandon(&mut self, previous: Option<u8>, day: u32) {
        if previous == Some(10) {
            self.finish(day, "已放棄本輪委託".into());
        } else {
            self.ui.arm = Some(10);
        }
    }

    fn choose_specialty(&mut self, k: usize, previous: Option<u8>, t: &Town, s: &Stats) {
        if self.specialty.is_some() || t.sandbox || s.rank < 9 {
            self.ui.note = "僅一般模式城市 9 級以上可選，專精只能決定一次".into();
        } else if previous == Some(k as u8) {
            self.specialty = Some(k as u8);
            self.population = s.pop;
            self.record(t.day, format!("專精已確定　{}", SPECIALTIES[k].0));
        } else {
            self.ui.arm = Some(k as u8);
            self.ui.note = "城市專精無法更改，請再按一次確認".into();
        }
    }

    pub fn click(&mut self, x: i32, y: i32, t: &mut Town, s: &Stats) -> bool {
        let previous = self.ui.arm.take();
        if (1106..1214).contains(&x) && (55..95).contains(&y) {
            return true;
        }
        if (99..135).contains(&y)
            && let Some(tab) = slot(x, 63, 190, 180, 6)
        {
            self.select_tab(tab);
            return false;
        }
        match self.ui.tab {
            0 => {
                if (148..182).contains(&y)
                    && let Some(i) = slot(x, 63, 130, 122, 4)
                {
                    self.ui.route = i;
                } else if let Some(i) = slot(y, 206, 50, 46, 9)
                    && (63..1215).contains(&x)
                {
                    self.choose_research(i, t);
                }
            }
            1 => {
                let (_, first, end) = SECTIONS[self.ui.page];
                if (148..182).contains(&y)
                    && let Some(i) = slot(x, 63, 89, 84, SECTIONS.len())
                {
                    self.ui.page = i;
                } else if let Some(i) = slot(y, 219, 43, 38, end - first) {
                    let key = (first + i) as u8;
                    if (1064..1211).contains(&x) {
                        self.commission_plan(key, if x < 1137 { -10 } else { 10 }, t, s);
                    }
                }
            }
            2 | 5 => {
                if self.ui.tab == 2 {
                    if (1060..1210).contains(&x) && (148..182).contains(&y) {
                        self.ui.interactions = !self.ui.interactions;
                        return false;
                    }
                    if self.ui.interactions {
                        return false;
                    }
                }
                let len = if self.ui.tab == 2 {
                    self.plans.len()
                } else {
                    self.history.len()
                };
                if (148..182).contains(&y) {
                    if (63..165).contains(&x) {
                        self.ui.review = self.ui.review.saturating_sub(1);
                    } else if (280..382).contains(&x) && (self.ui.review + 1) * 9 < len {
                        self.ui.review += 1;
                    }
                } else if self.ui.tab == 2
                    && let Some(i) = slot(y, 208, 50, 42, 9)
                    && let Some(k) = slot(x, 870, 115, 108, 3)
                    && let Some(&id) = self.plans.keys().nth(self.ui.review * 9 + i)
                {
                    self.decide(id, k as u8, t.day);
                    self.ui.review = self.ui.review.min(self.plans.len().saturating_sub(1) / 9);
                }
            }
            3 => {
                if self.commission.is_some() {
                    if (990..1198).contains(&x) && (324..358).contains(&y) {
                        self.abandon(previous, t.day);
                    }
                } else if (1000..1198).contains(&x)
                    && let Some(k) = slot(y, 240, 124, 34, 3)
                {
                    self.accept(k, t, s);
                }
            }
            4 => {
                if (990..1198).contains(&x)
                    && let Some(k) = slot(y, 226, 106, 34, 4)
                {
                    self.choose_specialty(k, previous, t, s);
                }
            }
            _ => {}
        }
        self.sync(t);
        false
    }

    pub fn draw(&self, p: &mut Canvas, f: &mut Type, t: &Town, s: &Stats) {
        for rgb in &mut p.rgb {
            *rgb = mix(*rgb, 0x091124, 147);
        }
        let mut u = Ui(p, f);
        u.0.panel(38, 32, 1204, 732, INK);
        u.text(64, 47, 27, TEXT, "市政議會");
        u.text(
            240,
            55,
            17,
            MUTED,
            format!(
                "第 {} 天　　城市 {} 級　　人口 {}　　市庫 $ {}　　政策日費 $ {}",
                t.day, s.rank, s.pop, t.cash, t.policy.daily_cost
            ),
        );
        u.button(1106, 57, 108, "返回地圖", false);
        for (i, label) in TABS.iter().enumerate() {
            u.button(63 + 190 * i as i32, 100, 180, label, i == self.ui.tab);
        }
        let policy_help;
        let help = match self.ui.tab {
            0 => {
                self.draw_tech(&mut u, t);
                "點選研究以啟動或切換。已有進度可免費續研。每條路線第 4 階只能選一項。"
            }
            1 => {
                self.draw_programs(&mut u);
                policy_help = format!(
                    "公職到位率 {:.1}%　　專案日費從 35% 起，隨進度增加。全市政策生效後按定額收費。效果按城市指標估算。",
                    s.market.public_staff_fill.unwrap_or(0.78) * 100.
                );
                policy_help.as_str()
            }
            2 => {
                self.draw_list(&mut u, false);
                if self.ui.interactions {
                    "同時執行的兩項政策會標為「並行」。配套提示供決策參考，不重複計算效果。"
                } else {
                    "覆核比較執行前後的指標變化。可保留現況、延長觀察 30 天或恢復原設定。"
                }
            }
            3 => {
                self.draw_jobs(&mut u, t, s);
                "一般模式、城市 3 級且超過 50 人可接案。連續目標中斷會重新計日，庫存只在到期日驗收。"
            }
            4 => {
                u.text(
                    66,
                    158,
                    18,
                    GOLD,
                    "一般模式城市 9 級開放　　選定並再次確認後永久生效",
                );
                for (i, (name, effect)) in SPECIALTIES.iter().enumerate() {
                    let y = 199 + 106 * i as i32;
                    let selected = self.specialty == Some(i as u8);
                    u.0.panel(63, y, 1150, 90, CARD);
                    u.text(85, y + 17, 20, if selected { MINT } else { TEXT }, name);
                    u.text(85, y + 50, 16, MUTED, effect);
                    let caption = if selected {
                        "已選定"
                    } else if self.specialty.is_some() {
                        "已鎖定"
                    } else if self.ui.arm == Some(i as u8) {
                        "確認永久選定"
                    } else if t.sandbox || s.rank < 9 {
                        "尚未開放"
                    } else {
                        "選擇此方向"
                    };
                    u.button(
                        990,
                        y + 27,
                        208,
                        caption,
                        selected || self.ui.arm == Some(i as u8),
                    );
                }
                "專精與已完成的科技可同時生效。"
            }
            _ => {
                self.draw_list(&mut u, true);
                "顯示最近 32 筆研究、政策與委託紀錄。"
            }
        };
        u.text(65, 672, 16, MUTED, help);
        u.text(65, 710, 17, GOLD, &self.ui.note);
    }

    fn draw_tech(&self, u: &mut Ui<'_>, t: &Town) {
        for (i, label) in ROUTES.iter().enumerate() {
            u.button(63 + i as i32 * 130, 148, 122, label, self.ui.route == i);
        }
        let current = self.active.map_or("尚未指定", |i| TECH[usize::from(i)].1);
        u.text(
            624,
            155,
            17,
            GOLD,
            format!(
                "研究中　{current}　　　　每天 +{} 點　　　　已完成 {} / 32",
                self.speed(),
                self.learned()
            ),
        );
        for j in 0..9 {
            let i = self.ui.route * 9 + j;
            let (id, name, effect) = TECH[i];
            let y = 206 + 50 * j as i32;
            let done = self.done(i);
            let active = self.active == Some(i as u8);
            let points = self.points(i);
            let state = if done {
                "已完成"
            } else if active {
                "研究中"
            } else if let Err(why) = self.prerequisite(i) {
                why
            } else if points > 0 {
                "繼續研究"
            } else {
                "啟動研究"
            };
            let fee = if t.sandbox || active || points > 0 {
                0
            } else {
                COST[j]
            };
            u.0.panel(63, y, 1150, 45, CARD);
            u.text(79, y + 10, 17, if done { MINT } else { GOLD }, id);
            u.text(146, y + 10, 17, TEXT, name);
            u.text(332, y + 11, 16, MUTED, effect);
            u.text(714, y + 10, 16, TEXT, format!("$ {fee}"));
            u.text(834, y + 5, 15, TEXT, format!("{points} / {} 點", POINTS[j]));
            u.bar(834, y + 30, 155, points.into(), POINTS[j].into());
            u.button(1016, y + 5, 181, state, active || done);
        }
    }

    fn draw_programs(&self, u: &mut Ui<'_>) {
        for (i, (name, _, _)) in SECTIONS.iter().enumerate() {
            u.button(63 + 89 * i as i32, 148, 84, name, self.ui.page == i);
        }
        for (x, label) in [
            (75, "項目"),
            (292, "生效後變化"),
            (580, "啟動費"),
            (687, "全額日費"),
            (783, "工作日"),
            (884, "狀態"),
            (1075, "操作"),
        ] {
            u.text(x, 191, 15, MUTED, label);
        }
        let (_, first, end) = SECTIONS[self.ui.page];
        for (j, spec) in PROGRAMS[first..end].iter().enumerate() {
            let key = (first + j) as u8;
            let plan = self.plans.get(&key);
            let pending = plan.is_some_and(|p| p.live == 0);
            let current = self.setting(key);
            let y = 219 + 43 * j as i32;
            u.0.panel(63, y, 1150, 38, CARD);
            u.text(75, y + 8, 16, TEXT, spec.name);
            let status = plan.map_or_else(|| "未提出".to_owned(), |p| p.status(spec));
            let benefit = if key < 3 {
                format!(
                    "目前 {current}%　提案 {}%",
                    plan.map_or(current, |p| p.target)
                )
            } else {
                plan.and_then(|p| p.deployment())
                    .unwrap_or_else(|| spec.benefit.to_owned())
            };
            u.text(292, y + 8, 15, MUTED, benefit);
            u.text(580, y + 8, 15, TEXT, format!("$ {}", spec.fee));
            u.text(687, y + 8, 15, TEXT, format!("$ {}", spec.daily));
            u.text(783, y + 8, 15, TEXT, spec.days.to_string());
            u.text(884, y + 8, 15, if pending { GOLD } else { MINT }, status);
            if key < 3 && !pending {
                u.button(1064, y + 2, 69, "−10", false);
                u.button(1138, y + 2, 69, "+10", false);
            } else {
                let action = if pending {
                    "取消提案"
                } else if current == 0 {
                    "啟動"
                } else if key < 29 {
                    "申請停用"
                } else {
                    "撤回"
                };
                u.button(1064, y + 2, 143, action, current != 0);
            }
        }
    }

    fn draw_list(&self, u: &mut Ui<'_>, history: bool) {
        if !history {
            u.button(
                1060,
                148,
                150,
                if self.ui.interactions {
                    "返回執行清單"
                } else {
                    "相互影響"
                },
                self.ui.interactions,
            );
            if self.ui.interactions {
                u.text(
                    72,
                    156,
                    17,
                    MUTED,
                    "政策配套與衝突　　執行中或已生效的政策會以綠色顯示",
                );
                for (i, &(a, b, kind, note)) in INTERACTIONS.iter().enumerate() {
                    let y = 208 + 50 * i as i32;
                    u.0.panel(63, y, 1150, 43, CARD);
                    let active = |key| {
                        self.plans
                            .get(&key)
                            .is_some_and(|plan| plan.target > 0 || self.setting(key) != 0)
                    };
                    for (x, key) in [(74, a), (258, b)] {
                        u.text(
                            x,
                            y + 10,
                            16,
                            if active(key) { MINT } else { MUTED },
                            PROGRAMS[usize::from(key)].name,
                        );
                    }
                    let tag = if active(a) && active(b) {
                        format!("並行 · {kind}")
                    } else {
                        kind.to_owned()
                    };
                    u.text(435, y + 10, 16, GOLD, tag);
                    u.text(572, y + 10, 16, TEXT, note);
                }
                return;
            }
        }
        let len = if history {
            self.history.len()
        } else {
            self.plans.len()
        };
        u.button(63, 148, 102, "上一頁", false);
        u.button(280, 148, 102, "下一頁", false);
        u.text(
            178,
            155,
            17,
            TEXT,
            format!("{} / {}", self.ui.review + 1, len.div_ceil(9).max(1)),
        );
        if len == 0 {
            u.text(68, 229, 20, MUTED, "目前沒有紀錄");
        }
        let offset = self.ui.review * 9;
        if history {
            for (j, message) in self.history.iter().rev().skip(offset).take(9).enumerate() {
                u.text(70, 215 + 50 * j as i32, 17, TEXT, message);
            }
            return;
        }
        u.text(
            460,
            156,
            16,
            MUTED,
            "項目　／　進度　／　相對提案時的變化　／　下次覆核日期",
        );
        for (j, (&key, p)) in self.plans.iter().skip(offset).take(9).enumerate() {
            let spec = &PROGRAMS[usize::from(key)];
            let y = 208 + 50 * j as i32;
            u.0.panel(63, y, 1150, 43, CARD);
            u.text(75, y + 9, 16, TEXT, spec.name);
            u.text(285, y + 9, 16, MINT, p.status(spec));
            if p.live == 0 {
                u.bar(480, y + 19, 306, p.percent(spec), 100);
            } else {
                let delta = if let Some(summary) = p.deployment() {
                    format!("{summary}  {}%", p.confidence)
                } else if p.reviews > 0 {
                    format!("{:+}", p.delta)
                } else {
                    "待覆核".into()
                };
                u.text(
                    453,
                    y + 9,
                    16,
                    MUTED,
                    if (29..35).contains(&key) {
                        delta
                    } else {
                        format!("{}　{delta}", spec.metric.label())
                    },
                );
                if p.next > 0 {
                    u.text(695, y + 9, 16, GOLD, format!("第 {} 天", p.next));
                }
                u.button(870, y + 4, 108, "保留", false);
                u.button(985, y + 4, 108, "延長", false);
            }
            u.button(
                1100,
                y + 4,
                108,
                if p.live == 0 { "取消" } else { "撤回" },
                false,
            );
        }
    }

    fn draw_jobs(&self, u: &mut Ui<'_>, t: &Town, s: &Stats) {
        u.text(65, 158, 17, TEXT, format!(
            "第 {} 輪　已完成 {} / 11 種　　當日運量 {}　　糧食出口 $ {}　　造船用鋼 {}　　鋼材 {}　　燃料 {}",
            self.round.saturating_add(1),self.completed.count_ones(),self.riders,self.trade_today[0],self.trade_today[1],t.steel,t.fuel));
        if let Some(c) = self.commission {
            let j = &JOBS[usize::from(c.index)];
            u.0.panel(63, 202, 1150, 188, CARD);
            u.text(83, 225, 23, TEXT, j.name);
            u.text(
                83,
                273,
                17,
                GOLD,
                format!(
                    "獎勵 $ {}　　到期日 {}　　還有 {} 天",
                    j.bonus,
                    c.start.saturating_add(j.term),
                    j.term.saturating_sub(t.day.saturating_sub(c.start))
                ),
            );
            u.bar(83, 330, 652, c.progress, j.target);
            u.text(760, 320, 19, MINT, format!("{} / {}", c.progress, j.target));
            u.button(
                990,
                324,
                208,
                if self.ui.arm == Some(10) {
                    "確認放棄"
                } else {
                    "放棄此案"
                },
                false,
            );
        } else {
            for (i, key) in self.offers(t.seed, s.rank).into_iter().enumerate() {
                let j = &JOBS[usize::from(key)];
                let y = 202 + 124 * i as i32;
                u.0.panel(63, y, 1150, 110, CARD);
                u.text(85, y + 17, 21, TEXT, j.name);
                u.text(
                    85,
                    y + 61,
                    17,
                    GOLD,
                    format!("期限 {} 天　　完成獎金 $ {}", j.term, j.bonus),
                );
                u.button(1000, y + 38, 198, "承接委託", false);
            }
        }
    }
}
