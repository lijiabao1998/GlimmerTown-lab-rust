//! The mayor's desk (T470–T474). The closing figures become a ranked list of
//! issues, a mode and a budget, and those decide which works are allowed.
use super::{
    daily::{Collection, market},
    pipes::Districts,
    *,
};

pub(super) fn clamp(x: f64) -> f64 {
    x.clamp(0., 1.)
}
/// Math.round of the Web version: halves go up, also below zero.
pub(super) fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}
pub(super) fn thousandths(x: f64) -> f64 {
    round(x * 1000.) / 1000.
}

/// The envelope that pays for a tool.
#[rustfmt::skip]
pub(super) fn fund(id: &str) -> Fund {
    match id {
        "bus" | "busrt" | "busLane" | "rail" | "railrt" | "station" | "grandStation"
        | "hsrStation" | "tram" | "tramrt" | "tramStation" | "metrort" | "parking" | "freight"
        | "port" | "dock" | "airport" | "megaport" | "marina" => Fund::Transit,
        "park" | "centralpark" | "grandPark" | "cultureComplex" | "museum" | "theater" | "cinema"
        | "aquarium" | "zoo" | "amuse" | "faithCenter" | "clockTower" | "observatory" | "windmill"
        | "skytower" | "ancienttree" | "harborlm" | "carousel" | "pavilion" | "lighthouse"
        | "fountain" | "monument" | "archway" | "ferriswheel" | "watertowerlm" | "dogpark"
        | "icerink" | "skatepark" | "pool" | "chapel" | "waterpark" | "skyrest"
        | "basketballCourt" | "tennisCourt" | "playground" | "skyLantern" | "glampsite"
        | "festivalMarket" | "aquaShow" | "balloonBase" | "dolphinarium" | "whaleWatch"
        | "glowGarden" => Fund::Culture,
        "fire" | "fireStation2" | "fireHQ" | "firewatch" | "police" | "policeBox" | "ambulance"
        | "clinic" | "hospital" | "megahosp" | "grandMedical" | "school" | "highschool"
        | "kindergarten" | "library" | "grandlib" | "university" | "unicampus" | "institute"
        | "seniorCenter" | "vetclinic" | "crematorium" | "cemetery" | "bigCemetery" | "post"
        | "bank" | "market" | "civichall" | "court" | "civiccenter" | "adminCampus"
        | "disasterCenter" | "shelterPark" | "disasterRadar" => Fund::Services,
        "road" | "alley" | "coll" | "art" | "hwy" | "oneway" | "light" | "rdec" | "flyover"
        | "interchange" | "lvline" | "udline" | "hvline" | "ugcable" | "wpipe" | "plant" | "solar"
        | "wind" | "nuclear" | "hydro" | "geo" | "ccgt" | "peaker" | "biomass" | "solarFarm"
        | "offshoreWind" | "smr" | "bess" | "pumpedStorage" | "hvSubstation" | "gridControl"
        | "microgrid" | "water" | "desalination" | "substation" | "sewage" | "pumpStation"
        | "dump" | "recycling" | "compost" | "wasteIncinerator" | "upcycle" | "levee" => {
            Fund::Infrastructure
        }
        "doze" => Fund::Emergency,
        _ => Fund::Growth,
    }
}
/// Works that a town cannot do without. They may use the reserve.
#[rustfmt::skip]
pub(super) fn essential(id: &str) -> bool {
    matches!(
        id,
        "doze" | "road" | "alley" | "coll" | "art" | "wpipe" | "geo" | "plant" | "water" | "sewage"
        | "dump" | "wasteIncinerator" | "pumpStation" | "substation" | "fire" | "fireStation2"
        | "police" | "policeBox" | "ambulance" | "clinic" | "hospital" | "zr" | "zc" | "zi"
        | "office" | "peaker" | "bess" | "hvSubstation" | "microgrid" | "hvline" | "ugcable"
        | "lvline" | "udline" | "distSubstation" | "switchingStation" | "valveStation"
    )
}
/// City-scale works, whatever they cost, and everything above $2500.
#[rustfmt::skip]
pub(super) fn major(id: &str, cost: f64) -> bool {
    cost >= 2500. || matches!(
        id,
        "grandMedical" | "cultureComplex" | "adminCampus" | "researchCampus" | "hsrStation"
        | "megaport" | "unicampus" | "megaproject" | "grandMall" | "grandPark" | "grandStation"
        | "sportsComplex" | "foodPlant" | "fireHQ" | "megahosp" | "techpark" | "civiccenter"
        | "resort" | "nuclear" | "airport" | "port" | "convention" | "botanical" | "ccgt"
        | "solarFarm" | "offshoreWind" | "smr" | "pumpedStorage" | "gridControl"
    )
}
#[rustfmt::skip]
pub(super) fn industry(id: &str) -> bool {
    matches!(
        id,
        "farm" | "bigFarm" | "ranch" | "greenhouse" | "foodPlant" | "warehouse" | "oilwell"
        | "gaswell" | "mine" | "refinery" | "steelMill" | "shipyard" | "fertplant" | "kitchen"
        | "fishfarm" | "tradepost" | "techpark" | "datacenter" | "brewery" | "upcycle"
        | "containerLogistics" | "intermodalHub" | "distributionCenter" | "coldStorage"
        | "grainSilo" | "fuelDepot" | "gasDepot" | "steelYard" | "bulkTerminal" | "containerPort"
    )
}
/// Works that draw the town outwards.
pub(super) fn expansion(id: &str) -> bool {
    matches!(
        id,
        "zr" | "zc"
            | "zi"
            | "office"
            | "tree"
            | "fill"
            | "socialHousing"
            | "guesthouse"
            | "hotel"
            | "resort"
            | "hostel"
            | "grandMall"
    )
}

