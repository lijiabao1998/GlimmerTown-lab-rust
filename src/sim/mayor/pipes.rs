//! The pipes under the town as the mayor reads them. The supply decides who
//! has water and a drain. The districts tell what the others lack: a pipe, a
//! source behind it, or room in the works (T449, T451).
use super::*;

/// How many cells of pipe a source can feed.
const REACH: u8 = 90;

/// Connected pipes. Every tile knows the number of its network.
pub(super) struct Pipes {
    net: HashMap<usize, usize>,
    pub count: usize,
}
impl Pipes {
    /// Water mains and sewer mains join the common pipes.
    pub fn new(t: &Town, main: &str) -> Self {
        let pipe = |i: usize| t.has(i, "wpipe") || t.has(i, main);
        let (mut net, mut count) = (HashMap::new(), 0);
        for start in t.layered_sites().filter(|&i| pipe(i)) {
            if net.contains_key(&start) {
                continue;
            }
            let mut open = vec![start];
            net.insert(start, count);
            while let Some(i) = open.pop() {
                for j in adjacent(i, t.n).filter(|&j| pipe(j)) {
                    net.entry(j).or_insert_with(|| {
                        open.push(j);
                        count
                    });
                }
            }
            count += 1;
        }
        Self { net, count }
    }
    /// The network below a building or along its walls.
    pub fn at(&self, t: &Town, i: usize) -> Option<usize> {
        around_lot(t, i).find_map(|j| self.net.get(&j).copied())
    }
}
/// The cells below a building, then those along its walls.
pub(super) fn around_lot(t: &Town, i: usize) -> impl Iterator<Item = usize> {
    let n = t.n;
    let size = t
        .towers
        .get(&i)
        .copied()
        .unwrap_or_else(|| t.cells[i].kind.size());
    footprint(i, n, size).chain(footprint(i, n, size).flat_map(move |j| adjacent(j, n)))
}

/// What a building without service lacks.
#[derive(Debug, PartialEq)]
pub(super) enum Lack {
    Pipe,
    /// A source for the pipes of this district.
    Source(usize),
    /// Room in the works of these districts.
    Room(Vec<usize>),
}

