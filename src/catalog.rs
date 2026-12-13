//! Additional build tools for the T793 map. The fifteen basic tools live in the core.
//! IDs, menu categories, base prices, footprints and city levels follow the playable
//! catalog, including tools registered after startup. Keep indices stable for saves.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Road,
    Utility,
    Transit,
    Power,
    Water,
    Health,
    Safety,
    Education,
    Waste,
    Park,
    Tourism,
    Food,
    Industry,
    Commerce,
    Housing,
    Office,
    Culture,
    Decor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    /// Build menu tab. This can differ from the simulated service.
    pub cat: &'static str,
    pub cost: i32,
    /// Width of the square footprint in map tiles.
    pub size: usize,
    /// Minimum city level. Zero means no level gate.
    pub rank: i32,
    pub class: Class,
    /// Daily base cost rounded to whole units before budget adjustments.
    pub upkeep: i32,
    /// Primary effect at level one. Road capacity, production (power, water,
    /// waste, food), service radius (health, safety, parks), school seats,
    /// jobs (industry, commerce, offices), residents, or visitors. Lodging
    /// uses beds. For transit and utilities this is the relevant facility
    /// capacity, with one unit for simple network connections.
    ///
    /// Multi-effect buildings use one representative value. Some service
    /// ranges and transfer weights are estimates. Convention attendance
    /// averages its 500 visitors over 20 days. Leisure-only attractions use
    /// one visitor per ten leisure points, with a minimum of one.
    pub value: i32,
    /// Land that requires nearby water. All-water sites, resource deposits,
    /// rail adjacency and the amount of required shoreline are ID-specific.
    pub coast: bool,
}

macro_rules! entry {
    ($id:literal, $name:literal, $cat:literal, $cost:literal, $size:literal, $rank:literal,
     $kind:ident, $upkeep:literal, $value:literal, $coast:literal) => {
        Entry {
            id: $id,
            name: $name,
            cat: $cat,
            cost: $cost,
            size: $size,
            rank: $rank,
            class: Class::$kind,
            upkeep: $upkeep,
            value: $value,
            coast: $coast,
        }
    };
}

