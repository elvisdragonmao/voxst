# Voxst

[English](README.md) · **繁體中文** · [期末專題報告](REPORT.md)

Voxst 是在終端機裡玩的多人 3D 方塊遊戲。你可以在 Lua 生成的世界裡飛行、放置和拆除方塊，或和其他玩家一起建造、聊天。客戶端和伺服器都用 Rust 編寫。

## 快速開始

準備好 Git、[Rust stable 與 Cargo](https://rustup.rs/)、C 編譯器和互動式終端機。macOS 可用 `xcode-select --install` 安裝編譯工具。專案會自行編譯 Lua 5.4，不需要另外安裝 Lua。

```sh
git clone https://github.com/elvisdragonmao/voxst.git
cd voxst
cargo run --release
```

已經建置過的話，在專案根目錄直接執行一行就能開啟主選單。

```sh
./target/release/voxst
```

遊戲把材質、五種地形與本機伺服器都打包在 `voxst`。可以只帶這個執行檔到同平台、同架構的電腦，在有寫入權限的目錄執行 `./voxst`。存檔與玩家設定保存在**啟動時的工作目錄**下的 `world/saves/`。要沿用舊進度，請固定從同一個目錄啟動。

## 主選單

用 ↑ ↓ 選擇，Enter 確認，Esc 返回。調整終端機視窗大小時，選單與遊戲會自動重排。

| 選項 | 功能 |
| --- | --- |
| Local worlds | 選擇現有存檔或按 N 建立新世界，使用獨立的本機連接埠 |
| Multiplayer | 輸入 IPv4，例如 `192.168.1.20` 或 `192.168.1.20:46000` |
| Player | 直接輸入名字取代舊名，← → 選擇顏色，Enter 儲存 |
| Controls | 查看按鍵，畫面較小時可上下捲動 |
| Quit | 離開程式 |

角色高兩格。選 Auto 會優先分配尚未使用的顏色，玩家離開後可重用。八色都有人使用時優先分配人數最少的顏色。也可手動選擇同色。姓名與偏好儲存在 `world/saves/.profile`。多人遊戲要同步改名、配色，請使用新版伺服器。

## 操作

| 按鍵 | 功能 |
| --- | --- |
| W / A / S / D | 前進、左移、後退、右移 |
| 空白鍵 / 單引號 `'` | 上升、下降 |
| H / L | 向左、向右看 |
| J / K | 向下、向上看 |
| 1 至 4 | 直接選擇泥土、草地、原木、木板 |
| - / = | 切換上一種、下一種方塊 |
| C / X | 在瞄準的表面放置方塊、拆除瞄準的方塊 |
| M | 開啟地圖選單，按 N 新增地圖 |
| T | 開啟聊天與歷史，Enter 送出，Esc 取消 |
| ↑ ↓ / Page Up、Page Down | 聊天時逐行或分頁捲動 |
| P | 編輯姓名與角色顏色 |
| ? / F1 | 顯示操作說明 |
| Esc | 遊戲中離開當前世界，回主選單 |
| Q | 離開遊戲 |

聊天訊息在畫面上顯示 8 秒，按 T 可回看本次連線最近 200 筆訊息與進出通知。每則最多 256 個字元，可輸入中文、貼上文字。切換世界或離開連線會清除對話。

## 建置與直接連線

```sh
cargo build --release --locked --bins
./target/release/voxst --help
./target/release/server --help
```

建置會在 `target/release/` 產生遊戲 `voxst`、獨立伺服器 `server` 和材質轉換工具 `texture`。傳入遊戲參數會略過主選單，直接加入指定伺服器。命令列指定 localhost 且沒有伺服器時會自動開房。原本的 `build.sh`、`run.sh` 仍可使用。

## 多人連線

在主機上執行以下指令，讓同一個區域網路的玩家加入。伺服器會監聽所有 IPv4 介面，請只在可信任的網路使用。只想在本機測試時，將 `0.0.0.0` 改成 `127.0.0.1`。

```sh
./target/release/server --listen 0.0.0.0 --port 46000 --world world/saves/home.lua
```

其他玩家將範例 IP 換成主機的區網 IPv4 位址。主機上的玩家可以另開終端機執行 `./target/release/voxst --name Alex`。

```sh
./target/release/voxst --server 192.168.1.20 --port 46000 --name Sam
```

玩家名稱請避免空格，最多保留 24 個字元。TCP 負責登入、聊天、方塊和位置同步，UDP 傳送移動與視角。兩者使用同一個連接埠。按 Ctrl+C 停止獨立伺服器。

## 新增與切換地圖

在遊戲裡按 **M**，用 ↑ ↓ 選擇存檔，按 **Enter** 進入。按 **Esc** 返回。聊天時請先關閉輸入框。

要建立新世界，按 **M → N**，輸入 1 到 32 個英文字母、數字、底線或連字號，用 ↑ ↓ 選擇地形，再按 **Enter**。同名存檔不會被覆蓋。

| 地形 | 特色 |
| --- | --- |
| [Hillside cabin](world/cabin.lua) | 起伏的草坡、樹林和木屋，預設世界 `home` 使用這張地圖 |
| [Sky islands](world/sky.lua) | 五座高低不同的浮島，沿著木橋走到瞭望門 |
| [Winding canyon](world/canyon.lua) | 沿蜿蜒的谷底穿過岩層和兩座高架橋 |
| [Volcano](world/crater.lua) | 從南側山口進入火山盆地，沿螺旋踏板爬升 |
| [Flat grassland](world/flat.lua) | 33 × 33 的平坦草地，適合自由建造 |

切換成功後會在本機開啟私人世界，使用系統分配的連接埠。若你原先連到別人的房間，切換只會讓你離開。若你是遊戲內建伺服器的房主，舊房間會關閉。想讓房間持續運作，請另開獨立伺服器。

### 存檔與備份

`world/*.lua` 是地形範例。第一次開啟本機清單會建立 `world/saves/home.lua`，之後可從清單選取這份進度。其他世界可按 M 切換。玩家操作只會追加到對應存檔，整個 `world/saves/` 都由 Git 忽略。備份時複製這個資料夾即可。要匯入舊版進度，請先關閉舊伺服器，將原本的 `world.lua` 複製為 `world/saves/legacy.lua`，再按 M 選取。只載入可信任的 Lua 檔案。

也可以直接指定存檔或範例。指定範例時會使用 `world/saves/` 下同名的副本。其他自訂路徑會直接作為可寫存檔，若不存在則生成平原。每個存檔同時只能由一個新版伺服器開啟。

```sh
./target/release/voxst --world world/sky.lua --port 46100
./target/release/voxst --world world/saves/demo.lua --port 46101
```

### 多房間

`--world` 只在啟動新伺服器時生效。每個房間應使用不同的存檔。以下指令會在本機啟動三間房，連接埠為 46000 到 46002，存檔分別為 `world/saves/room0.lua` 到 `world/saves/room2.lua`。

```sh
cargo build --release --locked --bins
./rooms.sh ./target/release/server 3 46000 127.0.0.1 ./world/saves
```

另開終端機執行 `./target/release/voxst --port 46001` 加入第二間房。回到啟動房間的終端機按 Ctrl+C 可一起關閉。

## 終端機相容性

建議使用支援 24 位元色彩的互動式終端機，視窗至少 80 × 24。遊戲會偵測鍵盤協定，並依終端機回報的像素尺寸調整投影比例。無像素資料時以 10 × 22 字格估算。

- **Ghostty、Kitty、iTerm2**　若終端機回報支援進階鍵盤協定，移動時會追蹤按下與放開事件。選單和聊天使用一般文字輸入。支援焦點通知時，切換視窗會清除按鍵狀態。
- **按鍵卡住或遠端連線異常**　可執行 `VOXST_KEYBOARD=legacy ./target/release/voxst` 跳過進階偵測。相容模式會將每次移動或轉向按鍵保留 90 毫秒。若作業系統首次重複按鍵的延遲較長，長按起始時仍可能短暫停頓。

## 常見問題

- **出現 interactive terminal 或 Device not configured**　請在 Terminal、iTerm2 或 VS Code 整合終端機執行，避免使用只顯示輸出的面板或將遊戲畫面導向檔案。
- **看得到畫面但無法移動**　確認主機的 UDP 連接埠可達。若按住按鍵時移動斷續，請試用支援鍵盤按下和放開事件的終端機。
- **連到錯的地圖**　檢查同一連接埠是否已有伺服器，或改用 `./target/release/voxst --port 46101` 啟動另一個本機世界。

目前執行的伺服器實作在 [src/server.rs](src/server.rs)。根目錄的 `server.c` 是早期實作，Cargo 不會編譯它。
