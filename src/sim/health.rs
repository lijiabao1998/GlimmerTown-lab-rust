//! T38 day ordering. An ordinary illness and the T137 outbreak have
//! independent clocks. Recorded cases survive a save between daily draws.
use super::*;

impl Town {
    pub(super) fn clear_illness(&mut self, i: usize) {
        self.ailments.remove(&i);
        self.sick_days.remove(&i);
    }

    pub(super) fn age_cases(&mut self, lots: &[usize]) {
        self.sick_days.retain(|i, _| self.ailments.contains(i));
        for &i in lots {
            if !self.ailments.contains(&i) || self.deaths.contains_key(&i) {
                continue;
            }
            let days = self.sick_days.entry(i).or_default();
            *days = days.saturating_add(1);
            if *days >= 3 && self.sequence.unit() < 0.10 {
                self.clear_illness(i);
                self.deaths.insert(i, 0);
                self.note("住宅發生喪事，附近居民需要墓園服務");
            }
        }
    }
    pub(super) fn age_deaths(&mut self) {
        self.deaths.retain(|&i, d| {
            *d = d.saturating_add(1);
            // L92644–45: the ten-day expiry clears illness too. The site
            // re-enters today's ordinary sickness draw before mortality.
            if *d >= 10 {
                self.ailments.remove(&i);
                self.sick_days.remove(&i);
            }
            *d < 10 && self.cells[i].kind == Home && self.cells[i].level > 0
        });
    }
    pub(super) fn grief(&self) -> HashSet<usize> {
        let mut affected = HashSet::new();
        if self.deaths.is_empty() {
            return affected;
        }
        let mut capacity = 0;
        let mut covered = HashSet::new();
        for i in self.occupied() {
            let (beds, r) = match self.cells[i].kind.id() {
                "cemetery" => (3, 10),
                "bigCemetery" => (24, 16),
                "crematorium" => (40, 12),
                _ => continue,
            };
            capacity += beds;
            covered.extend(around(i, self.n, 1, r).filter(|j| self.deaths.contains_key(j)));
        }
        for &i in self.deaths.keys() {
            if capacity > 0 && covered.contains(&i) {
                capacity -= 1;
                continue;
            }
            affected.extend(
                around(i, self.n, 1, 6)
                    .filter(|&j| self.cells[j].kind == Home && !self.deaths.contains_key(&j)),
            );
        }
        affected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn third_day_is_first_mortality_draw_and_grief_expires() {
        let mut t = Town::blank();
        let i = 9 * N + 5;
        for j in [i, i + 6, i + 7] {
            t.cells[j] = Cell {
                kind: Home,
                level: 1,
            };
        }
        t.ailments.insert(i);
        let start = t.sequence.state;
        t.age_cases(&[i]);
        t.age_cases(&[i]);
        assert_eq!(start, t.sequence.state);
        let mut copy: Town = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        copy.age_cases(&[i]);
        assert_eq!(copy.sequence.state, start.wrapping_add(0x6d2b79f5));
        t.clear_illness(i);
        t.deaths.insert(i, 0);
        assert_eq!(t.grief(), HashSet::from([i + 6]));
        assert!(t.tax_suspended(i));
        for _ in 0..9 {
            t.age_deaths();
        }
        assert!(t.deaths.contains_key(&i));
        t.age_deaths();
        assert!(!t.tax_suspended(i));
    }
}
