//! Multi-parcel redevelopment, weather, and persistent disaster effects.
use super::daily::{CLINIC, FIRE, POLICE, WARD, roll};
use super::*;

pub(super) fn runoff_hash(x: u32, y: u32, salt: u32) -> f64 {
    let mut value = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(salt.wrapping_mul(2246822519));
    value = (value ^ (value >> 15)).wrapping_mul(2246822519);
    value = (value ^ (value >> 13)).wrapping_mul(3266489917);
    f64::from(value ^ (value >> 16)) / 4294967296.
}

impl Town {
    /// Rebuild after an importer directly replaced the terrain and lots.
    pub fn rebuild_sites(&mut self) {
        self.sites = (0..self.cells.len())
            .filter(|&i| !self.cells[i].kind.terrain() && self.anchor(i) == i)
            .collect();
        self.established.retain(|&i, _| self.sites.contains(&i));
    }

    /// T499 (L98981–82). How wet and how white the ground is. It dries and
    /// melts some days after the last rain.
    pub(crate) fn ground_weather(&self) -> (f64, f64) {
        let after = |days: f64| (f64::from(self.recovery.rain) / days).min(1.);
        if self.season() == 3 {
            let blizzard = if self.hazard_days[8] > 0 { 0.82 } else { 0. };
            (0., after(6.).max(blizzard))
        } else {
            let today = [0., 0.46, 0.82][usize::from(self.weather_code())];
            (after(5.).max(today), 0.)
        }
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
                || self.check_debris(i, k).is_err()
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
            self.forget_damage(i);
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

    /// Manual controls use the same disaster gates as the reference sandbox.
    pub fn trigger(&mut self, kind: usize) -> bool {
        if !self.sandbox || kind >= DISASTERS.len() || (!self.disasters && kind != 2) {
            return false;
        }
        self.incident(kind, &self.stats(), true)
    }

    fn vulnerable(&self, i: usize) -> bool {
        let c = self.cells[i];
        matches!(c.kind, Home | Shop | Factory)
            && c.level > 0
            && self.tower_root(i).is_none()
            && !self.recovery.ruins.contains(&i)
    }
    // T364. A shelter only protects homes. The two protections multiply.
    fn protection(&self, i: usize) -> (u32, bool) {
        let (mut center, mut shelter) = (false, false);
        for j in around(i, self.n, 1, 10) {
            match self.cells[j].kind.id() {
                "disasterCenter" if self.availability(j) > 0.15 => center = true,
                "shelterPark" if self.cells[i].kind == Home && self.availability(j) > 0.15 => {
                    shelter |= (i % self.n).abs_diff(j % self.n) <= 7
                        && (i / self.n).abs_diff(j / self.n) <= 7
                }
                _ => {}
            }
        }
        (
            (if center { 60 } else { 100 }) * (if shelter { 55 } else { 100 }),
            center,
        )
    }
    fn blocked(&self, i: usize, salt: u32) -> bool {
        self.vulnerable(i) && roll(self.seed, salt, i) % 10_000 >= self.protection(i).0
    }
    fn ignite(&mut self, i: usize) {
        if self.vulnerable(i) {
            self.recovery.fires.entry(i).or_insert(1);
            self.hazard_days[2] = 4;
            self.sync_incident(i);
        }
    }
    fn destroy(&mut self, i: usize) {
        if self.cells[i].kind == Tree {
            self.cells[i] = self.cells[i].ground();
        }
        if !self.vulnerable(i) {
            return;
        }
        self.forget_damage(i);
        self.clear_illness(i);
        self.deaths.remove(&i);
        self.access_jobs.remove(&i);
        self.cells[i].level = 0;
        self.established.remove(&i);
        self.styles.remove(&i);
        self.recovery.ruins.insert(i);
        self.sync_incident(i);
        if self.policy.insurance {
            self.cash = self.cash.saturating_add(35);
            self.recovery.claims = self.recovery.claims.saturating_add(1);
        }
    }
    fn meteor(&mut self, i: usize) {
        let mut count = 0;
        for j in around(i, self.n, 1, 2) {
            if count < 3 && self.damage(j, 4) {
                count += 1;
            }
            if !self.blocked(j, 36483) {
                self.destroy(j);
            }
        }
        if self.recovery.ruins.remove(&i) {
            self.incidents.remove(&i);
            self.sites.remove(&i);
            self.cells[i] = self.ground.remove(&i).unwrap_or_else(|| Cell::flat(Grass));
        }
        self.recovery.craters.insert(i);
        self.note(&format!(
            "隕石坑 ({},{})，持續引燃鄰近建物，請盡快剷平",
            i % self.n + 1,
            i / self.n + 1
        ));
    }
    fn flood(&mut self, limit: usize) -> bool {
        let mut count = 0;
        let mut faults = 0;
        for i in 0..self.cells.len() {
            // Plain grass is implicit under most built lots.
            let ground = if self.cells[i].kind.terrain() {
                self.cells[i]
            } else {
                self.ground
                    .get(&i)
                    .copied()
                    .unwrap_or_else(|| Cell::flat(Grass))
            };
            if !matches!(ground.kind, Grass | Tree)
                || ground.level == 1
                || self.has(i, "levee")
                || self.recovery.flood.contains(&i)
                || !around(i, self.n, 1, 1).any(|j| self.under(j).kind == Water)
            {
                continue;
            }
            self.recovery.flood.insert(i);
            count += 1;
            let root = self.anchor(i);
            let k = self.cells[root].kind;
            if faults < 3
                && !k.is_road()
                && self.damage(
                    root,
                    if k == Power || k.entry().is_some_and(|e| e.class == Class::Power) {
                        3
                    } else {
                        2
                    },
                )
            {
                faults += 1;
            }
            self.sync_incident(root);
            if count == limit {
                break;
            }
        }
        if count > 0 {
            self.hazard_days[1] = 1;
        }
        count > 0
    }

    fn incident(&mut self, kind: usize, s: &Stats, manual: bool) -> bool {
        let n = self.n;
        let random = roll(self.seed, self.day, 850 + kind);
        let point = random as usize % self.cells.len();
        match kind {
            0 => {
                self.hazard_days[0] = if manual { 20 } else { 40 };
                let mut center = n / 2 * n + n / 2;
                if !manual {
                    let mut attempts = 0;
                    for _ in 0..40 {
                        // T115 L93076: each miss also advances the shared stream.
                        let i = (self.sequence.unit() * self.cells.len() as f64) as usize;
                        if self.vulnerable(i) && !self.recovery.fires.contains_key(&i) {
                            if attempts == 0 {
                                center = i;
                            }
                            if !self.blocked(i, 36481) {
                                self.ignite(i);
                            }
                            attempts += 1;
                            if attempts == 5 {
                                break;
                            }
                        }
                    }
                    if attempts == 0 {
                        return true;
                    }
                }
                let mut targets: Vec<_> = self
                    .occupied()
                    .filter(|&i| {
                        let k = self.cells[i].kind;
                        let dist = (i % n).abs_diff(center % n) + (i / n).abs_diff(center / n);
                        dist <= 18.max(n * 12 / 100)
                            && !k.is_road()
                            && k.zone().is_none()
                            && k != Park
                    })
                    .collect();
                targets.sort_by_key(|&i| roll(self.seed ^ 49311, self.day, i));
                for &i in targets.iter().take(2) {
                    self.damage(i, 2);
                }
            }
            1 => {
                if !self.flood(if manual { 12 } else { 8 }) {
                    return false;
                }
            }
            2 | 9 => {
                let Some(i) = self
                    .occupied()
                    .filter(|&i| {
                        self.vulnerable(i)
                            && if kind == 9 {
                                self.cells[i].kind == Factory
                                    && !self.recovery.leaks.contains_key(&i)
                            } else {
                                !self.recovery.fires.contains_key(&i)
                            }
                    })
                    .min_by_key(|&i| roll(self.seed ^ kind as u32, self.day, i))
                else {
                    return false;
                };
                self.ignite(i);
                if kind == 9 {
                    self.recovery.leaks.insert(i, 6);
                    self.hazard_days[9] = 6;
                }
            }
            3 => {
                let mut dx = (random % 3) as i8 - 1;
                let dy = ((random / 3) % 3) as i8 - 1;
                if dx == 0 && dy == 0 {
                    dx = 1;
                }
                self.recovery.tornado = Some((point, dx, dy));
                self.hazard_days[3] = 18 + ((random / 9) % 18) as u8;
            }
            4 => {
                self.meteor(point);
                return true;
            }
            5 | 6 => {
                if kind == 5 && s.happy >= 30 {
                    return false;
                }
                let cases: Vec<_> = self
                    .occupied()
                    .filter(|&i| {
                        if self.cells[i].kind != Home || !self.vulnerable(i) {
                            return false;
                        }
                        if kind == 5 {
                            around(i, n, 1, 4)
                                .filter(|j| self.recovery.crime.contains(j))
                                .take(2)
                                .count()
                                >= 2
                        } else {
                            s.coverage.get(&i).is_none_or(|&v| v & CLINIC == 0)
                                && around(i, n, 1, 3)
                                    .filter(|&j| self.cells[j].kind == Home && self.vulnerable(j))
                                    .take(6)
                                    .count()
                                    >= 6
                        }
                    })
                    .take(10)
                    .collect();
                if cases.is_empty() {
                    return false;
                }
                // L93124, L93157. A natural outbreak draws a duration after
                // the trigger and counts the current day as the first.
                let extra = if manual {
                    (random % 10) as u8
                } else {
                    (self.sequence.unit() * 10.) as u8
                };
                self.hazard_days[kind] =
                    if kind == 5 { 10 } else { 12 } + extra - u8::from(!manual);
                let active = if kind == 5 {
                    &mut self.recovery.riots
                } else {
                    &mut self.recovery.sick
                };
                let old = std::mem::take(active);
                active.extend(&cases);
                for i in old.into_iter().chain(cases) {
                    self.sync_incident(i);
                }
            }
            7 if self.season() == 1 => {
                self.hazard_days[7] = (200 - (self.day - 1) % 360) as u8;
                self.weather = 4;
            }
            8 => {
                self.hazard_days[8] = if manual || self.season() == 3 {
                    4 + (random % 4) as u8
                } else {
                    3 + (random % 3) as u8
                };
                self.weather = 2;
                if self.season() != 3 {
                    self.note("沙暴來襲，道路能見度降低");
                    return true;
                }
            }
            _ => return false,
        }
        self.note(&format!("{}來襲", DISASTERS[kind]));
        true
    }
    fn advance_storm(&mut self) {
        if let Some((point, dx, dy)) = self.recovery.tornado {
            let x = (point % self.n).checked_add_signed(dx as isize);
            let y = (point / self.n).checked_add_signed(dy as isize);
            self.recovery.tornado = None;
            if let (Some(x), Some(y)) = (x, y)
                && x < self.n
                && y < self.n
            {
                let i = y * self.n + x;
                self.damage(i, 3);
                if !self.blocked(i, 36482) {
                    self.destroy(i);
                }
                if self.hazard_days[3] > 0 {
                    self.recovery.tornado = Some((i, dx, dy));
                }
            } else {
                self.hazard_days[3] = 0;
            }
        }
    }
    // T454 L91155–59 and L93059–72. Roads are visited before buildings.
    // The hash selects sites without drawing from the growth stream.
    fn rain_flood(&mut self, scale: i32) {
        let sky = self.weather_code();
        let runoff = self.runoff();
        if sky > 0 {
            let mut new = Vec::with_capacity(8);
            for roads in [true, false] {
                if !roads && new.len() >= 3 {
                    break;
                }
                for i in self.occupied() {
                    let cell = self.cells[i];
                    if cell.kind.is_road() != roads
                        || self.recovery.flood.contains(&i)
                        || !roads
                            && (cell.level == 0 && cell.kind.zone().is_some()
                                || cell.kind.id() == "pumpStation")
                    {
                        continue;
                    }
                    let severity = runoff.severity(i);
                    if severity <= 0. {
                        continue;
                    }
                    let salt = if roads { 45480 } else { 45481 };
                    let x = ((i % self.n) as u32).wrapping_add(self.day.wrapping_mul(3));
                    let y = (i / self.n) as u32;
                    if runoff_hash(x, y, salt) < (if sky == 2 { 0.20 } else { 0.09 }) * severity {
                        new.push(i);
                        if new.len() == 8 {
                            break;
                        }
                    }
                }
            }
            for i in new {
                self.recovery.flood.insert(i);
                self.recovery.urban_flood.insert(i);
            }
        }
        // T493 L93061 and L103639: inspect wet asset footprints before
        // the recession draws. Clearing surface water cannot undo damage.
        let roots: BTreeSet<_> = self
            .recovery
            .flood
            .iter()
            .map(|&i| self.anchor(i))
            .collect();
        let mut faults = 0;
        for root in roots {
            let k = self.cells[root].kind;
            if k.is_road() || k.terrain() || k.zone().is_some() {
                continue;
            }
            let electric = k == Power || k.entry().is_some_and(|e| e.class == Class::Power);
            if self.damage(root, if electric { 3 } else { 2 }) {
                faults += 1;
                if faults == 3 {
                    break;
                }
            }
        }
        if self.recovery.rain >= 6 && self.sequence.unit() < 0.06 * f64::from(scale) {
            self.flood(8);
        }
        let flooded = std::mem::take(&mut self.recovery.flood);
        for i in flooded {
            let chance = runoff.clear_chance(i, self.recovery.urban_flood.contains(&i));
            if self.sequence.unit() >= chance {
                self.recovery.flood.insert(i);
            } else {
                self.recovery.urban_flood.remove(&i);
            }
            self.sync_incident(self.anchor(i));
        }
        self.hazard_days[1] = u8::from(!self.recovery.flood.is_empty());
    }
    fn spread_fire(&mut self, burning: &[usize]) {
        let claims = self.recovery.claims;
        // L93393–93431. Only sites that were burning at the start of
        // the fire phase can spread or age. A successful spread draws
        // a second number only if the row-ordered neighborhood is nonempty.
        for &i in burning {
            if self.sequence.unit() >= 0.20 {
                continue;
            }
            let targets: Vec<_> = around(i, self.n, 1, 1)
                .filter(|&j| self.vulnerable(j) && !self.recovery.fires.contains_key(&j))
                .collect();
            if !targets.is_empty() {
                let j = targets[(self.sequence.unit() * targets.len() as f64) as usize];
                if !self.blocked(j, 36484) {
                    self.ignite(j);
                }
            }
        }
        for &i in burning {
            if self.protection(i).1 && roll(self.seed ^ 36485, self.day, i) % 100 < 55 {
                if self.recovery.fires[&i] == 1 {
                    self.recovery.fires.remove(&i);
                } else if let Some(d) = self.recovery.fires.get_mut(&i) {
                    *d -= 1;
                }
                self.sync_incident(i);
            } else if self.recovery.fires[&i] >= 4 {
                self.destroy(i);
            } else {
                *self.recovery.fires.get_mut(&i).unwrap() += 1;
                self.sync_incident(i);
            }
        }
        if self.recovery.claims > claims {
            self.note("災害保險理賠，每戶 $35");
        }
    }

    fn age_crime(&mut self, lots: &[usize]) {
        // T71 L93457–68. Count the first report as day one. A closed or
        // abandoned site cannot consume further daily abandonment draws.
        for &i in lots {
            if !self.recovery.crime.contains(&i) || self.recovery.abandoned.contains(&i) {
                continue;
            }
            let days = self.recovery.crime_days.entry(i).or_default();
            *days = days.saturating_add(1);
            if *days >= 15 && self.sequence.unit() < 0.05 {
                self.recovery.abandoned.insert(i);
                self.note("長期犯罪導致建築廢棄，已停止繳稅");
            }
        }
    }

    pub(super) fn weather_step(&mut self, s: &Stats) {
        let season = self.season();

        // Legacy saves stored only countdowns. Keep their transient closures
        // separate from physical damage and active response cases.
        self.incidents.retain(|i, d| {
            if self.recovery.repairs.contains_key(i) || self.recovery.ruins.contains(i) {
                return true;
            }
            *d = d.saturating_sub(1);
            *d > 0
        });
        self.recovery.leaks.retain(|_, d| {
            *d = d.saturating_sub(1);
            *d > 0
        });
        let active = self.hazard_days;
        let drought = active[7] > 0;
        for d in &mut self.hazard_days {
            *d = d.saturating_sub(1);
        }
        match self.day % 360 {
            1 if self.day > 1 => self.note("春天來了，農田恢復春季產量"),
            201 if drought => {
                self.hazard_days[7] = 0;
                self.note("進入秋季，夏日乾旱解除");
            }
            301 => self.note("入冬了，請注意用電與糧食存量"),
            _ => {}
        }
        self.advance_storm();
        self.dispatch_with(s);
        // Impact craters are independent of the daily fire draws.
        for i in self.recovery.craters.iter().copied().collect::<Vec<_>>() {
            if roll(self.seed ^ 117, self.day, i) % 100 < 12
                && let Some(j) = around(i, self.n, 1, 3)
                    .filter(|&j| self.vulnerable(j) && !self.recovery.fires.contains_key(&j))
                    .min_by_key(|&j| roll(self.seed ^ i as u32, self.day, j))
            {
                self.ignite(j);
            }
        }
        for (kind, mask) in [(5, POLICE), (6, CLINIC)] {
            let cases = if kind == 5 {
                &mut self.recovery.riots
            } else {
                &mut self.recovery.sick
            };
            let old = std::mem::take(cases);
            for &i in &old {
                let treated = s.coverage.get(&i).is_some_and(|&v| v & mask != 0)
                    && roll(self.seed ^ kind as u32, self.day, i).is_multiple_of(2);
                if self.hazard_days[kind] > 0 && !treated {
                    cases.insert(i);
                }
            }
            if cases.is_empty() {
                self.hazard_days[kind] = 0;
            }
            for i in old {
                self.sync_incident(i);
            }
        }
        if !self.disasters || self.n == N {
            return;
        }
        self.recovery.rain = if self.weather_code() > 0 {
            self.recovery.rain.saturating_add(1)
        } else {
            self.recovery.rain.saturating_sub(1)
        };
        let scale = [1, 2, 3, 2][self.difficulty as usize];
        self.rain_flood(scale);
        for (kind, odds) in [
            (0, 15),
            (3, 6),
            (4, 4),
            (5, 500),
            (6, 200),
            (7, 30),
            (8, if season == 3 { 40 } else { 15 }),
        ] {
            if self.hazard_days[kind] != 0
                // L93113–77 checks for new outbreaks before expiring the previous one.
                || matches!(kind,0|5|6) && active[kind] > 0
                || kind == 8 && !matches!(season, 1 | 3)
            {
                continue;
            }
            if kind == 7 && season != 1 {
                continue;
            }
            if matches!(kind, 5 | 6) {
                if kind == 5 && (s.happy >= 30 || self.recovery.crime.len() < 2) {
                    continue;
                }
                let eligible = self.occupied().any(|i| {
                    if self.cells[i].kind != Home || !self.vulnerable(i) {
                        return false;
                    }
                    if kind == 5 {
                        around(i, self.n, 1, 4)
                            .filter(|j| self.recovery.crime.contains(j))
                            .take(2)
                            .count()
                            >= 2
                    } else {
                        s.coverage.get(&i).is_none_or(|&v| v & CLINIC == 0)
                            && around(i, self.n, 1, 3)
                                .filter(|&j| self.cells[j].kind == Home && self.vulnerable(j))
                                .take(6)
                                .count()
                                >= 6
                    }
                });
                if !eligible {
                    continue;
                }
            }
            if self.sequence.unit() * 20000. < f64::from(scale * odds) {
                self.incident(kind, s, false);
            }
        }
    }

    // L90674–84, L92606–10, L93431/53. A fire removes the factory's
    // emissions immediately. A subsequent crime narrows the next land
    // refresh to the union box of new cases. Outside it, only valuation
    // still sees the previous emissions. Do not change the live air map.
    fn partial_assessment(
        &mut self,
        fumes: &HashMap<usize, u8>,
        sources: &[usize],
        cases: &[usize],
    ) {
        let n = self.n;
        if cases.is_empty() {
            return;
        }
        let (left, top, right, bottom) = cases.iter().fold((n, n, 0, 0), |(l, t, r, b), &i| {
            let (x, y) = (i % n, i / n);
            (
                l.min(x.saturating_sub(4)),
                t.min(y.saturating_sub(4)),
                r.max(x + 4),
                b.max(y + 4),
            )
        });
        for &root in sources {
            if self.cells[root].kind != Factory || !self.recovery.ruins.contains(&root) {
                continue;
            }
            for i in around(root, n, 1, 5) {
                if self.cells[i].kind.zone().is_some()
                    && (!(left..=right).contains(&(i % n)) || !(top..=bottom).contains(&(i / n)))
                    && let Some(&prior) = fumes.get(&i)
                {
                    self.recovery.assessed_pollution.insert(i, prior);
                }
            }
        }
    }
    /// Check in three passes. The draw order is significant even for newly
    /// developed lots. Minor illness is distinct from a citywide outbreak.
    pub(super) fn daily_risks(&mut self, s: &Stats, opened: &[usize]) {
        self.recovery.assessed_pollution.clear();
        let burning: Vec<_> = self.recovery.fires.keys().copied().collect();
        if !self.disasters || self.n == N {
            self.spread_fire(&burning);
            return;
        }
        // tickBld visits older roots in map order, then new roots in the
        // order of successful draws. Sorting all sites changes who burns.
        let mut lots: Vec<_> = self
            .occupied()
            .filter(|&i| self.vulnerable(i) && !opened.contains(&i))
            .collect();
        lots.extend(opened.iter().copied().filter(|&i| self.vulnerable(i)));

        #[cfg(test)]
        self.trace_draws(3);
        let mut fires = Vec::new();
        let mut crimes = Vec::new();
        for &i in &lots {
            if self.recovery.fires.contains_key(&i) {
                continue;
            }
            let c = self.cells[i];
            let mask = s.coverage.get(&i).copied().unwrap_or(0);
            let mut risk = 0.0005 * self.policy.fire * f32::from(c.level);
            if c.kind == Factory {
                risk *= 3.;
            }
            if mask & FIRE != 0 {
                risk *= 0.15;
            }
            if self.hazard_days[7] > 0 {
                risk *= 2.5;
            }
            if self.sequence.unit() < f64::from(risk) {
                fires.push(i);
            }
        }
        fires.retain(|&i| !self.blocked(i, self.day.wrapping_add(36480)));
        if !fires.is_empty() {
            self.note("建築起火，請檢查消防車出勤路線");
        }
        for i in fires {
            self.ignite(i);
        }

        #[cfg(test)]
        self.trace_draws(4);
        self.spread_fire(&burning);
        #[cfg(test)]
        self.trace_draws(5);
        lots.retain(|&i| self.vulnerable(i));
        // L93433–42 includes new ignitions, even when the factory had
        // already lost its power. The first day consumes one leak day.
        for &i in &lots {
            if self.cells[i].kind == Factory
                && self.recovery.fires.contains_key(&i)
                && !self.recovery.leaks.contains_key(&i)
                && self.sequence.unit() < [0.25, 0.5, 0.75, 0.5][self.difficulty as usize]
                && !self.blocked(i, 36486)
            {
                self.recovery.leaks.insert(i, 5);
                self.hazard_days[9] = 5;
            }
        }

        #[cfg(test)]
        self.trace_draws(6);
        for &i in &lots {
            let mask = s.coverage.get(&i).copied().unwrap_or(0);
            if mask & POLICE != 0 || self.recovery.crime.contains(&i) {
                continue;
            }
            let c = self.cells[i];
            let risk =
                self.policy.crime * f32::from(c.level) * if c.kind == Shop { 0.002 } else { 0.001 };
            // T487 L74110–13 runs before tonight's service is computed.
            // Police-covered sites have already been excluded above.
            let night = self
                .market
                .safety_last_night
                .map_or(1., |score| (1.14 - 0.62 * score * 0.34).clamp(0.72, 1.20));
            if self.sequence.unit() < f64::from(risk) * night {
                crimes.push(i);
            }
        }
        self.partial_assessment(&s.fumes, &burning, &crimes);
        self.recovery.crime.extend(crimes);
        self.age_crime(&lots);
        #[cfg(test)]
        self.trace_draws(7);
        for &i in &lots {
            let c = self.cells[i];
            if c.kind != Home {
                continue;
            }
            let care = s.coverage.get(&i).copied().unwrap_or(0);
            if care & CLINIC != 0 {
                if self.ailments.contains(&i) && (care & WARD != 0 || self.sequence.unit() < 0.5) {
                    self.clear_illness(i);
                }
            } else if !self.ailments.contains(&i)
                // L90509 and L93485 use the same draw. A disconnected
                // household has quality D and no water delivery.
                && self.sequence.unit() < 0.001 * f64::from(c.level) +
                    if s.served.get(i).copied().unwrap_or(false) {0.} else {0.001 + 0.00055}
            {
                // L93485 still checks for illness during bereavement. The
                // mortality pass skips such sites while the marker exists.
                self.ailments.insert(i);
            }
        }

        #[cfg(test)]
        self.trace_draws(8);
        self.age_cases(&lots);
    }
}

#[cfg(test)]
mod timeline_tests {
    use super::*;

