# next-steps-P15（P16 工作序）

> 日期：2026-12-11（P15 轮产出）｜ 输入：v11 dump（仓库 `dump/v11/`，
> 用户已随仓库回传）+ 引擎新探针 `p15_*` + ROM 反汇编。
> 全程串行前台。取代 next-steps-P14.md。

## 一、本轮做了什么

1. **v11 音乐态时间线钉死**：f733 淡出启动（`W_F501=81`、`W_F504=
   0x0200`）→ f740 淡出完成 → f741 停乐（`W_F500=80→00`）→ f743
   VM 起始（`W_F512=02`）→ f744 VM 运行（`W_F514=02`、`W_F510=04`）
   → f765 音乐重启（`W_F501=80`、`W_F500=01`）。按 VM 起始对齐
   （偏移 +12）后，引擎与 GPGX 的停乐/VM 起始相对顺序一致。
2. **大命令落点钉死**：GPGX f744 在 V-int 链内处理邮箱命令 + 158 次
   68k YM 写；引擎对应链在 f733 l=54 结束（92 行），大命令由主循环
   队列调用 `$219F0` 在 f733 l=73 开始（99+65 次，链外）。
3. **根因前移**：引擎 760 帧仅 6 次 `$A01FFE` 写（GPGX 54 次）；
   Z80 驱动 740/760 帧停在 `$005D` 等待 `$1FFE`；ready 非零帧仅 18
   （GPGX 140，从 f8 起）；游戏侧 `$F80A` 仅 8 次写、有效歌曲号仅
   f731 的 0x8B 一次。**bit6 是声音请求链缺失的下游症状**。
4. **回归**：`cargo test --workspace` 全绿（4+1+91+1）；
   `golden_frames_600` 哈希不变；bit6 仍无；ready 重合率按帧最大值
   口径 18 帧 / 33.3% @ lag=21。

## 二、当前量化状态

| 观测 | P14 | **P15** | GPGX v11 |
|---|---|---|---|
| bit6 产生事件 | 未定帧 | **f744 C1@0032E2 / C0@00330E** | 同（已证）|
| 引擎链长 | 92 行 | **92 行（不变）** | ≥242 行 |
| 大命令位置 | 链外 | **链外 f733 l=73 起（队列调用）** | 链内 f744 |
| `$A01FFE` 写（0-760） | 未测 | **6** | 54（0-1800） |
| ready 非零帧 | 129/21.7% @ -19 | **18/33.3% @ 21（帧最大值）** | 140 |
| cargo test --workspace | 全绿 | **全绿** | — |
| 黄金哈希 | 通过 | **不变** | — |

## 三、P16 工作序（串行前台，前置 = 用户回传 v12 dump）

1. **用户侧**：BizHawk 运行
   `project/md-recomp/bizhawk_p15_cmdsource_v12.lua`（v11 全钩 +
   `$F560-$F564` 声音请求门控 + `$F80A/$F809` 命令队列 + 逐帧列），
   回传 `md_diag_v12_*`。
2. **请求链对拍**：v12 `W_F562/W_F80A/W_F809` 写者序列（68k PC +
   帧号）↔ 引擎 `p15_song_request`。判读要点：
   a) GPGX 首次有效请求的帧号与写者 PC；
   b) 引擎对应帧的游戏状态（场景/脚本指针）；
   c) `$F562` 是否被结构体指针写入（静态扫描无果，需 v12 写者 PC）。
3. **修复顺序**：先让引擎在开机后产生与 GPGX 同节拍的声音请求，
   再复核 Z80 命令流/ready 重合率，最后 `p12_f50e_trace` 验证 bit6。
   **不要先改 Z80 队列**——Z80 收到命令后处理正常（游标 ~0x80/帧）。
4. **每次只改一处**，每步 `p15_song_request` 验证请求序列，再
   `p10_ready_rhythm` 验证重合率。
5. **回归纪律**：`cargo test --workspace` + golden；哈希变 →
   `MD_RECOMP_REGEN=1` 重固化 + ADR。
6. **验收**：ready 重合率 ≥90%（P11 §6 口径）→ bit6 出现 →
   装配相位重评 → VRAM 重对拍 → 2.2 人工关卡前置。
7. **收尾**：更新 next-steps-P15/handoff.md → 清理临时文件 → 打包
   `md-recomp/`（**不含 rom/、target/、.git/**）→ 发送下载 → CHAT 详述
   待办与遗留（原始指令第 4 条）。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `verification/p15-v11-cmdphase-20261211/report.md` | 本轮报告 |
| `verification/p15-v11-cmdphase-20261211/data/` | v11 音乐态 + 引擎探针数据 |
| `crates/md-runtime/examples/p15_sound_gate.rs` | **$F560-$F564 门控探针** |
| `crates/md-runtime/examples/p15_channel_probe.rs` | **通道块 + Z80 游标探针** |
| `crates/md-runtime/examples/p15_song_request.rs` | **$F80x 请求链探针** |
| `crates/md-runtime/examples/p15_instr_trace.rs` | **窗口逐指令探针** |
| `project/md-recomp/bizhawk_p15_cmdsource_v12.lua` | **v12 dump 脚本（P16 前置输入）** |
