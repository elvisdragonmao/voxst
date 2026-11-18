# Voxst 通訊協定 v1

供後續實作 Rust client 與 C server。驗收範圍為 client 在同一個世界移動、編輯方塊與聊天。伺服器維護唯一的世界與玩家狀態。v1 部署範圍為 localhost 或課堂內網，TCP 與 UDP 均為明文。Session token 用於將 UDP 輸入對應到既有的 TCP 連線。

## 連線與更新頻率

| 項目 | v1 設定 |
| --- | --- |
| TCP | 預設 46000，可設定。登入、方塊編輯、聊天及 server 權威狀態。 |
| UDP | 預設 46001，由 WELCOME 宣告。client 將移動輸入送到 TCP peer 的相同 IP。 |
| 玩家數 | 最多 16 人，每條 TCP 連線對應一名玩家。 |
| 模擬 | Server 每 50 ms 執行一個 tick，每兩個 tick 下發一次玩家快照。 |
| 輸入 | Client 每秒最多送 30 個 UDP 輸入。移動結束時送出移動遮罩為零的狀態。 |

1. Client 建立 TCP 連線，在 10 秒內送出 HELLO。Server 驗證版本與名稱，分配玩家 ID、出生點與從系統隨機來源取得的 16-byte session token。第一版固定地圖沿用單機場景，預設出生點為 (0, 3, 5)，伺服器須選擇有效的空格。
2. Server 在同一個 tick 邊界依序排入 WELCOME、WORLD_SNAPSHOT、初次 PLAYER_STATE，之後該連線進入遊戲中。世界快照的版本與該邊界的地圖一致，後續更新接在初始訊息之後。
3. Client 套用初始快照後，開始送 UDP 輸入及 TCP 遊戲訊息。Server 在 tick 中先套用玩家輸入，再依入列順序處理方塊請求。
4. TCP 斷線時移除玩家並使 token 失效。其他 client 從下一次 PLAYER_STATE 的完整玩家列表得知該玩家離線。重連時建立新 session 並重讀快照。

## 共用編碼

- 整數一律使用固定寬度，多位元組整數使用 big-endian，有號整數採二補數。欄位依表中順序緊密排列，Rust 與 C 逐欄編解碼。
- `str16` 是 `len:u16` 加上 `len` 個 UTF-8 bytes，無結尾 NUL。名稱 1–24 bytes，聊天 1–256 bytes，錯誤文字 0–128 bytes。字串拒絕無效 UTF-8、C0／DEL／C1 控制字元、U+2028 與 U+2029。
- 方塊座標是 `x:i16, y:i16, z:i16`。有效範圍為 X、Z `-32..31`，Y `-8..23`，共 131,072 格。整數座標代表格中心，例如 `(0, 3, 0)` 的 Z 範圍為 `[-0.5, 0.5)`。
- 玩家位置使用 `x:i32, y:i32, z:i32`，單位為千分之一格，取最近整數，正好一半時遠離零。角度用 `yaw:i16, pitch:i16`，單位為百分之一度。Yaw 範圍 `[-18000, 17999]`，pitch 範圍 `[-8900, 8900]`。零視角朝 −Z，正 yaw 向左，正 pitch 向上。
- `block_id:u8` 的 0–4 依序為空氣、泥土、草地、原木、木板。Client 把 1–4 轉為原有程式的方塊索引 0–3。

## TCP 訊息

每則訊息為 `[payload_len:u32][type:u8][payload]`。長度只計算 payload，上限為 262144 bytes。接收端先累積 5-byte header，再等足 payload，依序解出同一次 read 中的每則訊息。傳送端保留尚未寫完的位元組，在 socket 可寫時繼續。每條 TCP 連線的待送佇列限制為 512 KiB，超出時關閉該連線。