    #[test]
    fn the_ground_stays_wet_for_days_and_turns_white_in_winter() {
        let mut t = Town::generate(72, 41021, 1);
        let mut ground = |day: u32, weather: u8, rain: u8| {
            (t.day, t.weather, t.recovery.rain) = (day, weather, rain);
            t.ground_weather()
        };
        assert_eq!(ground(10, 0, 0), (0., 0.));
        // Two days after a rain.
        assert_eq!(ground(10, 0, 2), (0.4, 0.));
        assert_eq!(ground(10, 1, 1), (0.46, 0.));
        assert_eq!(ground(10, 3, 1), (0.82, 0.));
        assert_eq!(ground(10, 1, 9), (1., 0.));
        // The same days in winter.
        assert_eq!(ground(310, 1, 3), (0., 0.5));
        t.hazard_days[8] = 2;
        assert_eq!(t.ground_weather(), (0., 0.82));
    }

    #[test]
    fn t315_partial_revaluation_keeps_only_lots_outside_the_union() {
        let mut t = Town::generate(72, 41021, 3);
        let (inside, outside, source) = (2540, 2541, 2690);
        for i in [inside, outside] {
            t.cells[i] = Cell {
                kind: Home,
                level: 1,
            };
        }
        t.cells[source] = Cell {
            kind: Factory,
            level: 0,
        };
        t.recovery.ruins.insert(source);
        let before = HashMap::from([(inside, 63), (outside, 91)]);
        t.partial_assessment(&before, &[source], &[2464]);
        assert!(!t.recovery.assessed_pollution.contains_key(&inside));
        assert_eq!(t.recovery.assessed_pollution.get(&outside), Some(&91));
        let mut resumed: Town = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(resumed.recovery.assessed_pollution[&outside], 91);
        resumed.disasters = false;
        resumed.daily_risks(&t.stats(), &[]);
        assert!(resumed.recovery.assessed_pollution.is_empty());
    }
    #[test]
    fn t71_abandonment_draw_starts_on_fifteenth_day_and_stops_after_abandonment() {
        let mut t = Town::blank();
        let i = N * 5 + 3;
        t.cells[i] = Cell {
            kind: Home,
            level: 1,
        };
        t.recovery.crime.insert(i);
        let before = t.sequence.state;
        for _ in 1..15 {
            t.age_crime(&[i]);
        }
        assert_eq!(t.sequence.state, before);
        let mut t: Town = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        t.age_crime(&[i]);
        assert_ne!(before, t.sequence.state);
        assert_eq!(t.recovery.crime_days[&i], 15);
        for _ in 0..512 {
            if t.recovery.abandoned.contains(&i) {
                break;
            }
            t.age_crime(&[i]);
        }
        assert!(t.recovery.abandoned.contains(&i) && t.tax_suspended(i));
        let end = t.sequence.state;
        t.age_crime(&[i]);
        assert_eq!(t.sequence.state, end);
    }

    #[test]
    fn t38_tenth_day_clears_both_death_and_second_illness() {
        let mut t = Town::blank();
        let i = N * 4 + 5;
        t.cells[i] = Cell {
            kind: Home,
            level: 1,
        };
        t.deaths.insert(i, 9);
        t.ailments.insert(i);
        t.age_cases(&[i]);
        assert!(!t.sick_days.contains_key(&i));
        let mut t: Town = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        t.age_deaths();
        t.age_cases(&[i]);
        assert!(!t.sick_days.contains_key(&i));
        assert!(!t.tax_suspended(i));
    }
}
