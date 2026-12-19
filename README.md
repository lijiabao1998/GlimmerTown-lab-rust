# 微光小鎮 Lab · Rust / Bevy

在河灣旁鋪第一條路，接通水電，再決定新市鎮如何長大。可以自己選地施工，也可以交由自動市長經營，打開觀測台看每一天的變化。

![Rust 版港區日景，使用與 Lab 展示城相同的地塊資料](docs/alignment/mid_day.png)

此分支以 [GlimmerTown-lab v14.79（T793）](https://github.com/lijiabao1998/GlimmerTown-lab/commit/e817114c31e9b979f016041bb7d8f77a619430ef) 為基準，從 Rust 0.1 的河畔示範鎮擴充為原生桌面版。遊戲以 Rust 執行模擬、輸入、等距繪製和音訊，Bevy 負責視窗、事件和 GPU 呈現。啟動遊戲不需要瀏覽器或原版資料。

**目前仍有差異。** 地形有固定種子回歸測試，建築、圖示和聲音重新製作。已核對兩個種子首月的[每日十項統計](docs/alignment/market.csv)、[候選判定與稅收](docs/alignment/decisions.csv)、[旅次起訖與運具](docs/alignment/od.csv)及[同址聘用和住戶資料](docs/alignment/payroll.csv)。另以兩個獨立開局核對[共 42 筆逐日紀錄的十六欄](docs/alignment/district.csv)、[建設、金融、住戶與旅次](docs/alignment/district-decisions.csv)，將原版第 7 天的存檔直接匯入 Rust，[逐日核對至第 60 天](docs/alignment/continuation.csv)。四城另有[第 1 至 91 天的逐欄比較](docs/alignment/quarter.csv)，5,824 / 5,824 欄相符。[6,853 次生長抽樣](docs/alignment/quarter-draws.csv)的地塊、抽樣值及開發結果相符，[企業與銀行明細](docs/alignment/quarter-finance.csv)仍有現金、生產力和金融風險差異。自動市長依原版規則重寫，在十座城共 1,740 天的逐日核對中，683 個施工階段有 680 個相同，詳見[市長對照紀錄](docs/mayor.md)。四個情境之外的供應鏈、住房、個人旅次、政策組合及災後復建仍有近似計算。網頁存檔只遷移可識別的子集。直式介面可在 Windows 窄視窗操作，尚未發行 Android 或 iOS 應用程式。詳見[本輪差距、逐日回放及前後畫面](docs/parity.md)、[功能驗收表](docs/results.md)、[測試及實拍對照](docs/verification.md)與[原版行為基準](docs/source-matrix.md)。

## 啟動

```sh
git clone -b alignment/lab-v14-79 https://github.com/lijiabao1998/GlimmerTown-lab-rust.git
cd GlimmerTown-lab-rust
cargo run --locked
```

Windows 可雙擊 **Play.cmd**。有本機建置時直接執行 `target\debug\glimmer-town-lab-rust.exe`，首次下載或切換分支後請先執行 `cargo build --locked`。直式預覽可用 `Play.cmd --portrait`，或將視窗調成直向。舊版示範地圖保留在主選單的「河畔示範鎮」。

- 實測環境為 Windows x86-64、Rust 1.100、Bevy 0.20.1 和 Vulkan。需要可用的圖形驅動、平台連結器及支援繁體中文的本機字型。Windows MSVC 需要 C++ Build Tools 與 Windows SDK。Windows GNU 需要 LLVM dlltool 在 PATH，專案已指定 Rust 內建 LLD，可用 `cargo +stable-gnu run --locked`。
- Linux 建置需備好 ALSA 開發檔及 Bevy X11 的系統依賴。未在 Linux、macOS 或行動裝置上驗證。字型自動偵測失敗時，可將 `GLIMMER_FONT` 設為本機含繁中字形的 TTF、TTC 或 OTF 檔。找不到音訊裝置時會靜音。
- `qa/` 的 JavaScript 只用於核對當地持有的 Lab 版本、擷取對照及計算畫面差異。Rust 遊戲和日常測試不會執行它。

## 第一座城市

1. 選「開拓新城市」，用標準難度、72 × 72、種子 777 開局。其他邊長可選 108、144、216、432、648 或 1000。大地圖會增加存檔和復原所需的記憶體。
2. 按 **3** 在草地拖曳支路。道路旁建電廠和水塔，沿路接配水管。分區工具可拖曳框選。住宅不要緊鄰工廠。點上方圖層按鈕檢查服務連通。
3. 選「市長」可指定自治程度、優先序、預備金和建設週期，核准或延後大型工程，也可只試行一日再復原。選「財政」可調整消防、警務、醫療和教育經費。選「市民」能看履歷與跟隨通勤。用「交通」規劃公車、軌道和地鐵，從「市政」推進科技、政策、專精與委託。
4. 主選單提供八關戰役、三種挑戰、場景編輯器。可在「目標」開臨時沙盒副本，再從同一處返回。沙盒可手動測試災害。選「檢視」點選受損建築，可查看修復、進口零件與臨時搶修選項。物流研究室採用自己的測試城，操作不會變更玩家城市。

| 操作 | 功能 |
| --- | --- |
| 左鍵、拖曳、右鍵或中鍵拖曳 | 點按操作，拉道路或區域，平移鏡頭。檢視時也可左鍵平移 |
| 滾輪、方向鍵、R | 以游標為中心縮放、平移、四向旋轉 |
| 1、2 至 6、7 至 9、0 | 檢視、五級道路、住商工、公園 |
| -、=、B、W、G | 拆除、路飾、公車站、水塔、配水管 |
| J、H、C、L、O、M | 警局、醫院、診所、圖書館、郵局、墓園 |
| F、F1、Esc | 搜尋建造目錄、說明、返回或取消選取 |
| Ctrl+Z、Ctrl+Y、Ctrl+Shift+Z | 撤銷、重做。拆除高等級分區要在三秒內再次確認 |
| 空白鍵 | 1、2、3、5 倍與暫停。1 倍每 0.9 秒一天，光照獨立循環 |
| 觸控 | 點按、長按後拖曳施工、快速滑動平移、雙指縮放。直式由「更多」及「建造」開啟功能 |

## 保存與遷移

- F5 儲存、F9 讀取目前槽位。一般及沙盒各有三槽。自動存檔預設開啟，城市有異動時每 25 秒、失焦或離開時嘗試儲存。全部槽位皆有檔案時，新城等待手動指定。覆寫前保留先前有效版本為 `.bak`。存檔和偏好只在工作目錄 `saves/` 內。
- 舊版 `town-v1.json` 可從「存讀」載入。持有 Lab 的使用者可將自有 v1 存檔或分享碼放在 `saves/lab.json`，使用「匯入 Lab 城市配置」。可遷移相容的住宅密度及財富、四種交通路線、部分災況、星級、里程碑與市長設定。居民履歷、歷史帳目、政策及自訂目標等未完整還原。匯入後先暫停，不會自動覆寫現有存檔。
- Rust 分享碼採 `GVR2:`，從 `saves/export.txt` 匯出，匯入請放在 `saves/import.txt`。場景編輯器使用 `saves/scenario.json`。請先備份要保留的匯出檔。網頁版無法直接回讀 Rust 格式。

## 測試與素材

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked -- --smoke
cargo run --locked -- --mobile-smoke
cargo run --locked -- --survey
cargo run --locked -- --audio-check
```

兩種畫面回放使用真實 Bevy 視窗，尺寸測試與存檔重開驗證寫在 `target/`。音訊檢查會將原創合成音寫到 `target/aligned/sound-check.wav`，以靜音回呼檢查預設輸出，不錄製其他程式的聲音。更多選項見[重現步驟](docs/verification.md)。

原庫未確認有允許將美術包及網頁程式碼重新公開的授權。本庫不收錄 Lab 圖檔、音檔、內嵌腳本、字型、原版存檔或測試城資料。畫面由 Rust 幾何繪製，音效與旋律由程式合成。展示城只在本機 QA 讀取由原版輸出的地格類型、位置和建物變體編號，再經 Rust 繪製。公開對照圖只包含 Rust 輸出。