/// What an issue is about. The player's priorities weigh the areas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Finance,
    Infrastructure,
    Emergency,
    Transit,
    Services,
    Growth,
    Culture,
    Industry,
    /// Junctions, which weigh the same under every priority.
    Streets,
}
impl Profile {
    pub(super) fn weight(self, area: Area) -> f64 {
        let row = match self {
            Self::Balanced => [1.; 9],
            Self::Growth => [0.92, 1.06, 1., 1.18, 0.95, 1.34, 0.82, 1.18, 1.],
            Self::Livability => [0.94, 1.12, 1.08, 1.17, 1.32, 0.88, 1.18, 0.72, 1.],
            Self::Fiscal => [1.42, 1.08, 1.08, 0.90, 0.94, 0.72, 0.52, 0.90, 1.],
        };
        row[area as usize]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub code: &'static str,
    pub area: Area,
    pub severity: f64,
    pub score: i32,
    /// 0 is the most urgent of six levels.
    pub level: u8,
    /// The figures behind it.
    pub reason: String,
}
impl Issue {
    pub fn title(&self) -> &'static str {
        title(self.code)
    }
}
pub(super) fn title(code: &str) -> &'static str {
    match code {
        "finance" => "財政安全網",
        "power" => "供電不足",
        "water" => "供水吃緊",
        "sewer" => "污水處理吃緊",
        "sanitation" => "垃圾清運超載",
        "drainage" => "排水不良",
        "emergency" => "緊急應變",
        "transit" => "公共運輸擁擠",
        "services" => "民生服務缺口",
        "happiness" => "市民滿意度低於 80%",
        "s.jobs" => "工作機會不足",
        "economy.jobs" => "失業偏高",
        "economy.goods" => "商品短缺",
        "economy.logistics" => "物流效率偏低",
        "enterprise.operations" => "企業開工不足",
        "economy.cycle" => "景氣轉弱",
        "economy.food" => "糧食短缺",
        "economy.gas" => "天然氣不足",
        "economy.fuel" => "燃料不足",
        "economy.steel" => "鋼材不足",
        "economy.supplies" => "工業原料不足",
        "housing.social" => "社會住宅缺口",
        "housing.high" => "高密度住宅短缺",
        "housing.mid" => "中密度住宅短缺",
        "housing.low" => "低密度住宅短缺",
        "growth" => "城市成長需求",
        "prosperity" => "可以興建大型工程",
        "forecast.finance" => "三十天內財政吃緊",
        "equity" => "區域服務落差",
        "civic.staffing" => "公共服務缺人",
        "junction.delay" => "路口延誤",
        "junction.safety" => "路口不安全",
        "junction.transit" => "公車卡在路口",
        _ if code.starts_with("forecast.") => "三十天內容量不足",
        _ => "城市運作穩定",
    }
}

