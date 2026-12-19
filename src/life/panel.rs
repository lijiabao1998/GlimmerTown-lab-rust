//! Player-facing city records. Coordinates share the same fixed viewport as the HUD.
use super::transit::{FARES, GRADES, GRIDS, Line, Mode, SERVICE, STOPS, TIMES};
use super::{Event, Kind, Life, Resident, Stats, Town, catalog};
use crate::canvas::{Canvas, Type, mix};
use std::collections::BTreeMap;

const INK: u32 = 0x101b32;
const PANEL: u32 = 0x1b2c47;
const BUTTON: u32 = 0x2c4361;
const TEXT: u32 = 0xf3f5f4;
const MUTED: u32 = 0xb0c6dd;
const MINT: u32 = 0x73e1c5;
const GOLD: u32 = 0xffd585;
const RED: u32 = 0xff9783;
const TABS: [&str; 4] = ["市民名冊", "人生事件", "交通營運", "設施統計"];
const FILTERS: [Option<Event>; 10] = [
    None,
    Some(Event::Birth),
    Some(Event::School),
    Some(Event::Hire),
    Some(Event::Lost),
    Some(Event::Retire),
    Some(Event::Death),
    Some(Event::Shop),
    Some(Event::Pay),
    Some(Event::Leave),
];
const ROWS: usize = 9;
#[cfg(test)]
#[path = "boundaries.rs"]
mod boundaries;
#[path = "journeys.rs"]
mod journeys;
#[path = "phone.rs"]
mod phone;

#[derive(Default)]
pub struct Ledger {
    journey: Option<journeys::Report>,
    tab: u8,
    cell: Option<usize>,
    person: Option<u32>,
    filter: usize,
    page: usize,
    history: usize,
    confirm: bool,
    tracked: Option<u32>,
    message: String,
}

struct Ui<'a>(&'a mut Canvas, &'a mut Type);
impl Ui<'_> {
    fn text(&mut self, x: i32, y: i32, sz: u16, color: u32, s: impl AsRef<str>) {
        self.1.draw(self.0, x, y, sz, color, s.as_ref());
    }
    fn btn(&mut self, x: i32, y: i32, w: i32, s: impl AsRef<str>, on: bool) {
        self.0.panel(x, y, w, 36, if on { MINT } else { BUTTON });
        self.text(x + 13, y + 8, 16, if on { INK } else { TEXT }, s);
    }
    fn meter(&mut self, x: i32, y: i32, w: i32, value: i32, col: u32) {
        self.0.rect(x, y, w, 6, BUTTON);
        self.0.rect(x, y, w * value.clamp(0, 100) / 100, 6, col);
    }
}
fn xy(i: usize, n: usize) -> String {
    format!("({},{})", i % n + 1, i / n + 1)
}
fn slot(pos: i32, start: i32, width: i32, len: usize) -> Option<usize> {
    (start..start + width * len as i32)
        .contains(&pos)
        .then(|| ((pos - start) / width) as usize)
}

#[derive(Default)]
struct Group {
    total: usize,
    linked: usize,
    first: usize,
}
fn facilities(t: &Town, s: &Stats) -> BTreeMap<&'static str, Group> {
    let mut rows = BTreeMap::<_, Group>::new();
    let mut count = |i: usize, k: &'static str| {
        let row = rows.entry(k).or_insert(Group {
            first: i,
            ..Group::default()
        });
        row.total += 1;
        row.linked += usize::from(s.served[i]);
    };
    for i in t.occupied() {
        let key = match t.cells[i].kind {
            Kind::Project(id) => catalog::get(id).name,
            Kind::Power => "電廠",
            Kind::Tower => "水塔",
            Kind::Road => "支路",
            Kind::Park => "公園",
            Kind::Home => "住宅",
            Kind::Shop => "商業",
            Kind::Factory => "工業",
            Kind::Office => "辦公",
            _ => continue,
        };
        count(i, key);
    }
    for i in t.layered_sites() {
        for &id in t.layers(i) {
            count(i, catalog::get(id).name);
        }
    }
    rows
}

