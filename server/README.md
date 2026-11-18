# Voxst Server

Voxst 多人連線伺服器使用 C11 與 POSIX sockets，可在 macOS 與 Linux 編譯。封包欄位、訊息方向和範例見 [Voxst 通訊協定 v1](../slides/protocol-v1.md)。

## 編譯與執行

在 repo 根目錄執行：

~~~sh
make -C server
./target/voxst-server/voxst-server
~~~

預設監聽 IPv4 localhost，TCP 46000 接收登入、聊天和方塊編輯並下發權威狀態，UDP 46001 接收移動與視角。課堂區網展示時可用 --bind 加指定的區網 IPv4 位址。--tcp-port 和 --udp-port 可修改連接埠，傳入 0 會由作業系統分配，啟動時印出實際連接埠。可用 Ctrl-C 結束伺服器。

伺服器最多接納 16 人，以 20 Hz 模擬玩家移動，每 100 ms 發出完整玩家狀態。首次加入和重連都會收到目前的世界快照。固定測試場景沿用原有 Rust 單機地圖，包含草地、原木與木板。

## 驗證

~~~sh
make -C server check
~~~

C 測試檢查協定欄位、碰撞與射線。Python 3 整合測試在 localhost 對實際 server 建立 TCP 和 UDP 連線，檢查分段訊息、聊天廣播、方塊編輯、重連與移動逾時。