/// How the town travels today, from the trip ledger.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Traffic {
    pub trips: f64,
    pub walk: f64,
    pub car: f64,
    pub unserved: f64,
    /// The fullest line and the fullest station.
    pub peak: f64,
    pub station: f64,
    /// Kinds of public transport in service, and whether riders change lines.
    pub modes: usize,
    pub transfers: bool,
    /// Cars for each place to park.
    pub parking: f64,
}
/// Junctions in the middle of the day.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Junctions {
    pub count: f64,
    pub delay: f64,
    pub safety: f64,
    pub saturated: f64,
    pub transit: f64,
    pub emergency: f64,
    /// One junction at least holds up a bus, or a fire engine.
    pub late_bus: bool,
    pub late_rescue: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Roots {
    pub all: f64,
    /// Homes, shops and factories.
    pub blocks: f64,
    pub homes: f64,
    pub roads: f64,
    /// Zones where nobody has built yet.
    pub vacant: f64,
    pub fires: f64,
    pub crimes: f64,
    pub sick: f64,
    /// Homes without fire, police, health, school and park service.
    pub gaps: [f64; 5],
    pub road_load: f64,
    pub count: HashMap<&'static str, usize>,
}
impl Roots {
    pub fn of(&self, id: &str) -> f64 {
        self.count.get(id).copied().unwrap_or(0) as f64
    }
    /// Room for visitors to stay the night.
    pub fn beds(&self) -> f64 {
        self.of("guesthouse") * 8.
            + self.of("hotel") * 40.
            + self.of("resort") * 110.
            + self.of("hostel") * 14.
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Electricity {
    pub demand: f64,
    pub available: f64,
    pub unserved: f64,
    pub unserved_by_day: f64,
    pub reserve: f64,
    pub curtailed: f64,
    pub no_grid: f64,
    pub no_capacity: f64,
    pub online: f64,
    pub offline: f64,
    pub dark_roads: f64,
    pub grids: f64,
    pub storage: f64,
    pub renewable: f64,
    /// The largest plant carries more than the town could spare.
    pub fragile: bool,
}
impl Electricity {
    /// Spare output for each unit of demand.
    pub fn margin(&self) -> f64 {
        if self.demand > 0. {
            thousandths(self.reserve / self.demand)
        } else {
            1.
        }
    }
    pub fn load(&self) -> f64 {
        if self.unserved > 0. {
            1. + self.unserved / self.demand.max(1.)
        } else if self.available > 0. {
            self.demand / self.available
        } else if self.demand > 0. {
            2.
        } else {
            0.
        }
    }
    /// The evening is short although the day is not.
    pub fn evening_gap(&self) -> bool {
        self.unserved > 0. && self.unserved_by_day <= 0.
    }
    fn tight(&self) -> bool {
        self.demand > 0. && self.unserved <= 0. && self.reserve / self.demand < 0.1
    }
}
/// Water or sewage works.
#[derive(Clone, Debug, Default)]
pub(super) struct Works {
    pub capacity: f64,
    pub used: f64,
    /// Water asked for in vain, or sewage that no plant takes.
    pub missed: f64,
    pub offline: f64,
    pub pipes: f64,
    pub cut_off: f64,
}
impl Works {
    pub fn load(&self) -> f64 {
        if self.capacity > 0. {
            self.used / self.capacity
        } else {
            0.
        }
    }
    fn issue(&self, offline: f64) -> Option<(f64, f64)> {
        let load = if self.capacity <= 0. && self.used > 0. {
            2.
        } else {
            self.load()
        };
        let severity = (load - 0.75).max(0.) * 2.
            + self.offline * offline
            + self.cut_off / self.pipes.max(20.) * 0.35;
        (severity > 0.04).then_some((severity, load))
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Refuse {
    pub total: f64,
    pub capacity: f64,
    pub overflow: f64,
    pub dead: f64,
    pub roadless: f64,
    pub overloaded: f64,
    pub districts: f64,
    pub worst: Option<f64>,
}
impl Refuse {
    /// Load of the fullest district, or of the whole town.
    pub fn load(&self) -> f64 {
        match self.worst {
            Some(load) if load.is_finite() => load,
            _ if self.capacity > 0. => self.total / self.capacity,
            _ => 0.,
        }
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Storm {
    pub total: f64,
    pub overflow: f64,
    pub dead: f64,
}
impl Storm {
    pub fn new(t: &Town) -> Self {
        if t.weather_code() == 0 {
            return Self::default();
        }
        let net = t.runoff();
        Self {
            total: net.total,
            overflow: net.overflow(),
            dead: net.dead,
        }
    }
}
/// Quantities of one commodity.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Ware {
    pub demand: f64,
    pub offered: f64,
    pub shortage: f64,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Economy {
    pub unemployment: f64,
    /// Food, goods, fuel, steel, gas and raw materials.
    pub wares: [Ware; 6],
    pub shelves: f64,
    pub stock: f64,
    pub logistics: f64,
    /// Goods bought and sold abroad.
    pub trade: f64,
    /// Demand for low, middle, high and social housing.
    pub housing: [f64; 4],
    pub housing_stress: f64,
    pub social_need: f64,
    pub firms: f64,
    pub posts: f64,
    pub staff: f64,
    pub use_rate: f64,
    pub works_first: bool,
    /// 2 overheats, 3 slows down, 4 shrinks, 5 recovers.
    pub cycle: u8,
    pub pulse: f64,
    pub demand: f64,
    pub production: f64,
    pub supply_stress: f64,
    pub capacity_stress: f64,
    pub strain: f64,
    pub staffing: f64,
    pub tourists: f64,
    pub gas: f64,
}

/// One reading of the town. The rules compare nothing but these figures.
#[derive(Clone, Debug, Default)]
pub(super) struct Reading {
    pub day: u32,
    pub money: f64,
    pub net: f64,
    pub tax: f64,
    pub pop: f64,
    pub jobs: f64,
    pub happy: f64,
    pub rank: i32,
    pub demand: [f64; 3],
    pub weather: u8,
    pub disasters: bool,
    pub center: (usize, usize),
    pub roots: Roots,
    pub power: Electricity,
    pub water: Works,
    pub sewer: Works,
    pub refuse: Refuse,
    pub storm: Storm,
    /// Stations at work and stations without a street: fire, police, medical.
    pub crews: [(f64, f64); 3],
    pub traffic: Traffic,
    pub junctions: Junctions,
    pub economy: Economy,
}

/// A fresh look at the town after the last change.
pub(super) struct View {
    pub now: Reading,
    pub supply: grid::Supply,
    pub cover: Cover,
    /// The share of a junction's capacity that gets through.
    flows: HashMap<usize, f64>,
}

const STORAGE: [&str; 3] = ["bess", "pumpedStorage", "microgrid"];

impl View {
    pub fn new(t: &Town, s: &ClosingSurvey, traffic: &Traffic) -> Self {
        let supply = t.supply();
        let cover = Cover::new(t);
        let (junctions, flows) = crate::council::junctions(t, &s.census);
        let mut now = Reading {
            day: t.day,
            money: t.purse(),
            net: s.brief.net,
            tax: s.census.market.taxes.iter().sum(),
            pop: f64::from(s.census.pop),
            jobs: f64::from(s.census.jobs),
            happy: s.brief.happy,
            rank: t.high_rank,
            demand: s.brief.demand,
            weather: t.weather_code(),
            disasters: t.disasters,
            traffic: *traffic,
            junctions,
            economy: Economy::new(t, s),
            ..Reading::default()
        };
        now.survey(t, &supply, &cover);
        now.networks(t, s, &supply);
        let mut view = Self {
            now,
            supply,
            cover,
            flows,
        };
        view.now.roots.road_load = t
            .road_load
            .iter()
            .map(|(&i, &load)| view.strain(t, i, load))
            .fold(0., f64::max);
        view
    }
    /// The load of a street against what its junctions let through (T503).
    pub fn strain(&self, t: &Town, i: usize, load: f32) -> f64 {
        let free = t.road_pressure(i, 1.);
        match self.flows.get(&i) {
            Some(flow) if free > 0. => {
                f64::from(load) / (round(flow / free * 100.) / 100.).max(0.25)
            }
            _ => t.road_pressure(i, load),
        }
    }
}

impl Reading {
    /// One walk over the sites of the town.
    fn survey(&mut self, t: &Town, supply: &grid::Supply, cover: &Cover) {
        let n = t.n;
        let r = &mut self.roots;
        let (mut sx, mut sy) = (0, 0);
        for i in t.occupied() {
            let k = t.cells[i].kind;
            if k.is_road() {
                r.roads += 1.;
                if !supply.feeders.lit(i) {
                    self.power.dark_roads += 1.;
                }
                continue;
            }
            if !built(t, i) {
                r.vacant += f64::from(u8::from(k.zone().is_some()));
                continue;
            }
            r.all += 1.;
            sx += i % n;
            sy += i / n;
            let id = entry(t, i);
            *r.count.entry(id).or_default() += 1;
            let dwelling = k == Home || id == "socialHousing";
            if dwelling || matches!(k, Shop | Factory | Office) {
                r.blocks += 1.;
            }
            r.fires += f64::from(u8::from(t.recovery.fires.contains_key(&i)));
            r.crimes += f64::from(u8::from(t.recovery.crime.contains(&i)));
            r.sick += f64::from(u8::from(t.ailments.contains(&i)));
            if dwelling {
                r.homes += 1.;
                for (gap, bits) in r.gaps.iter_mut().zip(Cover::DESK) {
                    *gap += f64::from(u8::from(!cover.has(i, bits)));
                }
            }
        }
        self.center = if r.all > 0. {
            (mean(sx, r.all as usize), mean(sy, r.all as usize))
        } else {
            (n / 2, n / 2)
        };
    }
    fn networks(&mut self, t: &Town, s: &ClosingSurvey, supply: &grid::Supply) {
        let f = &supply.feeders;
        let largest = f.largest;
        self.power = Electricity {
            demand: f.demand,
            available: f.available,
            unserved: f.unserved,
            unserved_by_day: f.unserved_by_day,
            reserve: f.reserve,
            curtailed: f.curtailed,
            no_grid: f.no_grid,
            no_capacity: f.no_capacity,
            online: f.online as f64,
            offline: f.offline.len() as f64,
            dark_roads: self.power.dark_roads,
            grids: f.rated.iter().filter(|&&v| v > 0).count() as f64,
            storage: STORAGE.iter().map(|id| self.roots.of(id)).sum(),
            renewable: f.renewable,
            fragile: f.demand > 0. && f.available - largest < f.demand * 0.7,
        };
        let works = |m: &grid::Mains, missed: f64, net: Districts| Works {
            capacity: m.capacity,
            used: m.used,
            missed,
            offline: m.offline.len() as f64,
            pipes: net.pipes() as f64,
            cut_off: (net.pipes() - net.fed.len()) as f64,
        };
        let untreated = supply.untreated as f64;
        self.water = works(&supply.mains, supply.mains.missed, Districts::water(t));
        self.sewer = works(&supply.sewers, untreated, Districts::sewage(t));
        // T442: a small town does without sewage works.
        if self.pop < 500. {
            self.sewer.used = 0.;
        } else {
            let map = Collection::survey(t, &s.census.market.residents, &s.accounts);
            self.refuse = Refuse {
                total: map.total,
                capacity: map.capacity(),
                overflow: map.overflow,
                dead: map.dead,
                roadless: map.roadless,
                overloaded: map.overloaded as f64,
                districts: map.districts as f64,
                worst: map.worst().map(|w| w.1),
            };
        }
        self.storm = Storm::new(t);
        self.crews = t.crews().map(|c| (c.online as f64, c.offline.len() as f64));
    }

    pub fn job_ratio(&self) -> f64 {
        if self.pop > 0. {
            self.jobs / self.pop
        } else {
            1.
        }
    }
    /// Days until the cash is gone.
    pub fn runway(&self) -> f64 {
        if self.net < 0. {
            self.money / (-self.net).max(1.)
        } else {
            999.
        }
    }
    /// A network is short already, so it comes before anything pleasant. A
    /// margin of exactly nothing is the odd case that the rule leaves out.
    pub fn critical(&self) -> bool {
        let margin = self.power.margin();
        self.power.unserved > 0.
            || (margin != 0. && margin < 0.08)
            || self.water.missed > 0.
            || self.sewer.missed > 0.
            || self.storm.overflow > 0.
            || self.refuse.overflow > 0.
    }

    /// Every issue that the figures show, the gravest first.
    pub fn issues(&self, m: &Mayor, quarter: Option<&Quarter>) -> Vec<Issue> {
        let mut a = Agenda {
            profile: m.profile,
            issues: Vec::new(),
        };
        self.utilities(&mut a);
        self.people(&mut a);
        self.business(&mut a);
        if self.money > 18000.
            && self.net > 15.
            && self.pop > 2500.
            && a.issues.iter().all(|q| q.level >= 3)
        {
            a.add(
                "prosperity",
                Area::Culture,
                [0.28, 0.52, 0.18, 0.44],
                || "財政和基礎服務都有餘裕".into(),
            );
        }
        if a.issues.is_empty() {
            a.add("maintain", Area::Growth, [0.12, 0.25, 0.12, 0.35], || {
                "各項指標都在安全範圍".into()
            });
        }
        self.crossings(&mut a);
        self.outlook(&mut a, m, quarter);
        a.issues
            .sort_by(|a, b| b.score.cmp(&a.score).then(a.code.cmp(b.code)));
        a.issues
    }
    fn utilities(&self, a: &mut Agenda) {
        use Area::*;
        let (money, net, run) = (self.money, self.net, self.runway());
        if money < 350. || (net < 0. && run < 35.) {
            let bare = money < 80.;
            a.add(
                "finance",
                Finance,
                [
                    if bare { 1. } else { (350. - money) / 350. },
                    (35. - run) / 35.,
                    if bare { 1. } else { 0.75 },
                    0.95,
                ],
                || {
                    if net < 0. {
                        format!("每天淨支出 ${:.0}，現金 ${money:.0}", -net)
                    } else {
                        format!("現金只剩 ${money:.0}")
                    }
                },
            );
        }
        let p = &self.power;
        let short = if p.demand > 0. {
            p.unserved / p.demand
        } else {
            0.
        };
        let affected = (p.no_grid + p.no_capacity) / self.roots.blocks.max(1.);
        let severity = short * 0.85
            + (0.16 - p.margin()).max(0.) / 0.16 * 0.5
            + affected
            + p.dark_roads / self.roots.roads.max(20.) * 0.28;
        if severity > 0.03 || p.offline > 0. || p.tight() {
            let urgency = if short > 0. { 1. } else { 0.78 };
            a.add(
                "power",
                Infrastructure,
                [severity, short.max(affected), urgency, 0.94],
                || {
                    format!(
                        "需要 {:.0}，可供 {:.0}，缺 {:.0}",
                        p.demand, p.available, p.unserved
                    )
                },
            );
        }
        if let Some((severity, load)) = self.water.issue(0.12) {
            a.add(
                "water",
                Infrastructure,
                [severity, load, 0.85, 0.88],
                || format!("供水負載 {:.0}%", load * 100.),
            );
        }
        if self.pop >= 500.
            && let Some((severity, load)) = self.sewer.issue(0.12)
        {
            a.add(
                "sewer",
                Infrastructure,
                [severity, load, 0.82, 0.86],
                || format!("污水負載 {:.0}%", load * 100.),
            );
        }
        let w = &self.refuse;
        let severity = (w.overflow + w.dead + w.roadless) / w.total.max(1.);
        if severity > 0.02 || w.overloaded > 0. {
            let share = w.overloaded / w.districts.max(1.);
            a.add(
                "sanitation",
                Infrastructure,
                [severity, share, 0.92, 0.9],
                || format!("{:.0} 個清運區超載", w.overloaded),
            );
        }
        let d = &self.storm;
        let severity = (d.overflow + d.dead) / d.total.max(1.);
        if severity > 0.04 {
            let urgency = if self.weather == 2 { 1. } else { 0.72 };
            a.add(
                "drainage",
                Infrastructure,
                [severity, 0., urgency, 0.82],
                || "雨水排不出去".into(),
            );
        }
        let r = &self.roots;
        let missing = self.crews.iter().filter(|c| c.0 <= 0.).count() as f64;
        let offline: f64 = self.crews.iter().map(|c| c.1).sum();
        let severity = missing * 0.34 + offline * 0.12 + r.fires / r.all.max(1.);
        if severity > 0.03 {
            let cases = (r.fires + r.crimes + r.sick) / r.all.max(1.);
            a.add(
                "emergency",
                Emergency,
                [severity, cases, 0.95, 0.94],
                || {
                    format!(
                        "缺 {missing:.0} 種救援隊，火警 {:.0}、治安 {:.0}、急病 {:.0}",
                        r.fires, r.crimes, r.sick
                    )
                },
            );
        }
    }
    fn people(&self, a: &mut Agenda) {
        use Area::*;
        let q = &self.traffic;
        let share = |v: f64| if q.trips > 0. { v / q.trips } else { 0. };
        let severity = (share(q.unserved) * 2.)
            .max((share(q.car) - 0.52) * 1.4)
            .max((q.peak - 0.82) * 1.7)
            .max((q.station - 0.9) * 1.6);
        if severity > 0.04 {
            let trips = q.trips / (self.pop * 1.2).max(300.);
            a.add("transit", Transit, [severity, trips, 0.72, 0.86], || {
                format!("開車占 {:.0}%", share(q.car) * 100.)
            });
        }
        let r = &self.roots;
        let missing: f64 = r.gaps.iter().sum();
        let ratio = missing / (r.homes * 5.).max(1.);
        if ratio > 0.08 {
            a.add("services", Services, [ratio * 1.5, ratio, 0.62, 0.78], || {
                let [fire, police, health, school, park] = r.gaps;
                format!("缺消防 {fire:.0}、警務 {police:.0}、醫療 {health:.0}、教育 {school:.0}、綠地 {park:.0}")
            });
        }
        let h = self.happy;
        if h < FLOOR {
            let urgency = if h < 0.65 { 0.88 } else { 0.58 };
            a.add(
                "happiness",
                Services,
                [(FLOOR - h) / 0.28, 0.82, urgency, 0.84],
                || format!("目前 {:.0}%", h * 100.),
            );
        }
        let ratio = self.job_ratio();
        if ratio < 0.58 && self.pop > 80. {
            let least = self.pop * 0.58;
            a.add(
                "s.jobs",
                Growth,
                [
                    (0.58 - ratio) / 0.35,
                    (least - self.jobs) / least.max(1.),
                    0.65,
                    0.84,
                ],
                || format!("{:.0} 人只有 {:.0} 個工作", self.pop, self.jobs),
            );
        }
    }
    fn business(&self, a: &mut Agenda) {
        use Area::*;
        let e = &self.economy;
        let u = e.unemployment;
        if u > 0.12 && self.pop > 100. {
            a.add(
                "economy.jobs",
                Growth,
                [(u - 0.08) / 0.22, u, 0.62, 0.82],
                || format!("失業率 {:.0}%", u * 100.),
            );
        }
        let goods = e.wares[market::GOODS];
        if goods.shortage > 0.16 {
            let need = goods.demand / (e.shelves * 0.15).max(1.);
            a.add(
                "economy.goods",
                Industry,
                [goods.shortage * 1.4, need, 0.72, 0.84],
                || format!("短缺 {:.0}%", goods.shortage * 100.),
            );
        }
        if e.logistics < 0.68 && goods.demand > 0. {
            a.add(
                "economy.logistics",
                Infrastructure,
                [(0.75 - e.logistics) / 0.30, goods.demand / 20., 0.58, 0.78],
                || format!("效率 {:.0}%", e.logistics * 100.),
            );
        }
        if e.firms > 0. && e.use_rate < 0.72 {
            let idle = (e.posts - e.staff) / e.posts.max(1.);
            a.add(
                "enterprise.operations",
                if e.works_first {
                    Infrastructure
                } else {
                    Industry
                },
                [(0.78 - e.use_rate) / 0.58, idle, 0.74, 0.88],
                || format!("開工率 {:.0}%", e.use_rate * 100.),
            );
        }
        if matches!(e.cycle, 2..=4) {
            let severity = match e.cycle {
                4 => 1. - e.pulse,
                3 => 0.70 - e.pulse,
                _ => e.capacity_stress * 0.65 + e.strain * 0.35,
            };
            let impact = (1. - e.demand).max(1. - e.production).max(e.strain);
            a.add(
                "economy.cycle",
                if e.cycle == 2 { Infrastructure } else { Growth },
                [
                    severity,
                    impact,
                    if e.cycle == 4 { 0.90 } else { 0.68 },
                    0.88,
                ],
                || ["景氣過熱", "景氣放緩", "景氣衰退"][usize::from(e.cycle) - 2].into(),
            );
        }
        for (code, ware, area) in [
            ("economy.food", market::FOOD, Industry),
            ("economy.gas", market::GAS, Infrastructure),
            ("economy.fuel", market::FUEL, Industry),
            ("economy.steel", market::STEEL, Industry),
            ("economy.supplies", market::RAW, Industry),
        ] {
            let w = e.wares[ware];
            if w.demand > 0. && w.shortage > 0.18 {
                a.add(
                    code,
                    area,
                    [w.shortage * 1.35, w.demand / w.offered.max(5.), 0.70, 0.80],
                    || format!("短缺 {:.0}%", w.shortage * 100.),
                );
            }
        }
        let mut hot = 0;
        for (k, &v) in e.housing.iter().enumerate() {
            if v > e.housing[hot] {
                hot = k;
            }
        }
        let wish = e.housing[hot].max(0.);
        if e.housing_stress > 0.14 || e.social_need > 0. || e.housing[hot] > 0.24 {
            let severity = e
                .housing_stress
                .max(wish * 0.75)
                .max(e.social_need / self.pop.max(150.));
            let codes = [
                "housing.low",
                "housing.mid",
                "housing.high",
                "housing.social",
            ];
            a.add(codes[hot], Growth, [severity, wish, 0.70, 0.88], || {
                format!("還缺 {:.0} 個可負擔的床位", e.social_need)
            });
        }
        let most = self.demand.iter().copied().fold(f64::MIN, f64::max);
        if most > 0.22 && self.money > 500. {
            let impact = if self.roots.vacant < 10. { 1. } else { 0.35 };
            a.add("growth", Growth, [most, impact, 0.42, 0.75], || {
                format!("最高需求 {:.0}%", most * 100.)
            });
        }
    }
    fn crossings(&self, a: &mut Agenda) {
        use Area::*;
        let q = &self.junctions;
        if q.count <= 0. {
            return;
        }
        if q.delay > 14. {
            a.add(
                "junction.delay",
                Streets,
                [q.delay / 32., q.saturated / q.count, 0.72, 0.90],
                || format!("平均等 {:.0} 秒", q.delay),
            );
        }
        if q.safety < 0.62 {
            a.add(
                "junction.safety",
                Services,
                [(0.72 - q.safety) / 0.35, 0.55, 0.78, 0.88],
                || format!("安全分數 {:.0}", q.safety * 100.),
            );
        }
        if q.transit > 8. {
            a.add(
                "junction.transit",
                Streets,
                [q.transit / 20., 0.52, 0.70, 0.94],
                || format!("公車平均等 {:.0} 秒", q.transit),
            );
        }
    }
    /// T470B. What the last thirty days promise, and who is left behind.
    fn outlook(&self, a: &mut Agenda, m: &Mayor, quarter: Option<&Quarter>) {
        use Area::*;
        let [pop, net, _] = m.slopes();
        let reserve = f64::from(m.budget.reserve);
        let cash = round(self.money + self.net * 30. + net * 30. * 30. * 0.12);
        if cash < reserve && self.money > reserve {
            a.add(
                "forecast.finance",
                Finance,
                [(reserve - cash) / reserve.max(350.), 0.55, 0.52, 0.9],
                || format!("照現在的收支，三十天後剩 ${cash:.0}"),
            );
        }
        let growth = if self.pop > 0. {
            (round(self.pop + pop * 30.).max(0.) / self.pop).max(0.75)
        } else {
            1.
        };
        let refuse = if self.refuse.capacity > 0. {
            self.refuse.total / self.refuse.capacity
        } else {
            0.
        };
        let mut worst: Option<(usize, f64)> = None;
        for (k, load) in [
            self.power.load(),
            self.water.load(),
            self.sewer.load(),
            refuse,
            self.storm.overflow / self.storm.total.max(1.),
        ]
        .into_iter()
        .enumerate()
        {
            let load = thousandths(load * growth.powf(0.85));
            if worst.is_none_or(|w| load > w.1) {
                worst = Some((k, load));
            }
        }
        if let Some((k, load)) = worst {
            let (code, early, name) = [
                ("power", "forecast.power", "供電"),
                ("water", "forecast.water", "供水"),
                ("sewer", "forecast.sewer", "污水"),
                ("sanitation", "forecast.sanitation", "垃圾"),
                ("drainage", "forecast.drainage", "排水"),
            ][k];
            if load > 0.92 && a.issues.iter().all(|q| q.code != code) {
                a.add(
                    early,
                    Infrastructure,
                    [(load - 0.85) * 2., 0.48, 0.45, 0.78],
                    || format!("{name}三十天後負載 {:.0}%", load * 100.),
                );
            }
        }
        if let Some(q) = quarter
            && q.homes >= 4.
            && q.score < 58.
        {
            a.add(
                "equity",
                Services,
                [
                    (65. - q.score) / 45.,
                    q.people / self.pop.max(100.),
                    0.48,
                    0.66,
                ],
                || format!("{}的服務最少", q.name),
            );
        }
        let staff = self.economy.staffing;
        if staff < 0.76 {
            a.add(
                "civic.staffing",
                Services,
                [(0.82 - staff) / 0.42, 0., 0.82, 0.90],
                || format!("公共職位只填滿 {:.0}%", staff * 100.),
            );
        }
    }

    /// T470. Crisis stops everything but repairs, prosperity allows monuments.
    pub fn mode(&self, issues: &[Issue]) -> Mode {
        let top = issues
            .first()
            .map_or((5, Area::Growth), |q| (q.level, q.area));
        let vital = matches!(
            top.1,
            Area::Finance | Area::Infrastructure | Area::Emergency
        );
        if top.0 <= 1 && vital || self.money < 80. {
            Mode::Crisis
        } else if top.0 <= 2 || self.happy < 0.65 {
            Mode::Stabilize
        } else if self.money > 18000. && self.net > 15. && self.pop > 2500. && self.happy >= FLOOR {
            Mode::Prosperity
        } else {
            Mode::Growth
        }
    }
    /// The day's envelope and the cash that it must leave alone.
    pub fn budget(&self, mode: Mode, profile: Profile) -> Budget {
        let days = (-self.net).max(0.) + (self.tax * 0.08).max(4.);
        let base = round(days * 12.).max(350.);
        let reserve = round(
            base * match profile {
                Profile::Fiscal => 1.75,
                Profile::Growth => 0.82,
                Profile::Livability => 1.05,
                Profile::Balanced => 1.,
            },
        );
        let aid = if mode == Mode::Crisis { 350. } else { 0. };
        let daily = (self.money - reserve)
            .max(0.)
            .min((self.tax * 3. + self.net.max(0.) * 5. + aid).max(120.));
        let mut share: [f64; 6] = match mode {
            Mode::Crisis => [0.28, 0.45, 0.04, 0.13, 0.10, 0.],
            Mode::Stabilize => [0.15, 0.34, 0.16, 0.12, 0.20, 0.03],
            Mode::Growth => [0.08, 0.25, 0.18, 0.30, 0.14, 0.05],
            Mode::Prosperity => [0.05, 0.18, 0.18, 0.22, 0.17, 0.20],
        };
        let favour: &[(Fund, f64)] = match profile {
            Profile::Balanced => &[],
            Profile::Growth => &[(Fund::Growth, 1.25)],
            Profile::Livability => &[
                (Fund::Services, 1.18),
                (Fund::Transit, 1.18),
                (Fund::Culture, 1.18),
            ],
            Profile::Fiscal => &[(Fund::Culture, 0.55), (Fund::Growth, 0.55)],
        };
        for &(f, v) in favour {
            share[f as usize] *= v;
        }
        let sum: f64 = share.iter().sum();
        Budget {
            total: round(daily) as i32,
            reserve: reserve as i32,
            caps: share.map(|v| round(daily * v / sum) as i32),
        }
    }
}

/// The citizens' satisfaction that the mayor works towards.
pub(super) const FLOOR: f64 = 0.80;

struct Agenda {
    profile: Profile,
    issues: Vec<Issue>,
}
impl Agenda {
    /// Severity, impact, urgency and efficiency, each between 0 and 1.
    fn add(
        &mut self,
        code: &'static str,
        area: Area,
        marks: [f64; 4],
        reason: impl FnOnce() -> String,
    ) {
        let [severity, impact, urgency, efficiency] = marks.map(clamp);
        let sum = severity * 0.45 + impact * 0.25 + urgency * 0.20 + efficiency * 0.10;
        let score = round((sum * 100. * self.profile.weight(area)).clamp(0., 100.)) as i32;
        self.issues.push(Issue {
            code,
            area,
            severity,
            score,
            level: match score {
                85.. => 0,
                70.. => 1,
                55.. => 2,
                40.. => 3,
                25.. => 4,
                _ => 5,
            },
            reason: reason(),
        });
    }
}

impl Economy {
    fn new(t: &Town, s: &ClosingSurvey) -> Self {
        let m = &s.census.market;
        let d = &m.desk;
        let [demand, production, supply_stress, capacity_stress] = m.indicators.unwrap_or_default();
        let mut wares = [Ware::default(); 6];
        for (k, w) in wares.iter_mut().enumerate() {
            *w = Ware {
                demand: d.wanted[k],
                offered: d.made[k] + f64::from(m.imports[k]),
                shortage: 1. - m.supply[k],
            };
        }
        Self {
            unemployment: 1. - m.employment,
            wares,
            shelves: f64::from(m.goods_cap),
            stock: m.goods_stock,
            logistics: m.logistics,
            trade: f64::from(m.imports[market::GOODS] + m.exports[market::GOODS]),
            housing: t.market.housing_demands,
            housing_stress: m.pressure,
            social_need: d.social_need,
            firms: d.firms as f64,
            posts: f64::from(d.posts),
            staff: d.staff,
            use_rate: d.use_rate,
            works_first: d.works_first,
            cycle: m.cycle,
            pulse: d.pulse,
            demand,
            production,
            supply_stress,
            capacity_stress,
            strain: d.strain,
            staffing: m.public_staff_fill.unwrap_or(1.),
            tourists: f64::from(s.census.tourists),
            gas: m.supply[market::GAS],
        }
    }
}

/// One of nine quarters of the town, the one that its homes lack most.
pub(super) struct Quarter {
    pub name: &'static str,
    pub homes: f64,
    pub people: f64,
    pub score: f64,
}
impl Quarter {
    pub fn worst(t: &Town, s: &ClosingSurvey, view: &View) -> Option<Self> {
        const NAMES: [&str; 9] = [
            "東區",
            "東南區",
            "南區",
            "西南區",
            "西區",
            "西北區",
            "北區",
            "東北區",
            "市中心",
        ];
        let n = t.n;
        let (cx, cy) = view.now.center;
        let core = (t.mayor.radius as f64 * 0.22).max(5.);
        // Homes, missing services and people of each quarter.
        let mut sums = [[0.; 3]; 9];
        for i in t.occupied() {
            if !dwelling(t, i) {
                continue;
            }
            let (dx, dy) = ((i % n) as f64 - cx as f64, (i / n) as f64 - cy as f64);
            let q = if dx.hypot(dy) < core {
                8
            } else {
                let turn = dy.atan2(dx);
                let turn = if turn < 0. {
                    turn + std::f64::consts::TAU
                } else {
                    turn
                };
                round(turn / std::f64::consts::FRAC_PI_4) as usize % 8
            };
            sums[q][0] += 1.;
            sums[q][1] += Cover::DESK
                .iter()
                .filter(|&&bits| !view.cover.has(i, bits))
                .count() as f64;
            sums[q][2] += f64::from(s.census.market.residents.get(&i).copied().unwrap_or(0));
        }
        (0..9)
            .filter(|&q| sums[q][0] > 0.)
            .map(|q| {
                let [homes, missing, people] = sums[q];
                let service = round(100. * (1. - missing / (homes * 5.)));
                Self {
                    name: NAMES[q],
                    homes,
                    people,
                    score: round(service * 0.62),
                }
            })
            .min_by(|a, b| {
                a.score
                    .total_cmp(&b.score)
                    .then(b.people.total_cmp(&a.people))
            })
    }
}

/// T470B. The works that answer the first issue: cost, benefit and risk.
/// A dash marks a choice without a tool of its own.
#[rustfmt::skip]
pub(super) fn options(v: &Reading, top: &str, profile: Profile) -> Vec<(&'static str, i32)> {
    let price = |id: &str| f64::from(kind_of(id).cost());
    let mut out: Vec<(&'static str, f64, f64, f64, bool)> = Vec::new();
    let mut add = |id: &'static str, gain: f64, risk: f64, back: bool| {
        out.push((id, price(id), gain, risk, back));
    };
    let p = &v.power;
    match top {
        "power" => {
            if p.offline > 0. && (v.roots.of("hvSubstation") == 0. || p.no_grid > p.no_capacity) {
                add("hvSubstation", 0.94, 0.12, true);
            } else {
                add("distSubstation", 0.62, 0.12, true);
            }
            if p.curtailed > (p.demand * 0.06).max(8.) {
                add("bess", 0.91, 0.10, true);
            } else {
                add("peaker", if p.evening_gap() { 0.86 } else { 0.62 }, 0.28, true);
            }
            add("ccgt", 0.84, 0.26, false);
            if profile == Profile::Livability {
                add("solarFarm", 0.88, 0.16, false);
            } else {
                add("smr", 0.88, 0.24, false);
            }
            if p.renewable > 0.30 {
                add("pumpedStorage", 0.9, 0.22, false);
            }
        }
        "water" | "forecast.water" => {
            add("riverIntake", 0.74, 0.16, false);
            add("waterTreatment", 0.82, 0.12, false);
            add("serviceReservoir", 0.77, 0.08, false);
            add("boosterStation", 0.72, 0.06, true);
            add("reclaimedWater", 0.70, 0.10, false);
        }
        "sewer" => {
            add("sewerLift", 0.74, 0.07, true);
            add("sewage", 0.88, 0.18, false);
            add("reclaimedWater", 0.64, 0.11, false);
        }
        "sanitation" => {
            add("recycling", 0.55, 0.08, false);
            add("compost", 0.52, 0.09, false);
            add("wasteIncinerator", 0.9, 0.42, false);
            add("dump", 0.62, 0.26, false);
        }
        "drainage" => {
            add("detentionBasin", 0.84, 0.10, false);
            add("constructedWetland", 0.72, 0.07, false);
            add("pumpStation", if v.storm.dead > 0.1 { 0.86 } else { 0.65 }, 0.16, false);
        }
        "transit" => {
            add("bus", 0.58, 0.12, true);
            add("metrort", 0.88, 0.38, false);
        }
        "services" => {
            let mut rows: Vec<_> = ["fire", "policeBox", "clinic", "school", "park"]
                .into_iter()
                .zip(v.roots.gaps)
                .collect();
            rows.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (id, gap) in rows.into_iter().take(3) {
                add(id, 0.62 + 0.03 * gap.min(5.), 0.12, false);
            }
        }
        "happiness" => add("park", 0.48, 0.04, true),
        "economy.food" => {
            add("farm", 0.72, 0.10, false);
            add("greenhouse", 0.68, 0.08, false);
            add("tradepost", 0.58, 0.12, false);
        }
        "economy.gas" => {
            add("gaswell", 0.78, 0.18, false);
            add("freight", 0.60, 0.10, false);
            add("bess", 0.62, 0.08, false);
        }
        "economy.fuel" => {
            add("refinery", 0.80, 0.22, false);
            add("oilwell", 0.66, 0.20, false);
            add("freight", 0.55, 0.10, false);
        }
        "economy.steel" => {
            add("steelMill", 0.82, 0.22, false);
            add("mine", 0.64, 0.20, false);
            add("warehouse", 0.48, 0.08, false);
        }
        "economy.supplies" => {
            add("freight", 0.68, 0.10, false);
            add("mine", 0.62, 0.18, false);
            add("oilwell", 0.58, 0.18, false);
        }
        "economy.goods" => {
            add("warehouse", 0.68, 0.08, false);
            add("freight", 0.78, 0.14, false);
            add("tradepost", 0.62, 0.16, false);
        }
        "economy.logistics" => {
            add("freight", 0.84, 0.14, false);
            add("warehouse", 0.68, 0.08, false);
        }
        "enterprise.operations" if v.economy.works_first => {
            add("substation", 0.82, 0.08, false);
            add("freight", 0.84, 0.12, false);
        }
        "enterprise.operations" => {
            add("freight", 0.82, 0.12, false);
            add("warehouse", 0.66, 0.08, false);
            add("tradepost", 0.62, 0.12, false);
        }
        "housing.social" => add("socialHousing", 0.88, 0.15, false),
        _ => {}
    }
    let purse = (v.money * 0.65).max(800.);
    let mut rows: Vec<_> = out
        .into_iter()
        .map(|(id, cost, gain, risk, back)| {
            let ease = 1. - clamp(cost / purse);
            let green = profile == Profile::Livability && id == "park";
            let score = gain * 58. + ease * 18. - risk * 14.
                + if back { 6. } else { 0. }
                + if green { 8. } else { 0. };
            (id, round(score.clamp(0., 100.)) as i32)
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.1));
    rows
}

impl Mayor {
    /// Daily change of people, net income and satisfaction over thirty days.
    fn slopes(&self) -> [f64; 3] {
        let (Some(a), Some(b)) = (self.trend.first(), self.trend.last()) else {
            return [0.; 3];
        };
        let days = f64::from(b.0.saturating_sub(a.0).max(1));
        std::array::from_fn(|k| (b.1[k] - a.1[k]) / days)
    }
    pub(super) fn remember(&mut self, v: &Reading) {
        self.trend.retain(|q| q.0 != v.day);
        self.trend.push((
            v.day,
            [
                v.pop,
                round(v.net * 10.) / 10.,
                round(v.happy * 100.) / 100.,
            ],
        ));
        let extra = self.trend.len().saturating_sub(30);
        self.trend.drain(..extra);
    }
    /// T470. An issue of the first four levels becomes a project until the
    /// figures clear it.
    pub(super) fn follow(&mut self, day: u32) {
        let mut done = Vec::new();
        for p in self.projects.iter_mut().filter(|p| !p.done) {
            if let Some(q) = self.issues.iter().find(|q| q.code == p.code) {
                p.seen = day;
                p.progress = clamp(1. - q.severity / p.start.max(0.05));
            } else if day.saturating_sub(p.since) >= 2 {
                p.done = true;
                p.seen = day;
                p.progress = 1.;
                done.push(format!("完成：{}", title(&p.code)));
            }
        }
        for q in self.issues.iter().filter(|q| q.level <= 3).take(6) {
            if !self.projects.iter().any(|p| !p.done && p.code == q.code) {
                self.projects.push(Task {
                    code: q.code.into(),
                    since: day,
                    seen: day,
                    start: q.severity.max(0.05),
                    progress: 0.,
                    done: false,
                });
            }
        }
        self.projects
            .retain(|p| !p.done || day.saturating_sub(p.seen) <= 120);
        let extra = self.projects.len().saturating_sub(14);
        self.projects.drain(..extra);
        for text in done {
            self.log(day, text);
        }
    }
    /// Cash that a work may use without waiting for tomorrow's budget.
    pub(super) fn may_spend(&self, fund: Fund, cost: f64, urgent: bool, purse: f64) -> bool {
        if self.autonomy == Autonomy::Advisor || purse - cost < self.floor {
            return false;
        }
        if urgent {
            return true;
        }
        purse - cost >= f64::from(self.budget.reserve)
            && self.total() + cost <= f64::from(self.budget.total).max(120.)
            && self.spent[fund as usize] + cost
                <= f64::from(self.budget.caps[fund as usize]).max(100.)
    }
    pub(super) fn total(&self) -> f64 {
        self.spent.iter().sum()
    }
}

impl Town {
    /// T470. Whether the mayor may build this tool here today.
    pub(super) fn mayor_allows(
        &mut self,
        s: &ClosingSurvey,
        i: usize,
        k: Kind,
        cost: f64,
        urgent: bool,
    ) -> bool {
        let id = tool(k);
        let purse = self.purse();
        let m = &self.mayor;
        let day = self.day;
        if m.autonomy == Autonomy::Advisor || purse - cost < m.floor && cost > 0. {
            return false;
        }
        let fund = fund(id);
        let vital = urgent || essential(id);
        if s.census.pop == 0
            && matches!(
                id,
                "road" | "coll" | "geo" | "plant" | "zr" | "zc" | "zi" | "wpipe" | "doze"
            )
        {
            return true;
        }
        if !vital {
            if m.locks.get(id).is_some_and(|&d| d > day) {
                return false;
            }
            // Broken networks come before growth and monuments.
            if matches!(fund, Fund::Growth | Fund::Culture)
                && m.issues
                    .first()
                    .is_some_and(|q| q.area == Area::Infrastructure && q.level <= 1)
            {
                return false;
            }
        }
        if m.denials.get(id).is_some_and(|&d| d > day) {
            return false;
        }
        let approved = m.approved(id, day);
        let major = major(id, cost);
        let permit = m.permit.is_some_and(|q| q.0 == id && cost <= q.1);
        let reserve = f64::from(m.budget.reserve);
        if major && !approved {
            if !vital
                && let Some(best) = m.options.first()
                && let Some(own) = m.options.iter().find(|q| q.0 == id)
                && own.1 + 24 < best.1
            {
                return false;
            }
            if matches!(m.mode, Mode::Crisis | Mode::Stabilize) && !permit {
                return false;
            }
            let score = self.mayor_prospect(id, i, k.size());
            if score < 32. {
                return false;
            }
            if self.mayor.autonomy == Autonomy::Shared {
                self.propose(id, i, cost, score);
                return false;
            }
        }
        let m = &self.mayor;
        if m.mode == Mode::Crisis && !vital && fund != Fund::Infrastructure {
            return false;
        }
        if m.mode == Mode::Stabilize && fund == Fund::Culture && !approved {
            return false;
        }
        if m.profile == Profile::Fiscal
            && (fund == Fund::Culture || major)
            && purse < reserve * 2.4
            && !approved
        {
            return false;
        }
        if m.profile == Profile::Livability && industry(id) && s.brief.happy < 0.58 && !vital {
            return false;
        }
        if m.mode == Mode::Growth
            && expansion(id)
            && s.census.pop > 500
            && m.lane_fit(i, self.n) < 0.28
            && chance(i % self.n, i / self.n) < 0.74
        {
            return false;
        }
        if vital {
            return true;
        }
        if purse - cost < reserve {
            return false;
        }
        let pass = major
            && (approved || permit || m.autonomy == Autonomy::Full && m.mode == Mode::Prosperity);
        pass || cost <= 0.
            || m.spent[fund as usize] + cost <= f64::from(m.budget.caps[fund as usize]).max(60.)
                && m.total() + cost <= f64::from(m.budget.total).max(120.)
    }
    /// A city-scale work that the player decides on.
    pub(super) fn propose(&mut self, id: &'static str, site: usize, cost: f64, score: f64) {
        let day = self.day;
        let m = &mut self.mayor;
        if m.proposal.as_ref().is_some_and(|p| p.expires >= day)
            || m.denials.get(id).is_some_and(|&d| d > day)
        {
            return;
        }
        let p = Proposal {
            tool: id.into(),
            site,
            cost: cost.round() as i32,
            score: round(score) as i32,
            expires: day + 60,
        };
        m.log(day, format!("提案：{}", p.title()));
        m.proposal = Some(p);
    }
}

impl Mayor {
    /// How far a site lies along the best direction for growth, 0..1.
    fn lane_fit(&self, i: usize, n: usize) -> f64 {
        let Some((dx, dy)) = self.lane else { return 1. };
        let x = (i % n) as f64 - self.center.0 as f64;
        let y = (i / n) as f64 - self.center.1 as f64;
        let d = x.hypot(y);
        if d < 7. {
            return 1.;
        }
        clamp(((x * dx + y * dy) / d + 0.2) / 1.2)
    }
}
/// T470. The side of the town with the most free land and streets.
pub(super) fn best_lane(t: &Town, (cx, cy): (usize, usize)) -> Option<(f64, f64)> {
    const WAYS: [(f64, f64); 8] = [
        (0., -1.),
        (1., -1.),
        (1., 0.),
        (1., 1.),
        (0., 1.),
        (-1., 1.),
        (-1., 0.),
        (-1., -1.),
    ];
    let n = t.n;
    let r = (t.mayor.radius + 10).clamp(14, 42);
    // Cells, free land and streets on each side.
    let mut sums = [[0.; 3]; 8];
    for y in (cy.saturating_sub(r)..=(cy + r).min(n - 1)).step_by(2) {
        for x in (cx.saturating_sub(r)..=(cx + r).min(n - 1)).step_by(2) {
            let (dx, dy) = (x as f64 - cx as f64, y as f64 - cy as f64);
            let d = dx.hypot(dy);
            if d < 5. || d > r as f64 {
                continue;
            }
            let mut best = (0, f64::MIN);
            for (k, w) in WAYS.iter().enumerate() {
                let dot = (dx * w.0 + dy * w.1) / (d * w.0.hypot(w.1));
                if dot > best.1 {
                    best = (k, dot);
                }
            }
            let i = y * n + x;
            let k = t.cells[i].kind;
            let sum = &mut sums[best.0];
            sum[0] += 1.;
            sum[1] += f64::from(u8::from(t.under(i).kind != Water && !built(t, i)));
            sum[2] += f64::from(u8::from(k.is_road()));
        }
    }
    let score = |q: &[f64; 3]| {
        let cells = q[0].max(1.);
        thousandths(q[1] / cells * 0.55 + q[2] / cells * 0.25)
    };
    // Equal sides rank by name in the Web version.
    let best = [0, 4, 2, 1, 3, 6, 7, 5].into_iter().reduce(|a, b| {
        if score(&sums[b]) > score(&sums[a]) {
            b
        } else {
            a
        }
    })?;
    let (x, y) = WAYS[best];
    let d = x.hypot(y);
    Some((x / d, y / d))
}
/// The same number for the same cell, so a refused site stays refused.
fn chance(x: usize, y: usize) -> f64 {
    let seed = x as i64 * 374_761_393 + y as i64 * 668_265_263 + 47_001 * 2_246_822_519;
    let mut h = seed as u32;
    h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(3_266_489_917);
    f64::from(h ^ (h >> 16)) / 4_294_967_296.
}
