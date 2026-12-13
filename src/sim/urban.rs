//! Multi-parcel redevelopment and temporary emergency closures.
use super::daily::{CLINIC, FIRE, POLICE, roll};
use super::*;

impl Town {
    /// Rebuild after an importer directly replaced the terrain and lots.
    pub fn rebuild_sites(&mut self) {
        self.sites = (0..self.cells.len())
            .filter(|&i| !self.cells[i].kind.terrain() && self.anchor(i) == i)
            .collect();
        self.established.retain(|&i, _| self.sites.contains(&i));
    }

    pub(super) fn tower_root(&self, i: usize) -> Option<usize> {
        if self.towers.is_empty()
            || i >= self.cells.len()
            || !matches!(self.cells[i].kind, Home | Shop)
        {
            return None;
        }
        let (x, y) = (i % self.n, i / self.n);
        for row in y.saturating_sub(2)..=y {
            let start = row * self.n + x.saturating_sub(2);
            let end = row * self.n + x;
            for (&root, &size) in self.towers.range(start..=end) {
                if x - root % self.n < size && y - row < size {
                    return Some(root);
                }
            }
        }
        None
    }

    pub(super) fn valid_towers(&self) -> bool {
        let mut seen = HashSet::new();
        self.towers.iter().all(|(&root, &size)| {
            if root >= self.cells.len()
                || !(2..=3).contains(&size)
                || root % self.n + size > self.n
                || root / self.n + size > self.n
            {
                return false;
            }
            let k = self.cells[root].kind;
            matches!(k, Home | Shop)
                && footprint(root, self.n, size)
                    .all(|i| self.cells[i] == (Cell { kind: k, level: 3 }) && seen.insert(i))
        })
    }

    /// Restoring a source tower accepts its matching developed or unbuilt
    /// parcels. Never overwrite a neighboring road, structure or utility.
    pub fn restore_tower(&mut self, root: usize, k: Kind, size: usize) -> bool {
        if !matches!(k, Home | Shop)
            || !(2..=3).contains(&size)
            || root >= self.cells.len()
            || root % self.n + size > self.n
            || root / self.n + size > self.n
        {
            return false;
        }
        if footprint(root, self.n, size).any(|i| {
            let c = self.cells[i];
            !(c.kind == k || c.kind == Park || c == Cell::flat(Grass))
                || self.tower_root(i).is_some()
                || self.layers(i).iter().any(|&id| {
                    matches!(
                        Project(id).id(),
                        "rail" | "tram" | "hvline" | "lvline" | "ugcable" | "levee"
                    )
                })
        }) {
            return false;
        }
        for i in footprint(root, self.n, size) {
            self.cells[i] = Cell { kind: k, level: 3 };
            self.sites.remove(&i);
            self.established.remove(&i);
            self.incidents.remove(&i);
        }
        self.sites.insert(root);
        self.towers.insert(root, size);
        self.established.insert(root, self.day);
        true
    }

    pub(super) fn redevelop(&mut self, s: &Stats) {
        if self.n == N || s.happy <= 55 {
            return;
        }
        // Test only windows containing a promising building. A qualifying
        // larger site gets first refusal even when today's construction roll fails.
        let mut reserved = HashSet::new();
        let mut windows = BTreeSet::new();
        for size in [3, 2] {
            if size == 3 && s.happy <= 60 {
                continue;
            }
            windows.clear();
            for i in self.occupied() {
                let c = self.cells[i];
                if !matches!(c.kind, Home | Shop)
                    || c.level < 2
                    || self.towers.contains_key(&i)
                    || !s.served[i]
                {
                    continue;
                }
                let (x, y) = (i % self.n, i / self.n);
                if size == 2 {
                    if x + 2 <= self.n && y + 2 <= self.n {
                        windows.insert(i);
                    }
                } else {
                    for row in y.saturating_sub(2)..=y.min(self.n - 3) {
                        for col in x.saturating_sub(2)..=x.min(self.n - 3) {
                            windows.insert(row * self.n + col);
                        }
                    }
                }
            }
            for &root in &windows {
                if reserved.contains(&root) {
                    continue;
                }
                let mut count = 0;
                let mut kind = None;
                let valid = footprint(root, self.n, size).all(|i| {
                    if reserved.contains(&i)
                        || self.incidents.contains_key(&i)
                        || self.tower_root(i).is_some()
                    {
                        return false;
                    }
                    let c = self.cells[i];
                    if size == 3 && (c.kind == Park || c == Cell::flat(Grass)) {
                        return true;
                    }
                    if !matches!(c.kind, Home | Shop) || *kind.get_or_insert(c.kind) != c.kind {
                        return false;
                    }
                    if c.level < 2 {
                        return size == 3;
                    }
                    if !s.served[i] || (s.pop >= 500 && !s.sewer.contains(&i)) {
                        return false;
                    }
                    count += 1;
                    true
                });
                if !valid || count < if size == 3 { 5 } else { 4 } {
                    continue;
                }
                let Some(k) = kind else {
                    continue;
                };
                let demand = s.demand[usize::from(k == Shop)];
                if demand <= if size == 3 { 62 } else { 65 } {
                    continue;
                }
                if size == 3 {
                    reserved.extend(footprint(root, self.n, size));
                }
                let odds = if size == 3 { 4 } else { 2 };
                if roll(self.seed ^ 0x341, self.day, root) % 100 < odds
                    && self.restore_tower(root, k, size)
                {
                    reserved.extend(footprint(root, self.n, size));
                    let name = match (size, k) {
                        (3, Home) => "住宅巨廈",
                        (3, _) => "商業綜合體",
                        (_, Home) => "住宅摩天樓",
                        _ => "商業摩天樓",
                    };
                    self.note(&format!("{name}落成，合併 {size}×{size} 街區"));
                }
            }
        }
    }

