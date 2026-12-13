//! Read-only trip survey. Every entry represents one sampled person and
//! purpose, and goes to exactly one mode or the unmet column.
use super::{GOLD, Kind, Life, MINT, MUTED, PANEL, Stats, TEXT, Town, Ui, catalog};
use crate::catalog::Class;
use crate::life::{class, transit};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Report {
    counts: [[usize; 6]; 5],
    board: [usize; 4],
    space: usize,
    cars: usize,
}
fn dist(a: usize, b: usize, n: usize) -> usize {
    (a % n).abs_diff(b % n) + (a / n).abs_diff(b / n)
}

struct Service<'a> {
    mode: usize,
    stops: &'a [usize],
    connections: u32,
}
fn services<'a>(l: &'a Life, t: &Town) -> Vec<Service<'a>> {
    let mut lines: Vec<_> = l
        .map_routes()
        .map(|(mode, _, stops)| Service {
            mode: mode as usize,
            stops,
            connections: 0,
        })
        .collect();
    // A transfer is allowed at a shared platform or a nearby pair of stops.
    for i in 0..lines.len() {
        let mut mask = 0;
        for (j, line) in lines.iter().enumerate() {
            if i != j
                && lines[i]
                    .stops
                    .iter()
                    .any(|&a| line.stops.iter().any(|&b| dist(a, b, t.n) <= 3))
            {
                mask |= 1 << j;
            }
        }
        lines[i].connections = mask;
    }
    lines
}
fn reach(lines: &[Service<'_>], i: usize, n: usize) -> u32 {
    let mut mask = 0;
    for (j, line) in lines.iter().enumerate() {
        let radius = [3, 4, 6, 4][line.mode];
        if line.stops.iter().any(|&s| dist(i, s, n) <= radius) {
            mask |= 1 << j;
        }
    }
    mask
}
impl Report {
    fn book(
        &mut self,
        lines: &[Service<'_>],
        from: u32,
        to: u32,
        steps: usize,
        cycle: bool,
    ) -> usize {
        if (1..=5).contains(&steps) {
            return 0;
        }
        if from & to != 0 {
            self.board[lines[(from & to).trailing_zeros() as usize].mode] += 1;
            return 3;
        }
        for (i, first) in lines.iter().enumerate() {
            let change = first.connections & to;
            if from & (1 << i) != 0 && change != 0 {
                self.board[first.mode] += 1;
                self.board[lines[change.trailing_zeros() as usize].mode] += 1;
                return 4;
            }
        }
        match steps {
            0 => 5,
            1..=18 if !cycle => 0,
            1..=36 => 1,
            _ if cycle && steps <= 54 => 1,
            _ => {
                self.cars += 1;
                2
            }
        }
    }
    pub(super) fn read(l: &Life, t: &Town, s: &Stats) -> Self {
        let mut report = Self::default();
        let mut lots: [Vec<usize>; 5] = Default::default();
        for i in t.occupied() {
            if !s.served[i] {
                continue;
            }
            let tile = t.cells[i];
            if tile.kind == Kind::Park {
                lots[4].push(i);
                continue;
            }
            if let Kind::Project(k) = tile.kind
                && catalog::get(k).id == "parking"
            {
                report.space += catalog::get(k).value.max(0) as usize;
            }
            match class(tile.kind) {
                Some(Class::Commerce)
                    if tile.level > 0 || matches!(tile.kind, Kind::Project(_)) =>
                {
                    lots[1].push(i)
                }
                Some(Class::Education) => lots[2].push(i),
                Some(Class::Health | Class::Safety) => lots[3].push(i),
                Some(Class::Tourism | Class::Culture | Class::Park) => lots[4].push(i),
                _ => {}
            }
        }
        let lines = services(l, t);
        let bikes: BTreeSet<_> = t
            .layered_sites()
            .filter(|&i| {
                t.layers(i).iter().any(|&k| {
                    matches!(
                        catalog::get(k).id,
                        "bikeLane" | "bikeLane502" | "stationCyclePath008"
                    )
                })
            })
            .collect();
        for p in l.people.iter().filter(|p| p.departed.is_none()) {
            let from = reach(&lines, p.home, t.n);
            for (purpose, sites) in lots.iter().enumerate() {
                if (purpose == 0 && !(18..65).contains(&p.age))
                    || (purpose == 2 && !(7..18).contains(&p.age))
                {
                    continue;
                }
                let target = if purpose == 0 {
                    p.work
                } else {
                    sites.iter().copied().min_by_key(|&i| dist(i, p.home, t.n))
                };
                let Some(i) = target else {
                    report.counts[purpose][5] += 1;
                    continue;
                };
                let way = transit::walk(t, p.home, i);
                let cycle = way.iter().any(|q| bikes.contains(q));
                let mode = report.book(&lines, from, reach(&lines, i, t.n), way.len(), cycle);
                report.counts[purpose][mode] += 1;
            }
        }
        report
    }
    pub(super) fn draw(&self, u: &mut Ui<'_>, phone: bool) {
        let (x, y, w, step, pitch, sz) = if phone {
            (12, 125, 366, 49, 52, 14)
        } else {
            (70, 178, 1135, 159, 56, 19)
        };
        u.text(x + 6, y, sz, MINT, "樣本旅次   依路網與營運中站點估計");
        for (i, name) in ["目的", "步行", "單車", "汽車", "直達", "轉乘", "缺口"]
            .iter()
            .enumerate()
        {
            u.text(x + 6 + step * i as i32, y + 43, sz, GOLD, name);
        }
        for (i, name) in ["工作", "購物", "教育", "服務", "休閒"].iter().enumerate() {
            let ay = y + 76 + i as i32 * pitch;
            u.0.panel(x, ay, w, pitch - 5, PANEL);
            u.text(x + 6, ay + 11, sz, TEXT, name);
            for (j, count) in self.counts[i].iter().enumerate() {
                u.text(
                    x + 6 + (j + 1) as i32 * step,
                    ay + 11,
                    sz,
                    TEXT,
                    count.to_string(),
                );
            }
        }
        let total = self.counts.iter().flatten().sum::<usize>();
        let missing = self.counts.iter().map(|r| r[5]).sum::<usize>();
        let ay = y + 85 + pitch * 5;
        u.text(
            x + 6,
            ay,
            sz,
            MINT,
            format!("需求 {total}   服務 {}   缺口 {missing}", total - missing),
        );
        u.text(
            x + 6,
            ay + 36,
            sz,
            TEXT,
            format!(
                "汽車 {}   停車位 {}   缺位 {}",
                self.cars,
                self.space,
                self.cars.saturating_sub(self.space)
            ),
        );
        u.text(
            x + 6,
            ay + 72,
            sz,
            TEXT,
            format!(
                "公車 {}    輕軌 {}    鐵路 {}    地鐵 {}",
                self.board[0], self.board[1], self.board[2], self.board[3]
            ),
        );
        u.text(x + 6, ay + 108, sz, MUTED, "每人每項一次。轉乘計兩次上車。");
        u.text(
            x + 6,
            ay + 140,
            sz,
            MUTED,
            "無目的地或無可行路線皆計入缺口。",
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_transfer_and_unserved_are_exclusive() {
        let mut report = Report::default();
        let lines = [
            Service {
                mode: 0,
                stops: &[10, 15],
                connections: 2,
            },
            Service {
                mode: 2,
                stops: &[15, 18],
                connections: 1,
            },
        ];
        assert_eq!(report.book(&lines, 1, 1, 20, false), 3);
        assert_eq!(report.book(&lines, 1, 2, 0, false), 4);
        assert_eq!(report.board, [2, 0, 1, 0]);
        assert_eq!(report.book(&[], 0, 0, 0, false), 5);
        assert_eq!(report.book(&[], 0, 0, 15, true), 1);
        assert_eq!(report.book(&[], 0, 0, 45, false), 2);
        assert_eq!(report.cars, 1);
    }
}
