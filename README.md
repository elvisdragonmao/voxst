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

兩支腳本都會切換到專案根目錄，傳入的相對路徑也以此為準。直接執行二進位檔時，請從專案根目錄啟動，讓遊戲能讀到 `assets/textures/` 和 `world.lua`。

## 多人連線

在主機上執行以下指令，讓同一個區域網路的玩家加入。伺服器會監聽所有 IPv4 介面，請只在可信任的網路使用。只想在本機測試時，將 `0.0.0.0` 改成 `127.0.0.1`。

```sh
./run.sh server --listen 0.0.0.0 --port 46000 --world world.lua
```

其他玩家將範例 IP 換成主機的區網 IPv4 位址。主機上的玩家可以另開終端機執行 `./run.sh --name Alex`。

```sh
./run.sh --server 192.168.1.20 --port 46000 --name Sam
```

玩家名稱請避免空格，最多保留 24 個字元。TCP 負責登入、聊天、方塊和位置同步，UDP 傳送移動與視角。兩者使用同一個連接埠。按 Ctrl+C 停止獨立伺服器。

### 世界存檔與多房間

伺服器啟動時執行 [world.lua](world.lua)，玩家修改方塊時會把 `set(x, y, z, block)` 追加到檔尾。方塊編號 0 表示移除，1 到 4 依序是泥土、草地、原木和木板。只載入你信任的 Lua 檔案。

想保留原始地圖，可以在啟動前複製一份。直接指定不存在的檔案會生成簡易預設地圖。

```sh
mkdir -p worlds
cp -n world.lua worlds/demo.lua
./run.sh --world worlds/demo.lua --port 46100
```

`--world` 只在啟動新伺服器時生效。每個房間應使用不同的存檔。以下指令會在本機啟動三間房，連接埠為 46000 到 46002，存檔分別為 `worlds/room0.lua` 到 `worlds/room2.lua`。

```sh
./build.sh
./rooms.sh ./target/release/server 3 46000 127.0.0.1 ./worlds
```

另開終端機執行 `./run.sh --port 46001` 加入第二間房。回到啟動房間的終端機按 Ctrl+C 可一起關閉。

## 常見問題

- **出現 interactive terminal 或 Device not configured**　請在 Terminal、iTerm2 或 VS Code 整合終端機執行，避免使用只顯示輸出的面板或將遊戲畫面導向檔案。
- **看得到畫面但無法移動**　確認主機的 UDP 連接埠可達。若按住按鍵時移動斷續，請試用支援鍵盤按下和放開事件的終端機。
- **連到錯的地圖**　檢查同一連接埠是否已有伺服器，或改用 `./run.sh --port 46101` 啟動另一個本機世界。

目前執行的伺服器實作在 [src/server.rs](src/server.rs)。根目錄的 `server.c` 和 `slides/` 保留早期實作與簡報，建置腳本不會用到它們。