    /// The public trigger is a sandbox control. Natural incidents use the
    /// same response model but obey the player's difficulty and disaster switch.
    pub fn trigger(&mut self, kind: usize) -> bool {
        if !self.sandbox || kind >= DISASTERS.len() {
            return false;
        }
        self.incident(kind, &self.stats())
    }

    fn incident(&mut self, kind: usize, s: &Stats) -> bool {
        let n = self.n;
        if matches!(kind, 7 | 8) {
            self.hazard_days[kind] = if kind == 7 { 14 } else { 7 };
            self.weather = if kind == 7 { 4 } else { 2 };
            self.note(if kind == 7 {
                "乾旱，供水與農產降低"
            } else {
                "暴風雪，運輸與供電降載"
            });
            return true;
        }
        let Some(epicenter) = self
            .occupied()
            .filter(|&i| {
                let c = self.cells[i];
                if c.kind.is_road()
                    || c.kind == Park
                    || self.incidents.contains_key(&i)
                    || (c.kind.zone().is_some() && c.level == 0)
                {
                    return false;
                }
                match kind {
                    1 => around(i, n, 1, 3).any(|j| self.cells[j].kind == Water),
                    5 | 6 => c.kind == Home,
                    9 => {
                        c.kind == Factory
                            || c.kind.entry().is_some_and(|e| e.class == Class::Industry)
                    }
                    _ => true,
                }
            })
            .min_by_key(|&i| roll(self.seed ^ kind as u32, self.day, i))
        else {
            return false;
        };
        let (radius, duration) = match kind {
            0 => (3, 6),
            1 => (3, 4),
            2 => (1, 4),
            3 => (4, 5),
            4 => (2, 12),
            5 => (2, 3),
            6 => (3, 7),
            _ => (2, 6),
        };
        let (ex, ey) = (epicenter % n, epicenter / n);
        let mut targets = BTreeSet::new();
        for i in around(epicenter, n, 1, radius) {
            let c = self.cells[i];
            if c.kind.terrain()
                || c.kind.is_road()
                || c.kind == Park
                || (c.kind.zone().is_some() && c.level == 0)
            {
                continue;
            }
            let dist = ex.abs_diff(i % n) + ey.abs_diff(i / n);
            if kind == 3 && ex.abs_diff(i % n) > 1 || kind != 3 && dist > radius {
                continue;
            }
            if matches!(kind, 5 | 6) && c.kind != Home {
                continue;
            }
            if kind == 1
                && (self.under(i).kind == Hill || around(i, n, 1, 3).any(|j| self.has(j, "levee")))
            {
                continue;
            }
            let root = self.anchor(i);
            if kind == 2 && root != epicenter && roll(self.seed, self.day, root) % 100 > 25 {
                continue;
            }
            targets.insert(root);
        }
        if targets.is_empty() {
            return false;
        }
        let shield = match kind {
            5 => POLICE,
            6 | 9 => CLINIC,
            _ => FIRE,
        };
        for &i in &targets {
            let protected = s.coverage.get(&i).is_some_and(|&v| v & shield != 0);
            let days = if protected { duration / 3 } else { duration };
            let entry = self.incidents.entry(i).or_default();
            *entry = (*entry).max(days);
        }
        self.hazard_days[kind] = duration;
        if kind == 1 {
            self.weather = 3;
        }
        self.note(&format!(
            "{}影響 {} 處，中心 ({}, {})",
            DISASTERS[kind],
            targets.len(),
            ex + 1,
            ey + 1
        ));
        true
    }

    pub(super) fn weather_step(&mut self, s: &Stats) {
        let season = self.season();
        let random = roll(self.seed, self.day, 719);
        let hazard = [1, 2, 3, 2][self.difficulty as usize];
        self.incidents.retain(|_, days| {
            *days = days.saturating_sub(1);
            *days > 0
        });
        for d in &mut self.hazard_days {
            *d = d.saturating_sub(1);
        }
        match self.day % 360 {
            1 if self.day > 1 => self.note("春天來了，農田恢復春季產量"),
            201 if self.hazard_days[7] > 0 => {
                self.hazard_days[7] = 0;
                self.note("進入秋季，夏日乾旱解除");
            }
            301 => self.note("入冬了，請注意用電與糧食存量"),
            _ => {}
        }
        self.weather = if self.hazard_days[7] > 0 {
            4
        } else if self.hazard_days[8] > 0 {
            2
        } else {
            match random % 100 {
                0..=3 if self.disasters && random % 10 < hazard => 3,
                0..=23 if season == 3 => 2,
                0..=23 => 1,
                _ => 0,
            }
        };
        if !self.disasters || self.n == N {
            return;
        }
        let chance = roll(self.seed, self.day, 291) % 100_000;
        let event = match () {
            _ if self.weather == 3 => 1,
            _ if chance < (hazard as f32 * 350.0 * self.policy.fire) as u32 => 2,
            _ if s.happy < 40 && chance < (hazard as f32 * 550.0 * self.policy.crime) as u32 => 5,
            _ if chance > 99_999 - hazard * 120 => match random % 7 {
                0 => 0,
                1 => 3,
                2 => 4,
                3 => 6,
                4 if season == 1 => 7,
                5 if season == 3 => 8,
                _ => 9,
            },
            _ => return,
        };
        if self.hazard_days[event] == 0 {
            self.incident(event, s);
        }
    }
}
