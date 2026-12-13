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
    pub(super) fn reroute(&mut self, t: &Town, s: &Stats) {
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

#[cfg(test)]
mod tests {
    use super::*;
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
