//! Buildings chosen by stable catalogue IDs. Families share materials and
//! details. Plans respond to footprint, rather than stretching a small sprite.
use super::*;

impl Plot<'_> {
    pub(super) fn project(&mut self, i: u16, n: i32) {
        let e = catalog::get(i);
        let id = e.id;
        let hash = id.bytes().fold(0x811c9dc5u32, |v, b| {
            (v ^ b as u32).wrapping_mul(0x01000193)
        });
        self.seed ^= hash;
        let r = 16 * n - 3;
        if e.cat == "road" {
            if matches!(e.class, Class::Decor) {
                self.walk(id);
            } else if id.starts_with("stationEntrance") || id.starts_with("bikeHub") {
                self.house(9, 6, 10, Steel, Flat);
                self.at(0, 0, 10).sign(3);
            } else if matches!(
                id,
                "stationCycleParking008"
                    | "bikeRack502"
                    | "stationBus008"
                    | "stationTaxi008"
                    | "parkRide502"
            ) {
                for d in [-1, 1] {
                    self.p.rect(self.x + d * 9, self.y - 10, 2, 11, INK);
                }
                self.p.rect(self.x - 10, self.y - 11, 22, 3, 0x45839a);
                self.p.rect(self.x - 10, self.y - 11, 22, 1, IVORY);
            } else if e.size > 1 {
                match id {
                    "britishStationEW008" => self.turn = (self.turn + 1) % 4,
                    "britishStationNS008" => {}
                    _ => {}
                }
                self.station(n, "stPancras");
            }
            return;
        }
        match id {
            "georgianRow"
            | "georgianEnd"
            | "georgianArea"
            | "georgianCorner"
            | "victorianGabledSemi"
            | "victorianBayVilla"
            | "victorianGardenVilla"
            | "victorianGothicVilla"
            | "stoneCottagePair"
            | "brickCatslideCottage"
            | "courtyardCottages"
            | "thatchedLongCottage"
            | "workersNarrowRow"
            | "workersYardTerrace"
            | "workersCourt"
            | "workersCornerShop"
            | "britishTerrace" => self.english_home(id),
            "university"
            | "unicampus"
            | "collegiateQuad014"
            | "collegeResidentialCourt014"
            | "heritageCountryManor014"
            | "manorStableCourt014"
            | "firefightersResidentialCourt014"
            | "collegeLibrary014"
            | "grandlib"
            | "library"
            | "edwardianLibrary"
            | "technicalInstitute"
            | "boardSchool"
            | "grammarSchool" => self.campus(n, id),
            "cultureComplex" if n >= 4 => self.culture_court(n),
            "seasideConcertHall"
            | "edwardianTheatre013"
            | "theater"
            | "cinema"
            | "convention"
            | "cultureComplex"
            | "coveredMarket"
            | "victorianBathsComplex014"
            | "municipalBaths"
            | "publicWashhouse014"
            | "bathsSwimmingHall014"
            | "romanBaths" => self.stage(n, id),
            "fireApplianceGarage014" | "centralBrigadeHQ014" | "edwardianFireStation" => {
                self.service(n, "fire")
            }
            "boroughPolice" | "disasterCenter" => self.service(n, "police"),
            "cottageSurgery" | "seniorCenter" => self.service(n, "clinic"),
            "shelterPark" | "centralpark" | "grandPark" => self.garden(n, id),
            "cricketPavilion" | "bowlsClub" => self.arena(n, id),
            "manorConservatory014" => self.garden(n, "greenhouse"),
            "historicTownHall"
            | "magistratesCourt"
            | "regionalNaturalHistory010"
            | "highStreetPost"
            | "ironBandstand"
            | "villageHall" => self.colonnade(n, id),
            "flintParishChurch" | "nonconformistChapel" => self.colonnade(n, "chapel"),
            "flowerStall012"
            | "produceStall012"
            | "stationNewsstand009"
            | "bookshop"
            | "chippy"
            | "coOpStores"
            | "stoneBakehouse"
            | "riversideArcade012"
            | "refreshmentCafe009"
            | "tearoom"
            | "cornerPub"
            | "foxFinchPub"
            | "tradepost" => self.terrace(n, hash, true),
            "stationHotel009"
            | "georgeInn"
            | "guesthouse"
            | "hostel"
            | "royalCrescent"
            | "lifeboatHeritageHall018"
            | "canalTollhouseExhibit018" => self.terrace(n, hash, false),
            "busDepot" | "tramDepot" | "railYard" | "metroDepot" => self.station(n, id),
            "dump" | "compost" | "crematorium" | "upcycle" | "recycling" | "fertplant"
            | "steelMill" | "foodPlant" => self.industrial(n, id),
            "institute" => self.house(r, r - 2, 24 + 8 * n, Blue, Flat),

            "port" | "dock" | "containerPort" | "bulkTerminal" | "shipyard"
            | "containerLogistics" | "freight" | "intermodalHub" | "steelYard" => {
                self.freight(n, id)
            }
            "station" | "grandStation" | "stPancras" | "hsrStation" | "airport" | "megaport"
            | "tramStation" | "parking" => self.station(n, id),
            "stad" | "sportsComplex" | "basketballCourt" | "tennisCourt" | "pool" | "waterpark"
            | "icerink" | "aquarium" | "dolphinarium" => self.arena(n, id),
            "ferriswheel" | "londonEye" | "amuse" | "carousel" => self.wheel(n),
            "cemetery" | "bigCemetery" | "zoo" | "botanical" | "market" | "festivalMarket"
            | "glampsite" | "balloonBase" | "skyLantern" | "ancienttree" | "glowGarden"
            | "fishfarm" | "aquaShow" | "fountain" | "constructedWetland" | "detentionBasin"
            | "greenhouse" | "dogpark" | "skatepark" | "playground" => self.garden(n, id),
            "fire" | "fireStation2" | "fireHQ" | "police" | "policeBox" | "ambulance"
            | "hospital" | "clinic" | "grandMedical" | "megahosp" | "vetclinic" | "school"
            | "highschool" | "kindergarten" | "post" => self.service(n, id),
            "lighthouse" | "clockTower" | "bigBen" | "firewatch" | "skytower" | "skyrest"
            | "tvtower" | "landmark" | "disasterRadar" | "wstation" | "observatory"
            | "megaproject" | "monument" | "trafalgar" => self.landmark(n, id),
            "watertowerlm" => self.water_tower(),
            "keep" | "windsor" | "edinburgh" | "prison" | "westminster" | "buckingham" => {
                self.castle(n, id)
            }
            "bank" | "civichall" | "museum" | "britishMuseum" | "nhm" | "adminCampus"
            | "civiccenter" | "court" | "cathedral" | "chapel" | "kingsChapel"
            | "westminsterAbbey" | "faithCenter" | "albertHall" | "radcliffe" | "greenwich"
            | "royalPavilion" => self.colonnade(n, id),
            "shard" | "gherkin" | "hotel" | "grandMall" | "resort" | "datacenter" | "techpark"
            | "researchCampus" | "socialHousing" => {
                self.diamond(r + 1, 0xa3a69e);
                let height = if matches!(id, "shard" | "gherkin") {
                    94
                } else {
                    n * 8 + 20
                };
                let mat = if id == "socialHousing" { White } else { Glass };
                let w = r.min(24);
                if n > 1 {
                    self.house(r, r - 3, 12, Steel, Flat);
                }
                self.at(0, 0, if n > 1 { 12 } else { 0 })
                    .house(w - 2, w - 4, height, mat, Flat);
                if id == "shard" {
                    self.at(0, 0, height + 12).house(6, 6, 13, Blue, Spire);
                } else if id == "gherkin" {
                    self.at(0, 0, height + 12).house(12, 12, 7, Glass, Hip);
                } else {
                    self.at(0, 0, height + if n > 1 { 12 } else { 0 }).mast(10);
                }
            }
            "marina" | "harborlm" | "fishpier" | "whaleWatch" | "pavilion" => {
                self.diamond(r, 0xaf845a);
                for i in [-1, 1] {
                    let (x, y) = self.point(i * r, 0, 0);
                    self.p.rect(x - 1, y - 11, 3, 12, 0x70523e);
                    self.p.rect(x - 1, y - 12, 3, 2, IVORY);
                }
                self.house(8, 8, 10, Timber, Hip);
                if id == "marina" {
                    let (x, y) = self.point(8, 5, 0);
                    self.p
                        .poly(&[(x, y - 32), (x, y - 4), (x + 15, y - 4)], IVORY);
                    self.p.line(x, y, x, y - 34, INK);
                }
            }
            "archway" | "stonehenge" => {
                for sign in [-1, 1] {
                    self.at(9 * sign, 0, 0).house(4, 4, 21, Stone, Flat);
                }
                self.at(0, 0, 21).house(14, 5, 5, Stone, Flat);
            }
            "windmill" | "battersea" | "farm" | "bigFarm" | "cgarden" | "ranch" | "nuclear"
            | "smr" | "warehouse" | "brewery" | "kitchen" | "coldStorage"
            | "distributionCenter" | "utilityPortal" | "gridControl" | "levee" | "mine"
            | "oilwell" | "gaswell" => self.industrial(n, id),
            _ => match e.class {
                Class::Power
                | Class::Water
                | Class::Waste
                | Class::Utility
                | Class::Industry
                | Class::Food => self.industrial(n, id),
                Class::Park => self.garden(n, id),
                Class::Safety | Class::Health | Class::Education => self.service(n, id),
                Class::Transit => self.station(n, id),
                Class::Road => {}
                Class::Office => self.house(r, r - 2, 24 + 8 * n, Blue, Flat),
                Class::Housing
                | Class::Commerce
                | Class::Tourism
                | Class::Culture
                | Class::Decor => {
                    self.terrace(n, hash, matches!(e.class, Class::Commerce | Class::Tourism))
                }
            },
        }
    }

    fn walk(&mut self, id: &str) {
        let (x, y) = (self.x, self.y);
        if id.contains("Bench") || id.contains("Court") {
            self.p.rect(x - 6, y - 5, 13, 4, 0x8e5635);
            self.p.rect(x - 6, y - 5, 13, 1, 0xcc965a);
            for d in [-1, 1] {
                self.p.rect(x + d * 5, y - 1, 2, 3, INK);
            }
        } else if id.contains("Lamp") || id.contains("Lantern") {
            self.p.rect(x - 1, y - 17, 3, 17, INK);
            self.p.rect(x - 3, y - 19, 7, 6, INK);
            self.p.rect(x - 2, y - 18, 5, 4, self.light());
            self.p.rect(x - 1, y - 21, 3, 2, INK);
        } else if id.contains("Sign") || id.contains("Display") || id.contains("Finger") {
            self.sign(self.seed % 5);
        } else if id.contains("Gate")
            || id.contains("Rail")
            || id.contains("Rack")
            || id.contains("Edge")
        {
            for i in -3..=3 {
                self.p.rect(x + i * 4, y + i * 2 - 8, 1, 8, INK);
            }
            self.p.line(x - 12, y - 14, x + 12, y - 2, INK);
        } else {
            self.p.rect(x - 5, y - 4, 10, 5, 0x95624b);
            self.at(0, 0, 3).shrub(4);
            self.p.rect(x - 2, y - 7, 2, 2, 0xe5907b);
        }
    }

    fn terrace(&mut self, n: i32, hash: u32, shop: bool) {
        let facade = match hash % 5 {
            0 => Cream,
            1 => Stone,
            2 => Timber,
            3 => Ochre,
            _ => Brick,
        };
        let roof = match hash / 11 % 5 {
            0 => Tile,
            1 => Hip,
            2 => Flat,
            _ => Slate,
        };
        let r = n * 16 - 2;
        self.diamond(r, if self.snow { SNOW } else { 0x9f9f8e });
        // Repeated narrow bays along the street, or a courtyard with end wings.
        let depth = 8 + (hash % 5) as i32;
        let height = 17 + 8 * ((hash >> 4) % 3) as i32;
        let count = if n == 1 && hash & 1 == 1 { 2 } else { n };
        let width = r / count;
        for k in 0..count {
            let j = if self.turn == 0 || self.turn == 1 {
                k
            } else {
                count - 1 - k
            };
            let a = (2 * j + 1 - count) * width;
            let mut home = self.at(a, 0, 0);
            home.seed = home.seed.wrapping_add(j as u32);
            home.house(width, depth, height, facade, roof);
            if shop {
                home.awning(width, depth);
            }
            if width > 9 {
                let mut gate = home.at(-6, depth + 1, 0);
                gate.shrub(3);
            }
        }
        if n > 1 {
            for s in [-1, 1] {
                self.at(s * (r - 7), r / 2 + 5, 0).house(
                    7,
                    (r / 2 - 6).max(4),
                    height - 7,
                    facade,
                    roof,
                );
            }
        }
    }

    fn service(&mut self, n: i32, id: &str) {
        let r = n * 16 - 3;
        let red = id.starts_with("fire");
        let police = id.starts_with("police");
        let health = matches!(
            id,
            "clinic" | "hospital" | "ambulance" | "vetclinic" | "megahosp" | "grandMedical"
        );
        let accent = if red || health {
            0xc23e37
        } else if police {
            0x2e5788
        } else {
            0xa05b3d
        };
        let mat = if red {
            Brick
        } else if health || police {
            White
        } else {
            Cream
        };
        self.diamond(r + 1, 0x9e9e90);
        let h = if health { 16 + n * 6 } else { 16 + 3 * n };
        let radius = (r - 1).min(24);
        if n > 1 {
            for side in [-1, 1] {
                self.at(side * (r - 6), 0, 0)
                    .house(6, r - 4, h - 5, mat, Flat);
            }
        }
        self.house(
            radius,
            radius - 2,
            h,
            mat,
            if !red && !health && !police {
                Tile
            } else {
                Flat
            },
        );
        let (x, y) = (self.x, self.y - h - 3);
        if health {
            self.p.rect(x - 7, y - 12, 15, 15, 0xebede4);
            self.p.rect(x - 2, y - 11, 5, 13, accent);
            self.p.rect(x - 6, y - 7, 13, 5, accent);
        } else if red || police {
            self.at(-6, 0, h).mast(18);
            self.p.rect(x - 2, y - 6, 12, 6, accent);
            self.p.rect(x, y - 4, 8, 2, self.light());
            let width = radius - 2;
            for k in 1..width {
                let a = x - k;
                let b = self.y + radius - 2 - k / 2;
                self.p
                    .line(a, b - 9, a, b - 1, if k % 8 == 0 { INK } else { accent });
                self.p.pixel(a, b - 7, IVORY);
            }
            self.p.rect(
                x + 5,
                y - 8,
                3,
                2,
                if self.t % 12 > 6 { LIGHT } else { accent },
            );
        } else {
            self.p.rect(x - 1, y - 23, 2, 13, INK);
            self.p.rect(x + 1, y - 23, 8, 5, accent);
            self.p.rect(x + 1, y - 21, 8, 1, IVORY);
        }
    }

    fn landmark(&mut self, n: i32, id: &str) {
        let r = (16 * n - 4).min(26);
        let (x, y) = (self.x, self.y);
        match id {
            "clockTower" | "bigBen" => {
                let h = 39 + n * 10;
                self.house(8, 8, h, Stone, Flat);
                self.at(0, 0, h).house(9, 9, 12, Ochre, Spire);
                for d in [-1, 1] {
                    self.p.ellipse(x + 8 * d, y - h + 4, 6, 6, INK);
                    self.p.ellipse(x + 8 * d, y - h + 4, 5, 5, self.light());
                    self.p.line(x + 8 * d, y - h + 4, x + 8 * d, y - h, INK);
                    self.p
                        .line(x + 8 * d, y - h + 4, x + 8 * d + 3, y - h + 5, INK);
                }
            }
            "lighthouse" | "firewatch" => {
                self.house(7, 7, 36, White, Flat);
                for i in [11, 27] {
                    self.p.rect(x - 13, y - i, 27, 5, 0xbf4638);
                }
                self.at(0, 0, 36).house(8, 8, 10, Glass, Tile);
                self.p.rect(x - 4, y - 43, 8, 4, self.light());
            }
            "observatory" | "wstation" | "disasterRadar" => {
                self.house(r - 2, r - 3, 15, White, Flat);
                self.p.ellipse(x, y - 19, 12, 12, 0xc1ced4);
                self.p.ellipse(x - 3, y - 20, 9, 11, 0xe0e4df);
                self.p.line(x - 3, y - 31, x + 4, y - 13, INK);
                self.p.line(x + 4, y - 23, x + 14, y - 35, INK);
                self.p.line(x + 3, y - 23, x + 13, y - 35, 0xa3b1b7);
            }
            "megaproject" => {
                self.house(r, r, 10, White, Flat);
                self.p.rect(x - 5, y - 69, 11, 60, 0xe4e4e4);
                self.p
                    .poly(&[(x - 5, y - 69), (x, y - 82), (x + 5, y - 69)], 0xc74e44);
                self.p.rect(x - 5, y - 54, 11, 5, INK);
                self.at(-12, 0, 12).mast(65);
            }
            _ => {
                let h = 51 + 7 * n;
                self.house(9, 9, 10, Stone, Flat);
                self.at(0, 0, 10).house(4, 4, h, White, Flat);
                if !matches!(id, "monument" | "trafalgar") {
                    self.at(0, 0, h + 10).house(10, 10, 11, Glass, Hip);
                }
                self.at(0, 0, h + 15).mast(22);
            }
        }
    }

    fn castle(&mut self, n: i32, id: &str) {
        let r = 16 * n - 4;
        self.house(r, r, 17, Stone, Flat);
        let mut corners = [(-r, -r), (r, -r), (-r, r), (r, r)];
        corners.sort_by_key(|&(a, b)| self.point(a, b, 0).1);
        for (a, b) in corners {
            let mut turret = self.at(a - a.signum() * 2, b - b.signum() * 2, 0);
            turret.house(5, 5, 30, Stone, if id == "prison" { Flat } else { Spire });
        }
        self.at(0, 0, 17).house(r / 2, r / 2, 18, Stone, Slate);
        self.at(0, 0, 48).mast(15);
    }

    fn colonnade(&mut self, n: i32, id: &str) {
        let r = 16 * n - 3;
        self.diamond(r + 2, 0xbfb9a4);
        let church = matches!(
            id,
            "chapel" | "kingsChapel" | "westminsterAbbey" | "faithCenter"
        );
        let h = 13 + n * 4;
        self.house(r, r - 4, h, Cream, if church { Slate } else { Flat });
        if church {
            self.at(0, r - 5, 0).house(6, 6, h + 16, Stone, Spire);
        } else {
            let (x, y) = (self.x, self.y - h);
            let width = (r - 2).min(24);
            self.p.ellipse(x, y - 6, width, width, 0x4f8074);
            self.p.ellipse(x - 2, y - 8, width - 3, width - 3, 0x88aa9a);
            for i in (-width + 2..width).step_by(5) {
                self.p
                    .line(x + i, y - 5, x + i / 2, y - width - 3, 0x4e7d70);
            }
            self.p.ellipse(x, y - 5, width, width / 3, 0xcfc6af);
            self.p.rect(x - 2, y - width - 11, 5, 6, 0xc0ad74);
            for k in (2..2 * r - 2).step_by(5) {
                let a = x + 4 - k;
                let b = y + r - 2 - k / 2;
                self.p.rect(a, b + 1, 3, h - 2, IVORY);
                self.p.rect(a - 1, b, 5, 2, 0xb1a08a);
                self.p.rect(a - 1, b + h - 2, 5, 2, 0xb1a08a);
            }
        }
    }
}

