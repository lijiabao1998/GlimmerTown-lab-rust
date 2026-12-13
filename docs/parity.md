# v14.79 對照紀錄

比較 [Lab T793](source-matrix.md)、[上一版 Rust](https://github.com/lijiabao1998/GlimmerTown-lab-rust/tree/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a) 和目前分支。這裡的「吻合」只涵蓋指明的輸入、畫面尺寸、日期與數值精度。每一組仍有差異或待測條件，見 [67 項驗收](results.md)。

## 兩座城市的第一個月

用 72×72 標準難度，在 (24,37) 和 (20,42) 分別開始種子 777 和 22。先建電廠和 24 格支路，在道路兩側各畫兩排 10 住宅、5 商業、7 工業，最後在另一端放水塔。每座城 114 次操作都成功。第 1 天代表施工完畢、尚未日結。之後兩邊各走 30 次，無自治、無額外施工。[完整逐日 CSV](alignment/market.csv) 有 62 筆，包含現金、人口、職位、勞動力、已聘用人數、空缺、就業率、工資指數、零售容量與旅次。差值是 Rust 減 Lab。旅次包括尚未找到可用運具的需求。

以下各格左為 Lab，右為本輪 Rust。

| 種子 | 日 | 現金 | 人口 | 職位 | 聘用 | 總旅次 |
| --- | --- | --- | --- | --- | --- | --- |
| 777 | 1 | 968 / 968 | 0 / 0 | 0 / 0 | 0.00 / 0.00 | 0.0 / 0.0 |
| 777 | 2 | 954 / 954 | 0 / 0 | 0 / 0 | 0.00 / 0.00 | 0.0 / 0.0 |
| 777 | 3 | 944 / 943 | 8 / 8 | 4 / 4 | 4.00 / 4.00 | 1.9 / 1.9 |
| 777 | 5 | 924 / 925 | 15 / 15 | 29 / 29 | 8.99 / 8.99 | 3.6 / 3.6 |
| 777 | 6 | 918 / 919 | 22 / 22 | 44 / 44 | 13.00 / 13.00 | 5.3 / 5.3 |
| 777 | 31 | 1679 / 1680 | 113 / 93 | 82 / 100 | 56.04 / 50.71 | 27.0 / 22.3 |
| 22 | 1 | 972 / 972 | 0 / 0 | 0 / 0 | 0.00 / 0.00 | 0.0 / 0.0 |
| 22 | 2 | 957 / 957 | 0 / 0 | 0 / 0 | 0.00 / 0.00 | 0.0 / 0.0 |
| 22 | 3 | 948 / 949 | 16 / 16 | 5 / 5 | 5.00 / 5.00 | 1.9 / 2.8 |
| 22 | 5 | 930 / 933 | 30 / 30 | 23 / 23 | 17.99 / 17.99 | 6.6 / 6.6 |
| 22 | 6 | 924 / 929 | 37 / 37 | 23 / 23 | 21.48 / 21.86 | 7.7 / 7.6 |
| 22 | 31 | 1728 / 1814 | 91 / 110 | 95 / 68 | 48.88 / 65.96 | 20.7 / 23.8 |

**已吻合的條件**

- 兩個種子第 1、2 天十欄均吻合。第 1 天現金各為 968、972。第一次日結兩邊都進口 3 單位鋼材，共花 9。第 2 天現金各為 954、957，人口、職位、總旅次仍為 0。原版 L76487 在沒有相關工廠時回傳 1，會觸發 L92997 的備料規則。
- 施工起算的亂數呼叫數在第一次結算時為 130、136，第一批三個建築的主格分別為 2560、2772、2834 和 2906、2919、3195。Rust 依相同種子產生，數值列為測試斷言。L92863、93254–56、93605–10 的日結順序使當日落成的地塊先繳稅，隔日才參與人口、職位及旅次計算。存讀保留這份結算名冊。
- 種子 777 的第 3 至 5 天職位是 4、19、29。一般供電區依 L90364、90399、90403–04 先將調度量取到小數兩位，最後才供工業。第一個短缺點是負載 5.941 而調度 5.94。第 6 天兩城的人口和職位也吻合。

**仍有差距**

- 第一次日結後，稅額、商業銷售、幸福、污染及土地評價仍是近似。第 3 天已可見現金差異。兩邊累積抽樣次數首度不符在種子 777 第 7 天及 22 第 6 天，地塊生長隨後分岔。原版逐日資料來自獨立的本機測試副本，記錄抽樣次數但不替換亂數值。
- 上一版兩城第 31 天人口為 132、144，現金為 1555、1486。本輪第 31 天人口為 93、110，現金為 1680、1814。比較的是同一開局在各自模擬中的結果。距離、照明、就業及稅收彼此影響，尚未分離每項規則造成的長期差值。
- 企業依可開職位、全城填補率與前日可達率聘人，加入 14 次結算的寬限與平滑。街區分五類旅次，使用住宅、營業地點和交通成本。畫面採樣至多 48 人，支援步行、騎車、搭車和室內隱藏。L94521–59、103287–324、106438 起的完整機會分布、公共職位分配、運能限制與社會修正仍有落差。名冊、動畫和總旅次不能逐筆互換。

## 復建、政策與續玩

| 項目 | 已實作與驗證 | 尚未驗證或仍有差異 |
| --- | --- | --- |
| 災害與復建 | D11 涵蓋十種手動災害、起火停業、淹水、隕石坑、保險、零件、臨時搶修和復建存讀。兩種畫面測過從檢視頁核准修復及撤銷。 | 救援按日檢查通路，完整派車動畫、都市排水、韌性及自治復建仍有落差。 |
| 政策 | G03 涵蓋 108 個政策與計畫、9 組互動，檢查冷卻、分組日費、撤回、覆核和舊版遷移。 | 行政人力預設 78%。部分交通、住宅、夜間營業和供應指標仍是估計值。 |
| 續玩 | F01–09 涵蓋原生三槽、自存、恢復、沙盒及分享。Lab v1 新增住宅密度與財富、四種交通路線、部分事故、目標、評鑑與分期獎勵。 | 原版重新載入時會重設部分天氣狀態（L106096）。跨版不能完整還原政策、個人履歷或原帳本。只支援單向匯入，未證實的欄位與拒收條件見[匯入範圍](results.md#匯入範圍)。 |

## 十組畫面

前八組在 5162026 展示城以相同鏡頭和光照相位比對，後兩組是各自產生的 777 新城。展示城中 924 個住商工單格重新劃為 341 個顯示街廓，主格、寬高、等級與樣式編號全部通過逐筆核對。原始位置和建物變體來自測試城，分組由 Rust 計算。展示城沒有日結和行人回放。詳細座標、倍率及兩種視窗的操作畫面見[實拍紀錄](verification.md)。

點選每個誤差值可查看該次 Rust 畫面。數值為該圖對 Lab 實拍的 RGB 平均絕對誤差，0 表示所有 RGB 像素吻合。右欄是同時查看兩版畫面的觀察。

| 場景 | 上一版 | 本輪 | 目視結果與仍可見的差異 |
| --- | ---: | ---: | --- |
| 都心正午 | [33.83](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/mid_day.png) | [31.49](alignment/mid_day.png) | 圓頂和拱頂車站的輪廓清楚，基座、亮面與岸線仍有差別。 |
| 都心深夜 | [22.93](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/mid_night.png) | [20.31](alignment/mid_night.png) | 站體與港岸可辨識，商業區窗光密度和路燈暈染有差異。 |
| 港區正午 | [43.97](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/near_day.png) | [40.27](alignment/near_day.png) | 可辨三座吊臂和貨櫃場。屋頂排列較規整，車輛位置不同。 |
| 港區深夜 | [26.18](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/near_night.png) | [24.12](alignment/near_night.png) | 工廠天窗亮度收斂，招牌位置和水面反光有差異。 |
| 住宅正午 | [57.25](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/home_day.png) | [42.81](alignment/home_day.png) | 三座白塔、玻璃塔退台和紅瓦屋列可見。山牆、院落、樓層窗距和屋頂變化仍有差異。 |
| 住宅日落 | [36.65](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/home_dusk.png) | [25.73](alignment/home_dusk.png) | 住宅窗戶有暖光。部分近景路燈的光暈越過建築邊界。 |
| 住宅深夜 | [36.62](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/home_night.png) | [26.19](alignment/home_night.png) | 天橋和窗列可辨，玻璃樓的橫向燈帶偏暗。 |
| 全景正午 | [41.20](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/far_day.png) | [8.25](alignment/far_day.png) | 縮至 0.45 倍時，改用小色塊和地面陰影顯示街廓。樹色和海岸波紋不同。 |
| 桌面新城 | [19.21](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/desktop-new.png) | [18.58](alignment/desktop-new.png) | 水域、沙地和林地分布吻合，樹冠、字體、圖示和工具列仍有區別。 |
| 直式新城 | [17.57](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/phone-new.png) | [13.12](alignment/phone-new.png) | 窄視窗有建造、更多及撤銷等入口，控件尺寸、留白和分頁與原版不同。 |

### 住宅正午

| [前版 Rust](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/home_day.png) | [本輪 Rust](alignment/home_day.png) |
| --- | --- |
| ![前版住宅](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/home_day.png) | ![本輪住宅](alignment/home_day.png) |

### 全景正午

| [前版 Rust](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/far_day.png) | [本輪 Rust](alignment/far_day.png) |
| --- | --- |
| ![前版全景](https://github.com/lijiabao1998/GlimmerTown-lab-rust/blob/9d803d9e5a55ab831cddd3e3c42b65a1d535ff7a/docs/alignment/far_day.png) | ![本輪全景](alignment/far_day.png) |

## 音訊與設備

[16 段音訊量測](alignment/audio.csv) 使用 24 kHz PCM，列出每段的開始、長度、幀數、峰值、均方根和符號變化次數。靜音段全零，其餘 15 段非零，最高峰值 0.156438。試聽了六個事件短音，按鈕、施工雙音、錯誤低音、慶祝上行音、成長提示及雷聲均能區分。雷聲尾段比按鈕音長。季節樂句、夜間節奏、路面、人群、工業、自然與雨天環境音有程式及波形驗證，未逐段和原版做聽感比對。音色與旋律均由本版獨立合成。

本輪 CPAL 預設輸出收到 25056 幀靜音，偏好在三次重新啟動後依序切換 1 → 2 → 0 → 1。未改系統音量、未錄取麥克風或其他程式。無實體喇叭回錄、耳機熱拔插或手機觸控證據。390×844 使用 Windows 直式窄視窗，沒有驗證 Android 或 iOS。

## 重現

依[實拍步驟](verification.md)備妥與清單雜湊一致的自有 Lab 檔案、Node.js 及瀏覽器。以下指令在 Rust 專案執行。將路徑代換成原版工作目錄。參照測試只在忽略的獨立副本執行。Rust 遊戲啟動及一般單元測試都不依賴原作。

```sh
node qa/lab-reference.mjs /path/to/GlimmerTown-lab
node qa/lab-reference.mjs /path/to/GlimmerTown-lab --facts
cargo test --locked regression::h02_d07 -- --nocapture > target/market-rust.log 2>&1
node qa/market-compare.mjs
cargo run --locked -- --gallery
cargo run --locked -- --smoke
cargo run --locked -- --mobile-smoke
cargo run --locked -- --survey
cargo run --locked -- --audio-check
node qa/compare.mjs
```

- 用瀏覽器開啟本機 `target/compare.html` 並排檢視 Lab 與 Rust。原作畫面、測試城及程式沒有獲確認的再散布授權，只保存在本機。上表公開的是兩次 Rust 輸出。
- `target/aligned/market.csv` 來自原版數值與 Rust 日誌。若遇到錯誤種子、重複日期、缺列、首批建設不同、首日鋼材或現金異常，核對工具會停止。
- `target/aligned/cues.wav` 可重聽六個提示，`target/aligned/sound-check.wav` 有全部 16 段。音訊、視窗驗收及原版擷取為獨立流程。