| Type | 訊息 | 方向 | Payload 欄位依序排列 |
| --- | --- | --- | --- |
| `0x01` | HELLO | C→S | `version:u16`（`1`）, `name:str16` |
| `0x02` | WELCOME | S→C | `version:u16`（`1`）, `player_id:u32`, `token:[u8;16]`, `tick_hz:u16`（`20`）, `udp_port:u16` |
| `0x03` | WORLD_SNAPSHOT | S→C | `world_rev:u64`, `blocks:[u8;131072]` |
| `0x04` | PLAYER_STATE | S→C | `tick:u32`, `ack_seq:u32`, `count:u16`, 接續 `count` 筆 `Player` |
| `0x05` | 保留 | | |
| `0x06` | EDIT_REQUEST | C→S | `req_id:u32`, `action:u8`, `x:i16`, `y:i16`, `z:i16`, `block_id:u8`, `yaw:i16`, `pitch:i16` |
| `0x07` | EDIT_RESULT | S→C | `req_id:u32`, `result:u8`, `world_rev:u64` |
| `0x08` | BLOCK_DELTA | S→C | `world_rev:u64`, `x:i16`, `y:i16`, `z:i16`, `block_id:u8` |
| `0x09` | CHAT_SEND | C→S | `text:str16` |
| `0x0A` | CHAT_BROADCAST | S→C | `player_id:u32`, `name:str16`, `text:str16` |
| `0x7F` | ERROR | S→C | `code:u16`, `detail:str16` |

`C` 為 client，`S` 為 server。`Player` 為 20 bytes，依序為 `player_id:u32, x:i32, y:i32, z:i32, yaw:i16, pitch:i16`。PLAYER_STATE 是當下全體玩家的清單，按 ID 由小到大排列。`ack_seq` 是該快照收件者最近一次在 tick 中被處理的輸入序號，尚未處理時為 `0`。遇到碰撞的輸入同樣算已處理。玩家 ID 從 1 起，同一 server 行程內依加入順序遞增。`tick` 從 0 起，每 50 ms 加一，以 u32 迴繞。

WORLD_SNAPSHOT 的 payload 固定為 131,080 bytes。方塊序列按 X 最快、Z 其次、Y 最慢排列，索引為 `((y + 8) * 64 + (z + 32)) * 64 + (x + 32)`。新世界的 `world_rev` 為 0，每次成功編輯加 1。Client 只套用下一個連續版本的 BLOCK_DELTA，遇到版本缺口便重連以取得完整快照。玩家快照的 `tick` 與方塊的 `world_rev` 各自獨立。

### 方塊編輯

- `req_id` 從 1 起依請求遞增，同一條連線內不可重用。`action = 1` 表示放置，座標填預計放入的空格，`block_id` 為 1–4。`action = 2` 表示破壞，座標填預計移除的目標格，`block_id` 為 0。
- Server 從當前權威位置依請求內的視角重算 5 格內的中心射線。放置座標必須等於第一個命中格加面法向量，並確認地圖邊界、目標格為空、格內無玩家。破壞座標必須等於第一個命中格。編輯請求自帶視角，可在該 tick 直接判定。
- 成功時更新世界並增加 `world_rev`，先向全體排入 BLOCK_DELTA，再向請求者排入同版本的 EDIT_RESULT。失敗只回 EDIT_RESULT，版本填當下值。Client 收到差分時更新地圖。
- `result` 值為 `0` 成功、`1` 動作／角度／方塊 ID／座標無效、`2` 無命中或超出距離、`3` 目標與 server 射線結果不符、`4` 放置格已佔用或有玩家、`5` 世界版本號已用完。依此順序回傳第一項失敗。

### 聊天與錯誤

- Server 以連線對應的 ID 及名稱組成 CHAT_BROADCAST，向所有玩家發送，包含發話者。
- ERROR 的 `code` 為 `1` 版本不符、`2` 格式錯誤（含未定義 type、長度、字串或重複／倒退的 `req_id`）、`3` 當前連線階段不接受此訊息、`4` 人數已滿或無可用出生點、`5` 方塊請求佇列已滿、`6` 無法分配玩家 ID 或 token。Server 送出 ERROR 後關閉 TCP，無法完成傳輸時直接關閉。Client 遇到不合法的 server frame 時關閉連線並顯示錯誤。

## UDP 移動輸入

每個 datagram 固定 27 bytes，僅由 client 傳給 server。

