//! The planned bends, platforms and tunnel length belong to the built line.
//! Re-zoning a parcel crossed by a tunnel must not move an existing station.
use super::{Class, Kind, Line, Metro, Network, Town, class, distance, metro_path};
use std::collections::{BTreeMap, BTreeSet};

fn urban(k: Kind) -> bool {
    !matches!(k, Kind::Water | Kind::Tree | Kind::Hill | Kind::Grass) && !k.is_road()
}

fn resistance(t: &Town, path: &[usize], grade: usize) -> usize {
    path.iter()
        .map(|&i| {
            let k = t.cells[i].kind;
            if grade == 1 {
                100
            } else if k.is_road() {
                82
            } else if k == Kind::Water {
                145
            } else if urban(k) {
                170
            } else {
                100
            }
        })
        .sum()
}

impl Line {
    pub(super) fn subway(&mut self, t: &Town) {
        let fixed = self.built && self.bends.len() + 1 == self.stops.len();
        if !fixed {
            self.bends.clear();
        }
        for (j, pair) in self.stops.windows(2).enumerate() {
            let [a, b] = [pair[0], pair[1]];
            let mut segment = if fixed {
                metro_path(a, b, t.n, self.bends[j])
            } else {
                let east = metro_path(a, b, t.n, true);
                let south = metro_path(a, b, t.n, false);
                let horizontal =
                    resistance(t, &east, self.grade) <= resistance(t, &south, self.grade);
                self.bends.push(horizontal);
                if horizontal { east } else { south }
            };
            self.path.extend(segment.drain(usize::from(j > 0)..));
        }
        if !fixed || self.stations.is_empty() {
            // Place intermediate platforms six tiles apart, leaving clearance
            // at hand-picked nodes, including any future nodes on this path.
            let mut stops: BTreeSet<usize> = self.stops.iter().copied().collect();
            for &p in self.path.iter().step_by(6) {
                let (x, y) = (p % t.n, p / t.n);
                let near = (y.saturating_sub(2)..=(y + 2).min(t.n - 1)).any(|v| {
                    (x.saturating_sub(2)..=(x + 2).min(t.n - 1)).any(|u| {
                        distance(v * t.n + u, p, t.n) < 3 && stops.contains(&(v * t.n + u))
                    })
                });
                if !near {
                    stops.insert(p);
                }
            }
            self.stations = self
                .path
                .iter()
                .copied()
                .filter(|i| stops.remove(i))
                .collect();
            let mut tunnel: Vec<bool> = self
                .path
                .iter()
                .map(|&i| {
                    let k = t.cells[i].kind;
                    self.grade == 1 || (self.grade == 0 && (k == Kind::Water || urban(k)))
                })
                .collect();
            if self.grade == 0 && tunnel.len() > 4 {
                let initial = tunnel.clone();
                for (j, s) in initial.windows(3).enumerate() {
                    if s[0] == s[2] {
                        tunnel[j + 1] = s[0];
                    }
                }
            }
            self.under = tunnel.into_iter().filter(|b| *b).count();
        }
        self.costs = (80 * self.stations.len() + 6 * (self.path.len() + self.under)) as i32;
    }

    pub(in crate::life) fn reverse(&mut self) {
        self.stops.reverse();
        self.stations.reverse();
        self.bends.reverse();
        for b in &mut self.bends {
            *b = !*b;
        }
    }
    pub(in crate::life) fn hall_level(&self) -> u8 {
        if self.mode == Metro {
            self.worst
                .and_then(|i| self.halls.get(&i))
                .copied()
                .unwrap_or(0)
        } else {
            self.upgrade
        }
    }
    pub(in crate::life) fn hall_price(&self) -> i32 {
        let base = if self.mode == Metro { 350 } else { 200 };
        base * (1 + i32::from(self.hall_level()))
    }
    pub(in crate::life) fn improve(&mut self) {
        if self.mode == Metro {
            if let Some(i) = self.worst {
                *self.halls.entry(i).or_default() += 1;
            }
        } else {
            self.upgrade += 1;
        }
    }
}