impl Ledger {
    pub fn stop(&mut self) {
        self.tracked = None;
    }
    pub fn follow(&self, life: &Life, _seconds: f32) -> Option<usize> {
        let id = self.tracked?;
        let r = life
            .people
            .iter()
            .find(|p| p.id == id && p.departed.is_none())?;
        Some(r.location())
    }
    pub fn open(&mut self, tab: u8, cell: Option<usize>) {
        *self = Self {
            tab: tab.min(3),
            tracked: self.tracked,
            cell,
            ..Self::default()
        };
    }
    fn roster(&self, l: &Life) -> Vec<u32> {
        if self.tab == 1 {
            l.feed
                .iter()
                .rev()
                .filter(|r| FILTERS[self.filter].is_none_or(|k| r.kind == k))
                .map(|r| r.person)
                .collect()
        } else {
            l.people
                .iter()
                .filter(|r| r.departed.is_none() && self.cell.is_none_or(|i| r.home == i))
                .map(|r| r.id)
                .collect()
        }
    }
    pub fn click(&mut self, x: i32, y: i32, life: &mut Life, town: &mut Town) -> bool {
        if (1106..1216).contains(&x) && (55..98).contains(&y) {
            return true;
        }
        if (99..139).contains(&y)
            && let Some(tab) = slot(x, 63, 190, 4)
        {
            self.open(tab as u8, None);
            if tab == 2 {
                self.page = life.network.focus / ROWS;
            }
            return false;
        }
        if self.tab == 3 {
            if (830..1040).contains(&x) && (99..139).contains(&y) {
                self.journey = if self.journey.is_some() {
                    None
                } else {
                    Some(journeys::Report::read(life, town, &town.stats()))
                };
                return false;
            }
            if self.journey.is_some() {
                return false;
            }
        }
        let old_confirm = self.confirm;
        self.confirm = false;
        self.message.clear();
        if (642..686).contains(&y) {
            let count = match self.tab {
                0 | 1 => self.roster(life).len(),
                2 => life.network.lines.len(),
                _ => facilities(town, &town.stats()).len(),
            };
            if (68..172).contains(&x) {
                self.page = self.page.saturating_sub(1);
            }
            if (334..438).contains(&x) {
                self.page = (self.page + 1).min(count.saturating_sub(1) / ROWS);
            }
            if self.tab <= 1 {
                if (647..774).contains(&x) {
                    self.history = self.history.saturating_sub(1);
                }
                if (956..1080).contains(&x) {
                    self.history = (self.history + 1).min(2);
                }
                if (1090..1210).contains(&x) {
                    self.person = None;
                    self.history = 0;
                }
            }
            return false;
        }
        let row = slot(y, 220, 46, ROWS).map(|r| self.page * ROWS + r);
        if self.tab <= 1 {
            if (1080..1204).contains(&x) && (236..279).contains(&y) {
                let focus = self
                    .person
                    .or_else(|| self.roster(life).get(self.page * ROWS).copied());
                if let Some(p) = life
                    .people
                    .iter()
                    .find(|p| Some(p.id) == focus && p.departed.is_none())
                {
                    if self.tracked == Some(p.id) {
                        self.stop();
                        self.message = "已停止跟隨".into();
                    } else {
                        self.tracked = Some(p.id);
                        return true;
                    }
                }
                return false;
            }
            if (159..198).contains(&y) {
                if self.tab == 1 {
                    if let Some(i) = slot(x, 67, 113, FILTERS.len()) {
                        self.filter = i;
                        self.page = 0;
                        self.person = None;
                        self.history = 0;
                    }
                } else if (407..584).contains(&x) {
                    self.cell = None;
                    self.page = 0;
                    self.person = None;
                    self.history = 0;
                }
            } else if (66..606).contains(&x)
                && let Some(i) = row
            {
                self.person = self.roster(life).get(i).copied();
                self.history = 0;
            }
        } else if self.tab == 2 {
            let net = &mut life.network;
            if (159..198).contains(&y)
                && let Some(i) = slot(x, 67, 166, 4)
            {
                match net.new_line(Mode::ALL[i]) {
                    Ok(id) => {
                        self.page = id / ROWS;
                        self.message = format!(
                            "新增 {}。返回地圖，用對應路線工具選站",
                            net.lines[id].label()
                        );
                    }
                    Err(e) => self.message = e,
                }
            } else if (159..198).contains(&y) && (1045..1215).contains(&x) {
                match net.plan(town) {
                    Ok(id) => {
                        self.page = id / ROWS;
                        self.message = format!(
                            "已規劃 {}，估價 ${}。確認施工前可調整控制點與形式",
                            net.lines[id].label(),
                            net.lines[id].costs
                        );
                    }
                    Err(e) => self.message = e,
                }
            } else if (67..503).contains(&x)
                && let Some(i) = row
                && i < net.lines.len()
            {
                net.focus = i;
            } else if let Some(l) = net.lines.get_mut(net.focus)
                && let (Some(col), Some(r)) = (slot(x, 544, 166, 4), slot(y, 450, 47, 4))
            {
                let action = r * 4 + col;
                if action == 15 {
                    if old_confirm {
                        net.lines.remove(net.focus);
                        net.focus = net.focus.min(net.lines.len().saturating_sub(1));
                        self.page = net.focus / ROWS;
                        self.message = "已移除路線。站體與軌道保留".into();
                    } else {
                        self.confirm = true;
                        self.message = "再次按下移除路線以確認".into();
                    }
                } else if action == 14 {
                    return true;
                } else {
                    self.message = operate(l, action, town);
                }
                net.update(town, &town.stats());
            }
        }
        false
    }
    pub fn draw(&self, p: &mut Canvas, f: &mut Type, life: &Life, town: &Town, stats: &Stats) {
        for c in &mut p.rgb {
            *c = mix(*c, 0x0a1325, 147);
        }
        let mut u = Ui(p, f);
        u.0.panel(38, 32, 1204, 732, INK);
        u.text(64, 48, 27, TEXT, "市政指揮中心");
        u.text(
            277,
            55,
            17,
            MUTED,
            format!(
                "第 {} 天    人口 {}    職位 {}    金庫 ${}",
                town.day, stats.pop, stats.jobs, town.cash
            ),
        );
        u.btn(1106, 57, 108, "返回地圖", false);
        for (i, name) in TABS.iter().enumerate() {
            u.btn(63 + i as i32 * 190, 100, 180, *name, i == self.tab as usize);
        }
        if self.tab == 3 {
            u.btn(
                830,
                100,
                210,
                if self.journey.is_some() {
                    "返回設施"
                } else {
                    "通勤與生活旅次"
                },
                self.journey.is_some(),
            );
            if let Some(r) = &self.journey {
                r.draw(&mut u, false);
                return;
            }
        }
        let (len, help) = match self.tab {
            0 | 1 => (
                self.draw_people(&mut u, life, town),
                "點選姓名查看履歷。每八人取樣一位，每天至多新增一位。",
            ),
            2 => (
                self.draw_routes(&mut u, life, town),
                "先選線，再返回地圖點站。地鐵控制點相隔至少四格，需再確認施工。",
            ),
            _ => (
                self.draw_stats(&mut u, town, stats),
                "統計依建築原點計數。已連接表示依建物類型取得道路或水電服務。",
            ),
        };
        u.btn(67, 646, 104, "上一頁", false);
        u.text(
            198,
            653,
            17,
            TEXT,
            format!("{} / {} 頁", self.page + 1, len.div_ceil(ROWS).max(1)),
        );
        u.btn(334, 646, 104, "下一頁", false);
        u.text(
            68,
            706,
            18,
            if self.message.is_empty() { MUTED } else { GOLD },
            if self.message.is_empty() {
                help
            } else {
                &self.message
            },
        );
    }