// Keep new entries at the end. The zero-based row number is stored on the map.
#[rustfmt::skip]
pub static ITEMS: &[Entry] = &[
    // Neighbourhoods and civic complexes
    // ID, name, tab, cost, size, level, class, upkeep, effect, near water
    entry!("collegiateQuad014", "英式大學學院四合院", "culture", 5800, 4, 8, Education, 16, 360, false),
    entry!("collegeLibrary014", "英式學院圖書館", "culture", 1700, 2, 5, Education, 5, 100, false),
    entry!("collegeResidentialCourt014", "英式學院住宅庭院", "zone", 1600, 2, 4, Housing, 0, 48, false),
    entry!("heritageCountryManor014", "英式鄉間莊園文物園區", "culture", 5400, 4, 7, Culture, 14, 26, false),
    entry!("manorConservatory014", "英式莊園玻璃溫室", "culture", 1500, 2, 5, Culture, 4, 9, false),
    entry!("manorStableCourt014", "英式莊園馬廄參觀庭院", "culture", 1250, 2, 4, Culture, 3, 7, false),
    entry!("victorianBathsComplex014", "英式維多利亞公共浴場洗衣園區", "culture", 5200, 4, 7, Culture, 15, 22, false),
    entry!("bathsSwimmingHall014", "英式公共泳池大廳", "culture", 1700, 2, 5, Culture, 5, 10, false),
    entry!("publicWashhouse014", "英式公共洗衣房", "culture", 1500, 2, 4, Culture, 5, 1, false),
    entry!("centralBrigadeHQ014", "英式中央消防暨訓練總部", "svc", 6000, 4, 8, Safety, 16, 16, false),
    entry!("fireApplianceGarage014", "英式消防車庫", "svc", 1800, 2, 5, Safety, 5, 9, false),
    entry!("firefightersResidentialCourt014", "英式消防住宅庭院", "zone", 1450, 2, 4, Housing, 0, 32, false),
    entry!("edwardianTheatre013", "英式愛德華時代劇院", "culture", 3600, 3, 7, Culture, 10, 20, false),
    entry!("riversideArcade012", "英式河畔拱廊市場", "civic", 3200, 3, 6, Commerce, 0, 18, false),
    entry!("flowerStall012", "英式河畔花卉攤", "civic", 380, 1, 3, Commerce, 0, 3, false),
    entry!("produceStall012", "英式河畔蔬果攤", "civic", 420, 1, 3, Commerce, 0, 4, false),
    entry!("regionalNaturalHistory010", "英式地方自然史博物館", "culture", 6400, 4, 9, Culture, 14, 30, false),
    entry!("stationHotel009", "英式鐵道旅館", "civic", 4200, 3, 6, Tourism, 0, 60, false),
    entry!("refreshmentCafe009", "英式車站茶點咖啡館", "civic", 1600, 2, 3, Commerce, 0, 8, false),
    entry!("stationNewsstand009", "英式車站報刊亭", "civic", 550, 1, 2, Commerce, 0, 3, false),
    entry!("historicTownHall", "歷史英式市政廳", "civic", 2600, 3, 5, Office, 7, 12, false),
    entry!("magistratesCourt", "紅磚治安法院", "civic", 2200, 3, 5, Safety, 6, 10, false),
    entry!("boroughPolice", "英式自治市警署", "civic", 1600, 2, 4, Safety, 6, 10, false),
    entry!("edwardianFireStation", "愛德華消防局", "civic", 2200, 3, 5, Safety, 7, 9, false),
    entry!("technicalInstitute", "英式技術學院", "civic", 2800, 3, 6, Education, 8, 180, false),
    entry!("grammarSchool", "英式文法學校", "civic", 2400, 3, 5, Education, 6, 180, false),
    entry!("flintParishChurch", "燧石教區教堂", "culture", 1800, 3, 4, Culture, 4, 10, false),
    entry!("nonconformistChapel", "英式非國教禮拜堂", "culture", 1000, 2, 3, Culture, 3, 9, false),
    entry!("cricketPavilion", "英式板球俱樂部", "culture", 1800, 3, 4, Culture, 6, 14, false),
    entry!("bowlsClub", "草地滾球會館", "culture", 950, 2, 3, Culture, 3, 7, false),
    entry!("ironBandstand", "鑄鐵公園演奏亭", "culture", 850, 2, 3, Culture, 3, 8, false),
    entry!("seasideConcertHall", "英式海濱音樂廳", "culture", 2800, 3, 6, Culture, 7, 17, false),
    entry!("georgianRow", "喬治式連續街屋", "zone", 1300, 2, 3, Housing, 0, 36, false),
    entry!("georgianCorner", "喬治式轉角街屋", "zone", 1600, 2, 4, Housing, 0, 40, false),
    entry!("georgianEnd", "喬治式端景宅", "zone", 1200, 2, 3, Housing, 0, 28, false),
    entry!("georgianArea", "喬治式下沉前庭宅", "zone", 1400, 2, 4, Housing, 0, 32, false),
    entry!("victorianGabledSemi", "維多利亞雙山牆半獨立屋", "zone", 950, 2, 3, Housing, 0, 20, false),
    entry!("victorianBayVilla", "維多利亞凸窗別墅", "zone", 1100, 2, 4, Housing, 0, 12, false),
    entry!("victorianGardenVilla", "維多利亞花園雙門面宅", "zone", 1200, 2, 4, Housing, 0, 12, false),
    entry!("victorianGothicVilla", "維多利亞哥德翼樓宅", "zone", 1250, 2, 4, Housing, 0, 16, false),
    entry!("stoneCottagePair", "英格蘭石砌雙農舍", "zone", 600, 2, 2, Housing, 0, 12, false),
    entry!("brickCatslideCottage", "英式長披簷磚農舍", "zone", 550, 2, 2, Housing, 0, 10, false),
    entry!("courtyardCottages", "英式圍院農舍", "zone", 800, 2, 2, Housing, 0, 18, false),
    entry!("thatchedLongCottage", "英式茅草長屋", "zone", 500, 2, 2, Housing, 0, 8, false),
    entry!("workersNarrowRow", "英國工人窄面連排屋", "zone", 850, 2, 2, Housing, 0, 32, false),
    entry!("workersYardTerrace", "英國工人後院連排屋", "zone", 900, 2, 2, Housing, 0, 28, false),
    entry!("workersCourt", "英國工人背靠背院落", "zone", 1000, 2, 3, Housing, 0, 36, false),
    entry!("workersCornerShop", "英國工人街角店宅", "zone", 1200, 2, 3, Housing, 0, 16, false),
    entry!("coOpStores", "英式合作社商店", "civic", 2000, 2, 4, Commerce, 0, 12, false),
    entry!("stoneBakehouse", "石造麵包店", "civic", 1500, 2, 3, Commerce, 0, 8, false),
    entry!("coveredMarket", "英式有蓋市場", "civic", 3500, 3, 6, Commerce, 0, 24, false),
    entry!("boardSchool", "砂岩學務委員會學校", "civic", 2200, 3, 4, Education, 4, 120, false),
    entry!("cottageSurgery", "田園社區診所", "civic", 1600, 2, 3, Health, 4, 6, false),
    entry!("highStreetPost", "新喬治式高街郵局", "civic", 1400, 2, 3, Office, 3, 6, false),
    entry!("municipalBaths", "紅磚市立游泳浴場", "culture", 3000, 3, 5, Culture, 5, 14, false),
    entry!("villageHall", "木構鄉村活動會堂", "culture", 1200, 2, 3, Culture, 2, 8, false),
    entry!("britishTerrace", "維多利亞紅磚連棟屋", "zone", 1100, 2, 3, Housing, 0, 32, false),
    entry!("foxFinchPub", "狐狸與雀鳥街角酒館", "civic", 1800, 2, 3, Commerce, 0, 10, false),
    entry!("edwardianLibrary", "愛德華時代公共圖書館", "culture", 2400, 3, 6, Education, 8, 160, false),
    // City services, transport, utilities, landmarks and depots
    // ID, name, tab, cost, size, level, class, upkeep, effect, near water
    entry!("alley", "小巷", "road", 8, 1, 0, Road, 0, 1, false),
    entry!("coll", "次幹道", "road", 28, 1, 0, Road, 0, 4, false),
    entry!("art", "主幹道", "road", 55, 1, 0, Road, 0, 8, false),
    entry!("hwy", "快速路", "road", 120, 1, 0, Road, 0, 16, false),
    entry!("wpipe", "配水管", "road", 10, 1, 0, Utility, 0, 1, false),
    entry!("waterMain", "大型輸水幹管", "road", 55, 1, 0, Utility, 0, 2, false),
    entry!("sewerMain", "污水截流幹管", "road", 65, 1, 0, Utility, 0, 2, false),
    entry!("lvline", "架空配電線／電線桿", "road", 22, 1, 0, Utility, 0, 1, false),
    entry!("udline", "地下配電電纜", "road", 58, 1, 0, Utility, 0, 1, false),
    entry!("hvline", "高壓輸電線", "road", 90, 1, 0, Utility, 0, 2, false),
    entry!("ugcable", "地下高壓電纜", "road", 180, 1, 0, Utility, 0, 2, false),
    entry!("flyover", "城市高架道路", "road", 320, 1, 0, Transit, 0, 8, false),
    entry!("interchange", "交流道／立交節點", "road", 680, 1, 0, Transit, 0, 16, false),
    entry!("rdec", "路飾", "road", 25, 1, 0, Decor, 0, 2, false),
    entry!("bus", "公車站", "road", 80, 1, 0, Transit, 0, 6, false),
    entry!("busrt", "路線", "road", 0, 1, 0, Transit, 0, 1, false),
    entry!("oneway", "單行道", "road", 20, 1, 0, Transit, 0, 1, false),
    entry!("light", "號誌", "road", 60, 1, 0, Transit, 0, 1, false),
    entry!("busLane", "公車道", "road", 35, 1, 0, Transit, 0, 1, false),
    entry!("rail", "鐵路", "road", 40, 1, 0, Transit, 0, 1, false),
    entry!("railrt", "鐵路線", "road", 0, 1, 0, Transit, 0, 1, false),
    entry!("tram", "輕軌", "road", 70, 1, 0, Transit, 0, 1, false),
    entry!("tramrt", "輕軌線", "road", 0, 1, 0, Transit, 0, 1, false),
    entry!("metrort", "地鐵線", "road", 0, 1, 0, Transit, 0, 1, false),
    entry!("fire", "消防局", "svc", 400, 1, 0, Safety, 3, 9, false),
    entry!("police", "警察局", "svc", 500, 1, 0, Safety, 4, 10, false),
    entry!("policeBox", "派出所", "svc", 250, 1, 0, Safety, 2, 5, false),
    entry!("hospital", "醫院", "svc", 600, 1, 0, Health, 5, 12, false),
    entry!("clinic", "診所", "svc", 250, 1, 0, Health, 3, 6, false),
    entry!("school", "學校", "svc", 350, 1, 0, Education, 3, 90, false),
    entry!("library", "圖書館", "svc", 280, 1, 0, Education, 2, 60, false),
    entry!("post", "郵局", "svc", 320, 1, 0, Office, 3, 5, false),
    entry!("cemetery", "墓園", "svc", 350, 1, 0, Health, 2, 10, false),
    entry!("bigCemetery", "大墓園", "svc", 1400, 3, 0, Health, 8, 16, false),
    entry!("dump", "垃圾場", "svc", 300, 1, 0, Waste, 2, 40, false),
    entry!("wasteIncinerator", "垃圾焚化發電廠", "svc", 1800, 2, 0, Waste, 10, 100, false),
    entry!("greenhouse", "溫室", "mega", 950, 2, 0, Food, 3, 6, false),
    entry!("warehouse", "倉儲物流中心", "mega", 1200, 2, 0, Industry, 4, 8, false),
    entry!("grandMall", "大型購物中心", "mega", 3000, 4, 0, Commerce, 16, 70, false),
    entry!("faithCenter", "信仰中心", "culture", 1600, 2, 0, Culture, 8, 8, false),
    entry!("clockTower", "鐘樓", "culture", 1100, 1, 8, Culture, 4, 12, false),
    entry!("observatory", "天文台", "culture", 2400, 2, 17, Culture, 9, 22, false),
    entry!("windmill", "風車", "culture", 900, 1, 8, Culture, 3, 10, false),
    entry!("skytower", "觀景塔", "culture", 1300, 1, 17, Culture, 5, 14, false),
    entry!("ancienttree", "古樹神木", "culture", 600, 1, 8, Culture, 2, 10, false),
    entry!("harborlm", "碼頭亭", "culture", 900, 1, 8, Culture, 3, 12, false),
    entry!("carousel", "旋轉木馬", "culture", 1700, 1, 17, Culture, 5, 20, false),
    entry!("pavilion", "涼亭", "culture", 800, 1, 8, Culture, 3, 9, false),
    entry!("lighthouse", "燈塔", "culture", 1400, 1, 8, Culture, 4, 16, false),
    entry!("fountain", "噴泉廣場", "culture", 700, 1, 8, Culture, 3, 8, false),
    entry!("monument", "紀念碑", "culture", 1600, 1, 17, Culture, 4, 18, false),
    entry!("archway", "凱旋門", "culture", 1500, 1, 17, Culture, 4, 17, false),
    entry!("ferriswheel", "摩天輪", "culture", 2000, 1, 17, Culture, 7, 24, false),
    entry!("watertowerlm", "水塔景觀", "culture", 1100, 1, 8, Culture, 4, 11, false),
    entry!("guesthouse", "民宿", "civic", 380, 1, 0, Tourism, 1, 8, false),
    entry!("hotel", "商務旅館", "mega", 1500, 2, 0, Tourism, 5, 40, false),
    entry!("resort", "度假酒店", "mega", 3800, 3, 0, Tourism, 12, 110, false),
    entry!("kindergarten", "幼兒園", "svc", 420, 1, 0, Education, 2, 50, false),
    entry!("seniorCenter", "樂齡中心", "svc", 450, 1, 0, Health, 2, 6, false),
    entry!("bank", "銀行", "civic", 1300, 1, 0, Office, 3, 8, false),
    entry!("market", "農貿市場", "civic", 950, 2, 0, Commerce, 3, 10, false),
    entry!("compost", "堆肥場", "resource", 550, 1, 0, Waste, 2, 60, false),
    entry!("tvtower", "電視塔", "culture", 2200, 1, 10, Culture, 4, 18, false),
    entry!("marina", "遊艇碼頭", "culture", 1700, 2, 8, Tourism, 4, 30, true),
    entry!("tradepost", "貿易站", "resource", 1100, 2, 0, Commerce, 4, 8, false),
    entry!("dogpark", "遛狗公園", "svc", 320, 1, 0, Park, 1, 4, false),
    entry!("icerink", "溜冰場", "culture", 900, 1, 0, Park, 3, 6, false),
    entry!("skatepark", "滑板公園", "culture", 550, 1, 0, Park, 2, 5, false),
    entry!("firewatch", "消防瞭望塔", "svc", 180, 1, 0, Safety, 1, 6, false),
    entry!("pool", "游泳池", "svc", 650, 1, 0, Park, 2, 6, false),
    entry!("fishpier", "釣魚碼頭", "resource", 520, 1, 0, Food, 1, 3, true),
    entry!("hostel", "青年旅舍", "civic", 600, 1, 0, Tourism, 2, 14, false),
    entry!("chapel", "婚禮教堂", "culture", 1250, 1, 0, Culture, 3, 8, false),
    entry!("brewery", "釀酒廠", "resource", 1350, 2, 0, Industry, 5, 14, false),
    entry!("waterpark", "水上樂園", "culture", 2400, 2, 0, Culture, 6, 34, false),
    entry!("vetclinic", "寵物醫院", "svc", 480, 1, 0, Health, 2, 5, false),
    entry!("skyrest", "天際觀景餐廳", "culture", 1900, 1, 12, Culture, 4, 16, false),
    entry!("cgarden", "社區菜園", "svc", 260, 1, 0, Food, 1, 1, false),
    entry!("crematorium", "火葬場", "svc", 900, 1, 0, Health, 3, 12, false),
    entry!("highschool", "高中", "svc", 1600, 2, 0, Education, 5, 180, false),
    entry!("techpark", "科技園", "mega", 4200, 3, 13, Industry, 10, 45, false),
    entry!("freight", "貨運站", "resource", 1800, 2, 0, Industry, 4, 10, false),
    entry!("upcycle", "資源回收廠", "resource", 1900, 2, 0, Waste, 4, 40, false),
    entry!("centralpark", "中央公園", "svc", 2200, 3, 0, Park, 2, 8, false),
    entry!("grandPark", "都會大公園", "svc", 4200, 4, 0, Park, 6, 12, false),
    entry!("grandMedical", "大型醫學中心", "mega", 9800, 5, 15, Health, 32, 24, false),
    entry!("cultureComplex", "文化藝術中心", "culture", 8800, 5, 16, Culture, 26, 80, false),
    entry!("adminCampus", "中央行政園區", "civic", 12500, 6, 18, Office, 38, 120, false),
    entry!("researchCampus", "科技研究園區", "mega", 13800, 6, 19, Office, 42, 140, false),
    entry!("unicampus", "大學城", "mega", 6800, 4, 14, Education, 12, 520, false),
    entry!("megaport", "國際機場", "mega", 9500, 5, 18, Transit, 20, 60, false),
    entry!("civiccenter", "市民中心", "civic", 3000, 3, 0, Office, 6, 18, false),
    entry!("datacenter", "數據中心", "mega", 3600, 2, 13, Industry, 8, 20, false),
    entry!("gaswell", "天然氣井", "resource", 1400, 1, 0, Industry, 4, 6, false),
    entry!("fertplant", "化肥廠", "resource", 1700, 2, 0, Industry, 5, 14, false),
    entry!("kitchen", "中央廚房", "civic", 1500, 2, 0, Industry, 4, 12, false),
    entry!("fishfarm", "魚塘", "resource", 700, 1, 0, Food, 2, 4, true),
    entry!("refinery", "煉油廠", "resource", 2800, 3, 0, Industry, 11, 18, false),
    entry!("steelMill", "鋼鐵廠", "resource", 3200, 3, 0, Industry, 13, 22, false),
    entry!("shipyard", "造船廠", "resource", 3800, 3, 0, Industry, 15, 16, true),
    entry!("containerLogistics", "貨櫃物流中心", "resource", 6200, 4, 12, Industry, 18, 36, false),
    entry!("intermodalHub", "鐵公路聯運中心", "resource", 6800, 4, 13, Industry, 20, 42, false),
    entry!("distributionCenter", "大型配送中心", "resource", 3600, 3, 9, Industry, 12, 24, false),
    entry!("coldStorage", "冷鏈倉儲", "resource", 2200, 2, 8, Industry, 8, 14, false),
    entry!("grainSilo", "糧食筒倉", "resource", 1800, 2, 8, Industry, 6, 8, false),
    entry!("fuelDepot", "燃料儲運站", "resource", 4200, 3, 10, Industry, 14, 16, false),
    entry!("gasDepot", "天然氣儲配站", "resource", 4400, 3, 11, Industry, 14, 18, false),
    entry!("steelYard", "鋼材物流場", "resource", 2400, 2, 9, Industry, 8, 12, false),
    entry!("bulkTerminal", "散裝貨運碼頭", "resource", 7200, 4, 14, Industry, 22, 38, true),
    entry!("containerPort", "大型貨櫃碼頭", "mega", 12800, 5, 17, Industry, 36, 70, true),
    entry!("basketballCourt", "籃球場", "svc", 260, 1, 0, Park, 1, 4, false),
    entry!("tennisCourt", "網球場", "svc", 300, 1, 0, Park, 1, 4, false),
    entry!("playground", "兒童遊樂場", "svc", 220, 1, 0, Park, 1, 4, false),
    entry!("socialHousing", "社會住宅", "civic", 1100, 2, 0, Housing, 5, 76, false),
    entry!("substation", "變電所", "svc", 520, 1, 0, Utility, 3, 90, false),
    entry!("distSubstation", "配電變電站", "svc", 850, 1, 7, Utility, 3, 90, false),
    entry!("switchingStation", "電纜開關站", "svc", 650, 1, 8, Utility, 2, 90, false),
    entry!("valveStation", "配水調壓站", "svc", 520, 1, 7, Utility, 2, 90, false),
    entry!("utilityPortal", "共同管道入口", "svc", 1800, 2, 10, Utility, 5, 90, false),
    entry!("desalination", "海水淡化廠", "svc", 1800, 2, 0, Water, 11, 180, true),
    entry!("pumpStation", "抽水站", "svc", 650, 1, 0, Utility, 4, 60, false),
    entry!("disasterCenter", "防災中心", "civic", 2100, 2, 0, Safety, 12, 10, false),
    entry!("shelterPark", "避難公園", "svc", 850, 2, 0, Safety, 4, 7, false),
    entry!("disasterRadar", "防災雷達", "civic", 1450, 2, 0, Safety, 7, 10, false),
    entry!("stad", "體育場", "svc", 1200, 2, 0, Park, 8, 10, false),
    entry!("sportsComplex", "體育園區", "mega", 2600, 3, 0, Park, 18, 16, false),
    entry!("foodPlant", "食品加工廠", "mega", 1800, 3, 0, Industry, 14, 25, false),
    entry!("ambulance", "救護站", "svc", 550, 1, 0, Health, 4, 10, false),
    entry!("recycling", "回收中心", "svc", 350, 1, 0, Waste, 2, 30, false),
    entry!("fireStation2", "高級消防", "svc", 800, 1, 0, Safety, 6, 12, false),
    entry!("fireHQ", "消防總局", "svc", 1600, 3, 0, Safety, 10, 16, false),
    entry!("sewage", "污水廠", "svc", 500, 1, 0, Waste, 3, 180, true),
    entry!("station", "火車站", "mega", 900, 1, 0, Transit, 6, 12, false),
    entry!("grandStation", "中央車站", "mega", 2200, 3, 0, Transit, 15, 30, false),
    entry!("hsrStation", "高速鐵路車站", "mega", 12000, 5, 20, Transit, 0, 30, false),
    entry!("port", "港口", "mega", 1100, 1, 0, Transit, 5, 10, true),
    entry!("dock", "碼頭", "mega", 80, 1, 0, Transit, 0, 1, false),
    entry!("airport", "機場", "mega", 3500, 4, 0, Transit, 25, 40, false),
    entry!("tramStation", "輕軌站", "mega", 700, 1, 0, Transit, 4, 6, false),
    entry!("farm", "農場", "mega", 120, 2, 0, Food, 1, 3, false),
    entry!("bigFarm", "大農場", "mega", 750, 5, 0, Food, 6, 20, false),
    entry!("ranch", "牧場", "mega", 180, 2, 0, Food, 2, 2, false),
    entry!("landmark", "地標", "mega", 2000, 2, 8, Tourism, 8, 25, false),
    entry!("solar", "太陽能", "mega", 450, 2, 0, Power, 1, 25, false),
    entry!("wind", "風力", "mega", 600, 1, 0, Power, 2, 32, false),
    entry!("nuclear", "核電廠", "mega", 5000, 3, 0, Power, 28, 300, false),
    entry!("hydro", "水力發電", "mega", 2200, 2, 0, Power, 9, 130, true),
    entry!("geo", "地熱發電", "mega", 900, 1, 0, Power, 4, 60, false),
    entry!("ccgt", "複循環天然氣電廠", "mega", 4200, 3, 12, Power, 16, 140, false),
    entry!("peaker", "燃氣尖峰機組", "svc", 1100, 1, 9, Power, 5, 55, false),
    entry!("biomass", "生質能熱電廠", "mega", 2400, 2, 10, Power, 9, 75, false),
    entry!("solarFarm", "大型太陽能園區", "mega", 5200, 4, 12, Power, 10, 110, false),
    entry!("offshoreWind", "離岸風電場", "mega", 7500, 4, 14, Power, 18, 135, false),
    entry!("smr", "小型模組化核電", "mega", 6800, 2, 16, Power, 20, 120, false),
    entry!("bess", "電池儲能站", "svc", 3200, 2, 11, Utility, 8, 70, false),
    entry!("pumpedStorage", "抽蓄水力站", "mega", 6500, 3, 15, Utility, 14, 110, true),
    entry!("hvSubstation", "高壓輸電變電站", "svc", 2600, 2, 11, Utility, 8, 90, false),
    entry!("gridControl", "電網調度中心", "civic", 4800, 3, 15, Utility, 14, 1, false),
    entry!("microgrid", "緊急微電網", "svc", 1800, 2, 10, Power, 7, 35, false),
    entry!("riverIntake", "河川取水口", "svc", 1800, 2, 8, Water, 7, 240, true),
    entry!("groundwater", "地下水井場", "svc", 1350, 2, 7, Water, 5, 120, false),
    entry!("waterTreatment", "淨水處理廠", "svc", 3200, 3, 9, Water, 12, 220, false),
    entry!("serviceReservoir", "清水庫／服務水庫", "mega", 3600, 4, 10, Utility, 6, 420, false),
    entry!("boosterStation", "供水加壓站", "svc", 680, 1, 8, Utility, 3, 1, false),
    entry!("advancedSewage", "高級污水處理廠", "mega", 4600, 4, 12, Waste, 18, 340, false),
    entry!("sewerLift", "污水提升站", "svc", 720, 1, 8, Utility, 3, 1, false),
    entry!("reclaimedWater", "再生水中心", "svc", 3400, 3, 11, Water, 11, 190, false),
    entry!("detentionBasin", "都市滯洪池", "mega", 2200, 4, 9, Utility, 4, 140, false),
    entry!("constructedWetland", "人工濕地", "svc", 1900, 4, 9, Utility, 4, 80, false),
    entry!("prison", "監獄", "mega", 900, 2, 0, Safety, 5, 8, false),
    entry!("university", "大學", "mega", 1200, 3, 0, Education, 8, 260, false),
    entry!("parking", "停車場", "mega", 150, 2, 0, Transit, 2, 8, false),
    entry!("levee", "堤防", "mega", 60, 1, 0, Safety, 0, 1, true),
    entry!("museum", "博物館", "culture", 1400, 2, 6, Culture, 6, 15, false),
    entry!("theater", "劇院", "culture", 1100, 2, 6, Culture, 5, 12, false),
    entry!("aquarium", "水族館", "culture", 1700, 2, 6, Culture, 7, 35, false),
    entry!("zoo", "動物園", "culture", 2300, 3, 6, Culture, 10, 45, false),
    entry!("amuse", "遊樂園", "culture", 2700, 3, 6, Culture, 12, 55, false),
    entry!("cinema", "電影院", "culture", 550, 1, 6, Culture, 3, 8, false),
    entry!("grandlib", "圖書總館", "culture", 1900, 2, 6, Education, 8, 160, false),
    entry!("civichall", "市政廳", "civic", 2000, 2, 0, Office, 10, 20, false),
    entry!("court", "法院", "civic", 900, 2, 0, Safety, 6, 10, false),
    entry!("convention", "會展中心", "civic", 3200, 3, 0, Culture, 20, 25, false),
    entry!("institute", "研究院", "civic", 1600, 2, 12, Office, 10, 22, false),
    entry!("wstation", "氣象站", "civic", 700, 1, 0, Safety, 4, 8, false),
    entry!("botanical", "植物園", "civic", 2200, 3, 0, Tourism, 14, 20, false),
    entry!("megahosp", "綜合醫院", "civic", 2800, 3, 0, Health, 16, 18, false),
    entry!("oilwell", "油井", "resource", 1300, 1, 0, Industry, 4, 6, false),
    entry!("mine", "礦場", "resource", 1500, 1, 0, Industry, 5, 8, false),
    entry!("megaproject", "太空研究中心", "resource", 4500, 3, 22, Industry, 25, 40, false),
    entry!("festivalMarket", "節慶市集", "culture", 750, 1, 6, Culture, 3, 10, false),
    entry!("glampsite", "星空露營區", "culture", 650, 1, 0, Culture, 1, 8, false),
    entry!("skyLantern", "天燈廣場", "culture", 900, 1, 8, Culture, 3, 14, false),
    entry!("aquaShow", "水舞光泉", "culture", 1400, 1, 8, Culture, 4, 15, false),
    entry!("balloonBase", "熱氣球基地", "culture", 1600, 1, 12, Culture, 5, 22, false),
    entry!("dolphinarium", "海豚灣劇場", "culture", 2600, 1, 12, Culture, 9, 28, true),
    entry!("whaleWatch", "賞鯨台", "culture", 2000, 1, 8, Culture, 4, 24, true),
    entry!("glowGarden", "夜光花園", "culture", 800, 1, 6, Culture, 2, 12, false),
    entry!("cathedral", "聖保羅座堂", "culture", 5200, 2, 17, Culture, 11, 34, false),
    entry!("keep", "倫敦塔", "culture", 4800, 3, 17, Culture, 13, 39, false),
    entry!("battersea", "巴特西發電站", "culture", 8800, 2, 22, Culture, 14, 38, false),
    entry!("bigBen", "大笨鐘", "culture", 3800, 1, 17, Culture, 7, 26, false),
    entry!("westminster", "西敏宮", "culture", 6800, 2, 17, Culture, 14, 42, false),
    entry!("bookshop", "英式書店", "svc", 1800, 1, 0, Commerce, 5, 8, false),
    entry!("cornerPub", "轉角酒館", "svc", 4200, 2, 0, Commerce, 7, 10, false),
    entry!("tearoom", "英式茶室", "svc", 1600, 1, 0, Commerce, 4, 7, false),
    entry!("chippy", "炸魚薯條店", "svc", 1400, 1, 0, Commerce, 3, 6, false),
    entry!("georgeInn", "有廊客棧", "culture", 5400, 2, 17, Culture, 11, 34, false),
    entry!("albertHall", "皇家音樂廳", "culture", 6200, 2, 17, Culture, 16, 40, false),
    entry!("shard", "碎片大廈", "culture", 7400, 1, 22, Culture, 14, 40, false),
    entry!("gherkin", "小黃瓜", "culture", 5200, 1, 20, Culture, 10, 30, false),
    entry!("radcliffe", "拉德克利夫圓樓", "culture", 3600, 1, 17, Culture, 6, 24, false),
    entry!("kingsChapel", "國王學院禮拜堂", "culture", 4800, 2, 17, Culture, 9, 32, false),
    entry!("royalPavilion", "布萊頓英皇閣", "culture", 5000, 2, 18, Culture, 10, 34, false),
    entry!("britishMuseum", "大英博物館", "culture", 6000, 2, 17, Culture, 12, 36, false),
    entry!("nhm", "自然史博物館", "culture", 5800, 2, 17, Culture, 11, 34, false),
    entry!("stPancras", "聖潘克拉斯車站", "culture", 8400, 3, 22, Culture, 15, 40, false),
    entry!("greenwich", "格林威治", "culture", 5400, 2, 18, Culture, 10, 32, false),
    entry!("westminsterAbbey", "西敏寺", "culture", 5600, 2, 17, Culture, 11, 36, false),
    entry!("londonEye", "倫敦眼", "culture", 6400, 2, 20, Culture, 13, 40, false),
    entry!("buckingham", "白金漢宮", "culture", 9200, 3, 22, Culture, 18, 48, false),
    entry!("trafalgar", "特拉法加廣場", "culture", 4600, 2, 17, Culture, 9, 30, false),
    entry!("stonehenge", "巨石陣", "culture", 4400, 2, 17, Culture, 6, 30, false),
    entry!("romanBaths", "羅馬浴場", "culture", 5000, 2, 18, Culture, 10, 34, false),
    entry!("royalCrescent", "皇家新月樓", "culture", 6600, 3, 20, Culture, 14, 36, false),
    entry!("windsor", "溫莎城堡", "culture", 9600, 3, 24, Culture, 18, 46, false),
    entry!("edinburgh", "愛丁堡城堡", "culture", 9400, 3, 24, Culture, 18, 45, false),
    entry!("busDepot", "公車車庫", "mega", 2200, 2, 7, Transit, 6, 8, false),
    entry!("tramDepot", "輕軌車庫", "mega", 3200, 2, 9, Transit, 8, 6, false),
    entry!("railYard", "鐵路車輛基地", "mega", 5200, 3, 11, Transit, 12, 8, false),
    entry!("metroDepot", "地鐵機廠", "mega", 5800, 3, 13, Transit, 14, 10, false),
    // Pedestrian, cycle and station connections
    // ID, name, tab, cost, size, level, class, upkeep, effect, near water
    entry!("footpath502", "人行步道", "road", 12, 1, 5, Transit, 0, 1, false),
    entry!("bikeLane502", "道路自行車道", "road", 22, 1, 5, Transit, 0, 1, false),
    entry!("bikePath502", "獨立自行車道", "road", 30, 1, 5, Transit, 0, 1, false),
    entry!("crossing502", "安全斑馬線", "road", 18, 1, 5, Transit, 0, 1, false),
    entry!("footbridge502", "人行天橋", "road", 140, 1, 5, Transit, 0, 1, false),
    entry!("underpass502", "人行地下道", "road", 180, 1, 5, Transit, 0, 1, false),
    entry!("bikeRack502", "自行車架", "road", 90, 1, 5, Transit, 0, 20, false),
    entry!("bikeHub502", "自行車停車中心", "road", 380, 1, 5, Transit, 0, 100, false),
    entry!("stationEntrance502", "車站出口", "road", 280, 1, 8, Transit, 0, 180, false),
    entry!("stationEntranceLarge502", "大型車站出口", "road", 650, 1, 8, Transit, 0, 420, false),
    entry!("parkRide502", "轉乘停車場", "road", 900, 1, 8, Transit, 0, 120, false),
    entry!("walkTransfer502", "站外轉乘通道", "road", 450, 1, 8, Transit, 0, 360, false),
    entry!("britishStationNS008", "英式中央車站 · 南北軌道", "road", 12000, 5, 20, Transit, 0, 30, false),
    entry!("britishStationEW008", "英式中央車站 · 東西軌道", "road", 12000, 5, 20, Transit, 0, 30, false),
    entry!("stationSquare008", "車站石板廣場", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("stationEntrance008", "車站正式入口", "road", 650, 1, 8, Transit, 0, 420, false),
    entry!("stationBus008", "車站巴士候車與行人穿越", "road", 98, 1, 4, Transit, 0, 6, false),
    entry!("stationTaxi008", "車站計程車候車路緣", "road", 33, 1, 4, Transit, 0, 1, false),
    entry!("stationCycleParking008", "車站有蓋自行車停放", "road", 380, 1, 5, Transit, 0, 100, false),
    entry!("stationCyclePath008", "車站自行車通道", "road", 30, 1, 4, Transit, 0, 1, false),
    entry!("stationWalkTransfer008", "車站步行轉乘門廊", "road", 450, 1, 8, Transit, 0, 360, false),
    // Street and promenade variants
    // ID, name, tab, cost, size, level, class, upkeep, effect, near water
    entry!("stationBench009", "鐵道木椅步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("stationPlanter009", "英式花槽步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("stationFingerpost009", "英式鐵製路標步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("museumGate010", "博物館鐵門步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("museumGarden010", "英式規整花園步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("museumBench010", "博物館木椅步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("riverQuay012", "英式石砌岸沿步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("riverRail012", "英式鐵欄河畔步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("riverPromenade012", "英式河畔散步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("theatreTicket013", "英式售票亭步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("theatrePlaza013", "英式劇院前廣場步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("theatreRail013", "英式劇院鐵欄步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("theatreBench013", "英式劇院木椅步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("theatrePlanter013", "英式劇院花槽步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("theatreLamp013", "英式劇院街燈步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("collegeGate014", "英式學院門樓步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("collegeCloister014", "英式學院迴廊步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("collegeLibraryWalk014", "英式學院圖書館步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("collegeGarden014", "英式學院庭園步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("manorGate014", "英式莊園門樓步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("manorTerrace014", "英式莊園露臺步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("manorParterre014", "英式莊園花壇步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("manorPond014", "英式莊園水池步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("bathsPromenade014", "英式浴場長廊步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("bathsFountain014", "英式浴場噴泉步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("bathsTowelGarden014", "英式浴場花園步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("bathsLaundryWalk014", "英式浴場洗衣步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("fireApron014", "英式消防出勤前庭步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("fireHoseWalk014", "英式消防水帶步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("fireMemorialGarden014", "英式消防紀念花園步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("fireBrigadeWalk014", "英式消防總部步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("heritageLantern015", "英式六角鑄鐵街燈", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("basketLamp015", "英式花籃彎頸街燈", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("teaTradeSign015", "英式茶室懸招步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("bookTradeSign015", "英式書店懸招步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("ironUrn015", "英式鑄鐵花甕步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("roseTrellis015", "英式玫瑰木花架步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("sundialCourt015", "英式日晷磚庭步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("wicketCourt015", "英式小院木門步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("pumpCourt016", "英式手壓水泵庭角", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("birdbathCourt016", "英式鳥浴石盆庭角", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("pottingBench016", "英式園藝工作桌步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("croquetCorner016", "英式槌球休憩角步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("chessCourt016", "英式戶外棋桌步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("orchardPress016", "英式果園木壓榨架步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("mooringBitts017", "英式繫船柱步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("quayCapstan017", "英式碼頭絞盤步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("lifebuoyStand017", "英式救生圈架步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("anchorDisplay017", "英式船錨陳設步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("withyPots017", "英式柳編漁簍步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("netDryingRack017", "英式曬網架步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("arrivalCourt019", "水岸展館入口廣場", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("brickPromenade019", "水岸紅磚主步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("quayEdgeWalk019", "水岸護欄步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("quayCorner019", "水岸轉角眺望台", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("heritageDisplay019", "海事解說台步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("watersideBench019", "水岸長椅花台", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("harbourLantern019", "水岸港燈步道", "road", 12, 1, 4, Decor, 0, 1, false),
    entry!("timberShelter019", "水岸木構涼亭", "road", 12, 1, 4, Decor, 0, 1, false),
    // Waterfront exhibits
    // ID, name, tab, cost, size, level, class, upkeep, effect, near water
    entry!("lifeboatHeritageHall018", "英式海難救援史展館", "culture", 1250, 2, 4, Culture, 3, 7, false),
    entry!("canalTollhouseExhibit018", "英式運河收費亭展館", "culture", 1250, 2, 4, Culture, 3, 7, false),
];

/// Retrieve a validated catalog index. Check external indices against ITEMS.len() first.
pub fn get(i: u16) -> &'static Entry {
    &ITEMS[usize::from(i)]
}

pub fn find(id: &str) -> Option<u16> {
    ITEMS
        .iter()
        .position(|entry| entry.id == id)
        .and_then(|i| u16::try_from(i).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> &'static Entry {
        get(find(id).unwrap())
    }

    #[test]
    fn complete_and_unique_catalog_indices() {
        assert_eq!(ITEMS.len(), 372);
        for (i, entry) in ITEMS.iter().enumerate() {
            let index = u16::try_from(i).unwrap();
            assert_eq!(find(entry.id), Some(index));
            assert_eq!(get(index), entry);
            assert!(!entry.name.trim().is_empty());
            assert!((1..=6).contains(&entry.size));
            assert!(entry.rank >= 0 && entry.upkeep >= 0 && entry.value > 0);
            assert_eq!(
                entry.cost == 0,
                matches!(entry.id, "busrt" | "railrt" | "tramrt" | "metrort")
            );
        }
        for id in [
            "pan", "road", "zr", "zc", "zi", "plant", "water", "park", "doze", "tree", "office",
            "tdig", "tland", "traise", "fill", "unknown",
        ] {
            assert_eq!(find(id), None);
        }
    }

    #[test]
    fn tab_counts_include_runtime_additions() {
        for (cat, count) in [
            ("road", 104),
            ("zone", 19),
            ("svc", 57),
            ("mega", 47),
            ("culture", 84),
            ("civic", 37),
            ("resource", 24),
        ] {
            assert_eq!(
                ITEMS.iter().filter(|e| e.cat == cat).count(),
                count,
                "{cat}"
            );
        }
        let station = item("britishStationEW008");
        assert_eq!((station.cost, station.size, station.rank), (12000, 5, 20));
        assert_eq!(item("tramDepot").value, 6);
        assert_eq!(item("footpath502").cost, 12);
        assert_eq!(item("canalTollhouseExhibit018").size, 2);
    }

    #[test]
    fn primary_effects_and_placement_constraints() {
        let castle = item("windsor");
        assert_eq!((castle.cost, castle.size, castle.rank), (9600, 3, 24));
        assert_eq!((castle.upkeep, castle.value), (18, 46));
        let highway = item("hwy");
        assert_eq!(
            (highway.class, highway.cost, highway.value),
            (Class::Road, 120, 16)
        );
        assert_eq!(item("nuclear").value, 300);
        assert_eq!(item("socialHousing").value, 76);
        assert_eq!(item("bigFarm").value, 20);
        assert_eq!(item("adminCampus").size, 6);
        assert!(item("containerPort").coast);
        assert!(item("riverIntake").coast);
        assert!(!item("offshoreWind").coast);
    }
}