impl Network {
    // Propose an unbuilt corridor. Use only occupied cells even on large maps.
    // A player can inspect the quoted price and edit the draft before paying.
    pub(in crate::life) fn plan(&mut self, t: &Town) -> Result<usize, String> {
        let mut grid = BTreeMap::new();
        let stats = t.stats();
        for i in t.occupied() {
            if !crate::life::active_site(t, &stats, i) {
                continue;
            }
            let tile = t.cells[i];
            let weight = match class(tile.kind) {
                Some(Class::Housing | Class::Commerce) => match tile.kind {
                    Kind::Project(k) => crate::catalog::get(k).value.max(1) as usize,
                    _ => [0, 8, 22, 54][usize::from(tile.level).min(3)],
                },
                Some(Class::Transit) if !tile.kind.is_road() => 200,
                Some(Class::Tourism | Class::Culture) => 70,
                _ => continue,
            };
            if weight == 0 {
                continue;
            }
            let (x, y) = (i % t.n, i / t.n);
            let p = grid.entry((x / 10, y / 10)).or_insert((0, 0, 0, 0));
            p.0 += x;
            p.1 += y;
            p.2 += weight;
            p.3 += 1;
        }
        let mut zones: Vec<_> = grid
            .into_values()
            .filter(|p| p.2 >= 40)
            .filter_map(|(x, y, w, c)| {
                let i = ((y + c / 2) / c) * t.n + (x + c / 2) / c;
                (t.cells[i].kind != Kind::Water).then_some((i, w))
            })
            .collect();
        if zones.len() < 3 {
            return Err("至少需要三個客流充足的街區".into());
        }
        zones.sort_by_key(|z| std::cmp::Reverse(z.1));
        let existing: Vec<_> = self
            .lines
            .iter()
            .filter(|l| l.mode == Metro && l.built)
            .flat_map(|l| l.stations.iter())
            .copied()
            .collect();
        let start = zones
            .iter()
            .take(15)
            .max_by_key(|&&(i, w)| {
                w * existing
                    .iter()
                    .map(|&q| distance(i, q, t.n))
                    .min()
                    .unwrap_or(18)
                    .min(18)
            })
            .unwrap()
            .0;
        let (mut left, mut right, mut top, mut bottom) = (t.n, 0, t.n, 0);
        for &(p, _) in &zones {
            left = left.min(p % t.n);
            right = right.max(p % t.n);
            top = top.min(p / t.n);
            bottom = bottom.max(p / t.n);
        }
        let span = (42 * (right - left + bottom - top)).div_ceil(100).max(14);
        let end = zones
            .iter()
            .filter(|&&(p, _)| distance(p, start, t.n) >= span)
            .max_by_key(|&&(p, w)| w * distance(p, start, t.n))
            .ok_or("主要街區之間的距離不足")?
            .0;
        let offset = |p: usize| {
            (
                (p % t.n) as f64 - (start % t.n) as f64,
                (p / t.n) as f64 - (start / t.n) as f64,
            )
        };
        let (dx, dy) = offset(end);
        let length = dx.hypot(dy);
        let mut candidates: Vec<_> = zones
            .iter()
            .filter_map(|&(i, _)| {
                let (x, y) = offset(i);
                let along = (x * dx + y * dy) / length;
                let away = (x * dy - y * dx).abs() / length;
                (along > 2.0 && along < length - 2.0 && away < 12.0 && distance(end, i, t.n) >= 4)
                    .then_some((along, i))
            })
            .collect();
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut nodes = vec![start];
        let mut last = 0.;
        for (along, i) in candidates {
            if along - last >= 8.0 && nodes.len() + 1 < Metro.max_stops() {
                nodes.push(i);
                last = along;
            }
        }
        nodes.push(end);
        let id = self.new_line(Metro)?;
        self.lines[id].stops = nodes;
        self.update(t, &stats);
        Ok(id)
    }
}
