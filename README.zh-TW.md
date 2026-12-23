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
| Local worlds | 選擇第一項 **+ New world** 建立世界，或選擇已有的存檔 |
| Listen | 開啟世界前按 Enter 或 ← → 切換是否對外開放，預設關閉 |
| Multiplayer | 輸入 IPv4，例如 `192.168.1.20` 或 `192.168.1.20:46000`。會記住最近成功連線的五個位址，用 ↑ ↓ 選擇，直接輸入數字則取代 |
| Player | 直接輸入名字取代舊名，← → 選擇顏色，Enter 儲存。按 Tab 切到顏色欄後也可用 H、L |
| Quit | 離開程式 |

首頁與選單以遊戲的 ASCII 渲染器呈現浮島。最近連線的位址存放在 `world/saves/.servers`。遊戲上方顯示座標 (x,y,z)、水平角、俯仰角和實測 FPS。按 **?** 或 **F1** 可在世界中央查看說明。Esc 會先關閉說明，再按一次才離開世界。

選單也可用 H、J、K、L 代替方向鍵，輸入名稱或聊天文字時除外。

角色寬 0.6 格、高 1.8 格，可通過一格寬的門。往開口邊緣前進時，若相差在半格內會自動導入。Player 選單會預覽角色顏色與名稱。同一房間出現重名時，伺服器會暫時加上序號，例如 `EM 2`、`EM 3`，不會改寫本機偏好。選 Auto 會優先分配尚未使用的顏色，玩家離開後可重用。八色都有人使用時優先分配人數最少的顏色。也可手動選擇同色。姓名與偏好儲存在 `world/saves/.profile`。多人遊戲要同步改名、配色，請使用新版伺服器。

## 操作

| 按鍵 | 功能 |
| --- | --- |
| W / A / S / D | 前進、左移、後退、右移 |
| 空白鍵 | 上升 |
| Shift / 單引號 `'` | 下降，Shift 的支援情況見終端機說明 |
| H / L | 向左、向右看 |
| J / K | 向下、向上看 |
| 1 至 4 | 直接選擇泥土、草地、原木、木板 |
| - / = | 切換上一種、下一種方塊 |
| C / X | 在瞄準的表面放置方塊、拆除瞄準的方塊 |
| T | 開啟聊天與歷史，Enter 送出，Esc 取消 |
| ↑ ↓ / Page Up、Page Down | 聊天時逐行或分頁捲動 |
| P | 編輯姓名與角色顏色 |
| ? / F1 | 顯示操作說明 |
| Esc | 遊戲中離開當前世界，回主選單 |
| Q | 離開遊戲 |

聊天訊息第 6 秒開始淡出，第 8 秒消失，按 T 可回看本次連線最近 200 筆訊息與進出通知。每則最多 256 個字元，可輸入中文、貼上文字。切換世界或離開連線會清除對話。

## 建置與直接連線

```sh
cargo build --release --locked --bins
./target/release/voxst --help
./target/release/server --help
```

建置會在 `target/release/` 產生遊戲 `voxst`、獨立伺服器 `server` 和材質轉換工具 `texture`。傳入遊戲參數會略過主選單，直接加入指定伺服器。命令列指定 localhost 且沒有伺服器時會自動開房。原本的 `build.sh`、`run.sh` 仍可使用。

## 多人連線

在首頁將 **Listen** 切到 **ON**，再從 **Local worlds** 開啟世界。按 **?** 查看 **Join** 位址，連接埠優先使用 46000，被占用時由系統分配，請其他玩家在 **Multiplayer** 輸入完整位址。開啟時會監聽所有 IPv4 介面，請只在可信任的網路使用。關閉時只允許本機連入。房主離開世界後，內建伺服器也會結束。

若要讓房間持續運作，在主機上啟動獨立伺服器。伺服器會監聽所有 IPv4 介面，請只在可信任的網路使用。只想在本機測試時，將 `0.0.0.0` 改成 `127.0.0.1`。

```sh
./target/release/server --listen 0.0.0.0 --port 46000 --world world/saves/home.lua
```

其他玩家將範例 IP 換成主機的區網 IPv4 位址。主機上的玩家可以另開終端機執行 `./target/release/voxst --name Alex`。

```sh
./target/release/voxst --server 192.168.1.20 --port 46000 --name Sam
```

玩家名稱請避免空格，最多保留 24 個字元。TCP 負責登入、聊天、方塊和位置同步，UDP 傳送移動與視角。兩者使用同一個連接埠。按 Ctrl+C 停止獨立伺服器。

