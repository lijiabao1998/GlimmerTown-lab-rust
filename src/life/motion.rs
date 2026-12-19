//! Lab T295b uses real time for walking, independently of simulation speed.
//! Paths are stored road-only in saves. Home/work are the two extra endpoints.
use super::{Class, Life, Resident, Stats, Town, class, transit};

#[derive(Clone, Default)]
pub(super) struct Motion {
    work: bool,
    walking: bool,
    distance: f32,
}
impl Resident {
    fn at(&self, j: usize) -> usize {
        let n = self.commute.len() + 1;
        let k = if self.motion.work {
            n - j.min(n)
        } else {
            j.min(n)
        };
        if k == 0 {
            self.home
        } else {
            self.commute
                .get(k - 1)
                .copied()
                .unwrap_or_else(|| self.work.unwrap_or(self.home))
        }
    }
    pub(super) fn location(&self) -> usize {
        self.at(if self.motion.walking {
            self.motion.distance.round() as usize
        } else {
            0
        })
    }
    fn move_for(&mut self, daylight: bool, dt: f32) {
        if self.work.is_none() || self.departed.is_some() {
            self.motion = Motion::default();
            return;
        }
        if !self.motion.walking && self.motion.work != daylight {
            if self.commute.is_empty() {
                self.motion.work = daylight;
                return;
            }
            self.motion.walking = true;
            self.motion.distance = 0.;
        }
        if self.motion.walking {
            self.motion.distance += dt * 0.9;
            if self.motion.distance >= (self.commute.len() + 1) as f32 {
                self.motion = Motion {
                    work: !self.motion.work,
                    ..Motion::default()
                };
            }
        }
    }
}
impl Life {
    pub fn advance(&mut self, dt: f32, hour: f32) {
        let sunlight = ((hour / 24. - 0.25) * std::f32::consts::TAU).sin().max(0.);
        let daytime = 0.34 + 0.66 * sunlight.powf(0.7) > 0.52;
        for p in &mut self.people {
            p.move_for(daytime, dt.clamp(0., 0.05));
        }
    }
    pub fn travellers(&self) -> impl Iterator<Item = (u32, usize, usize, f32)> {
        self.people
            .iter()
            .filter(|p| {
                p.motion.walking
                    && p.departed.is_none()
                    && p.work.is_some()
                    && !p.commute.is_empty()
            })
            .map(|p| {
                let i = p.motion.distance as usize;
                (p.id, p.at(i), p.at(i + 1), p.motion.distance.fract())
            })
    }
    pub(crate) fn reroute(&mut self, t: &Town, s: &Stats) {
        for p in &mut self.people {
            let Some(w) = p.work else {
                p.motion = Motion::default();
                continue;
            };
            if p.departed.is_some() {
                continue;
            }
            if !super::active_site(t, s, p.home)
                || !super::active_site(t, s, w)
                || class(t.cells[p.home].kind) != Some(Class::Housing)
                || !matches!(
                    class(t.cells[w].kind),
                    Some(Class::Commerce | Class::Office | Class::Industry)
                )
            {
                p.commute.clear();
                p.motion = Motion::default();
            } else if p.commute.is_empty()
                || p.commute
                    .iter()
                    .any(|&i| !t.cells[i].kind.is_road() || t.road_closed(i))
            {
                p.commute = transit::walk(t, p.home, w);
                p.motion = Motion::default();
            }
        }
    }
}

