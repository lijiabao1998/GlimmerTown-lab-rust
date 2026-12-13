use super::*;

pub(super) const POLICE: u8 = 1;
pub(super) const FIRE: u8 = 2;
const SCHOOL: u8 = 4;
pub(super) const CLINIC: u8 = 8;
const GREEN: u8 = 16;

struct Day {
    stats: Stats,
    food: i32,
    goods: i32,
    waste: i32,
    fuel: i32,
    steel: i32,
}

fn percent(x: i32, y: i32) -> i32 {
    if y <= 0 {
        0
    } else {
        ((x as i64 * 100) / y as i64).clamp(0, 100) as i32
    }
}
fn scale(value: i32, pct: i32) -> i32 {
    (value as i64 * pct as i64 / 100).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}
pub(super) fn roll(seed: u32, day: u32, i: usize) -> u32 {
    let mut h = seed
        .wrapping_add(day.wrapping_mul(0x9e3779b9))
        .wrapping_add(i as u32);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    h ^ (h >> 16)
}

// D07 / T481. Compute the commercial bar independently of the other two
// demand channels. The native economy keeps daily aggregates rather than
// web enterprise payrolls, wealth tiers or a separate commodity price ledger.
struct RetailMarket {
    units: f64,
    population: i32,
    jobs: i32,
    visitors: i32,
    happiness: i32,
    tax: f64,
    food_price: f64,
    goods_available: i32,
    stock_share: f64,
    import_room: i32,
}

fn active_commerce(legacy: f64, purchasing: f64, utilization: f64, shortage: f64) -> i32 {
    let signal = |change: f64, band: f64| (change / band).clamp(-1., 1.);
    let signed = legacy * 0.18
        + signal(purchasing - 1., 0.35) * 0.34
        + signal(utilization - 0.72, 0.45) * 0.62
        - shortage * 0.22;
    (50. + 50. * signed.clamp(-1., 1.)).round() as i32
}

impl RetailMarket {
    fn demand(&self, stores: i32) -> i32 {
        // The source uses actual assigned retail staff. Estimate each sector's
        // staffing proportionately from the local working population and jobs.
        let workers = (f64::from(self.population) * 0.60).round();
        let jobs = f64::from(self.jobs);
        let units = self.units * (workers / jobs.max(1.)).min(1.);
        if units <= 0. || jobs <= 0. {
            // T793. Preserve the native integer conversion on the original
            // no-capacity path, including empty lots and unstaffed buildings.
            return 50
                + (((i64::from(self.population) * 50) / i64::from(stores.max(1)) - 150) / 6)
                    .clamp(-50, 50) as i32;
        }
        let population = f64::from(self.population);
        let legacy = ((population / f64::from(stores.max(1)) - 3.) / 6.).clamp(-1., 1.);
        let employment = (jobs / workers).min(1.);
        let wage = (jobs / workers).clamp(0.55, 1.55);
        // Neutral wealth and business-cycle multipliers. Use this day's
        // happiness and food price, with a neutral base goods price for
        // purchases and a local stock/shortage quote for the closing signal.
        let purchasing = |goods_price: f64| {
            let living = self.food_price * 0.55 + goods_price * 0.45;
            let mood = 0.92 + 0.08 * f64::from(self.happiness) / 100.;
            let tax = (1. - (self.tax - 1.).max(0.) * 0.18).clamp(0.82, 1.06);
            let prices = (1.12 - living * 0.12).clamp(0.82, 1.08);
            ((0.55 + 0.45 * employment) * (0.82 + 0.18 * wage) * mood * tax * prices)
                .clamp(0.45, 1.45)
        };
        let capacity = (0.80 * units).max(1.);
        let wanted = (population / 180. * purchasing(1.) + f64::from(self.visitors) / 320.)
            .max(0.12 * units);
        let need = wanted.min(capacity).ceil();
        let domestic = f64::from(self.goods_available).min(need);
        let imports = f64::from(self.import_room).min(need - domestic);
        let supplied = domestic + imports;
        let shortage = 1. - supplied / need;
        let goods_price = (1. + shortage * 0.18 + imports / supplied.max(1.) * 0.05
            - self.stock_share * 0.06)
            .clamp(0.82, 1.32);
        let sample = |n: f64| (n * 1000.).round() / 1000.;
        active_commerce(
            legacy,
            sample(purchasing(goods_price)),
            sample(wanted / capacity),
            sample(shortage),
        )
    }
}

