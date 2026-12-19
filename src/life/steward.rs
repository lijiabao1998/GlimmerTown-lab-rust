//! T470. The automatic mayor's hands on the public transport: lines for idle
//! stops and stations, vehicles and platforms for crowded lines, and a metro.
use super::{
    Life,
    transit::{Line, Mode, Network, linked},
};
use crate::sim::{Stats, Town};

/// What the fullest line needs most, and its price.
pub(crate) struct Relief {
    line: usize,
    hall: bool,
    pub price: i32,
    pub text: String,
}

impl Line {
    /// The fullest period of the day against the seats on offer.
    fn crowding(&self) -> f64 {
        self.demand
            .iter()
            .zip(self.cap)
            .map(|(&n, cap)| f64::from(n) / f64::from(cap.max(1)))
            .fold(0., f64::max)
    }
    /// The same for the platforms of a metro line.
    fn platforms(&self) -> f64 {
        if self.mode != Mode::Metro {
            return 0.;
        }
        let room = [260, 650, 1200][usize::from(self.hall_level()).min(2)];
        let most = self.demand.iter().copied().max().unwrap_or(0);
        f64::from(most) / f64::from((room * self.stations.len() as i32).max(1))
    }
}

impl Network {
    /// Give every group of connected stops without a line one of its own.
    fn cover(&mut self, t: &Town) -> usize {
        let mut opened = 0;
        for mode in [Mode::Bus, Mode::Rail, Mode::Tram] {
            let idle = |l: &Line| l.mode == mode && l.stops.len() < 2;
            if mode != Mode::Bus && self.lines.iter().any(|l| l.mode == mode) {
                continue;
            }
            for group in linked(t, mode) {
                let taken = |l: &Line| {
                    l.mode == mode && l.stops.len() > 1 && l.stops.iter().any(|i| group.contains(i))
                };
                if self.lines.iter().any(taken) {
                    continue;
                }
                let index = match self.lines.iter().position(idle) {
                    Some(index) => index,
                    None => match self.new_line(mode) {
                        Ok(index) => index,
                        Err(_) => break,
                    },
                };
                let line = &mut self.lines[index];
                if mode == Mode::Bus {
                    let step = (group.len() / 8).max(1);
                    line.stops = group.iter().copied().step_by(step).take(8).collect();
                    line.fleet = line.fleet.max(2);
                } else {
                    line.fleet = (group.len() as i32 - 1).clamp(1, 2);
                    line.stops = group.into_iter().take(10).collect();
                }
                opened += 1;
            }
        }
        opened
    }
}

impl Life {
    /// Put idle stops and stations into service. Returns how many lines open.
    pub(crate) fn open_lines(&mut self, t: &Town, s: &Stats) -> usize {
        let opened = self.network.cover(t);
        if opened > 0 {
            self.network.update(t, s);
        }
        opened
    }
    pub(crate) fn lines_of(&self, tool: &str) -> usize {
        let Some(mode) = Mode::parse(tool) else {
            return 0;
        };
        let ready = |l: &&Line| l.mode == mode && l.built && l.stops.len() > 1;
        self.network.lines.iter().filter(ready).count()
    }
    /// The most crowded line that can still grow.
    pub(crate) fn bottleneck(&self) -> Option<Relief> {
        let load = |l: &Line| l.crowding().max(l.platforms());
        let (index, l) = self
            .network
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.ready() && l.crowding() > 0.85)
            .max_by(|a, b| load(a.1).total_cmp(&load(b.1)).then(b.0.cmp(&a.0)))?;
        if l.platforms() > 1. && l.hall_level() < 2 && l.worst.is_some() {
            return Some(Relief {
                line: index,
                hall: true,
                price: l.hall_price(),
                text: format!("擴建 {} 的車站", l.label()),
            });
        }
        (l.fleet < 12).then(|| Relief {
            line: index,
            hall: false,
            price: l.mode.price(),
            text: format!("{} 增備車輛", l.label()),
        })
    }
    /// Carry it out. The price has been paid.
    pub(crate) fn relieve(&mut self, need: &Relief, t: &Town, s: &Stats) {
        if let Some(l) = self.network.lines.get_mut(need.line) {
            if need.hall {
                l.improve();
            } else {
                l.fleet += 1;
            }
            self.network.update(t, s);
        }
    }
    /// Plan a metro line between the busiest quarters. It opens if the town
    /// can pay `purse` at most, and costs what this returns.
    pub(crate) fn dig_metro(&mut self, t: &Town, s: &Stats, purse: f64) -> Option<i32> {
        let focus = self.network.focus;
        let index = self.network.plan(t).ok()?;
        let line = &mut self.network.lines[index];
        let cost = line.costs;
        if line.path.is_empty() || cost <= 0 || f64::from(cost) > purse {
            self.network.lines.remove(index);
            self.network.focus = focus;
            return None;
        }
        line.built = true;
        self.network.update(t, s);
        Some(cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog,
        sim::{Cell, Kind},
    };

    #[test]
    fn idle_stops_get_a_line_and_a_crowded_line_gets_a_bus() {
        let mut t = Town::generate(72, 777, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        let start = 15 * 72 + 6;
        for i in start..=start + 24 {
            t.place(i, Kind::Road).unwrap();
        }
        let stop = Kind::Project(catalog::find("bus").unwrap());
        let mut life = Life::default();
        t.place(start, stop).unwrap();
        // One stop does not make a line.
        assert_eq!(life.open_lines(&t, &t.stats()), 0);
        for i in [start + 12, start + 24] {
            t.place(i, stop).unwrap();
        }
        assert_eq!(life.open_lines(&t, &t.stats()), 1);
        assert_eq!(life.open_lines(&t, &t.stats()), 0);
        assert_eq!(life.lines_of("busrt"), 1);
        assert_eq!(life.network.lines[0].stops.len(), 3);

        assert!(life.bottleneck().is_none());
        let line = &mut life.network.lines[0];
        (line.demand, line.cap) = ([90; 4], [100; 4]);
        let (fleet, price) = (line.fleet, line.mode.price());
        let need = life.bottleneck().expect("a crowded line");
        assert_eq!(need.price, price);
        life.relieve(&need, &t, &t.stats());
        assert_eq!(life.network.lines[0].fleet, fleet + 1);
        // A full depot ends it.
        let line = &mut life.network.lines[0];
        (line.demand, line.cap, line.fleet) = ([90; 4], [100; 4], 12);
        assert!(life.bottleneck().is_none());
    }
}
