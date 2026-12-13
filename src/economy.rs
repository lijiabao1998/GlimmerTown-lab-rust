//! Municipal pilot projects. Only a player order can affect goods, homes or cash.
//! Credit is municipal lending to households/firms, separate from the town's debt.
use crate::{
    canvas::{Canvas, Type},
    catalog::{self, Class},
    sim::{Kind, Stats, Town},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Default)]
struct Snapshot {
    day: u32,
    cash: i32,
    income: i32,
    debt: i32,
    firms: i32,
    trained: i32,
    next: Option<usize>,
    home: Option<usize>,
    homes: i32,
    vacancies: i32,
    population: i32,
    jobs: i32,
    goods: i32,
    food: i32,
    imports: i32,
    exports: i32,
    partners: i32,
    education: i32,
    risk: [i32; 2],
    workers: i32,
    filled: i32,
    vacant: i32,
    wage: f64,
    purchasing: f64,
    living: f64,
    volume: i32,
    limit: i32,
    trade_balance: i32,
    goods_cap: i32,
    cycle: u8,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Economy {
    day: u32,
    population: i32,
    change: i32,
    rehoused: u32,
    adopted: BTreeSet<usize>,
    // Remaining instalments, settled once on a new day. A missed payment
    // expires rather than becoming a claim on unrelated future residents.
    due: [u8; 2],
    paid: i32,
    losses: i32,
    #[serde(skip)]
    now: Snapshot,
    #[serde(skip)]
    notice: String,
}

fn firm(t: &Town, i: usize) -> bool {
    let Some(c) = t.cells.get(i) else {
        return false;
    };
    match c.kind {
        Kind::Shop | Kind::Office | Kind::Factory => c.level > 0,
        Kind::Project(id) => matches!(
            catalog::get(id).class,
            Class::Industry | Class::Office | Class::Commerce
        ),
        _ => false,
    }
}

fn percent(x: i32, n: i32) -> i32 {
    (i64::from(x) * 100 / i64::from(n.max(1))).clamp(0, 100) as i32
}

impl Economy {
    pub fn valid(&self) -> bool {
        self.adopted.len() <= 512
            && self.adopted.iter().all(|&i| i < 1_000_000)
            && self.due.iter().all(|&n| n <= 6)
            && self.population >= 0
            && self.paid >= 0
            && self.losses >= 0
    }

    /// Recompute indicators without advancing the programme or collecting money.
    pub fn refresh(&mut self, t: &Town, s: &Stats) {
        let mut v = Snapshot {
            day: t.day,
            cash: t.cash,
            income: s.income,
            debt: t.debt,
            population: s.pop,
            jobs: s.jobs,
            goods: t.goods,
            food: t.food,
            education: s.education,
            exports: s.export,
            imports: s.market.imports[0],
            workers: s.market.workers,
            filled: s.market.employed.round() as i32,
            vacant: s.market.vacancies.round() as i32,
            wage: s.market.wage,
            purchasing: s.market.purchasing,
            living: s.market.living,
            volume: s.market.capacity - s.market.remaining,
            limit: s.market.capacity,
            trade_balance: s.market.export_gold - s.market.import_cost,
            goods_cap: if t.n == crate::sim::N {
                100
            } else {
                s.market.goods_cap
            },
            cycle: s.market.cycle,
            ..Default::default()
        };
        for i in t.occupied() {
            let cell = t.cells[i];
            if cell.kind == Kind::Home && cell.level > 0 {
                v.homes += 1;
            }
            if !s.served[i] || t.incidents.contains_key(&i) {
                continue;
            }
            if cell.kind == Kind::Home && cell.level == 0 {
                v.vacancies += 1;
                v.home.get_or_insert(i);
            }
            if firm(t, i) {
                v.firms += 1;
                if self.adopted.contains(&i) {
                    v.trained += 1;
                } else {
                    v.next.get_or_insert(i);
                }
            }
            if let Kind::Project(id) = cell.kind {
                let e = catalog::get(id);
                if e.class == Class::Housing {
                    v.homes += 1;
                }
                if matches!(
                    e.id,
                    "tradepost"
                        | "port"
                        | "megaport"
                        | "containerPort"
                        | "bulkTerminal"
                        | "freight"
                ) {
                    v.partners += 1;
                }
            }
        }
        // The 20x20 scenario predates the market and assigns one worker per resident.
        let hungry = if t.n == crate::sim::N {
            v.workers = s.pop;
            v.filled = s.pop.min(s.jobs);
            v.vacant = (s.jobs - s.pop).max(0);
            v.wage = 1.;
            v.purchasing = 1.;
            v.living = 1.;
            v.limit = 3;
            let shortage = ((s.pop + 9) / 10 - t.food).max(0);
            v.imports = shortage.min(v.limit);
            v.volume = v.imports;
            shortage > v.imports
        } else {
            s.market.supply[0] < 1.
        };
        // Stress indices are local estimates rather than individual credit files.
        let pressure = 10 * i32::from(t.debt > 0) + 10 * i32::from(s.income < 0);
        v.risk = [
            (percent((v.workers - v.filled).max(0), v.workers) / 2
                + (100 - s.happy) / 3
                + 20 * i32::from(hungry)
                + pressure)
                .clamp(0, 100),
            (s.traffic / 3
                + percent(v.vacant, v.jobs) / 3
                + 20 * i32::from(t.goods == 0)
                + pressure
                - percent(v.trained, v.firms) / 5)
                .clamp(0, 100),
        ];
        self.now = v;
    }

