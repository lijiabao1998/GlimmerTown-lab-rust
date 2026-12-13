//! The simulation continues the map stream. Visuals and sound never draw here.
use super::*;
use crate::terrain::Stream;

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sequence {
    pub(crate) state: u32,
    sky: u8,
    remaining: u8,
    #[serde(skip)]
    pub(crate) thunder: bool,
}
impl Sequence {
    pub(super) fn new(mut r: Stream) -> Self {
        // Weather interval, then the two city-name components.
        let remaining = 3 + r.choice(5) as u8;
        r.unit();
        r.unit();
        Self {
            state: r.0,
            remaining,
            ..Self::default()
        }
    }
    pub(super) fn unit(&mut self) -> f64 {
        let mut r = Stream(self.state);
        let v = r.unit();
        self.state = r.0;
        v
    }
    fn choose(&mut self, n: u8) -> u8 {
        (self.unit() * n as f64) as u8
    }
    fn forecast(&mut self, winter: bool) -> u8 {
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining == 0 {
            let current = self.sky;
            (self.sky, self.remaining) = match current {
                0 if self.unit() < 0.12 => (1, 3 + self.choose(6)),
                0 => (0, 3 + self.choose(5)),
                1 if self.unit() < 0.20 => (2, 1 + self.choose(2)),
                1 if self.unit() < 0.35 => (0, 4 + self.choose(6)),
                1 => (1, 2 + self.choose(3)),
                _ if self.unit() < 0.35 => (0, 4 + self.choose(6)),
                _ => (1, 2 + self.choose(4)),
            };
        }
        self.thunder = self.sky == 2 && !winter && self.unit() < 0.25;
        match self.sky {
            0 => 0,
            _ if winter => 2,
            1 => 1,
            _ => 3,
        }
    }
    pub(super) fn valid(&self) -> bool {
        self.sky <= 2 && self.remaining <= 9
    }
}
impl Town {
    pub(crate) fn resume_lab(&mut self) {
        self.sequence = Sequence {
            state: self.seed ^ self.day,
            ..Sequence::default()
        };
    }
    pub(super) fn forecast(&mut self) {
        let sky = self.sequence.forecast(self.season() == 3);
        self.weather = if self.hazard_days[7] > 0 {
            4
        } else if self.hazard_days[8] > 0 {
            2
        } else {
            sky
        };
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_stream_yields_lab_first_water_and_weather_draws() {
        for (seed, after_map, first) in [
            (777, 3408212946u32, 0.5710434424690902),
            (22, 842988011, 0.12388341221958399),
        ] {
            let mut t = Town::generate(72, seed, 1);
            assert_eq!(
                t.sequence.state,
                after_map.wrapping_add(0x6d2b79f5u32.wrapping_mul(3))
            );
            assert_eq!(t.sequence.unit(), first);
        }
    }
}