| Byte offset | 欄位 | 內容 |
| --- | --- | --- |
| 0 | `version:u8` | `1` |
| 1 | `type:u8` | `1`（INPUT） |
| 2–17 | `token:[u8;16]` | WELCOME 取得的 session token |
| 18–21 | `seq:u32` | 同一 session 從 1 開始遞增 |
| 22 | `move_bits:u8` | bits 0–5 依序為前、後、左、右、上、下。bits 6–7 為 0。 |
| 23–24 | `yaw:i16` | 絕對水平視角 |
| 25–26 | `pitch:i16` | 絕對上下視角 |

- Server 靜默丟棄長度、版本、type、token、保留 bit 或角度不合法，以及來源 IP 與對應 TCP peer 不符的 datagram。
- 每個玩家保留最新合法輸入，收到 `seq = 0` 或不大於上一次接納序號時丟棄。每包攜帶完整輸入狀態，遺失的 datagram 不重送。`seq` 和 `req_id` 用完前須重連，新 session 從 1 開始。
- 每個 tick 取最新輸入，更新 `ack_seq` 與視角。距上次接納新輸入達 250 ms 時，清除移動遮罩，保留最後視角與 `ack_seq`。
- 水平方向依 yaw 計算，垂直移動沿世界 Y 軸。相反方向抵消，合成方向非零時正規化，速度為每秒 10 格。以不超過 0.25 格的小段推進，每段依 X、Y、Z 軸逐一檢查目標格。遇到實心格或地圖邊界時擋下該軸。格座標為 `floor(pos + 0.5)`。v1 延續點碰撞與自由升降。
- 終端目前讀取按鍵字元，連線版可用按鍵事件短暫維持移動 bit。Client 第一版直接套用權威位置，之後可用同一個 `ack_seq` 做預測校正。

## 地圖生成與儲存

先由 C 建立固定地圖，讓連線、編輯及重連可獨立驗收。以 `--world PATH` 啟用存檔，格式為 `VOXW`（4 B）、格式版本 `u16`（1）、`world_rev:u64` 與完整方塊格。啟動時載入，執行中定期保存，正常結束時補寫。啟用選用的 Lua 版本時，C 程式在建立新地圖時會呼叫腳本的 `generate(seed)`，並提供校驗座標與方塊 ID 的 `set_block(x, y, z, block_id)`。相同腳本、Lua 版本與 seed 可重建起始地形，已編輯的地圖由存檔恢復。 [Lua C API](https://www.lua.org/manual/5.4/manual.html#4)

## 封包範例

以下為十六進位，豎線隔開 TCP header 與 payload，換行只供閱讀。

**HELLO，版本 1，名稱 `demo`**

```text
00 00 00 08 01 | 00 01 00 04 64 65 6d 6f
```

**UDP INPUT，前進，序號 42，yaw 90.00°，pitch −12.50°**

```text
01 01
00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f
00 00 00 2a 01 23 28 fb 1e
```

**EDIT_REQUEST `req_id = 1`，在 `(0, 3, 1)` 放入泥土，yaw/pitch 為 0**

```text
00 00 00 10 06 | 00 00 00 01 01 00 00 00 03 00 01 01 00 00 00 00
```

**BLOCK_DELTA，世界版本 1，`(0, 3, 1)` 變成泥土**

```text
00 00 00 0f 08 | 00 00 00 00 00 00 00 01 00 00 00 03 00 01 01
```

## 實作驗收

| 情境 | 應觀察到的結果 |
| --- | --- |
| TCP 訊息逐 byte 餵入，或一次餵入多則 | 解析結果與完整 frame 一次送入相同。 |
| UDP 收到 `1 → 3 → 2`，接著停送 | Server 保留序號 3，`ack_seq` 為 3，滿 250 ms 後停止移動。 |
| 兩人同時放置同一格 | 依入列順序驗證，只第一次合法編輯使版本增加。兩人的方塊一致。 |
| A 放置後 B 重連 | B 的完整快照包含該方塊，後續差分從下一版本開始。 |
| 聊天內容為「你好」 | 以 6 bytes 計長度，雙方看到相同文字與發話者。 |

傳輸層參考 [RFC 9293（TCP）](https://www.rfc-editor.org/rfc/rfc9293) 與 [RFC 8085（UDP）](https://www.rfc-editor.org/rfc/rfc8085)。