/// Pipes that touch the same works belong together, because the works join
/// them inside.
#[derive(Default)]
pub(super) struct Districts {
    of: HashMap<usize, usize>,
    /// The pipes of each district, row by row.
    pub cells: Vec<Vec<usize>>,
    room: Vec<i32>,
    /// Pipes that a source feeds, the nearest first.
    pub fed: Vec<usize>,
    hops: HashMap<usize, u8>,
}
impl Districts {
    pub fn water(t: &Town) -> Self {
        Self::new(t, |k| match tool(k) {
            "water" => Some(80),
            "desalination" | "riverIntake" | "groundwater" | "waterTreatment" => {
                k.entry().map(|e| e.value)
            }
            _ => None,
        })
    }
    pub fn sewage(t: &Town) -> Self {
        Self::new(t, |k| match tool(k) {
            "sewage" | "advancedSewage" => k.entry().map(|e| e.value),
            _ => None,
        })
    }
    fn new(t: &Town, works: impl Fn(Kind) -> Option<i32>) -> Self {
        let n = t.n;
        let runs = Pipes::new(t, "wpipe");
        let mut district: Vec<usize> = (0..runs.count).collect();
        let mut sources = Vec::new();
        for i in t.occupied() {
            let k = t.cells[i].kind;
            let Some(value) = works(k).filter(|_| t.availability(i) > 0.) else {
                continue;
            };
            let mut taps = Vec::new();
            for j in footprint(i, n, k.size()).flat_map(|a| beside(a, n)) {
                if runs.net.contains_key(&j) && !taps.contains(&j) {
                    taps.push(j);
                }
            }
            let mut joined = taps.iter().map(|i| district[runs.net[i]]);
            if let Some(first) = joined.next() {
                let others: Vec<_> = joined.collect();
                for d in district.iter_mut().filter(|d| others.contains(d)) {
                    *d = first;
                }
            }
            sources.push((value, taps));
        }
        let mut s = Self::default();
        let mut number = HashMap::new();
        for i in t.layered_sites().filter(|i| runs.net.contains_key(i)) {
            let d = *number.entry(district[runs.net[&i]]).or_insert_with(|| {
                s.cells.push(Vec::new());
                s.room.push(0);
                s.cells.len() - 1
            });
            s.of.insert(i, d);
            s.cells[d].push(i);
        }
        for (value, taps) in sources {
            if let Some(i) = taps.first() {
                s.room[s.of[i]] += value;
            }
            for i in taps {
                if s.hops.insert(i, 0).is_none() {
                    s.fed.push(i);
                }
            }
        }
        let mut next = 0;
        while let Some(&i) = s.fed.get(next) {
            next += 1;
            let d = s.hops[&i];
            for j in beside(i, n).filter(|j| d < REACH && s.of.contains_key(j)) {
                s.hops.entry(j).or_insert_with(|| {
                    s.fed.push(j);
                    d + 1
                });
            }
        }
        s
    }
    pub fn feeds(&self, i: usize) -> bool {
        self.hops.contains_key(&i)
    }
    pub fn pipes(&self) -> usize {
        self.of.len()
    }
    /// The districts within two cells, the nearest first and then the one
    /// with the most room.
    fn near(&self, i: usize, n: usize, fed: bool) -> Vec<usize> {
        let mut found: Vec<(usize, i32, usize)> = Vec::new();
        for j in around(i, n, 1, 2).filter(|&j| !fed || self.feeds(j)) {
            let Some(&d) = self.of.get(&j) else {
                continue;
            };
            if found.iter().all(|q| q.2 != d) {
                let away = (i % n).abs_diff(j % n).max((i / n).abs_diff(j / n));
                found.push((away, -self.room[d], d));
            }
        }
        found.sort_unstable();
        found.into_iter().map(|q| q.2).collect()
    }
    /// Every home, shop and factory takes a place, row by row. The result is
    /// what the rest of them lack.
    pub fn lacks(&mut self, t: &Town) -> Vec<(usize, Lack)> {
        let customer = |i: &usize| {
            let k = t.cells[*i].kind;
            let housing = k.entry().is_some_and(|e| e.class == Class::Housing);
            built(t, *i) && (k.zone().is_some() || housing)
        };
        let mut rest = Vec::new();
        for i in t.occupied().filter(customer) {
            let d = self.near(i, t.n, true);
            match d.into_iter().find(|&d| self.room[d] > 0) {
                Some(d) => self.room[d] -= 1,
                None => rest.push(i),
            }
        }
        let lack = |i: usize| {
            let fed = self.near(i, t.n, true);
            match self.near(i, t.n, false).first() {
                _ if !fed.is_empty() => Lack::Room(fed),
                Some(&d) => Lack::Source(d),
                None => Lack::Pipe,
            }
        };
        rest.into_iter().map(|i| (i, lack(i))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SIDE: usize = 40;

    #[test]
    fn a_building_lacks_a_pipe_or_a_source_or_room_in_the_works() {
        let mut t = Town {
            n: SIDE,
            cells: vec![Cell::flat(Grass); SIDE * SIDE],
            cash: 60_000,
            ..Town::default()
        };
        let (pipe, at) = (project("wpipe"), |x: usize, y: usize| y * SIDE + x);
        // Two runs meet at the tower. The third one leads nowhere.
        t.place(at(10, 10), Tower).unwrap();
        for x in (5..=20).filter(|&x| x != 10) {
            t.place(at(x, 10), pipe).unwrap();
        }
        for x in 5..=9 {
            t.place(at(x, 20), pipe).unwrap();
        }
        let [served, dead, bare] = [at(18, 12), at(6, 21), at(30, 30)];
        for i in [served, dead, bare] {
            t.place(i, Home).unwrap();
            t.cells[i].level = 1;
        }
        let mut d = Districts::water(&t);
        assert_eq!((d.pipes(), d.cells.len()), (20, 2));
        assert!(d.feeds(at(5, 10)) && d.feeds(at(20, 10)) && !d.feeds(at(5, 20)));
        assert_eq!(d.near(served, SIDE, true), [0]);
        // The homes have no electricity, and that is another matter.
        let lacks = d.lacks(&t);
        assert_eq!(lacks, [(dead, Lack::Source(1)), (bare, Lack::Pipe)]);
        let mut full = Districts::water(&t);
        full.room[0] = 0;
        assert_eq!(full.lacks(&t)[0], (served, Lack::Room(vec![0])));
        // The same pipes carry no waste water without a plant. The tower
        // does not join the two runs beside it.
        let lacks = Districts::sewage(&t).lacks(&t);
        assert_eq!(lacks[0], (served, Lack::Source(1)));
        assert_eq!(lacks.len(), 3);
    }
}
