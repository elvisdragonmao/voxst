# Voxst

Voxst 是在終端機裡玩的多人 3D 方塊遊戲。你可以在 Lua 生成的世界裡飛行、放置和拆除方塊，或和其他玩家一起建造、聊天。客戶端和伺服器都用 Rust 編寫。

## 快速開始

準備好 Git、[Rust stable 與 Cargo](https://rustup.rs/)、C 編譯器和互動式終端機。macOS 可用 `xcode-select --install` 安裝編譯工具。專案會自行編譯 Lua 5.4，不需要另外安裝 Lua。

```sh
git clone https://github.com/elvisdragonmao/voxst.git
cd voxst
./run.sh
```

第一次執行會下載依賴並編譯 release 版本。遊戲預設連到 `127.0.0.1:46000`。如果本機沒有伺服器，遊戲會自動啟動一個，按 **Q** 離開時也會一併關閉。要讓其他玩家在你離開後繼續玩，請使用下方的獨立伺服器。

## 操作

| 按鍵 | 功能 |
| --- | --- |
| W / A / S / D | 前進、左移、後退、右移 |
| 空白鍵 / 單引號 `'` | 上升、下降 |
| H / L | 向左、向右看 |
| J / K | 向下、向上看 |
| - / = | 切換上一種、下一種方塊 |
| C / X | 在瞄準的表面放置方塊、拆除瞄準的方塊 |
| M | 開啟地圖選單，按 N 新增地圖 |
| T | 開啟聊天，Enter 送出，Esc 取消 |
| Q | 離開遊戲 |

## 建置與執行

```sh
./build.sh
./run.sh --name Em
./run.sh --help
./run.sh server --help
```

`./build.sh` 使用 `cargo build --locked --release --bins`，預設在 `target/release/` 產生遊戲 `voxst`、獨立伺服器 `server` 和材質轉換工具 `texture`。只想玩遊戲時可跳過建置步驟，直接執行 `./run.sh` 或 `cargo run --release`。

兩支腳本都會切換到專案根目錄，傳入的相對路徑也以此為準。直接執行二進位檔時，請從專案根目錄啟動，讓遊戲能讀到 `assets/textures/` 和 `world/`。

## 多人連線

在主機上執行以下指令，讓同一個區域網路的玩家加入。伺服器會監聽所有 IPv4 介面，請只在可信任的網路使用。只想在本機測試時，將 `0.0.0.0` 改成 `127.0.0.1`。

```sh
./run.sh server --listen 0.0.0.0 --port 46000 --world world/saves/home.lua
```

其他玩家將範例 IP 換成主機的區網 IPv4 位址。主機上的玩家可以另開終端機執行 `./run.sh --name Alex`。

```sh
./run.sh --server 192.168.1.20 --port 46000 --name Sam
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

`world/*.lua` 是地形範例。第一次啟動本機遊戲會建立 `world/saves/home.lua`，之後預設載入這份進度。其他世界可按 M 切換。玩家操作只會追加到對應存檔，整個 `world/saves/` 都由 Git 忽略。備份時複製這個資料夾即可。要匯入舊版進度，請先關閉舊伺服器，將原本的 `world.lua` 複製為 `world/saves/legacy.lua`，再按 M 選取。只載入可信任的 Lua 檔案。

也可以直接指定存檔或範例。指定範例時會使用 `world/saves/` 下同名的副本。其他自訂路徑會直接作為可寫存檔，若不存在則生成平原。每個存檔同時只能由一個新版伺服器開啟。

```sh
./run.sh --world world/sky.lua --port 46100
./run.sh --world world/saves/demo.lua --port 46101
```

### 多房間

`--world` 只在啟動新伺服器時生效。每個房間應使用不同的存檔。以下指令會在本機啟動三間房，連接埠為 46000 到 46002，存檔分別為 `world/saves/room0.lua` 到 `world/saves/room2.lua`。

```sh
./build.sh
./rooms.sh ./target/release/server 3 46000 127.0.0.1 ./world/saves
```

另開終端機執行 `./run.sh --port 46001` 加入第二間房。回到啟動房間的終端機按 Ctrl+C 可一起關閉。

## 常見問題

- **出現 interactive terminal 或 Device not configured**　請在 Terminal、iTerm2 或 VS Code 整合終端機執行，避免使用只顯示輸出的面板或將遊戲畫面導向檔案。
- **看得到畫面但無法移動**　確認主機的 UDP 連接埠可達。若按住按鍵時移動斷續，請試用支援鍵盤按下和放開事件的終端機。
- **連到錯的地圖**　檢查同一連接埠是否已有伺服器，或改用 `./run.sh --port 46101` 啟動另一個本機世界。

目前執行的伺服器實作在 [src/server.rs](src/server.rs)。根目錄的 `server.c` 和 `slides/` 保留早期實作與簡報，建置腳本不會用到它們。