// Visual-only vehicle state. It never consumes growth RNG or enters saves.
#[derive(Default, Clone)]
pub(super) struct Traffic {
    cars: Vec<Car>,
    buses: std::collections::BTreeMap<(usize, usize), Bus>,
    visible: Vec<(u32, usize, usize, f32, u8)>,
    seed: u32,
}
#[derive(Clone)]
struct Car {
    id: u32,
    from: usize,
    to: usize,
    progress: f32,
}
#[derive(Clone, Default)]
struct Bus {
    index: usize,
    back: bool,
    wait: f32,
    progress: f32,
}
fn draw(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed
}
fn drive(t: &Town, i: usize) -> bool {
    t.cells.get(i).is_some_and(|c| c.kind.is_road()) && !t.road_closed(i)
}
fn turn(t: &Town, i: usize, prev: usize, seed: &mut u32) -> Option<usize> {
    let mut dirs = [0; 4];
    let mut n = 0;
    for j in [i.wrapping_sub(t.n), i + 1, i + t.n, i.wrapping_sub(1)] {
        if j != prev
            && drive(t, j)
            && (i % t.n).abs_diff(j % t.n) + (i / t.n).abs_diff(j / t.n) == 1
        {
            dirs[n] = j;
            n += 1;
        }
    }
    if n > 0 {
        Some(dirs[draw(seed) as usize % n])
    } else {
        drive(t, prev).then_some(prev)
    }
}
fn speed(t: &Town, s: &Stats, i: usize, bus: bool) -> f32 {
    let has = |id| t.layers(i).iter().any(|&k| crate::catalog::get(k).id == id);
    let kind = match t.cells[i].kind {
        super::Kind::Project(k) => crate::catalog::get(k).id,
        _ => "",
    };
    let base = if bus {
        // L94828/94885/103175: transit has separate lane and priority weights.
        1.1 * if kind == "hwy" { 1.6 } else { 1. } * if has("busLane") { 1.3 } else { 1. }
    } else {
        let road = match kind {
            "alley" => 0.5,
            "coll" => 1.4,
            "art" => 2.0,
            "hwy" => 3.5,
            _ => 1.,
        };
        1.5 * road
            * if has("busLane") { 1.05 } else { 1. }
            * if has("flyover") { 1.16 } else { 1. }
            * if has("interchange") { 1.08 } else { 1. }
    };
    base * t.policy.junction_factor(t, s, i, if bus { 1 } else { 0 }) as f32
}
impl Life {
    #[cfg(test)]
    pub fn vehicles(&self) -> impl Iterator<Item = (u32, usize, usize, f32, u8)> + '_ {
        self.network.traffic.visible.iter().copied()
    }
    pub fn advance_with(&mut self, dt: f32, hour: f32, t: &Town, s: &Stats) {
        self.advance(dt, hour);
        let dt = dt.clamp(0., 0.05);
        if dt <= 0. {
            return;
        }
        let riders = self.riders();
        let traffic = &mut self.network.traffic;
        traffic.visible.clear();
        if traffic.seed == 0 {
            traffic.seed = t.seed.max(1);
        }
        // L94618–94626. Fall back to ridership when the OD ledger is closed.
        let limit = ((s.pop - riders).max(0) as usize / 26).min((64 * t.n + 36) / 72);
        traffic.cars.truncate(limit);
        let seed = &mut traffic.seed;
        if traffic.cars.len() < limit && draw(seed) % 100 < 22 {
            for _ in 0..30 {
                let from = draw(seed) as usize % t.cells.len();
                if drive(t, from)
                    && let Some(to) = turn(t, from, usize::MAX, seed)
                {
                    traffic.cars.push(Car {
                        id: draw(seed),
                        from,
                        to,
                        progress: draw(seed) as f32 / u32::MAX as f32,
                    });
                    break;
                }
            }
        }
        let mut nearby = std::collections::HashMap::<usize, u16>::new();
        for c in &traffic.cars {
            *nearby.entry(c.from).or_default() += 1;
        }
        traffic.cars.retain_mut(|car| {
            if !drive(t, car.from) || !drive(t, car.to) {
                return false;
            }
            let i = car.from;
            let count = [i, i.wrapping_sub(t.n), i + t.n, i.wrapping_sub(1), i + 1]
                .into_iter()
                .filter(|&j| (i % t.n).abs_diff(j % t.n) <= 1)
                .filter_map(|j| nearby.get(&j))
                .sum::<u16>();
            let variation = 0.82 + 0.46 * car.id as f32 / u32::MAX as f32;
            car.progress +=
                dt * speed(t, s, i, false) * variation * if count >= 3 { 0.55 } else { 1. };
            if car.progress >= 1. {
                let Some(next) = turn(t, car.to, i, seed) else {
                    return false;
                };
                car.from = car.to;
                car.to = next;
                car.progress -= 1.;
            }
            traffic
                .visible
                .push((car.id, car.from, car.to, car.progress, 1));
            true
        });
        let mut old = std::mem::take(&mut traffic.buses);
        for line in &self.network.lines {
            if line.mode != transit::Mode::Bus || !line.ready() || line.path.len() < 2 {
                continue;
            }
            for slot in 0..(line.fleet as usize).min(3) {
                let key = (line.slot, slot);
                let path = &line.path;
                let mut bus = old.remove(&key).unwrap_or_else(|| {
                    let start = line.stops[slot % line.stops.len()];
                    Bus {
                        index: path.iter().position(|&i| i == start).unwrap_or_default(),
                        wait: 0.35,
                        ..Default::default()
                    }
                });
                let last = path.len() - 1;
                bus.index = bus.index.min(last);
                if bus.index == 0 || bus.index == last {
                    bus.back = bus.index == last;
                }
                let next = if bus.back {
                    bus.index - 1
                } else {
                    bus.index + 1
                };
                let here = path[bus.index];
                let there = path[next];
                if !drive(t, here) || !drive(t, there) {
                    continue;
                }
                if bus.wait > 0. {
                    bus.wait -= dt;
                } else {
                    bus.progress += dt * speed(t, s, here, true);
                }
                let id = 0x4000_0000 + (line.slot * 4 + slot) as u32;
                traffic
                    .visible
                    .push((id, here, there, bus.progress.min(1.), 2));
                if bus.progress >= 1. {
                    bus.index = next;
                    bus.progress -= 1.;
                    if line.stops.contains(&there) {
                        bus.progress = 0.;
                        bus.wait = 0.5;
                    }
                }
                traffic.buses.insert(key, bus);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transit_vehicles_wait_depart_and_stop_on_a_broken_route() {
        use crate::sim::{Cell, Kind};
        let mut t = Town::generate(72, 777, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        let a = t.n * 24 + 8;
        for i in a..=a + 10 {
            t.place(i, Kind::Road).unwrap();
        }
        let mut l = Life::default();
        for i in [a, a + 10] {
            t.place(i, Kind::Project(crate::catalog::find("bus").unwrap()))
                .unwrap();
            l.route_point("busrt", i, &t).unwrap();
        }
        let stats = t.stats();
        l.advance_with(0.05, 12., &t, &stats);
        let first = l.vehicles().next().unwrap();
        assert_eq!((first.1, first.2, first.3, first.4), (a, a + 1, 0., 2));
        for _ in 0..10 {
            l.advance_with(0.05, 12., &t, &stats);
        }
        let next = l.vehicles().next().unwrap();
        assert!(next.3 > 0.);
        let step = 1.1 * t.policy.junction_factor(&t, &stats, a, 1) as f32 * 0.05;
        l.advance_with(0.05, 12., &t, &stats);
        assert!((l.vehicles().next().unwrap().3 - next.3 - step).abs() < 1e-5);
        t.place(a + 5, Kind::Clear).unwrap();
        let stats = t.stats();
        l.refresh(&t, &stats);
        l.advance_with(0.05, 12., &t, &stats);
        assert_eq!(l.vehicles().count(), 0);
    }
    #[test]
    fn daylight_commute_reaches_work_then_returns_at_night() {
        let mut city = Life::default();
        let mut p = super::super::sample(1, 777, 8);
        p.work = Some(12);
        p.commute = vec![9, 10, 11];
        city.people.push(p);
        assert_eq!(city.map_commutes().count(), 1);
        city.advance(2., 5.);
        assert!(city.travellers().next().is_none());
        city.advance(2., 12.);
        let (_, a, b, x) = city.travellers().next().unwrap();
        assert_eq!((a, b), (8, 9));
        assert!((x - 0.045).abs() < 0.0001);
        for _ in 0..90 {
            city.advance(0.05, 12.);
        }
        assert_eq!(city.people[0].location(), 12);
        assert_eq!(city.travellers().count(), 0);
        city.advance(0.05, 21.);
        assert_eq!(city.travellers().next().unwrap().1, 12);
        for _ in 0..90 {
            city.advance(0.05, 21.);
        }
        assert_eq!(city.people[0].location(), 8);
    }
}
