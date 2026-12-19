//! T141 representative paths and T129 congestion. Keep the previous routes
//! separately from the rolling load so a reload preserves the four-day phase.
use super::*;

fn exits(t: &Town, i: usize) -> impl Iterator<Item = usize> + '_ {
    let n = t.n;
    // North, east, south, west. Equal distances retain the first frontage.
    [
        (i >= n).then(|| i - n),
        (i % n + 1 < n).then_some(i + 1),
        (i + n < n * n).then_some(i + n),
        (!i.is_multiple_of(n)).then(|| i - 1),
    ]
    .into_iter()
    .flatten()
    .filter(|&j| t.cells[j].kind.is_road())
}

fn rebuild(t: &Town) -> BTreeMap<usize, u32> {
    let mut queue = VecDeque::new();
    let mut paths = HashMap::new();
    let roots = t
        .occupied()
        .filter(|&i| t.cells[i].level > 0 && matches!(t.cells[i].kind, Shop | Factory));
    for i in roots {
        for j in exits(t, i) {
            if paths.insert(j, (0u16, None)).is_none() {
                queue.push_back(j);
            }
        }
    }
    if queue.is_empty() {
        return BTreeMap::new();
    }
    while let Some(i) = queue.pop_front() {
        let distance = paths[&i].0 + 1;
        if distance >= 9999 {
            continue;
        }
        for j in exits(t, i) {
            if let std::collections::hash_map::Entry::Vacant(e) = paths.entry(j) {
                e.insert((distance, Some(i)));
                queue.push_back(j);
            }
        }
    }
    let mut visited = HashSet::new();
    let mut passes = BTreeMap::new();
    for i in t.occupied() {
        let c = t.cells[i];
        if !(c.kind == Home && c.level > 0
            || c.kind.entry().is_some_and(|e| e.class == Class::Housing))
        {
            continue;
        }
        if !visited.insert((i % t.n / 6, i / t.n / 6)) {
            continue;
        }
        let mut current = exits(t, i)
            .filter(|j| paths.contains_key(j))
            .min_by_key(|j| paths[j].0);
        for _ in 0..600 {
            let Some(road) = current else { break };
            *passes.entry(road).or_default() += 1;
            current = paths[&road].1;
        }
    }
    passes
}

impl Town {
    pub(super) fn roll_commute(&mut self) {
        if self.n == N {
            return;
        }
        if self.day.saturating_add(1).is_multiple_of(4) {
            self.commute_paths = rebuild(self);
        }
        for &road in self.commute_paths.keys() {
            self.road_load.entry(road).or_default();
        }
        self.road_load.retain(|road, load| {
            let trips = self.commute_paths.get(road).copied().unwrap_or_default();
            *load = (f64::from(*load) * 0.85 + f64::from(trips) * 0.15) as f32;
            *load > f32::EPSILON
        });
    }
    // T462 L103108–116, T491 L103282. Car fares consume the last
    // component survey. A fresh board has no survey, even when T129
    // already has representative commute loads on individual tiles.
    pub(crate) fn survey_roads(&mut self) {
        self.mobility_load.clear();
        let mut seen = HashSet::new();
        for (&root, &load) in &self.road_load {
            if load <= 0.
                || !self.cells[root].kind.is_road()
                || self.road_closed(root)
                || !seen.insert(root)
            {
                continue;
            }
            let mut tiles = vec![root];
            let mut sum = 0.;
            let mut total = 0.;
            let mut at = 0;
            while at < tiles.len() {
                let i = tiles[at];
                at += 1;
                sum += f64::from(self.road_load.get(&i).copied().unwrap_or(0.));
                total += 1. / self.road_pressure(i, 1.);
                for j in exits(self, i) {
                    if !self.road_closed(j) && seen.insert(j) {
                        tiles.push(j);
                    }
                }
            }
            let ratio = (sum / total).clamp(0., 2.) as f32;
            for j in tiles {
                self.mobility_load.insert(j, ratio);
            }
        }
    }
    pub(crate) fn surveyed_delay(&self, portal: Option<usize>) -> f32 {
        portal
            .and_then(|i| self.mobility_load.get(&i))
            .copied()
            .unwrap_or_default()
            * 7.
    }
    pub(super) fn road_pressure(&self, j: usize, load: f32) -> f64 {
        let k = self.cells[j].kind;
        if !k.is_road() {
            return 0.;
        }
        let cap = f64::from(k.road_cap())
            * if self.has(j, "flyover") { 1.28 } else { 1. }
            * if self.has(j, "interchange") { 1.55 } else { 1. };
        f64::from(load) / ((cap * 100.).round() / 100.).max(1.)
    }
    /// Roads that carry more than they were built for.
    pub(super) fn jams(&self) -> impl Iterator<Item = usize> + '_ {
        self.road_load
            .iter()
            .filter(|q| self.road_pressure(*q.0, *q.1) > 1.)
            .map(|q| *q.0)
    }
    pub(super) fn congestion(&self, i: usize) -> u32 {
        if self.road_load.is_empty() {
            return 0;
        }
        around(i, self.n, 1, 2)
            .filter(|&j| {
                self.road_load
                    .get(&j)
                    .is_some_and(|&load| self.road_pressure(j, load) > 1.)
            })
            .count() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t462_survey_is_component_specific_and_separate_from_the_daily_census() {
        let mut t = Town::generate(36, 777, 1);
        for i in [150, 151, 153] {
            t.cells[i] = Cell::flat(Road);
            t.sites.insert(i);
        }
        t.road_load.insert(150, 2.);
        assert_eq!(t.surveyed_delay(Some(151)), 0.);
        t.survey_roads();
        assert_eq!(t.surveyed_delay(Some(151)), 7. / Road.road_cap() as f32);
        assert_eq!(t.surveyed_delay(Some(153)), 0.);
        t.road_load.clear();
        t.survey_roads();
        assert_eq!(t.surveyed_delay(Some(150)), 0.);
    }
    #[test]
    fn representative_passes_include_both_ends_and_expire_after_rebuild() {
        let mut t = Town::generate(36, 777, 1);
        let start = 12 * t.n + 3;
        for (i, k) in (0..15).map(|j| (j + start, Road)).chain([
            (start + t.n, Home),
            (start + t.n + 1, Home),
            (start + t.n + 5, Home),
            (start + t.n + 11, Home),
            (start + 15, Shop),
        ]) {
            t.cells[i].kind = k;
            t.cells[i].level = 1;
            t.sites.insert(i);
        }
        t.day = 3;
        t.roll_commute();
        assert_eq!(t.commute_paths[&start], 1);
        assert_eq!(t.commute_paths[&(start + 5)], 2);
        assert_eq!(t.commute_paths[&(start + 14)], 3);
        assert_eq!(t.road_load[&(start + 14)], 0.45);
        t.cells[start + 15].level = 0;
        t.day += 1;
        t.roll_commute();
        assert_eq!(t.road_load[&(start + 14)], 0.8325);
        t.day = 7;
        t.roll_commute();
        assert!(t.commute_paths.is_empty());
        assert!(t.road_load[&(start + 14)] < 0.71);
    }
    #[test]
    fn only_strict_overload_inside_the_square_counts() {
        let mut t = Town::generate(36, 22, 1);
        let i = 15 * t.n + 15;
        for j in [i + 2 * t.n + 2, i + 1, i + 2, i + 3] {
            t.cells[j].kind = Road;
            t.road_load.insert(j, 2.1);
        }
        t.road_load.insert(i + 1, 2.);
        assert_eq!(t.congestion(i), 2);
    }
}
