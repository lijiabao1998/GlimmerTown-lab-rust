//! T299 city events. Web slot numbers are stable across v1 saves.
//! Event selection is calendar-based and never advances the simulation RNG.
use super::{Town, urban::runoff_hash};
use serde::{Deserialize, Serialize};

// T793 L75001–75061. Duration, mood points, income %, food %.
type Rule = (u8, i8, u8, u8);
const RULES: [Rule; 61] = [
    (6, 4, 100, 150),
    (8, 2, 125, 100),
    (6, 3, 120, 100),
    (5, 6, 110, 100),
    (7, 3, 130, 100),
    (5, 5, 115, 110),
    (5, 6, 110, 130),
    (4, 5, 120, 150),
    (3, 4, 130, 90),
    (3, 7, 105, 100),
    (7, 3, 140, 110),
    (5, 8, 90, 120),
    (6, 5, 115, 140),
    (10, 2, 125, 100),
    (4, 6, 100, 130),
    (3, 7, 130, 140),
    (5, 6, 85, 100),
    (7, 4, 105, 130),
    (3, 5, 120, 160),
    (6, 3, 115, 160),
    (7, 4, 125, 90),
    (5, 6, 110, 100),
    (8, 2, 135, 100),
    (4, 7, 100, 150),
    (3, 3, 105, 150),
    (5, 5, 95, 120),
    (3, 6, 110, 140),
    (6, 8, 100, 120),
    (4, 5, 105, 130),
    (3, 4, 110, 150),
    (5, -3, 80, 85),
    (7, -6, 90, 70),
    (6, -4, 75, 80),
    (10, -5, 70, 100),
    (5, -4, 85, 90),
    (4, -6, 80, 75),
    (6, -5, 95, 100),
    (8, -3, 90, 70),
    (5, -4, 90, 95),
    (3, -5, 70, 80),
    (4, -6, 80, 90),
    (10, -4, 85, 70),
    (3, -3, 90, 100),
    (6, -2, 95, 60),
    (4, -5, 85, 105),
    (5, -4, 90, 100),
    (4, 9, 110, 100),
    (6, 5, 130, 100),
    (5, 6, 100, 100),
    (3, 6, 90, 100),
    (7, 4, 120, 100),
    (5, 5, 125, 90),
    (6, 3, 115, 100),
    (5, 4, 112, 105),
    (4, 5, 105, 100),
    (6, 6, 108, 100),
    (5, 3, 97, 100),
    (4, 5, 118, 95),
    (5, 7, 112, 100),
    (3, 6, 125, 100),
    (6, 5, 115, 120),
];

#[derive(Clone, Copy, Default, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct CityEvent {
    slot: u8,
    remaining: u8,
}

impl CityEvent {
    pub fn valid(&self) -> bool {
        if self.remaining == 0 {
            return self.slot == 0;
        }
        RULES
            .get(usize::from(self.slot))
            .is_some_and(|r| self.remaining <= r.0)
    }

    pub(crate) fn from_lab(slot: i64, days: i64) -> Self {
        // L106128. Unknown slots disappear. A missing/zero countdown
        // denotes the final active day. Bound malformed durations.
        let Some(&rule) = usize::try_from(slot).ok().and_then(|i| RULES.get(i)) else {
            return Self::default();
        };
        Self {
            slot: slot as u8,
            remaining: days.clamp(1, i64::from(rule.0)) as u8,
        }
    }

    fn active(&self) -> Option<&'static Rule> {
        if self.remaining == 0 {
            return None;
        }
        RULES.get(usize::from(self.slot))
    }
}

impl Town {
    /// T793 L92560–64. Call once before evaluating the coming day.
    /// A closing event consumes this turn even on a new trigger date.
    pub fn step_event(&mut self, previous_population: i32) {
        if self.event.remaining > 0 {
            self.event.remaining -= 1;
            if self.event.remaining == 0 {
                self.event = CityEvent::default();
            }
            return;
        }
        let day = self.day.saturating_add(1);
        if previous_population > 50 && day > 15 && day.is_multiple_of(37) {
            let slot = (runoff_hash(day, 7, 888) * RULES.len() as f64) as usize;
            self.event = CityEvent {
                slot: slot as u8,
                remaining: RULES[slot].0,
            };
        }
    }

    pub fn event_happy(&self) -> f64 {
        self.event.active().map_or(0., |r| f64::from(r.1) / 100.)
    }

    pub fn event_food(&self) -> f64 {
        self.event.active().map_or(1., |r| f64::from(r.3) / 100.)
    }

    /// L93674. Income is in whole currency units before expenses.
    /// Even a neutral multiplier rounds during an event. JS ties round up.
    pub fn event_income(&self, amount: f64) -> f64 {
        let Some(rule) = self.event.active() else {
            return amount;
        };
        let adjusted = amount * (f64::from(rule.2) / 100.);
        if adjusted.fract() == -0.5 {
            adjusted.ceil()
        } else {
            adjusted.round()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t299_trigger_uses_previous_population_and_calendar_not_city_seed() {
        let mut town = Town::generate(72, 777, 1);
        town.day = 36;
        let state = town.sequence.state;
        town.step_event(50);
        assert_eq!(town.event, CityEvent::default());
        assert_eq!(town.event_income(10.25), 10.25);
        town.step_event(51);
        assert_eq!(town.event, CityEvent::from_lab(18, 3));
        assert_eq!(town.event_happy(), 0.05);
        assert_eq!(town.event_food(), 1.6);
        assert_eq!(town.event_income(15.5), 19.);
        for day in 38..=40 {
            town.day = day - 1;
            town.step_event(18);
            assert_eq!(town.event.remaining, (40 - day) as u8);
        }
        assert_eq!(town.event, CityEvent::default());
        town.day = 73;
        town.step_event(146);
        assert_eq!(town.event, CityEvent::from_lab(37, 8));
        assert_eq!(town.event_happy(), -0.03);
        assert_eq!(town.event_food(), 0.7);
        assert_eq!(town.event_income(15.), 14.);
        assert_eq!(town.sequence.state, state);
    }

    #[test]
    fn t299_ending_event_does_not_retrigger_and_legacy_slots_are_bounded() {
        let mut town = Town::generate(72, 22, 1);
        town.day = 36;
        town.event = CityEvent::from_lab(0, 0);
        assert_eq!(town.event_income(8.5), 9.);
        assert_eq!(town.event_income(-1.5), -1.);
        town.step_event(1000);
        assert_eq!(town.event, CityEvent::default());
        assert_eq!(town.event_food(), 1.);
        for (slot, &(days, _, _, _)) in RULES.iter().enumerate() {
            let event = CityEvent::from_lab(slot as i64, i64::MAX);
            assert_eq!(event.remaining, days);
            assert!(event.valid());
            let encoded = serde_json::to_vec(&event).unwrap();
            assert_eq!(
                serde_json::from_slice::<CityEvent>(&encoded).unwrap(),
                event
            );
            assert!(
                !CityEvent {
                    remaining: days + 1,
                    ..event
                }
                .valid()
            );
        }
        assert!(
            !CityEvent {
                slot: 61,
                remaining: 1
            }
            .valid()
        );
    }
}
