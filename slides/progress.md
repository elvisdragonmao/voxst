---
marp: true
title: 20_Voxst｜專題進度報告
lang: zh-TW
size: 16:9
style: |
  section {
    --ink: #202331;
    --muted: #555a6b;
    --violet: #533b8d;
    --line: #d9d7e0;
    background: #f8f7f4;
    color: var(--ink);
    font-family: "PingFang TC", "Noto Sans CJK TC", "Microsoft JhengHei", sans-serif;
    font-size: 23px;
    line-height: 1.53;
    align-content: start;
    padding: 61px 76px 54px;
  }
  h1, h2, h3, p, ul, pre, figure { margin: 0; }
  h1 { color: var(--ink); font-size: 46px; line-height: 1.15; letter-spacing: -.025em; }
  h2 { color: var(--ink); font-size: 27px; line-height: 1.25; font-weight: 650; }
  h3 { color: var(--ink); font-size: 22px; line-height: 1.3; font-weight: 650; }
  p, ul { margin-top: 10px; }
  ul { padding-left: 1.2em; }
  li + li { margin-top: 7px; }
  code, pre, .key b, .formula {
    font-family: "SF Mono", Menlo, Consolas, "PingFang TC", monospace;
    font-size: .9em;
  }
  :not(pre) > code { background: #eee9f7; color: #3a286b; padding: .09em .25em; border-radius: 3px; }
  em { font-style: normal; color: var(--violet); }
  section.cover { background: #211935; color: #faf7ff; padding-top: 87px; }
  section.cover h1 { color: #faf7ff; font-size: 88px; line-height: .96; font-weight: 680; margin: 21px 0 11px; }
  section.cover p { color: #e6dcf5; font-size: 24px; margin-top: 14px; }
  .cover-grid { display: grid; grid-template-columns: 398px minmax(0, 1fr); gap: 40px; align-items: center; margin-top: 72px; }
  .cover-grid .group { color: #c8b9e4; font-size: 20px; font-weight: 650; }
  .hero img { display: block; width: 100%; border: 1px solid #8c71ba; }
  .roster { list-style: none; padding: 16px 0 0; margin-top: 26px; border-top: 1px solid #715f91; }
  .roster li { display: grid; grid-template-columns: 5em 1fr; gap: 10px; font-size: 21px; }
  .roster li + li { margin-top: 8px; }
  .roster span + span { color: #d6c8ee; font-variant-numeric: tabular-nums; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 45px; margin-top: 38px; }
  .cols > div { border-top: 2px solid var(--line); padding-top: 19px; }
  .cols h2 + p { margin-top: 14px; }
  .lines { margin-top: 24px; }
  .lines > div { display: grid; grid-template-columns: 165px 1fr; gap: 20px; padding: 15px 0; border-top: 1px solid var(--line); }
  .lines strong { color: var(--violet); }
  .note { color: var(--muted); margin-top: 21px; font-size: 19px; }
  .keyboard { margin-top: 31px; }
  .keyrow { display: grid; grid-template-columns: repeat(60, 1fr); gap: 0; }
  .key {
    grid-column: span 4; min-width: 0; height: 51px; margin: 0 5px 5px 0;
    padding: 6px 4px 4px; display: flex; flex-direction: column; align-items: center;
    justify-content: center; border: 1px solid #dfdce2; border-radius: 6px;
    background: #efedf0; color: #585563; line-height: 1.2;
  }
  .key b { font-size: 20px; font-weight: 650; }
  .key small { font-size: 15px; margin-top: 4px; white-space: nowrap; }
  .key.live { border-color: #9b88ca; color: #362266; background: #e9e0fa; }
  .key.plan { border-color: #488877; color: #174f44; background: #eaf4ef; border-style: dashed; }
  .s5 { grid-column: span 5; } .s6 { grid-column: span 6; } .s7 { grid-column: span 7; }
  .s8 { grid-column: span 8; } .s9 { grid-column: span 9; } .s11 { grid-column: span 11; }
  .s25 { grid-column: span 25; }
  .key-legend { display: flex; gap: 24px; align-items: center; margin-top: 18px; font-size: 17px; }
  .key-legend span { display: inline-flex; align-items: center; gap: 8px; }
  .key-legend i { display: inline-block; width: 15px; height: 15px; border-radius: 4px; background: #e9e0fa; border: 1px solid #9b88ca; }
  .key-legend .planned i { background: #eaf4ef; border: 1px dashed #488877; }
  .shots { display: grid; grid-template-columns: repeat(3, 1fr); gap: 17px; margin-top: 31px; }
  .shots img { width: 100%; display: block; border: 1px solid #aca2bd; }
  figcaption { font-size: 19px; margin-top: 9px; }
  .shots + .lines { margin-top: 24px; font-size: 21px; }
  .pipeline { color: #392b5d; margin-top: 27px; padding: 13px 0; border-block: 2px solid #ad9ec7; font-size: 22px; }
  .wire { border-left: 3px solid #9b83c5; background: #ece7f3; color: #32264b; margin-top: 23px; padding: 11px 16px; white-space: pre-wrap; font-size: 19px; }
  .wire code { font-size: inherit; }
  .intro { max-width: 1000px; margin-top: 24px; font-size: 25px; }
  .shots { margin-top: 23px; }
  .columns-tight { gap: 50px; margin-top: 31px; }
  .label { color: var(--violet); font-size: 18px; font-weight: 650; margin: 19px 0 5px; }
  .block { margin-top: 17px; }
  .block p { margin-top: 5px; }
  .block + .block { padding-top: 17px; border-top: 1px solid var(--line); }
  .compact { font-size: 21px; }
  .sequence { margin-top: 20px; }
  .seq-heading, .seq-group { display: grid; grid-template-columns: 152px 1fr; gap: 36px; }
  .seq-heading { padding-bottom: 7px; font-size: 20px; font-weight: 650; }
  .seq-heading > div { display: flex; justify-content: space-between; padding: 0 5px; }
  .seq-group { border-top: 1px solid var(--line); }
  .seq-group h2 { font-size: 20px; padding-top: 13px; }
  .lifelines { border-inline: 1px solid #ae9cc7; padding: 4px 0 9px; }
  .message { position: relative; margin: 0; padding: 3px 17px 2px; text-align: center; font-size: 18px; line-height: 1.3; }
  .message::after { content: ""; display: block; border-bottom: 1px solid #8068a2; margin: 4px -17px 0; }
  .message::before { content: ""; position: absolute; right: 0; bottom: -1px; border-block: 4px solid transparent; border-left: 8px solid #8068a2; }
  .message.in::before { right: auto; left: 0; border-left: none; border-right: 8px solid #8068a2; }
  .message.udp::after { border-bottom-style: dashed; }
  .seq-note { font-size: 17px; margin: 12px 0 0; color: var(--muted); }
  .allocation { margin-top: 14px; }
  .allocation > div { display: grid; grid-template-columns: 100px 1fr; gap: 14px; padding: 13px 0; border-bottom: 1px solid var(--line); }
  .allocation strong { color: var(--violet); }
  .concurrency { margin-top: 24px; padding-top: 16px; border-top: 2px solid var(--line); }
  .concurrency p { margin-top: 6px; font-size: 20px; }
  .concurrency strong { color: var(--violet); }

---

<!-- _class: cover -->

<div class="cover-grid">
<div>
<div class="group">第 20 組</div>
<h1>Voxst</h1>
<p>A Multiplayer Voxel Sandbox in Terminal</p>
<ul class="roster">
<li><span>簡煦恩</span><span>114550017</span></li>
<li><span>張秩嘉</span><span>114550095</span></li>
<li><span>毛宥鈞</span><span>114550020</span></li>
</ul>
</div>
<figure class="hero"><img src="assets/explore.avif" alt="Voxst 在終端機中的實際畫面"></figure>
</div>

---

# 專題內容

<div class="intro">Voxst 是一款在終端機運行的第一人稱方塊沙盒。玩家用鍵盤探索 3D 場景，並透過準星放置或破壞方塊。</div>

<div class="shots">
<figure><img src="assets/before.avif" alt="初始視角，準星指向原木"><figcaption>初始畫面｜準星指向原木</figcaption></figure>
<figure><img src="assets/placed.avif" alt="按 C 後，準星指向新放置的泥土"><figcaption>C｜在原木前方放置泥土</figcaption></figure>
<figure><img src="assets/removed.avif" alt="按 X 兩次後，正前方的兩個方塊已消失"><figcaption>X × 2｜依序移除泥土與原木</figcaption></figure>
</div>

<div class="lines">
<div><strong>目前進度</strong><span>Rust client 支援單機與多人。已用兩個終端實測同步移動、方塊編輯和聊天。</span></div>
<div><strong>多人模式</strong><span>玩家共用伺服器的世界，重連後會重新取得最新地圖。</span></div>
</div>

---

# 功能與操作

<div class="keyboard">
<div class="keyrow">
<div class="key live s6"><b>Esc</b><small>取消聊天</small></div>
</div>
<div class="keyrow">
<div class="key"><b>&#96;</b></div><div class="key"><b>1</b></div><div class="key"><b>2</b></div><div class="key"><b>3</b></div><div class="key"><b>4</b></div><div class="key"><b>5</b></div><div class="key"><b>6</b></div><div class="key"><b>7</b></div><div class="key"><b>8</b></div><div class="key"><b>9</b></div><div class="key"><b>0</b></div><div class="key live"><b>-</b><small>上一材質</small></div><div class="key live"><b>=</b><small>下一材質</small></div><div class="key s8"><b>Backspace</b></div>
</div>
<div class="keyrow">
<div class="key s6"><b>Tab</b></div><div class="key live"><b>Q</b><small>離開</small></div><div class="key live"><b>W</b><small>前進</small></div><div class="key"><b>E</b></div><div class="key"><b>R</b></div><div class="key live"><b>T</b><small>開啟聊天</small></div><div class="key"><b>Y</b></div><div class="key"><b>U</b></div><div class="key"><b>I</b></div><div class="key"><b>O</b></div><div class="key live"><b>P</b><small>重新連線</small></div><div class="key"><b>[</b></div><div class="key"><b>]</b></div><div class="key s6"><b>\</b></div>
</div>
<div class="keyrow">
<div class="key s7"><b>Caps</b></div><div class="key live"><b>A</b><small>左移</small></div><div class="key live"><b>S</b><small>後退</small></div><div class="key live"><b>D</b><small>右移</small></div><div class="key"><b>F</b></div><div class="key"><b>G</b></div><div class="key live"><b>H</b><small>左看</small></div><div class="key live"><b>J</b><small>下看</small></div><div class="key live"><b>K</b><small>上看</small></div><div class="key live"><b>L</b><small>右看</small></div><div class="key"><b>;</b></div><div class="key live"><b>'</b><small>下降</small></div><div class="key live s9"><b>Enter</b><small>送出聊天</small></div>
</div>
<div class="keyrow">
<div class="key s9"><b>Shift</b></div><div class="key"><b>Z</b></div><div class="key live"><b>X</b><small>破壞方塊</small></div><div class="key live"><b>C</b><small>放置方塊</small></div><div class="key"><b>V</b></div><div class="key"><b>B</b></div><div class="key"><b>N</b></div><div class="key plan"><b>M</b><small>音效靜音</small></div><div class="key"><b>,</b></div><div class="key"><b>.</b></div><div class="key"><b>/</b></div><div class="key s11"><b>Shift</b></div>
</div>
<div class="keyrow">
<div class="key s5"><b>Ctrl</b></div><div class="key s5"><b>Fn</b></div><div class="key s5"><b>Alt</b></div><div class="key s5"><b>Cmd</b></div><div class="key live s25"><b>Space</b><small>上升</small></div><div class="key s5"><b>Cmd</b></div><div class="key s5"><b>Alt</b></div><div class="key s5"><b>Ctrl</b></div>
</div>
</div>

<div class="key-legend"><span><i></i>現行操作，英文字母用小寫</span><span class="planned"><i></i>預定按鍵</span></div>

<div class="note">連線模式提供聊天與重新連線。方塊放置與破壞音效待實作。</div>

---

# 設計架構

<div class="cols columns-tight compact">
<div>

## Rust Client

<div class="label">已完成</div>
<div class="block">
<h3>終端渲染</h3>
<p>CPU 為每個字元格投射射線。連線版沿格線走訪，找到首個方塊後取樣材質，再輸出 ANSI 字元與色彩。</p>
</div>
<div class="block">
<h3>遊戲邏輯</h3>
<p>準星射線找出 5 格內的命中面。多人模式由伺服器確認位置與方塊操作，Client 套用回傳狀態。</p>
</div>

</div>
<div>

## C Server

<div class="label">已完成 v1 · 依課程要求使用 C</div>
<div class="block">
<h3>伺服器端世界狀態（SSOT）</h3>
<p>伺服器維護世界和玩家狀態，統一判定移動、碰撞和方塊編輯，再同步給各端。</p>
</div>
<div class="block">
<h3>地圖生成與保存</h3>
<p>提供固定地圖，保存世界格與版本號。Lua 自訂地形為選用功能，依課程規定啟用。</p>
</div>

</div>
</div>

<div class="pipeline">渲染優化規劃　按畫面列分配 CPU 工作，各執行緒共用唯讀場景，由主執行緒輸出畫面。</div>

<!-- Lua C API：https://www.lua.org/manual/5.4/manual.html#4 -->

---

# 運作與訊息流程

<div class="sequence">
<div class="seq-heading"><span></span><div><span>Rust Client</span><span>C Server</span></div></div>
<div class="seq-group"><h2>加入世界</h2><div class="lifelines">
<div class="message">TCP · HELLO（版本、名稱）</div>
<div class="message in">TCP · WELCOME（session token）→ 世界快照與初始玩家狀態</div>
</div></div>
<div class="seq-group"><h2>玩家移動</h2><div class="lifelines">
<div class="message udp">UDP · INPUT（序號、移動遮罩、視角）</div>
<div class="message in">TCP · PLAYER_STATE（權威位置、已處理的序號）</div>
</div></div>
<div class="seq-group"><h2>方塊編輯</h2><div class="lifelines">
<div class="message">TCP · EDIT_REQUEST（放置或破壞）→ Server 重做射線檢查</div>
<div class="message in">TCP · BLOCK_DELTA（成功時廣播座標、方塊 ID 與新版本）→ EDIT_RESULT</div>
</div></div>
<div class="seq-group"><h2>聊天室</h2><div class="lifelines">
<div class="message">TCP · CHAT_SEND（UTF-8 文字）</div>
<div class="message in">TCP · CHAT_BROADCAST（發話者與訊息）</div>
</div></div>
</div>
<p class="seq-note">Server 以 20 Hz 套用輸入，每 100 ms 回傳玩家狀態。重連時重新取得世界快照。</p>

<pre class="wire"><code>TCP   payload 長度 4 B ｜訊息類型 1 B ｜ payload
UDP   版本 1 B ｜類型 1 B ｜token 16 B ｜序號 4 B ｜移動 1 B ｜視角 4 B</code></pre>

<!-- TCP 與 UDP 傳輸層參考 RFC 9293 和 RFC 8085
https://www.rfc-editor.org/rfc/rfc9293
https://www.rfc-editor.org/rfc/rfc8085
-->

---

# 專題分工與遭遇問題

<div class="cols columns-tight compact">
<div>

## 工作分工

<div class="allocation">
<div><strong>簡煦恩</strong><span>Client 渲染、遊戲邏輯</span></div>
<div><strong>張秩嘉</strong><span>Server</span></div>
<div><strong>毛宥鈞</strong><span>通訊協定、TUI、簡報</span></div>
</div>

</div>
<div>

## 遭遇問題

<div class="block">
<h3>世界占滿視野時，繪製變慢</h3>
<p>單機初版逐塊求交。連線版沿射線走訪方塊格，後續規劃將畫面按列交給 CPU 執行緒。</p>
</div>
<div class="block">
<h3>方塊資料要同時支援查詢和遍歷</h3>
<p>原先用 Vec，編輯時需逐一找座標。改採 IndexMap 以座標查找，渲染時也可遍歷方塊。</p>
</div>

</div>
</div>

<div class="concurrency">
<h2>伺服器多執行緒與請求同步</h2>
<p><strong>目前</strong>　非阻塞 poll 接收多條連線。每 50 ms 先套用最新移動，再依收件順序用最新世界重驗方塊操作。</p>
<p><strong>規劃</strong>　I/O 透過加鎖的有界佇列交接請求。模擬執行緒獨自寫入世界與版本，再由 I/O 廣播快照或差分。</p>
</div>