impl Town {
    pub fn season(&self) -> usize {
        match (self.day.saturating_sub(1)) % 360 {
            0..=99 => 0,
            100..=199 => 1,
            200..=299 => 2,
            _ => 3,
        }
    }

    pub fn stats(&self) -> Stats {
        self.evaluate().stats
    }

    fn evaluate(&self) -> Day {
        let classic = self.n == N;
        let season = self.season();
        let grid = self.supply();
        let (mut pop, mut retail, mut industry, mut shops, mut stores, mut parks, mut outages) =
            (0, 0, 0, 0, 0, 0, 0);
        let (mut health, mut safety, mut schooling, mut covered, mut homes, mut seats) =
            (0, 0, 0, 0, 0, 0);
        let (
            mut trade,
            mut tourists,
            mut beds,
            mut harvest,
            mut disposal,
            mut mobility,
            mut storage,
        ) = (0, 0, 0, 0, 0, grid.transport, 0);
        let policy = &self.policy;
        let (mut oil, mut ore, mut refinery, mut mills, mut shipyards, mut ports) =
            (0, 0, 0, 0, 0, 0);
        let mut retail_units = 0.0;
        let mut cost = 0_i64; // hundredths of a coin
        let mut coverage: HashMap<usize, u8> = HashMap::new();
        let mut fumes: HashMap<usize, u8> = HashMap::new();
        let mut residential = Vec::new();
        for i in self.occupied() {
            let Cell { kind: k, level } = self.cells[i];
            let lv = level as usize;
            if k.is_road() {
                cost += if classic {
                    100
                } else {
                    match k.road_cap() {
                        1 => 1,
                        2 => 2,
                        4 => 5,
                        8 => 12,
                        _ => 35,
                    }
                };
                continue;
            }
            if matches!(k, Shop | Office) {
                stores += 1;
            }
            if k == Home {
                residential.push(i);
            }
            if k.zone().is_some() && !grid.served[i] {
                outages += 1;
            }
            if k.zone().is_some() && !grid.powered.contains(&i) {
                continue;
            }
            let mut mask = 0;
            let mut radius = 0;
            let mut pollution = 0;
            match k {
                Home => {
                    pop += if let Some(&size) = self.towers.get(&i) {
                        if !grid.served[i] {
                            0
                        } else if size == 2 {
                            248
                        } else {
                            656
                        }
                    } else if classic {
                        level as i32 * 4
                    } else {
                        [0, 8, 22, 54][lv] / if grid.served[i] { 1 } else { 2 }
                    }
                }
                Shop | Office if level > 0 => {
                    let jobs = if let Some(&size) = self.towers.get(&i) {
                        if !grid.served[i] {
                            0
                        } else if size == 2 {
                            175
                        } else {
                            462
                        }
                    } else if classic {
                        level as i32 * 4
                    } else {
                        [0, 5, 14, 38][lv]
                    };
                    retail += if k == Office { jobs * 3 / 2 } else { jobs };
                    if k == Shop && jobs > 0 {
                        if level >= 2 {
                            retail_units += 1.;
                        }
                        shops += 1;
                    }
                }
                Factory if level > 0 => {
                    industry += if classic {
                        level as i32 * 7
                    } else {
                        [0, 7, 20, 48][lv]
                    };
                    pollution = level * 8;
                }
                Power => {
                    cost += if classic { 600 } else { 400 };
                    pollution = 18;
                }
                Tower => cost += if classic { 400 } else { 300 },
                Park => {
                    cost += if classic { 200 } else { 50 };
                    if grid.served[i] {
                        parks += 1;
                        mask = GREEN;
                        radius = 5;
                    }
                }
                Project(_) => {
                    let Some(e) = k.entry() else { continue };
                    cost += e.upkeep as i64 * 100;
                    if !grid.served[i] {
                        continue;
                    }
                    let v = e.value.max(0);
                    match e.class {
                        Class::Health => {
                            mask = CLINIC;
                            radius = v;
                        }
                        Class::Safety => {
                            mask = match e.id {
                                "fire"
                                | "fireHQ"
                                | "fireStation2"
                                | "edwardianFireStation"
                                | "centralBrigadeHQ014"
                                | "fireApplianceGarage014"
                                | "firewatch" => FIRE,
                                "police" | "policeBox" | "boroughPolice" => POLICE,
                                "disasterCenter" | "shelterPark" | "disasterRadar" => FIRE | POLICE,
                                _ => 0,
                            };
                            radius = v;
                        }
                        Class::Education => {
                            seats += v;
                            radius = if e.id == "library" { 6 } else { 8 };
                            mask = SCHOOL;
                        }
                        Class::Waste if !matches!(e.id, "sewage" | "advancedSewage") => {
                            disposal += v
                        }
                        Class::Housing => {
                            pop += v;
                            residential.push(i);
                        }
                        Class::Office => retail += v,
                        Class::Commerce => {
                            // A mall contributes three units. For other retail projects
                            // use listed job capacity at 14 staff per unit.
                            retail_units += if e.id == "grandMall" {
                                3.
                            } else {
                                f64::from(v) / 14.
                            };
                            retail += v;
                            shops += 1;
                        }
                        Class::Industry => {
                            industry += v;
                            pollution = 12;
                        }
                        Class::Park => {
                            parks += 1;
                            mask = GREEN;
                            radius = v;
                        }
                        Class::Transit => mobility += v,
                        Class::Culture | Class::Tourism => {
                            if matches!(
                                e.id,
                                "guesthouse" | "hotel" | "resort" | "hostel" | "stationHotel009"
                            ) {
                                beds += v;
                            } else {
                                tourists += v;
                            }
                        }
                        Class::Food => {
                            harvest += if e.id == "greenhouse" {
                                v
                            } else {
                                scale(v, [100, 115, 130, 50][season])
                            };
                        }
                        _ => {}
                    }
                    match e.id {
                        "oilwell" | "gaswell" => oil += 3,
                        "mine" => ore += 2,
                        "steelMill" => mills += 1,
                        "refinery" => refinery += 1,
                        "shipyard" => shipyards += 1,
                        "tradepost" | "port" | "megaport" | "containerPort" | "bulkTerminal"
                        | "freight" => {
                            trade += 15;
                            if matches!(
                                e.id,
                                "port" | "megaport" | "containerPort" | "bulkTerminal"
                            ) {
                                ports += 1;
                            }
                        }
                        "warehouse" | "grainSilo" | "coldStorage" => storage += 150,
                        _ => {}
                    }
                }
                _ => {}
            }
            if mask != 0 {
                let r = radius.clamp(1, 20) as usize;
                for j in around(i, self.n, k.size(), r) {
                    if self.cells[j].kind.zone().is_some()
                        || self.cells[j]
                            .kind
                            .entry()
                            .is_some_and(|e| e.class == Class::Housing)
                    {
                        *coverage.entry(j).or_default() |= mask;
                    }
                }
            }
            if pollution > 0 {
                pollution = (pollution as f32 * policy.pollution).round() as u8;
                for j in around(i, self.n, k.size(), 4) {
                    if self.cells[j].kind.zone().is_none() {
                        continue;
                    }
                    let dist =
                        (i % self.n).abs_diff(j % self.n) + (i / self.n).abs_diff(j / self.n);
                    let f = fumes.entry(j).or_default();
                    *f = f.saturating_add(pollution.saturating_sub((dist * 3) as u8));
                }
            }
        }
        let mut exposure = 0;
        for &i in &residential {
            homes += 1;
            let mask = coverage.get(&i).copied().unwrap_or(0);
            covered += mask.count_ones() as i32;
            safety += (mask & (POLICE | FIRE)).count_ones() as i32;
            health += i32::from(mask & CLINIC != 0);
            schooling += i32::from(mask & SCHOOL != 0);
            exposure += fumes.get(&i).copied().unwrap_or(0) as i32;
        }
        let health = percent(health, homes);
        let base_safety = percent(safety, homes * 2);
        let safety =
            (100 - ((100 - base_safety) as f32 * policy.crime).round() as i32).clamp(0, 100);
        let seats = (seats as f32 * policy.education).round() as i32;
        mobility = (mobility as f32 * policy.transit).round() as i32;
        if self.hazard_days[8] > 0 {
            mobility /= 2;
        }
        if self.hazard_days[7] > 0 {
            harvest /= 2;
        }
        let education = percent(schooling, homes).min(percent(seats, pop / 5 + 1));
        let jobs = retail + industry;
        let traffic = percent(pop.min(jobs) + tourists / 4, (grid.roads + mobility) * 8);
        tourists =
            scale(tourists + parks * 2, [100, 130, 120, 85][season]).min(beds + pop / 4 + mobility);
        tourists = (tourists as f32 * policy.tourism).round() as i32;
        if self.weather == 3 {
            tourists /= 2;
        }
        let food_need = (pop + 9) / 10 + (tourists + 159) / 160;
        let goods_need = (retail + 9) / 10;
        let food_balance = self.food + harvest - food_need;
        // District trade brings in feedstock when local extraction falls short.
        let fuel_feed = (3 * refinery).min(oil + trade);
        let steel_feed = (2 * mills).min(ore + (trade - (fuel_feed - oil).max(0)).max(0));
        let feed_cost = (fuel_feed - oil).max(0) + (steel_feed - ore).max(0);
        let fuel_used = (self.fuel + fuel_feed).min(industry / 25 + mobility / 30);
        let fuel = (self.fuel + fuel_feed - fuel_used).min(120);
        let steel_used = (self.steel + steel_feed).min(shipyards);
        let steel = (self.steel + steel_feed - steel_used).min(120);
        let ship_gold = (ports as f32 * steel_used as f32 * 5.0 * policy.shipyard)
            .round()
            .min(100_000_000.0) as i32;
        let goods_balance = self.goods + industry / 5 + fuel_used - goods_need;
        cost += feed_cost as i64 * 100;
        let imports = (-food_balance).max(0).min(3 + trade);
        let sales = (food_balance.max(0) + goods_balance.max(0)).min(trade);
        let food_sales = food_balance.max(0).min(sales);
        let food = (food_balance - food_sales + imports).clamp(0, 100 + storage);
        let goods = (goods_balance - (sales - food_sales)).clamp(0, 100 + storage);
        let waste = (self.waste + (pop + 49) / 50 + industry / 20 - disposal).clamp(0, 100_000_000);
        let pollution = (exposure / homes.max(1) + waste / 15 - parks).clamp(0, 100);
        let coverage_score = percent(covered, homes * 5);
        let happy = if classic {
            (60 + (parks * 5).min(20) + (shops * 3).min(12) - (pop - jobs).max(0) - outages * 4)
                .clamp(0, 100)
        } else {
            (60 + coverage_score / 4 + (shops * 2).min(6) + health / 20 + education / 20
                - pollution / 4
                - traffic / 10
                - (self.tax - 100) / 4
                - (outages * 2).min(18)
                - if food_balance + imports < 0 { 6 } else { 0 })
            .clamp(0, 100)
        };
        let happy = (happy + policy.happy).clamp(0, 100);
        let points =
            ((pop + (happy - 60) * 4 + coverage_score * 8) as f32 * policy.points).round() as i32;
        let rank = self
            .high_rank
            .max(RANKS.partition_point(|&r| r <= points) as i32);
        let income = if classic {
            scale(pop + 2 * pop.min(jobs) + 2 * shops, self.tax) - (cost / 100) as i32
        } else {
            // 12% residential, 18% commercial, 15% industrial at neutral tax.
            let taxes = (12.0 * pop as f64 * policy.tax_r as f64
                + (if goods_balance < 0 { 15.0 } else { 18.0 })
                    * retail as f64
                    * policy.tax_c as f64
                + 15.0 * industry as f64 * policy.tax_i as f64)
                .round() as i64;
            let revenue = taxes * self.tax as i64 / 100
                + tourists as i64 * 12
                + (sales + ship_gold) as i64 * 100;
            ((revenue - cost - imports as i64 * 25) / 100).clamp(-1_000_000_000, 1_000_000_000)
                as i32
        } - self.installment.min(self.debt)
            - policy.daily_cost;
        // Display range 0..100 represents -1..1 in the demand model.
        let mut demand = if classic {
            [
                (32 + jobs * 3 - pop * 2 + parks * 2).clamp(0, 100),
                (pop * 5 - shops * 15).clamp(0, 100),
                (15 + pop * 3 - jobs * 2).clamp(0, 100),
            ]
        } else {
            let worker_signal = (scale(jobs, 120) + 25 - scale(pop, 60)).clamp(-70, 70);
            // Approximate the T482 price and delivery inputs without
            // charging imports a second time or changing the goods ledger.
            let food_ratio = f64::from(food_balance + imports) / f64::from(food_need.max(1));
            let commercial = RetailMarket {
                units: retail_units,
                population: pop,
                jobs,
                visitors: tourists,
                happiness: happy,
                tax: f64::from(self.tax) * f64::from(policy.tax_r) / 100.,
                food_price: 1. + (-food_ratio).clamp(0., 1.) * 0.32
                    - food_ratio.clamp(0., 1.) * 0.08,
                goods_available: (goods_balance + goods_need).max(0),
                stock_share: f64::from(goods) / f64::from(100 + storage),
                import_room: (3 + trade - imports - feed_cost).max(0),
            }
            .demand(stores);
            [
                (50 + worker_signal / 2 + (happy - 60) * 18 / 100).clamp(0, 100),
                commercial,
                (50 + (retail * 4 / 5 - industry).clamp(-40, 40) * 5 / 4).clamp(0, 100),
            ]
        };
        demand[2] = (demand[2] + policy.industry_demand).clamp(0, 100);
        Day {
            stats: Stats {
                export: sales,
                food_sales,
                steel_used,
                pop,
                jobs,
                happy,
                income,
                power: grid.power,
                water: grid.water,
                demand,
                served: grid.served,
                shops,
                rank,
                pollution,
                health,
                education,
                safety,
                traffic,
                tourists,
                coverage,
                fumes,
                powered: grid.powered,
                sewer: grid.sewer,
            },
            food,
            goods,
            waste,
            steel,
            fuel,
        }
    }

