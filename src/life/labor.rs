//! Daily block-level job matching (Lab 103312–25).
//! Employment is capped separately by the market on the next day.
use super::{BTreeMap, Graph, HashMap, Life, Services, Stats, Town, dist, parcels, width};

fn smooth(t: &Town, root: usize, target: f64) -> f64 {
    let prev = t.access_jobs.get(&root).copied().unwrap_or(1.);
    let mix = (1. - f64::from(t.mobility_grace) / 14.).max(0.15);
    let soft = 1. + mix * (target.clamp(0., 1.) - 1.);
    ((prev + (soft - prev) * 0.38) * 10000.).round() / 10000.
}

fn give(left: &mut f64, want: f64) -> f64 {
    let n = left.min(want);
    if n <= 0.02 {
        return 0.;
    }
    *left -= n;
    n
}
fn top(v: &mut Vec<(usize, f64)>, n: usize) {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(n);
}

impl Life {
    pub(crate) fn labor_access(&self, t: &Town, s: &Stats) -> BTreeMap<usize, f64> {
        let jobs = &s.market.active_positions;
        if jobs.is_empty() {
            return BTreeMap::new();
        }
        // No dense network allocation for vacant cities, even on 1000².
        if s.pop <= 0 || !jobs.values().any(|&v| v > 0.) {
            return jobs
                .iter()
                .filter(|(_, v)| **v > 0.)
                .map(|(&i, _)| (i, smooth(t, i, 0.)))
                .collect();
        }
        let g = Graph::new(t, s);
        let services = Services::new(self, t, &g);
        let b = parcels(t, s, &g);
        let n = t.n;
        let w = width(n);
        let block = |i: usize| {
            ((i / n / w * w + w / 2).min(n - 1)) * n + (i % n / w * w + w / 2).min(n - 1)
        };
        let indices: BTreeMap<_, _> = b.iter().enumerate().map(|(i, q)| (q.center, i)).collect();
        let mut capacity = vec![0.; b.len()];
        let mut previous = vec![false; b.len()];
        for (&root, &qty) in jobs {
            if qty > 0.
                && let Some(&i) = indices.get(&block(root))
            {
                capacity[i] += qty;
                previous[i] |= t.access_jobs.contains_key(&root);
            }
        }
        let mut left = capacity.clone();
        let mut workers: Vec<_> = b
            .iter()
            .enumerate()
            .filter(|(_, q)| q.people > 0.)
            .map(|(i, q)| (i, f64::from(q.people) * 0.60))
            .collect();
        let total = workers.iter().map(|q| q.1).sum::<f64>();
        let mut dests: Vec<_> = capacity
            .iter()
            .copied()
            .enumerate()
            .filter(|q| q.1 > 0.)
            .collect();
        let large = n > 216;
        top(&mut workers, if large { 180 } else { 150 });
        top(&mut dests, if large { 120 } else { 100 });
        let mut selected = 0.;
        let mut used = 0.;
        let mut opportunity = vec![0f64; b.len()];
        let mut cache = HashMap::new();
        for &(oi, budget) in &workers {
            selected += budget;
            let o = &b[oi];
            let mut cheap: Vec<_> = dests
                .iter()
                .filter(|&&(i, _)| left[i] > 0.02)
                .map(|&(i, q)| (i, q / (5. + 0.5 * dist(o.center, b[i].center, n) as f64)))
                .collect();
            if cheap.is_empty() {
                break;
            }
            top(&mut cheap, 14);
            let paths = g.block_paths(o.center, o.start);
            let from = services.access(&paths);
            let mut options = Vec::with_capacity(14);
            for (i, _) in cheap {
                let d = &b[i];
                let mut cost = if oi == i {
                    1.4
                } else {
                    (g.block_cost(&paths, d.center, 0) * 1.03).max(1.4)
                };
                if d.bike > 0. {
                    let bike = g.block_cost(&paths, d.center, 1);
                    cost = cost.min((bike * 0.55 + 2.5 + (8. - d.bike).max(0.) * 0.12).max(2.2));
                }
                if let Some(dest) = d.goals[0] {
                    cost = cost.min(
                        7. + paths.cost(dest, 2) * 0.98
                            + (s.traffic as f32 / 100.).clamp(0., 2.) * 7.,
                    );
                }
                if !services.empty() {
                    let to = cache
                        .entry(i)
                        .or_insert_with(|| services.access(&g.block_paths(d.center, None)));
                    cost = cost.min(services.best(&from, to).cost * 0.93);
                }
                if cost.is_finite() {
                    let cost = f64::from(cost);
                    options.push((i, capacity[i] / (5. + cost).powf(1.18)));
                    opportunity[i] += capacity[i] * (-cost / 28.).exp();
                }
            }
            top(&mut options, 9);
            let sum = options.iter().map(|q| q.1).sum::<f64>();
            let mut got = 0.;
            for &(i, score) in &options {
                got += give(&mut left[i], budget * score / sum);
            }
            if got < budget * 0.78 {
                for &(i, _) in &options {
                    got += give(&mut left[i], budget - got);
                    if got >= budget - 0.02 {
                        break;
                    }
                }
            }
            used += got;
        }

        // L103315 distributes overflow by the previous opportunity field.
        // Native saves retain last day's active roots but not the whole raster;
        // estimate the field from verified, currently reachable pairs only.
        let scale = (capacity.iter().sum::<f64>() * 0.18).max(18.);
        let weights: Vec<_> = left
            .iter()
            .enumerate()
            .filter_map(|(i, &rem)| {
                if rem <= 0.02 || !previous[i] {
                    return None;
                }
                let score = ((1. - (-opportunity[i] / scale).exp()) * 100.).round() / 100.;
                (score > 0.).then_some((i, rem * (0.15 + 0.85 * score)))
            })
            .collect();
        let sum = weights.iter().map(|q| q.1).sum::<f64>();
        let extra = (total - selected).max(0.);
        for &(i, weight) in &weights {
            used += give(&mut left[i], extra * weight / sum);
        }
        for &(i, _) in &weights {
            if total - used <= 0.02 {
                break;
            }
            used += give(&mut left[i], total - used);
        }
        jobs.iter()
            .filter_map(|(&root, &qty)| {
                if qty <= 0. {
                    return None;
                }
                let i = *indices.get(&block(root))?;
                let slots = capacity[i];
                let matched = (slots - left[i]) * slots / slots.max(1.);
                Some((root, smooth(t, root, matched / slots.max(1.))))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Cell, Kind};

    #[test]
    fn labor_dispatch_follows_broken_and_restored_road() {
        let mut t = Town::generate(72, 777, 3);
        t.cells.fill(Cell {
            kind: Kind::Grass,
            level: 0,
        });
        let road = t.n * 12 + 4;
        for i in road..=road + 16 {
            t.place(i, Kind::Road).unwrap();
        }
        let home = road - t.n;
        let job = home + 16;
        t.place(home, Kind::Home).unwrap();
        t.place(job, Kind::Shop).unwrap();
        t.cells[home].level = 1;
        t.cells[job].level = 1;
        let mut s = t.stats();
        s.pop = 10;
        s.jobs = 6;
        s.market.residents.insert(home, 10);
        s.market.active_positions.insert(job, 6.);
        t.mobility_grace = 0;
        let life = Life::default();
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&job], 1.);
        // Hold the census constant to isolate network reachability from power.
        t.place(road + 8, Kind::Clear).unwrap();
        t.access_jobs = life.labor_access(&t, &s);
        assert_eq!(t.access_jobs[&job], 0.62);
        t.place(road + 8, Kind::Road).unwrap();
        assert_eq!(life.labor_access(&t, &s)[&job], 0.7644);
        t.access_jobs.clear();
        s.market.active_positions.insert(job, 12.);
        assert_eq!(life.labor_access(&t, &s)[&job], 0.81);
    }
    #[test]
    fn labor_grace_is_city_wide_and_vacant_jobs_decay() {
        let mut t = Town::generate(72, 22, 3);
        let mut s = t.stats();
        s.pop = 0;
        let root = 123;
        s.market.active_positions.insert(root, 5.);
        t.mobility_grace = 14;
        let life = Life::default();
        assert_eq!(life.labor_access(&t, &s)[&root], 0.943);
        t.mobility_grace = 7;
        assert_eq!(life.labor_access(&t, &s)[&root], 0.81);
        t.mobility_grace = 0;
        assert_eq!(life.labor_access(&t, &s)[&root], 0.62);
        s.market.active_positions.insert(root, 0.);
        assert!(life.labor_access(&t, &s).is_empty());
    }
}