## 新增與切換地圖

遊戲中按 **Esc** 退回首頁，選 **Local worlds**，用 ↑ ↓ 選擇存檔，按 **Enter** 進入。要建立新世界，選清單第一項 **+ New world**，用 ↑ ↓ 選擇地形並按 **Enter**，再沿用預設名稱（`New World`、`New World 2`……）或輸入 1 到 32 個英文字母、數字、空格、底線或連字號。同名存檔不會被覆蓋。

| 地形 | 特色 |
| --- | --- |
| [Hillside cabin](world/cabin.lua) | 起伏的草坡、樹林和木屋，預設世界 `home` 使用這張地圖 |
| [Sky islands](world/sky.lua) | 五座高低不同的浮島，沿著木橋走到瞭望門 |
| [Winding canyon](world/canyon.lua) | 沿蜿蜒的谷底穿過岩層和兩座高架橋 |
| [Volcano](world/crater.lua) | 從南側山口進入火山盆地，沿螺旋踏板爬升 |
| [Flat grassland](world/flat.lua) | 33 × 33 的平坦草地，適合自由建造 |

### 自訂地形

將可信任的 Lua 檔放進 `world/custom/`，例如 `world/custom/island.lua`。重新進入 **+ New world** 就會讀取清單，不用重新編譯。第一行指定顯示名稱，沒有指定時使用檔名。Git 會忽略這個資料夾，建立新世界時會把腳本複製到存檔。

```lua
-- name: 口袋島
for z = -8, 8 do
    for x = -8, 8 do
        if x*x + z*z <= 64 then set(x, 0, z, 2) end
    end
end
```

`set(x, y, z, block)` 的最後一個參數使用 0 移除方塊，1 到 4 依序代表泥土、草地、原木和木板。

### 存檔與備份

`world/*.lua` 是地形範例。第一次開啟本機清單會建立 `world/saves/home.lua`，之後可從清單選取這份進度。玩家操作只會追加到對應存檔，整個 `world/saves/` 都由 Git 忽略。備份時複製這個資料夾即可。要匯入舊版進度，請先關閉舊伺服器，將原本的 `world.lua` 複製為 `world/saves/legacy.lua`，再從 Local worlds 選取。只載入可信任的 Lua 檔案。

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

- **Ghostty、Kitty、iTerm2**　若終端機回報支援進階鍵盤協定，移動時會追蹤按下與放開事件。選單和聊天使用一般文字輸入。支援焦點通知時，切換視窗會清除按鍵狀態。說明面板最後一行會顯示目前是 Full 或 Basic 鍵盤模式。
- **iTerm2**　若顯示 Basic，請開啟 **Settings → Profiles → Keys → General → Apps can change how keys are reported**。
- **用 Shift 下降**　Full 模式可單獨按 Shift。Basic 模式只有搭配移動或轉向鍵時才收得到 Shift，要垂直下降請用 `'`。
- **按鍵卡住或遠端連線異常**　可執行 `VOXST_KEYBOARD=legacy ./target/release/voxst` 跳過進階偵測。相容模式會將每次移動或轉向按鍵保留 90 毫秒。若作業系統首次重複按鍵的延遲較長，長按起始時仍可能短暫停頓。

## 常見問題

- **出現 interactive terminal 或 Device not configured**　請在 Terminal、iTerm2 或 VS Code 整合終端機執行，避免使用只顯示輸出的面板或將遊戲畫面導向檔案。
- **看得到畫面但無法移動**　確認主機的 UDP 連接埠可達。若按住按鍵時移動斷續，請試用支援鍵盤按下和放開事件的終端機。
- **連到錯的地圖**　檢查同一連接埠是否已有伺服器，或改用 `./target/release/voxst --port 46101` 啟動另一個本機世界。

遊戲與 Cargo 使用 [src/server.rs](src/server.rs)。[server.c](server.c) 是協定、碰撞、地形與存檔行為相同的 C 版本，Cargo 不會編譯它。C 版需要 Lua 5.4 以上，同樣支援 `--listen`、`--port` 與 `--world`。請在專案根目錄編譯，內建地形會一併嵌入執行檔。

```sh
cc -O2 server.c -o target/server-c $(pkg-config --cflags --libs lua) -lm
./target/server-c --port 46000
```

在 Debian 或 Ubuntu 上請安裝 `liblua5.4-dev`，並將套件名稱改為 `lua5.4`。