    pub(super) fn note(&mut self, text: &str) {
        if self.events.len() >= 24 {
            self.events.remove(0);
        }
        self.events.push(format!("第 {} 天　{}", self.day, text));
    }

    pub fn borrow(&mut self) -> bool {
        if self.debt != 0 || self.sandbox {
            return false;
        }
        let bank = self.occupied().any(|i| self.cells[i].kind.id() == "bank");
        let (principal, days, daily) = if bank {
            (5000, 40, 150)
        } else {
            (2000, 20, 120)
        };
        self.cash = self.cash.saturating_add(principal);
        self.debt = days * daily;
        self.installment = daily;
        self.note(&format!("貸款入帳 {principal}，分 {days} 天償還"));
        true
    }
    pub fn repay(&mut self) -> bool {
        if self.debt <= 0 || self.cash < self.debt {
            return false;
        }
        self.cash -= self.debt;
        self.debt = 0;
        self.installment = 0;
        self.note("已提前清償貸款");
        true
    }
    fn growth(&mut self, d: &Day) {
        let classic = self.n == N;
        let s = &d.stats;
        let mut zones: Vec<_> = self
            .occupied()
            .filter(|&i| self.cells[i].kind.zone().is_some())
            .collect();
        if !classic {
            for i in (1..zones.len()).rev() {
                let j = roll(self.seed, self.day, i) as usize % (i + 1);
                zones.swap(i, j);
            }
        }
        let mut new = 0;
        for i in zones {
            let c = &mut self.cells[i];
            let z = c.kind.zone().unwrap_or(0);
            let demand = s.demand[if z == 3 { 1 } else { z }];
            if classic {
                if s.served[i]
                    && c.level < 3
                    && demand > 0
                    && (self.day % 3 + (i % 3) as u32).is_multiple_of(3)
                {
                    c.level += 1;
                }
                continue;
            }
            if !s.powered.contains(&i) || c.level >= 3 {
                continue;
            }
            let chance = (roll(self.seed ^ 0x789a, self.day, i) % 10000) as i32;
            let flags = d.stats.coverage.get(&i).copied().unwrap_or(0);
            if c.level == 0 {
                if new >= 3 || demand < 25 {
                    continue;
                }
                let mut p = 1000 + 12 * (demand - 50);
                if c.kind == Home {
                    if s.happy < 40 {
                        p /= 2;
                    }
                    if flags & GREEN != 0 {
                        p = p * 6 / 5;
                    }
                } else if c.kind == Office {
                    p = p * 135 / 100;
                }
                if chance >= p {
                    continue;
                }
                new += 1;
            } else {
                let old = self.established.get(&i).copied().unwrap_or(0);
                if self.day.saturating_sub(old) <= 14
                    || demand <= 57
                    || (c.kind == Home && s.happy <= 45)
                {
                    continue;
                }
                if c.level == 1 && flags & POLICE == 0 {
                    continue;
                }
                if c.level == 2
                    && (!s.served[i]
                        || flags & SCHOOL == 0
                        || s.fumes.get(&i).is_some_and(|&v| v >= 15)
                        || (s.pop >= 500 && !s.sewer.contains(&i)))
                {
                    continue;
                }
                let p = if flags & SCHOOL != 0 && c.kind == Home {
                    560
                } else {
                    350
                };
                if chance >= (p as f32 * self.policy.growth).round() as i32 {
                    continue;
                }
            }
            c.level += 1;
            self.established.insert(i, self.day);
        }
    }