    fn draw_people(&self, u: &mut Ui<'_>, l: &Life, t: &Town) -> usize {
        let ids = self.roster(l);
        let events: Vec<_> = l
            .feed
            .iter()
            .rev()
            .filter(|r| FILTERS[self.filter].is_none_or(|k| r.kind == k))
            .collect();
        if self.tab == 0 {
            let home = self
                .cell
                .map(|i| format!("住宅 {}", xy(i, t.n)))
                .unwrap_or_else(|| "全城".into());
            u.text(
                68,
                165,
                19,
                MINT,
                format!("{home}     取樣 {} 人", ids.len()),
            );
            if self.cell.is_some() {
                u.btn(407, 159, 177, "查看全城名冊", false);
            }
        } else {
            for (i, tag) in FILTERS.iter().enumerate() {
                u.btn(
                    67 + i as i32 * 113,
                    159,
                    106,
                    tag.map(Event::label).unwrap_or("全部"),
                    self.filter == i,
                );
            }
        }
        let start = self.page * ROWS;
        let focus = self.person.or_else(|| ids.get(start).copied());
        if ids.is_empty() {
            u.text(
                73,
                248,
                19,
                MUTED,
                if self.tab == 1 {
                    "暫無符合篩選的事件"
                } else {
                    "尚無取樣居民，請稍候或查看全城名冊"
                },
            );
        }
        for (j, &id) in ids.iter().enumerate().skip(start).take(ROWS) {
            let Some(r) = l.people.iter().find(|r| r.id == id) else {
                continue;
            };
            let y = 220 + ((j - start) * 46) as i32;
            let on = focus == Some(id);
            u.0.panel(66, y, 543, 41, if on { BUTTON } else { PANEL });
            let (left, right) = if self.tab == 1 {
                let e = events[j];
                (
                    format!("第 {} 天", e.day),
                    format!(
                        "{}   {}",
                        e.kind.label(),
                        e.detail.chars().take(10).collect::<String>()
                    ),
                )
            } else {
                (
                    format!("{} 歲", r.age),
                    format!("{}     住宅 {}", r.status(), xy(r.home, t.n)),
                )
            };
            u.text(79, y + 10, 16, MUTED, left);
            u.text(202, y + 9, 17, if on { GOLD } else { TEXT }, &r.name);
            u.text(299, y + 10, 16, MINT, right);
        }
        u.0.panel(628, 220, 587, 415, PANEL);
        if let Some(r) = l.people.iter().find(|r| Some(r.id) == focus) {
            profile(u, r, t.n, self.history);
            if r.departed.is_none() {
                let on = self.tracked == Some(r.id);
                u.btn(1080, 239, 124, if on { "停止跟隨" } else { "跟隨市民" }, on);
            }
            u.btn(647, 646, 126, "較新紀錄", false);
            u.text(802, 654, 16, MUTED, format!("最近 {} 筆", r.log.len()));
            u.btn(956, 646, 124, "較早紀錄", false);
            u.btn(1090, 646, 120, "返回清單", false);
        } else {
            u.text(658, 258, 20, MUTED, "選取居民開啟個人履歷");
        }
        ids.len()
    }
    fn route_labels(&self, l: &Line) -> [String; 16] {
        let draft = l.mode == Mode::Metro && !l.built;
        [
            GRIDS[l.schedule].to_string(),
            format!("停站 {}", STOPS[l.pattern]),
            format!("服務 {}", SERVICE[l.policy]),
            format!("票價 {}", FARES[l.fare]),
            format!("購車 ${}", l.mode.price()),
            "減少一輛".into(),
            if l.paused {
                "恢復營運"
            } else {
                "暫停營運"
            }
            .into(),
            if l.hall_level() == 2 {
                "站場滿級".into()
            } else {
                format!("升級站場 ${}", l.hall_price())
            },
            if draft {
                GRADES[l.grade].to_string()
            } else {
                "路線資訊".into()
            },
            if draft {
                format!("確認施工 ${}", l.costs)
            } else {
                "重算班表".into()
            },
            "回退末站".into(),
            "反轉順序".into(),
            "查看站點".into(),
            "首末位置".into(),
            "返回選站".into(),
            if self.confirm {
                "再次確認"
            } else {
                "移除路線"
            }
            .into(),
        ]
    }
    fn draw_routes(&self, u: &mut Ui<'_>, life: &Life, t: &Town) -> usize {
        let net = &life.network;
        for (j, m) in Mode::ALL.into_iter().enumerate() {
            u.btn(
                67 + j as i32 * 166,
                159,
                156,
                format!("＋ {}線", m.name()),
                false,
            );
        }
        u.text(
            747,
            165,
            16,
            MINT,
            format!("{} 人次   淨收支 {:+}", life.riders(), life.revenue()),
        );
        u.btn(1045, 159, 165, "自動規劃地鐵", false);
        for (j, l) in net
            .lines
            .iter()
            .enumerate()
            .skip(self.page * ROWS)
            .take(ROWS)
        {
            let y = 220 + (j % ROWS) as i32 * 46;
            u.0.panel(67, y, 436, 41, if j == net.focus { BUTTON } else { PANEL });
            u.text(
                80,
                y + 8,
                17,
                GOLD,
                format!("{}   {}", l.label(), l.mode.name()),
            );
            u.text(246, y + 8, 16, TEXT, format!("{} 站", l.stations.len()));
            u.text(
                319,
                y + 8,
                16,
                if matches!(l.status(), "正常" | "擁擠") {
                    MINT
                } else {
                    RED
                },
                l.status(),
            );
            u.text(386, y + 8, 16, TEXT, format!("{:+}", l.net));
        }
        if net.lines.is_empty() {
            u.text(76, 240, 18, MUTED, "選擇上方運具，新增第一條路線。");
        }
        let Some(l) = net.lines.get(net.focus) else {
            return net.lines.len();
        };
        u.0.panel(523, 220, 692, 214, PANEL);
        u.text(
            545,
            232,
            19,
            GOLD,
            format!(
                "{}  {}   ·   {}   ·   {} 格    班距 {} 分    準點率 {}%",
                l.label(),
                l.mode.name(),
                l.status(),
                l.path.len(),
                l.interval,
                l.punctuality
            ),
        );
        let stops = match (l.stops.first(), l.stops.last()) {
            (Some(&a), Some(&b)) => format!("{} 至 {}", xy(a, t.n), xy(b, t.n)),
            _ => "尚未選站".into(),
        };
        u.text(
            545,
            270,
            16,
            TEXT,
            format!(
                "{stops}    車隊 {}    機廠需求 {}/{}    站場 Lv.{}",
                l.fleet,
                l.requested,
                l.depot,
                l.hall_level() + 1
            ),
        );
        for (i, time) in TIMES.iter().enumerate() {
            let x = 545 + i as i32 * 163;
            u.text(x, 312, 16, MUTED, *time);
            u.text(x, 341, 17, TEXT, format!("{}/{} 人", l.riders[i], l.cap[i]));
            u.meter(
                x,
                373,
                139,
                l.demand[i] * 100 / l.cap[i].max(1),
                if l.cap[i] < l.demand[i] { RED } else { MINT },
            );
        }
        u.text(
            545,
            393,
            15,
            MUTED,
            if l.mode == Mode::Metro {
                let detail = l
                    .worst
                    .map(|i| format!("負荷最高的站廳 {}", xy(i, t.n)))
                    .unwrap_or_else(|| format!("{} 控制點", l.stops.len()));
                format!(
                    "地下 {} 格   高架 {} 格    {detail}    {} 站",
                    l.under,
                    l.path.len().saturating_sub(l.under),
                    l.stations.len()
                )
            } else {
                "各時段顯示實際人次／運力，橘紅代表需求超出班次供應。".to_string()
            },
        );
        let metro = l.mode == Mode::Metro;
        let draft = metro && !l.built;
        let labels = self.route_labels(l);
        for (i, label) in labels.iter().enumerate() {
            u.btn(
                544 + i as i32 % 4 * 166,
                450 + i as i32 / 4 * 47,
                158,
                label,
                (draft && i == 9) || (self.confirm && i == 15),
            );
        }
        net.lines.len()
    }

