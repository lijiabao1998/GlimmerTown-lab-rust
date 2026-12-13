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
    #[cfg(test)]
    pub(super) fn trace_draws(&self, phase: u8) {
        if std::env::var_os("GLIMMER_H02_STAGES").is_some() {
            println!(
                "DRAW,{},{},{},{}",
                self.seed, self.day, phase, self.sequence.state
            );
        }
    }

    pub(crate) fn resume_lab(&mut self) {
        // T793 L106030,106096: restoring a Lab snapshot starts a new
        // weather interval. The existing city name consumes no extra draws.
        let mut random = Stream(self.seed ^ self.day);
        let remaining = 3 + random.choice(5) as u8;
        self.weather = 0;
        self.sequence = Sequence {
            state: random.0,
            remaining,
            ..Sequence::default()
        };
    }
    pub(super) fn forecast(&mut self) {
        // L92560-85: called before evaluate(), which still holds yesterday's
        // calendar date. Winter suppresses thunder, not storm runoff.
        let tomorrow = self.day % 360;
        let sky = self.sequence.forecast(tomorrow >= 300);
        self.weather = if self.hazard_days[7] > 0 && (100..200).contains(&tomorrow) {
            4
        } else if self.hazard_days[8] > 0 {
            2
        } else {
            sky
        };
    }

    // T17 has three precipitation states. Snow and drought are display
    // overrides in Rust and must not erase the simulated precipitation.
    pub(crate) fn weather_code(&self) -> u8 {
        match self.weather {
            1 => 1,
            3 => 2,
            2 | 4 => self.sequence.sky,
            _ => 0,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t17_rain_roll_precedes_daily_mood_and_does_not_draw_for_steady_rain() {
        // Start at an observed pre-weather state. No city-specific forcing.
        let mut t = Town::blank();
        t.sequence = Sequence {
            state: 1173273066,
            remaining: 1,
            ..Default::default()
        };
        t.forecast();
        assert_eq!((t.weather_code(), t.sequence.remaining), (1, 6));
        let state = t.sequence.state;
        for _ in 0..5 {
            t.forecast();
            assert_eq!(t.sequence.state, state);
            assert_eq!(t.weather_code(), 1);
        }
        let mut copy: Sequence =
            serde_json::from_slice(&serde_json::to_vec(&t.sequence).unwrap()).unwrap();
        assert_eq!(copy.forecast(false), t.sequence.forecast(false));
        assert_eq!(copy.state, t.sequence.state);
    }
    #[test]
    fn t17_first_winter_day_preserves_storm_strength_without_thunder_draw() {
        let mut t = Town::blank();
        t.day = 300;
        t.sequence.sky = 2;
        t.sequence.remaining = 2;
        let state = t.sequence.state;
        t.forecast();
        assert_eq!((t.weather, t.weather_code()), (2, 2));
        assert_eq!(t.sequence.state, state);
        t.day = 360;
        t.sequence.remaining = 2;
        t.forecast();
        assert_eq!((t.weather, t.weather_code()), (3, 2));
        assert_ne!(t.sequence.state, state);
    }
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