    pub fn tick(&mut self) {
        let d = self.evaluate();
        let s = &d.stats;
        self.cash = self.cash.saturating_add(s.income);
        if self.n == N {
            self.cash = self.cash.max(0);
        }
        if self.debt > 0 {
            self.debt = (self.debt - self.installment).max(0);
            if self.debt == 0 {
                self.installment = 0;
                self.note("貸款已還清");
            }
        }
        if self.cash < 20 && s.income <= 0 && self.day.saturating_sub(self.relief) > 60 {
            self.cash += 250;
            self.relief = self.day;
            self.note("銀行提供 250 紓困金");
        }
        self.food = d.food;
        self.goods = d.goods;
        self.waste = d.waste;
        self.fuel = d.fuel;
        self.steel = d.steel;
        if s.rank > self.high_rank {
            self.high_rank = s.rank;
            self.note(&format!("城市升至 Lv.{}", s.rank));
        }
        for (met, name) in [
            (s.pop > 0, "第一戶人家"),
            (s.shops > 0, "開張大吉"),
            (s.pop >= 100 && s.income > 0, "百人小鎮"),
            (s.tourists >= 100, "觀光熱點"),
            (
                s.pop >= 500 && s.education >= 80 && s.health >= 80,
                "宜居新城",
            ),
            (s.rank >= 26, "微光之巔"),
        ] {
            if met && !self.achievements.iter().any(|a| a == name) && self.achievements.len() < 32 {
                self.achievements.push(name.to_owned());
                self.note(&format!("達成成就　{name}"));
            }
        }
        self.day = self.day.saturating_add(1);
        self.growth(&d);
        self.redevelop(s);
        self.weather_step(s);
    }

