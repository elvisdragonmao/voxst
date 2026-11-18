# Voxst Server

Voxst 多人連線伺服器使用 C11 與 POSIX sockets，可在 macOS 與 Linux 編譯。封包欄位、訊息方向和範例見 [Voxst 通訊協定 v1](../slides/protocol-v1.md)。

## 編譯與執行

在 repo 根目錄執行：

~~~sh
make -C server
./target/voxst-server/voxst-server
~~~

預設監聽 IPv4 localhost，TCP 46000 接收登入、聊天和方塊編輯並下發權威狀態，UDP 46001 接收移動與視角。課堂區網展示時可用 `--bind` 加指定的區網 IPv4 位址。`--tcp-port` 和 `--udp-port` 可修改連接埠，傳入 0 會由作業系統分配，啟動時印出實際連接埠。可用 Ctrl-C 結束伺服器。

伺服器最多接納 16 人，以 20 Hz 模擬玩家移動，每 100 ms 發出完整玩家狀態。首次加入和重連都會收到目前的世界快照。固定測試場景沿用原有 Rust 單機地圖，包含草地、原木與木板。

## 連接 Rust 遊戲端

保持伺服器運行，在另外兩個終端從 repo 根目錄執行：

~~~sh
cargo run --release -- --connect 127.0.0.1:46000 --name Alice
cargo run --release -- --connect 127.0.0.1:46000 --name Bob
~~~

HUD 會顯示上線人數與世界版本，其他玩家以淺藍色 `@` 出現在場景中。操作鍵沿用單機模式，`T` 開啟聊天，`Enter` 送出，`Esc` 取消，`P` 重新連線並下載完整快照。玩家名稱上限為 24 個 UTF-8 bytes，聊天上限為 256 個 UTF-8 bytes。終端鍵盤輸入靠按鍵重複延續移動，停止輸入後會自動停止。直接執行 `cargo run --release` 可進入單機模式。

## 儲存世界

~~~sh
./target/voxst-server/voxst-server --world ./world.vox
~~~

已有存檔時會載入世界和版本號。首次執行會把固定測試場景存入指定路徑，之後約每秒檢查是否需要寫入，正常關閉時也會保存尚未寫入的編輯。每次寫入使用同目錄的暫存檔與原子更名。伴隨的 `.lock` 檔防止兩個伺服器同時開啟同一路徑；載入失敗時會中止啟動並保留檔案。

檔案格式為 4-byte ASCII `VOXW`、u16 格式版本 1、u64 世界版本號及 131072 bytes 方塊格。整數使用 big-endian，方塊順序沿用 `WORLD_SNAPSHOT`。

## 選用 Lua 地圖生成

若課程允許使用 Lua，可用 Lua 5.4 或更新版本的開發函式庫建置。Linux 預設由 `pkg-config` 查找 `lua5.4`。若使用其他版本，可設定 `LUA_PKG`，或直接提供 `LUA_CFLAGS` 與 `LUA_LIBS`。

~~~sh
make -C server lua
./target/voxst-server/voxst-server-lua --lua server/maps/terrain.lua --seed 42 --world ./terrain.vox
~~~

macOS 使用 Homebrew 的 Lua 時，可直接指定路徑：

~~~sh
lua_prefix=$(brew --prefix lua)
make -C server check-lua LUA_CFLAGS="-I$lua_prefix/include/lua" LUA_LIBS="-L$lua_prefix/lib -llua"
~~~

腳本定義 `generate(seed)`，並呼叫 `set_block(x, y, z, block_id)`。預設 seed 為 0，可指定 0 到 2⁶³−1。X、Z 為 −32 到 31，Y 為 −8 到 23。提供 `AIR`、`DIRT`、`GRASS`、`LOG`、`PLANKS` 常數與 `math` 函式庫。生成器從全空世界開始，啟動時只執行一次。已存在的世界存檔會直接載入。腳本必須由伺服器管理者指定，座標錯誤或執行指令超量會中止啟動。

## 驗證

~~~sh
make -C server check
~~~

C 測試檢查協定欄位、碰撞與射線。Python 3 整合測試在 localhost 對實際 server 建立 TCP 和 UDP 連線，檢查分段訊息、聊天廣播、方塊編輯、重連及移動逾時，並驗證存檔重啟、損壞存檔和同檔鎖定。

執行 `make -C server check-lua` 可加測 Lua 生成結果、seed 重現與腳本錯誤處理。
