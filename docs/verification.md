# Lab 對齊分支 · 實測紀錄

基準是 [Pages 合併版本 e817114](https://github.com/lijiabao1998/GlimmerTown-lab/tree/e817114c31e9b979f016041bb7d8f77a619430ef)。核對時主線為 `a32ba07b11da456292e8be3317768c922aea9fc3`，兩者的 `index.html` Git blob 同為 `e4129584f8794b9a68b33fd480197c500dcdd369`。僅納入這版可執行的 Lab，未把後續草稿當成一般遊戲功能。歷次變化見[對照紀錄](parity.md)。詳見[原版行為](source-matrix.md)及[逐項結果](results.md)。

## 同一鏡頭

[本機對照工具](../qa/compare.mjs)會產生 `target/compare.html`，左側是本機原版實拍，右側是 Rust 版。原作未確認有可公開再散布的素材授權，因此下表僅提供 Rust 實拍圖。原版畫面、地格清單和遊戲檔均留在本機。

![Rust 日落住宅區](alignment/home_dusk.png)

### 取得兩側的畫面

已有合法可用的 Lab 基準工作目錄、Node.js、Chrome 或 Edge，以及可編譯本專案的 Rust 環境後，從 Rust 專案根目錄執行下列指令。將指令中的 /path/to/GlimmerTown-lab 換成本機原版目錄。QA 程式會先核對入口及測試工具的 Git blob，再把兩個檔案複製到忽略的測試目錄，用獨立瀏覽器設定檔在本機執行。請勿將這個目錄作為網站公開。

```sh
node qa/lab-reference.mjs /path/to/GlimmerTown-lab
node qa/lab-reference.mjs /path/to/GlimmerTown-lab --facts
cargo run --locked -- --gallery
cargo run --locked -- --smoke
cargo run --locked -- --mobile-smoke
node qa/compare.mjs
```

前八組用原作提供的 72² 展示城，種子 5162026，攝影機朝南，天氣固定。Rust 只讀格子數值，重建 945 棟建築的主格，含八座 2×2 或 3×3 合併塔樓、451 格道路及 46 格軌道。這是靜態場景，不能用來推論兩部模擬器會自然長出相同的城市。兩張新城則由兩邊分別生成種子 777 的標準難度地圖。原版於擷取前設回 .38 相位並保留操作介面，動畫有少量時差。

| Rust 畫面 | 中心 | 倍率 | 光照相位 | RGB 平均絕對誤差 |
| --- | --- | --- | --- | --- |
| [都心正午](alignment/mid_day.png) | 36,36 | 0.75× | .50 | 30.60 |
| [都心深夜](alignment/mid_night.png) | 36,36 | 0.75× | .02 | 17.01 |
| [港區正午](alignment/near_day.png) | 36,36 | 1.50× | .50 | 38.32 |
| [港區深夜](alignment/near_night.png) | 36,36 | 1.50× | .02 | 21.01 |
| [住宅正午](alignment/home_day.png) | 12,12 | 2.00× | .50 | 38.76 |
| [住宅日落](alignment/home_dusk.png) | 12,12 | 2.00× | .73 | 23.14 |
| [住宅深夜](alignment/home_night.png) | 12,12 | 2.00× | .02 | 22.78 |
| [全景正午](alignment/far_day.png) | 22,44 | 0.45× | .50 | 8.06 |
| [桌面新城](alignment/desktop-new.png) | 43,40 | 1.00× | .38 | 15.32 |
| [直式新城](alignment/phone-new.png) | 43,40 | 1.00× | .38 | 12.95 |

每張圖先檢查尺寸，再對應相同座標的 RGB 三個通道，取誤差絕對值後平均。範圍 0–255，0 才表示 RGB 全部吻合。桌面 1280×800，直式 390×844。可追查[量測資料](alignment/metrics.csv)。住宅屋頂、工廠、材質、樹型與夜光變化最容易辨識。補上自動市長後重畫前八張，與原圖逐像素相同。新城六種地表的逐格雜湊有測試，種子 777 的水域 1333、沙地 499、草地 2014、平地樹木 541、高地 642、高地樹木 155。

## 視窗與操作

Windows x86-64，Rust 1.100.0 GNU，Bevy 0.20.1，Intel Arc 140V，Vulkan。早期版本（`9d803d9`）經 `Play.cmd` 啟動一般視窗並操作編輯器。首輪快速拖曳只留下最後一格。改用有順序的 Bevy 視窗事件後，在同一位置一次拖出十格支路，Ctrl+Z 整筆撤銷、Ctrl+Y 重做，R 旋轉後沿街劃設九格住宅，再用 F 搜尋 bus 確認五筆結果。本輪更新後另從同一入口啟動下列兩個自動回放，未逐個重做上述手動操作。

`Play.cmd --smoke` 與 `Play.cmd --mobile-smoke` 使用原生視窗和相同的按鈕命中區，從選單進入標準新城，開道路目錄、施工、撤銷、重做及旋轉，啟動自治並走過 90 天。驗證存檔回讀的人口與日期，再依次開啟居民、市長辦公室、物流、觀測台、議會、交通與產業頁。每次擷取都檢查交換鏈輸出的明暗像素，截圖供人工審閱。兩次均到第 91 天，人口 326、商店 18、工作 112、每日淨額 -3、現金 -88。物流冷鏈回放在拆軌、停下、重鋪後顯示 13 件在來源、0 件在途、7 件由收方保管。

| 狀態 | 桌面 | 直式 |
| --- | --- | --- |
| 主選單 | [桌面](alignment/desktop-title.png) | [直式](alignment/phone-title.png) |
| 開局設定 | [桌面](alignment/desktop-options.png) | [直式](alignment/phone-options.png) |
| 新城 | [桌面](alignment/desktop-new.png) | [直式](alignment/phone-new.png) |
| 道路目錄 | [桌面](alignment/desktop-roads.png) | [直式](alignment/phone-roads.png) |
| 自治第 91 天 | [桌面](alignment/desktop-mayor.png) | [直式](alignment/phone-mayor.png) |
| 市長辦公室 | [桌面](alignment/desktop-office.png) | [直式](alignment/phone-office.png) |
| 市民名冊 | [桌面](alignment/desktop-residents.png) | [直式](alignment/phone-residents.png) |
| 夜間 | [桌面](alignment/desktop-night.png) | [直式](alignment/phone-night.png) |
| 物流研究 | [桌面](alignment/desktop-logistics.png) | [直式](alignment/phone-logistics.png) |
| 觀測台 | [桌面](alignment/desktop-observatory.png) | [直式](alignment/phone-observatory.png) |
| 議會 | [桌面](alignment/desktop-council.png) | [直式](alignment/phone-council.png) |
| 交通 | [桌面](alignment/desktop-transit.png) | [直式](alignment/phone-transit.png) |
| 產業 | [桌面](alignment/desktop-economy.png) | [直式](alignment/phone-economy.png) |

直式為 Windows 窄視窗。測試以 Bevy 觸控訊息注入雙指、取消與重新落點。沒有在實體手機上安裝或驗證實機觸摸。早期版本音效另做六段聽測，見[本輪紀錄](parity.md)。

## 測試與重現

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked -- --survey
cargo run --locked -- --audio-check
```

一般測試 343 項通過。預設略過的七項也已分開執行並通過，其中一項是[自動市長的七城比較](mayor.md#重現)。季度比較逐日驗證四座城市的全部十六欄，另以 Node 比對生長抽樣。企業現金、生產力和銀行風險另有未吻合的數值，詳見[四城季度回放](parity.md#四城季度回放)。原版存檔延長到第 60 天，重現指令見[對照步驟](parity.md#重現)。以下 PowerShell 指令用於成熟城市和實時間隔測試，請先將 $LabRoot 指向本機自有 Lab 目錄。

```powershell
$env:GLIMMER_LAB_MATURE = Join-Path $LabRoot 'docs/branch/GPT-022-guard-inputs/native-city-mature36-021.json'
cargo test --locked regression -- --ignored --nocapture --test-threads=1 --skip compare_districts --skip quarter_lab --skip the_mayor_beside_the_web_version
```

- H02 以 777 及 22 驗 30 日冷啟動商業。36² 成熟城匯入布局後從第 88 天推到第 118 天，未出現活躍商店為零的一天。原版歷史帳目不在核對範圍。
- H03 兩種子 20261104、87 各跑 60 天，24 個五日檢查點。比較城市、人口與交通，另記日夜相位和未滿一天的累積秒數。實時間隔 CPU 測試兩個畫布合計 251 幀，10.881 秒，平均 43.35 毫秒，最慢 104.65 毫秒，0 幀截斷。市長蓋的城比以前大，畫面和換日都更花時間。不含 GPU 和螢幕顯示時間。
- H05 共 16 個種子情境、384 個合成情境。四向和四種倍率下，圖內背景外露 0、遠端外溢 0、接縫缺格 0/1872、岩壁缺漏 0/180。
- E07 公車線完好時 75 人，拆掉號誌電源後 0 人，拆斷道路後路徑清空。
- `--survey` 在獨立工作目錄驗證自動儲存、三個一般槽、重啟續玩、分享碼回讀、沙盒及臨時副本。尺寸測試使用種子 777，逐格驗證新城存讀後的地圖。以下為單次 CPU 毫秒數，0 表示未達一毫秒。沒有量測各尺寸尖峰記憶體或逐幀延遲分布。

| 邊長 | 建城 | 初次畫布 | 縮至 0.25× | 寫入 | 讀取 | 位元組 |
| --- | --- | --- | --- | --- | --- | --- |
| 72 | 0 | 11 | 2 | 3 | 8 | 152535 |
| 108 | 1 | 10 | 3 | 4 | 13 | 339359 |
| 144 | 2 | 10 | 4 | 5 | 11 | 600536 |
| 216 | 5 | 12 | 4 | 8 | 16 | 1347070 |
| 432 | 26 | 11 | 5 | 25 | 45 | 5375487 |
| 648 | 48 | 10 | 5 | 47 | 104 | 12087666 |
| 1000 | 121 | 12 | 5 | 129 | 266 | 28774078 |

[尺寸原始數據](alignment/sizes.csv)