    /// A single affordable action per call. Reinforce the main grid before
    /// adding more demand and leave a street end free for extensions.
    pub fn mayor(&mut self) -> Option<usize> {
        let n = self.n;
        let center = n / 2;
        let distance = |i: usize| (i % n).abs_diff(center) + (i / n).abs_diff(center);
        let mut streets: HashSet<_> = self
            .occupied()
            .filter(|&i| self.cells[i].kind.is_road())
            .collect();
        let mut main = Vec::new();
        for i in self.occupied() {
            if !streets.remove(&i) {
                continue;
            }
            let mut network = vec![i];
            let mut next = 0;
            while next < network.len() {
                for j in adjacent(network[next], n) {
                    if streets.remove(&j) {
                        network.push(j);
                    }
                }
                next += 1;
            }
            if network.len() > main.len() {
                main = network;
            }
        }
        if main.is_empty() {
            let i = (0..self.cells.len())
                .filter(|&i| {
                    self.cells[i].kind.open()
                        && self.layers(i).is_empty()
                        && adjacent(i, n)
                            .filter(|&j| self.cells[j].kind.open())
                            .count()
                            >= 3
                })
                .min_by_key(|&i| distance(i))?;
            self.place(i, Road).ok()?;
            return Some(i);
        }
        let mut lots = BTreeSet::new();
        let mut neighbors = BTreeSet::new();
        for &i in &main {
            for j in adjacent(i, n) {
                let k = self.cells[j].kind;
                if k.open() && self.layers(j).is_empty() {
                    lots.insert(j);
                } else if !k.is_road() {
                    neighbors.insert(j);
                }
            }
        }
        let mut site = *lots.iter().min_by_key(|&&j| distance(j))?;
        let (mut p, mut w, mut parks) = (0, 0, 0);
        let mut zones = [0; 4];
        let mut has_tower = false;
        for &i in &neighbors {
            let k = self.cells[i].kind;
            match k {
                Power => p += if n == N { POWER } else { 75 },
                Tower => {
                    w += if n == N { WATER } else { 80 };
                    has_tower = true;
                }
                Park => parks += 1,
                _ => {
                    if let Some(z) = k.zone() {
                        zones[z] += 1;
                        p -= LOAD[z].0;
                        w -= LOAD[z].1;
                    }
                }
            }
        }
        let s = self.stats();
        let k = if n != N
            && has_tower
            && main.iter().any(|&i| {
                !self.has(i, "wpipe")
                    && self.cells[i].kind != Water
                    && !self.ground.get(&i).is_some_and(|c| c.kind == Water)
            }) {
            site = *main.iter().find(|&&i| {
                !self.has(i, "wpipe") && !self.ground.get(&i).is_some_and(|c| c.kind == Water)
            })?;
            Project(catalog::find("wpipe")?)
        } else if lots.len() <= 3 {
            site = *lots.iter().max_by_key(|&&i| {
                adjacent(i, n)
                    .filter(|&j| self.cells[j].kind.open() && !lots.contains(&j))
                    .count()
            })?;
            Road
        } else if p < 3 {
            Power
        } else if w < 2 {
            Tower
        } else if zones[0] == 0 {
            Home
        } else if zones[1] == 0 && (s.pop > 0 || n != N) {
            Shop
        } else if zones[2] == 0 {
            Factory
        } else if zones.iter().sum::<i32>() > (parks + 1) * 6 {
            Park
        } else if n != N
            && s.pop >= 50
            && self.cash > 550
            && !neighbors
                .iter()
                .any(|&i| self.cells[i].kind.id() == "policeBox")
        {
            Project(catalog::find("policeBox")?)
        } else if n != N
            && s.pop >= 90
            && self.cash > 850
            && !neighbors
                .iter()
                .any(|&i| self.cells[i].kind.id() == "school")
        {
            Project(catalog::find("school")?)
        } else if n != N
            && self.waste >= 30
            && self.cash > 600
            && !neighbors.iter().any(|&i| self.cells[i].kind.id() == "dump")
        {
            Project(catalog::find("dump")?)
        } else {
            let z = (0..3).max_by_key(|&z| s.demand[z] - zones[z] * 2)?;
            [Home, Shop, Factory][z]
        };
        self.place(site, k).ok()?;
        Some(site)
    }
}