    pub fn tick(&mut self, t: &mut Town, s: &Stats) {
        self.refresh(t, s);
        if self.day >= t.day {
            return;
        }
        self.notice.clear();
        self.change = if self.day == 0 {
            0
        } else {
            s.pop - self.population
        };
        self.day = t.day;
        self.population = s.pop;
        self.adopted.retain(|&i| firm(t, i));
        if t.sandbox {
            return;
        }
        for n in 0..2 {
            if self.due[n] == 0 {
                continue;
            }
            self.due[n] -= 1;
            let eligible = if n == 0 {
                s.pop > 0
            } else {
                self.now.firms > 0
            };
            let value = [10, 20][n];
            if eligible && self.now.risk[n] < 60 {
                t.cash = t.cash.saturating_add(value);
                self.paid = self.paid.saturating_add(value);
            } else {
                self.losses = self.losses.saturating_add(value);
            }
        }
        self.now.cash = t.cash;
    }

    fn order(&mut self, k: usize, t: &mut Town) -> Result<&'static str, &'static str> {
        if t.sandbox {
            return Err("沙盒僅供觀察，不動用市庫");
        }
        let price = [80, 24, 90, 60, 120][k];
        if t.cash < price {
            return Err("市庫不足，未扣款");
        }
        let v = &self.now;
        match k {
            0 => {
                let i = v.next.ok_or("需要尚未採用且水電正常的企業")?;
                if self.adopted.len() >= 512 {
                    return Err("已達試辦上限 512 家");
                }
                let output = 6 + v.education.clamp(0, 100) / 20;
                if t.goods > v.goods_cap - output {
                    return Err("商品庫存空間不足");
                }
                if !self.adopted.insert(i) {
                    return Err("此企業已參與");
                }
                t.goods += output;
            }
            1 => {
                if v.partners == 0 {
                    return Err("先接通貿易站、貨運站或港口");
                }
                if (if t.n == crate::sim::N {
                    t.food
                } else {
                    t.market.ordered_food
                }) > 88
                {
                    return Err("待到貨糧食空間不足");
                }
                if t.n == crate::sim::N {
                    t.food += 12
                } else {
                    t.market.ordered_food += 12;
                }
            }
            2 => {
                let i = v.home.ok_or("需要已接通水電的空住宅用地")?;
                t.cells[i].level = 1;
                t.restore_zone_age(i, 0);
                self.rehoused = self.rehoused.saturating_add(1);
            }
            _ => {
                let n = k - 3;
                if self.due[n] > 0 {
                    return Err("該筆貸款尚未到期");
                }
                if n == 0 {
                    if v.population == 0 {
                        return Err("尚無居民可申貸");
                    }
                    if (if t.n == crate::sim::N {
                        t.food
                    } else {
                        t.market.ordered_food
                    }) > 94
                    {
                        return Err("待到貨糧食空間不足");
                    }
                    if t.n == crate::sim::N {
                        t.food += 6
                    } else {
                        t.market.ordered_food += 6;
                    }
                } else {
                    if v.firms == 0 {
                        return Err("需要水電正常的營業企業");
                    }
                    if t.goods > v.goods_cap - 12 {
                        return Err("商品庫存空間不足");
                    }
                    t.goods += 12;
                }
                self.due[n] = 6;
                self.day = t.day;
                self.population = v.population;
            }
        }
        t.cash -= price;
        Ok([
            "已輔導一家企業，商品入庫",
            "已採購 12 糧食",
            "空住宅已完工，居民入住",
            "家戶獲 6 糧食，每日應還 $10",
            "企業獲 12 商品，每日應還 $20",
        ][k])
    }
    pub fn click(&mut self, x: i32, y: i32, t: &mut Town, narrow: bool) -> bool {
        if (12..92).contains(&x) && (12..56).contains(&y) {
            return true;
        }
        for k in 0..5 {
            let (left, top, w, h) = button(k, narrow);
            if (left..left + w).contains(&x) && (top..top + h).contains(&y) {
                self.refresh(t, &t.stats());
                self.notice = match self.order(k, t) {
                    Ok(s) | Err(s) => s.into(),
                };
                self.refresh(t, &t.stats());
                break;
            }
        }
        false
    }