type Wing = (i32, i32, i32, i32, i32, facades::Finish, facades::Roof);

impl Plot<'_> {
    fn wings(&mut self, wings: &mut [Wing]) {
        // Fixed parcel positions, back to front at each camera angle.
        wings.sort_unstable_by_key(|&(u, v, ..)| self.point(u, v, 0).1);
        for &(u, v, a, b, h, finish, roof) in wings.iter() {
            let mut part = self.at(u, v, 0);
            part.seed = part.seed.wrapping_add((u * 13 + v * 37) as u32);
            part.house(a, b, h, finish, roof);
        }
    }

    fn english_home(&mut self, id: &str) {
        let winter = self.snow;
        self.diamond(30, if winter { SNOW } else { 0x819858 });
        for k in -1..=1 {
            let (a, b) = self.point(k, -29, 0);
            let (c, d) = self.point(k, 29, 0);
            self.p.line(a, b, c, d, 0xd7c7a3);
        }
        match id {
            "georgianRow" | "georgianEnd" | "georgianArea" | "georgianCorner" => {
                let end = if id == "georgianEnd" { Cream } else { Brick };
                let h = if id == "georgianArea" { 35 } else { 28 };
                let wing = if id == "georgianCorner" {
                    (18, 15, 10, 12, h, Stone, Slate)
                } else {
                    (0, 12, 4, 3, 7, Stone, Hip)
                };
                self.wings(&mut [
                    (-18, -7, 9, 12, h, end, Slate),
                    (0, -7, 9, 12, h, Brick, Slate),
                    (18, -7, 9, 12, h, Brick, Slate),
                    wing,
                ]);
            }
            "victorianGabledSemi"
            | "victorianBayVilla"
            | "victorianGardenVilla"
            | "victorianGothicVilla" => {
                let gothic = id == "victorianGothicVilla";
                let side = if id == "victorianGabledSemi" {
                    Brick
                } else {
                    Cream
                };
                let bay = if id == "victorianBayVilla" { 6 } else { 4 };
                self.wings(&mut [
                    (-11, -6, 11, 13, 21, Brick, Slate),
                    (11, -6, 11, 13, 21, side, Tile),
                    (-12, 11, bay, bay, 19, Cream, Hip),
                    (
                        12,
                        11,
                        bay,
                        bay,
                        if gothic { 29 } else { 19 },
                        side,
                        if gothic { Spire } else { Hip },
                    ),
                    (0, 10, 4, 3, 9, Timber, Slate),
                ]);
                if id == "victorianGardenVilla" {
                    self.at(-21, -20, 0).tree(8);
                }
            }
            "workersCourt" | "courtyardCottages" => {
                self.wings(&mut [
                    (0, -18, 27, 8, 16, Stone, Slate),
                    (-18, 8, 9, 17, 15, Brick, Tile),
                    (18, 8, 9, 17, 15, Brick, Tile),
                ]);
            }
            "stoneCottagePair" | "brickCatslideCottage" | "thatchedLongCottage" => {
                if id == "stoneCottagePair" {
                    self.wings(&mut [
                        (-13, -2, 11, 12, 12, Stone, Slate),
                        (13, -2, 11, 12, 12, Stone, Slate),
                    ]);
                } else {
                    let wall = if id == "brickCatslideCottage" {
                        Brick
                    } else {
                        Timber
                    };
                    self.wings(&mut [
                        (0, -4, 24, 11, 12, wall, Tile),
                        (6, 11, 7, 5, 9, wall, Slate),
                    ]);
                }
                self.at(-21, 19, 0).tree(8);
            }
            _ => {
                let n = if id == "workersNarrowRow" { 5 } else { 4 };
                let width = 28 / n;
                let height = if id == "britishTerrace" { 26 } else { 18 };
                for i in 0..n {
                    let j = if self.turn < 2 { i } else { n - 1 - i };
                    let mut bay = self.at((2 * j + 1 - n) * width, -7, 0);
                    bay.seed = bay.seed.wrapping_add(j as u32);
                    bay.house(width, 12, height, Brick, Slate);
                    if id == "workersCornerShop" && j == n - 1 {
                        bay.awning(width, 12);
                    }
                }
                if id == "workersYardTerrace" {
                    self.at(12, 16, 0).house(8, 5, 7, Timber, Tile);
                }
            }
        }
        for j in [-26, -18, 18, 26] {
            if self.point(j, 25, 0).1 >= self.y {
                self.at(j, 25, 0).shrub(4);
            }
        }
    }

    fn campus(&mut self, n: i32, id: &str) {
        let r = 16 * n - 4;
        let college = matches!(
            id,
            "university" | "unicampus" | "collegiateQuad014" | "collegeResidentialCourt014"
        );
        let reading = matches!(
            id,
            "library" | "grandlib" | "edwardianLibrary" | "collegeLibrary014"
        );
        let mat = if college {
            Stone
        } else if reading {
            Cream
        } else {
            Brick
        };
        let h = 16 + 4 * n;
        self.diamond(r + 2, if self.snow { SNOW } else { 0x94a56f });
        self.diamond(r / 2, 0xcabe9e);
        let wing = (r / 4).clamp(5, 14);
        let edge = r - wing;
        let end = if college { h } else { 10 };
        self.wings(&mut [
            (0, -edge, r, wing, h + 5, mat, Slate),
            (-edge, 0, wing, r - 2 * wing, h, mat, Tile),
            (edge, 0, wing, r - 2 * wing, h, mat, Slate),
            (-r / 2, edge, r / 2 - 4, wing, end, mat, Slate),
            (r / 2, edge, r / 2 - 4, wing, end, mat, Slate),
            (
                0,
                edge,
                5,
                wing,
                h + 8,
                Stone,
                if college { Spire } else { Hip },
            ),
        ]);
        let mut garden = self.at(0, 0, 0);
        if college {
            garden.tree(8);
        } else {
            garden.shrub(5);
        }
    }

    fn culture_court(&mut self, n: i32) {
        let r = n * 16 - 3;
        self.diamond(r + 2, 0x879267);
        self.diamond(r - 2, if self.snow { SNOW } else { 0xc6bda1 });
        let offset = r - 18;
        let mut halls = [(-offset, -8), (0, 0), (offset, -8), (0, offset)];
        halls.sort_by_key(|&(a, b)| self.point(a, b, 0).1);
        for (a, b) in halls {
            let mut piece = self.at(a, b, 0);
            if a == 0 && b == 0 {
                piece.colonnade(2, "museum");
            } else if a == 0 {
                let (x, y) = (piece.x, piece.y);
                piece.p.ellipse(x, y, 17, 9, 0x807660);
                piece.p.ellipse(x, y - 2, 16, 8, 0xe3dcc6);
                piece.p.ellipse(x, y - 3, 11, 6, 0x759ca0);
                piece.p.rect(x - 5, y - 9, 11, 7, 0x978b72);
                for dx in [-1, 1] {
                    for i in -2..=2 {
                        piece
                            .p
                            .line(x + dx * 5 + i, y - 7, x + dx * 10 + i, y - 19, 0x67655b);
                        piece
                            .p
                            .line(x + dx * 10 + i, y - 19, x + i, y - 26, 0xaaa185);
                    }
                }
            } else {
                piece.house(14, r - 20, 18, Cream, Flat);
                piece.at(0, 0, 18).house(9, r - 23, 4, Stone, Flat);
                for j in (-r + 24..r - 20).step_by(8) {
                    let (x, y) = piece.point(14, j, 0);
                    if matches!(piece.turn, 0 | 1) {
                        piece.p.rect(x - 1, y - 16, 3, 16, IVORY);
                        piece.p.rect(x - 2, y - 17, 5, 2, 0xbca781);
                    }
                }
            }
        }
        for a in [-offset, offset] {
            for b in [-offset, offset] {
                self.at(a, b, 0).tree(6);
            }
        }
    }

    fn stage(&mut self, n: i32, id: &str) {
        let r = 16 * n - 4;
        let evening = matches!(
            id,
            "theater" | "cinema" | "edwardianTheatre013" | "seasideConcertHall"
        );
        let wall = if evening { Brick } else { Steel };
        self.house(r, r - 4, 19 + 3 * n, wall, Flat);
        if evening {
            self.awning(r, r - 4);
            self.at(0, 0, 19 + 3 * n).sign(2);
            let (x, y) = (self.x + 4, self.y + r - 2);
            for i in 0..2 * r {
                if i % 3 == 0 {
                    self.p.pixel(
                        x - i,
                        y - i / 2 - 11,
                        if self.night { LIGHT } else { IVORY },
                    );
                }
            }
        } else {
            self.at(0, 0, 19 + 3 * n)
                .house(r - 6, r / 3, 11, Glass, Hip);
        }
    }
}