    fn draw_stats(&self, u: &mut Ui<'_>, t: &Town, s: &Stats) -> usize {
        let entries = facilities(t, s);
        u.text(
            68,
            166,
            18,
            MINT,
            "設施類別                              已連接 / 總數              首座座標",
        );
        for (j, (name, row)) in entries.iter().skip(self.page * ROWS).take(ROWS).enumerate() {
            let y = 220 + j as i32 * 46;
            u.0.panel(67, y, 547, 41, PANEL);
            u.text(
                81,
                y + 8,
                17,
                TEXT,
                name.chars().take(13).collect::<String>(),
            );
            u.text(
                323,
                y + 8,
                17,
                if row.linked == row.total { MINT } else { GOLD },
                format!("{} / {}", row.linked, row.total),
            );
            u.text(467, y + 8, 16, MUTED, xy(row.first, t.n));
        }
        u.0.panel(632, 159, 584, 476, PANEL);
        u.text(
            656,
            184,
            21,
            GOLD,
            format!("城市等級 {}      觀光客 {} 人", s.rank, s.tourists),
        );
        let fields = [
            ("健康", s.health),
            ("教育", s.education),
            ("安全", s.safety),
            ("幸福", s.happy),
            ("污染", s.pollution),
            ("交通壓力", s.traffic),
        ];
        for (j, (title, value)) in fields.into_iter().enumerate() {
            let y = 240 + 42 * j as i32;
            u.text(656, y, 17, TEXT, title);
            u.meter(765, y + 9, 320, value, if j >= 4 { GOLD } else { MINT });
            u.text(1104, y, 17, TEXT, format!("{value}%"));
        }
        u.text(
            656,
            515,
            18,
            TEXT,
            format!(
                "糧食 {}      商品 {}      廢棄物 {}",
                t.food, t.goods, t.waste
            ),
        );
        u.text(
            656,
            560,
            18,
            TEXT,
            format!("電力餘額 {:+}     水量餘額 {:+}", s.power, s.water),
        );
        entries.len()
    }
}