#[cfg(test)]
mod commercial_tests {
    use super::*;
    #[test]
    fn d07_t481_weights_and_saturation() {
        // T793 reference inputs, with the commercial result mapped to 0..100.
        assert_eq!(active_commerce(0.5, 0.8, 0.9, 0.1), 56);
        assert_eq!(active_commerce(0., 1., 0.72, 0.), 50);
        assert_eq!(active_commerce(0., 1., 0.72, 1.), 39);
        assert_eq!(active_commerce(1., 1.5, 2., 0.), 100);
        assert_eq!(active_commerce(-1., 0.5, 0., 1.), 0);
    }

    #[test]
    fn d07_capacity_requires_level_two_power_and_staff() {
        let mut t = Town::generate(72, 777, 3);
        t.cells.fill(Cell {
            kind: Grass,
            level: 0,
        });
        let street = t.n * 36 + 36;
        let home = street - t.n;
        let store = street + t.n;
        t.place(street, Road).unwrap();
        t.place(street + 1, Power).unwrap();
        t.place(home, Home).unwrap();
        t.place(store, Shop).unwrap();
        t.cells[store].level = 2;
        assert_eq!(t.stats().demand[1], 25, "no workers");
        t.cells[home].level = 1;
        t.cells[store].level = 1;
        let boot = t.stats();
        assert_eq!(boot.pop, 4);
        assert_eq!(
            boot.demand[1], 58,
            "first tier has jobs but no retail capacity"
        );
        t.cells[store].level = 2;
        let active = t.stats();
        assert_eq!(active.pop, boot.pop);
        assert!(
            active.demand[1] < boot.demand[1],
            "unused shelves lower commercial pressure"
        );
        t.place(street + 1, Clear).unwrap();
        assert_eq!(
            t.stats().demand[1],
            25,
            "power loss removes selling capacity"
        );
    }
}