    pub fn draw(&self, p: &mut Canvas, f: &mut Type, narrow: bool) {
        let v = &self.now;
        let text = 0xf2f4ed;
        let soft = 0xb1c5d7;
        let gold = 0xffd894;
        let mint = 0x82e4c8;
        let body = if narrow { 14 } else { 20 };
        p.rect(0, 0, p.w, p.h, 0x0d1b30);
        p.panel(12, 12, 80, 44, 0x294862);
        f.draw(p, 34, 21, 17, text, "返回");
        f.draw(
            p,
            110,
            16,
            if narrow { 21 } else { 28 },
            text,
            "企業、安置與信用",
        );
        let (left, y) = if narrow { (14, 58) } else { (565, 23) };
        f.draw(
            p,
            left,
            y,
            body,
            gold,
            &format!(
                "第 {} 天   市庫 ${}   日收支 {:+}   市債 ${}",
                v.day, v.cash, v.income, v.debt
            ),
        );
        let rows = [
            (
                "企業創新",
                format!(
                    "供應正常 {} 家    採用 {} 家    教育 {}%",
                    v.firms, v.trained, v.education
                ),
                format!(
                    "每家限一次    產出 {} 商品    庫存 {}",
                    6 + v.education / 20,
                    v.goods
                ),
                percent(v.trained, v.firms),
            ),
            (
                "供應夥伴",
                format!(
                    "運量 {}/{}　進糧 {}　出口 {}　淨額 ${:+}",
                    v.volume, v.limit, v.imports, v.exports, v.trade_balance
                ),
                format!("據點 {}　日餘糧 {}　採購下次結算", v.partners, v.food),
                percent(v.imports, v.imports + v.food),
            ),
            (
                "居民安置",
                format!(
                    "勞動 {}　就業 {}　職缺 {}　工資 {:.2}",
                    v.workers, v.filled, v.vacant, v.wage
                ),
                format!(
                    "人口 {} ({:+})　住宅 {}　可安置 {}",
                    v.population, self.change, v.homes, v.vacancies
                ),
                percent(v.homes, v.homes + v.vacancies),
            ),
            (
                "信用壓力估計",
                format!(
                    "家戶 {}% 餘 {} 期    企業 {}% 餘 {} 期",
                    v.risk[0], self.due[0], v.risk[1], self.due[1]
                ),
                format!(
                    "已收 ${}    損失 ${}    貸款分六日還本",
                    self.paid, self.losses
                ),
                v.risk[0].max(v.risk[1]),
            ),
        ];
        for (i, (title, first, second, rate)) in rows.iter().enumerate() {
            let (x, y, w, h) = card(i, narrow);
            let accent = if i == 3 && *rate >= 60 {
                0xff988a
            } else {
                [mint, gold, 0x97caff, 0xd2b4fe][i]
            };
            let gap = if narrow { 27 } else { 46 };
            p.panel(x, y, w, h, 0x192f49);
            f.draw(p, x + 16, y + 9, body + 3, accent, title);
            f.draw(p, x + 16, y + 11 + gap, body, text, first);
            f.draw(p, x + 16, y + 10 + gap * 2, body, soft, second);
            let by = y + 13 + gap * 3;
            p.rect(x + 16, by, w - 32, 5, 0x304966);
            p.rect(x + 16, by, (w - 32) * rate / 100, 5, accent);
        }
        for (k, label) in [
            "輔導一家  $80",
            "採購 12 糧食  $24",
            "安置一棟  $90",
            "貸家戶 $60",
            "貸企業 $120",
        ]
        .iter()
        .enumerate()
        {
            let (x, y, w, h) = button(k, narrow);
            p.panel(
                x,
                y,
                w,
                h,
                if k >= 3 && self.due[k - 3] > 0 {
                    0x39485e
                } else {
                    0x206258
                },
            );
            f.draw(
                p,
                x + 15,
                y + (h - i32::from(body)) / 2 - 2,
                body,
                text,
                label,
            );
        }
        let y = if narrow { 758 } else { 660 };
        let market_summary = format!(
            "{}　購買力 {:.2}　生活費 {:.2}　糧食下期入帳",
            ["平穩", "擴張", "過熱", "放緩", "衰退", "復甦"][v.cycle as usize],
            v.purchasing,
            v.living
        );
        f.draw(
            p,
            18,
            y,
            body,
            gold,
            if self.notice.is_empty() {
                &market_summary
            } else {
                &self.notice
            },
        );
        f.draw(
            p,
            18,
            y + if narrow { 24 } else { 36 },
            body,
            soft,
            "家戶貸款供 6 糧食，企業貸款供 12 商品",
        );
        f.draw(
            p,
            18,
            y + if narrow { 48 } else { 72 },
            body,
            soft,
            "每日還本 $10 或 $20，未申辦不扣款",
        );
    }
}

fn card(i: usize, narrow: bool) -> (i32, i32, i32, i32) {
    if narrow {
        (10, 84 + 168 * i as i32, 370, 160)
    } else {
        (
            32 + 616 * (i % 2) as i32,
            85 + 280 * (i / 2) as i32,
            600,
            262,
        )
    }
}

fn button(k: usize, narrow: bool) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = card(k.min(3), narrow);
    let bh = if narrow { 40 } else { 52 };
    let width = if k < 3 { w - 32 } else { (w - 40) / 2 };
    (
        x + 16 + if k == 4 { width + 8 } else { 0 },
        y + h - bh - 10,
        width,
        bh,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_intervention_until_requested() {
        let mut t = Town::new();
        let before = serde_json::to_string(&t).unwrap();
        let mut e = Economy::default();
        let s = t.stats();
        e.tick(&mut t, &s);
        assert_eq!(serde_json::to_string(&t).unwrap(), before);
        assert!(e.click(30, 30, &mut t, true));
        assert!(e.click(30, 30, &mut t, false));
        t.cash = 0;
        let before = serde_json::to_string(&t).unwrap();
        for k in 0..5 {
            let (x, y, _, _) = button(k, true);
            assert!(!e.click(x + 5, y + 5, &mut t, true));
        }
        assert_eq!(serde_json::to_string(&t).unwrap(), before);
    }

    #[test]
    fn lending_reloads_and_settles_once_per_day() {
        let mut t = Town::new();
        let mut e = Economy::default();
        let mut s = t.stats();
        s.pop = 20;
        s.jobs = 20;
        s.happy = 90;
        s.income = 1;
        e.tick(&mut t, &s);
        let cash = t.cash;
        e.order(3, &mut t).unwrap();
        assert!(e.order(3, &mut t).is_err());
        assert_eq!(t.cash, cash - 60);
        let mut loaded: Economy =
            serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert!(loaded.valid());
        for _ in 0..6 {
            t.day += 1;
            loaded.tick(&mut t, &s);
            loaded.tick(&mut t, &s);
        }
        assert_eq!((loaded.paid, t.cash, loaded.due[0]), (60, cash, 0));
        loaded.order(3, &mut t).unwrap();
        t.day += 1;
        s.pop = 0;
        loaded.tick(&mut t, &s);
        assert_eq!(loaded.losses, 10);
        loaded.due[1] = 7;
        assert!(!loaded.valid());
    }

    #[test]
    fn serviced_parcels_drive_orders_and_preserve_budget() {
        let mut t = Town::new();
        let i = 9 * t.n + 8;
        t.cells[i].level = 0;
        let mut s = t.stats();
        s.served.fill(true);
        let mut e = Economy::default();
        e.refresh(&t, &s);
        let cash = t.cash;
        e.order(0, &mut t).unwrap();
        assert_eq!(e.adopted.len(), 1);
        assert!(t.goods >= 6);
        assert!(e.order(1, &mut t).is_err());
        e.order(2, &mut t).unwrap();
        assert_eq!(t.cells[i].level, 1);
        assert_eq!(t.cash, cash - 170);
        assert!(t.validate());
    }
}