impl Resident {
    /// A plot inside a block has no street beside it, so nobody is seen walking
    /// there. The straight distance still tells how far the work is.
    pub(super) fn way(&self, work: usize, n: usize) -> String {
        if !self.commute.is_empty() {
            return format!("步行 {} 格", self.commute.len());
        }
        let (x, y) = (self.home % n, self.home / n);
        let apart = x.abs_diff(work % n) + y.abs_diff(work / n);
        format!("相距 {apart} 格")
    }
}

fn profile(u: &mut Ui<'_>, r: &Resident, n: usize, history: usize) {
    let (x, y) = (676, 259);
    let jacket = [0x80d6bd, 0xfbba83, 0x9ec5ed, 0xcdabe5][r.id as usize % 4];
    u.0.ellipse(x, y, 30, 30, BUTTON);
    u.0.ellipse(x, y + 16, 17, 11, jacket);
    u.0.ellipse(x, y - 5, 12, 14, 0xf3c795);
    u.0.ellipse(
        x,
        y - 15,
        13,
        7,
        if r.age >= 65 { 0xd2d8df } else { 0x5b4342 },
    );
    u.0.rect(x - 6, y - 5, 2, 3, INK);
    u.0.rect(x + 4, y - 5, 2, 3, INK);
    u.0.rect(x - 3, y + 2, 6, 1, 0x954743);
    u.text(
        725,
        235,
        22,
        TEXT,
        format!("{}   ·   {} 歲   ·   {}", r.name, r.age, r.status()),
    );
    u.text(
        725,
        268,
        16,
        MUTED,
        format!("住宅 {}    編號 {}", xy(r.home, n), r.id),
    );
    let commute = if let Some(work) = r.work {
        format!(
            "職業 {}    工作地點 {}    {}",
            r.profession,
            xy(work, n),
            r.way(work, n)
        )
    } else if let Some(day) = r.departed {
        format!("紀錄截止於第 {day} 天")
    } else {
        "尚無固定工作地點".into()
    };
    u.text(650, 311, 17, MINT, commute);
    u.0.rect(648, 349, 544, 1, BUTTON);
    let page = history.min(r.log.len().saturating_sub(1) / 7);
    for (i, e) in r.log.iter().rev().skip(page * 7).take(7).enumerate() {
        let y = 362 + i as i32 * 38;
        u.text(650, y, 15, MUTED, format!("第 {} 天", e.day));
        u.text(755, y, 15, GOLD, e.kind.label());
        u.text(
            853,
            y,
            15,
            TEXT,
            e.detail.chars().take(22).collect::<String>(),
        );
    }
}

fn spend(t: &mut Town, cost: i32) -> bool {
    if t.sandbox {
        return true;
    }
    if cost > t.cash {
        return false;
    }
    t.cash -= cost;
    true
}

fn operate(l: &mut Line, i: usize, t: &mut Town) -> String {
    match i {
        0 => {
            l.schedule = (l.schedule + 1) % GRIDS.len();
            "已更改四時段班表"
        }
        1 => {
            if matches!(l.mode, Mode::Bus | Mode::Tram) || l.stations.len() < 4 {
                return "快車至少需要四個鐵路或地鐵站，區間車需要五站".into();
            }
            l.pattern = (l.pattern + 1) % if l.stations.len() >= 5 { 3 } else { 2 };
            "已調整停站方式"
        }
        2 => {
            l.policy = (l.policy + 1) % SERVICE.len();
            "已調整服務密度"
        }
        3 => {
            l.fare = (l.fare + 1) % FARES.len();
            "已調整票價政策"
        }
        4 => {
            if !l.built {
                return "請先確認地鐵施工".into();
            }
            if l.fleet >= 12 {
                return "單線已有 12 輛車".into();
            }
            if !spend(t, l.mode.price()) {
                return "車輛預算不足".into();
            }
            l.fleet += 1;
            "新增一輛車"
        }
        5 => {
            if l.fleet == 0 {
                return "沒有可調離的車輛".into();
            }
            l.fleet -= 1;
            "已調離一輛車，不退還購置費"
        }
        6 => {
            l.paused = !l.paused;
            if l.paused {
                "本線已停駛"
            } else {
                "取消停駛，重新檢查連通性"
            }
        }
        7 => {
            if !l.built || l.stops.len() < 2 {
                return "請先完成車站配置".into();
            }
            if l.mode == Mode::Metro && (l.worst.is_none() || l.paused || l.path.is_empty()) {
                return "請先啟用地鐵路線".into();
            }
            if l.hall_level() >= 2 {
                return "站場已達最高等級".into();
            }
            if !spend(t, l.hall_price()) {
                return "站場升級預算不足".into();
            }
            l.improve();
            "班表的站場容量上限已提高"
        }
        8 if l.mode == Mode::Metro && !l.built => {
            l.grade = (l.grade + 1) % GRADES.len();
            "已更新地鐵形式及估價"
        }
        8 => {
            return format!(
                "{} · {} · {} 站 · 運力 {} · 當日收支 {:+}",
                l.label(),
                l.status(),
                l.stations.len(),
                l.cap.iter().sum::<i32>(),
                l.net
            );
        }
        9 if l.mode == Mode::Metro && !l.built => {
            if l.stops.len() < 2 || l.path.is_empty() || l.costs <= 0 {
                return "請先選兩個可通行的陸地控制點".into();
            }
            if !spend(t, l.costs) {
                return "地鐵工程預算不足".into();
            }
            l.built = true;
            "工程完成，地鐵線已啟用"
        }
        9 => "已按路網與車隊重新計算班表",
        10 if l.mode == Mode::Metro && l.built => "已通車的地鐵不能直接刪除控制點",
        10 => {
            l.stops.pop();
            l.pattern = 0;
            "已回退末站"
        }
        11 => {
            l.reverse();
            "已反轉行駛方向"
        }
        12 => {
            return if l.stations.is_empty() {
                "尚無站點".into()
            } else {
                l.stations
                    .iter()
                    .take(10)
                    .map(|&i| xy(i, t.n))
                    .collect::<Vec<_>>()
                    .join(" → ")
            };
        }
        13 => {
            return if let (Some(&a), Some(&b)) = (l.stops.first(), l.stops.last()) {
                format!(
                    "首站 {}   末站 {}   途經 {} 格",
                    xy(a, t.n),
                    xy(b, t.n),
                    l.path.len()
                )
            } else {
                "尚無站點".into()
            };
        }
        _ => "",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn build_with_confirmation_and_restore_from_a_stop() {
        let mut town = Town::new();
        let mut life = Life::default();
        let mut ui = Ledger::default();
        ui.open(2, None);
        let a = 10 * town.n + 6;
        life.route_point("metrort", a, &town).unwrap();
        life.route_point("metrort", a + 8, &town).unwrap();
        let due = life.network.lines[0].costs;
        assert!(due > 0);
        let cash = town.cash;
        town.cash = 0;
        ui.click(751, 555, &mut life, &mut town);
        assert!(life.routes().is_empty());
        town.cash = cash;
        ui.click(751, 555, &mut life, &mut town);
        assert_eq!(town.cash, cash - due);
        assert_eq!(life.routes().len(), 1);
        ui.click(912, 509, &mut life, &mut town);
        assert!(life.routes().is_empty());
        ui.click(912, 509, &mut life, &mut town);
        assert_eq!(life.routes().len(), 1);
        assert!(!facilities(&town, &town.stats()).is_empty());
    }
    #[test]
    fn statistics_count_standalone_tracks_and_road_layers_once() {
        let mut t = Town::new();
        let i = 10 * t.n + 6;
        t.place(i, Kind::Project(catalog::find("bus").unwrap()))
            .unwrap();
        let grass = t.cells.iter().position(|c| c.kind == Kind::Grass).unwrap();
        t.place(grass, Kind::Project(catalog::find("rail").unwrap()))
            .unwrap();
        let counts = facilities(&t, &t.stats());
        assert_eq!(counts["公車站"].total, 1);
        assert_eq!(counts["鐵路"].total, 1);
        assert_eq!(counts["支路"].total, 15);
    }
    #[test]
    fn follow_and_stop_use_the_visible_commute() {
        let t = Town::new();
        let mut l = Life::default();
        l.tick(&t, &t.stats());
        l.people[0].home = 205;
        l.people[0].work = Some(208);
        l.people[0].commute = vec![206, 207];
        let mut t = t;
        let mut ui = Ledger::default();
        assert!(ui.click(1138, 252, &mut l, &mut t));
        assert_eq!(ui.follow(&l, 0.), Some(205));
        for _ in 0..44 {
            l.advance(0.05, 12.);
        }
        assert_eq!(ui.follow(&l, 2.2), Some(207));
        ui.open(0, None);
        assert!(!ui.click(1138, 252, &mut l, &mut t));
        assert_eq!(ui.follow(&l, 3.2), None);
    }
    #[test]
    fn a_home_inside_a_block_shows_how_far_the_work_is() {
        let t = Town::new();
        let mut l = Life::default();
        l.tick(&t, &t.stats());
        let r = &mut l.people[0];
        (r.home, r.commute) = (3 * 20 + 5, vec![]);
        assert_eq!(r.way(6 * 20 + 1, 20), "相距 7 格");
        r.commute = vec![206, 207];
        assert_eq!(r.way(208, 20), "步行 2 格");
    }
    #[test]
    fn click_filtered_obituary_opens_linked_profile() {
        let mut town = Town::new();
        let mut life = Life::default();
        life.tick(&town, &town.stats());
        life.people[0].age = 81;
        town.day = 40;
        life.tick(&town, &town.stats());
        let mut ui = Ledger::default();
        ui.open(1, None);
        ui.click(760, 182, &mut life, &mut town);
        ui.click(223, 242, &mut life, &mut town);
        assert_eq!(ui.person, Some(life.people[0].id));
        assert_eq!(ui.filter, 6);
        ui.click(1135, 660, &mut life, &mut town);
        assert!(ui.person.is_none());
        assert!(ui.click(1135, 77, &mut life, &mut town));
    }
}
