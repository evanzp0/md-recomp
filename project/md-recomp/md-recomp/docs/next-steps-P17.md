# next-steps-P17（P18 工作序）

> 日期：2026-12-11（P17 轮产出）｜ 输入：v12 dump（GPGX 基准）+ 引擎
> 新探针 p17_chain_probe / p17_frames_probe + ROM 反汇编（Z80 驱动
> $005D/$0120-$017C）。全程串行前台。取代 next-steps-P16.md。

## 一、本轮做了什么

1. **链闭合时长首次精标**：GPGX 262 行（f744 V-int 开 → f745 V-int [4]
   $2F72 闭；P16 的 "~500 行" 与引擎 "~150 行" 均为粗估失准）。引擎
   修复前 372 行（+110）。
2. **逐笔分解**：基路径 ~420 周期两侧同构；引擎忙轮 1.5 次/笔（60%
   轮询抓到 $1F2A=40）→ ~858 周期/笔；GPGX ~600-660。
3. **根因钉死 = busreq 授予期 z80_debt 积账**（ADR-0019 偶然行为）：
   Z80 在释放窗口数倍速补跑、相位锁定停在 $1F2A=40 写点 → 忙轮泛滥。
   **ADR-0039 修复**：授予期停摆不积账（GPGX z80_run 空转消费同口径）。
4. **修复效果**：链 372→299 行；忙轮 0.49 次/笔；大编程相位 196 行
   （GPGX ~194，**对齐**）；bit6 C1/C0 = f735 l204/l205（GPGX l204，
   **对齐**）；间隔中位数 1004→420。
5. **回归**：cargo test 全绿（4+1+91+1）；golden 第九次重固化（帧 3 起
   漂移 = busreq 修正预期传播，instr_count 30656→30681）。
6. **VRAM 引擎侧五快照重导出**（f240/700/744/750/760，ADR-0039 后
   必然漂移），待用户 v13 lua 回传比对。
7. **v14 lua 脚本产出**：Z80 侧 $1F2A/$1F2B/$1FFx 写钩 + $A11100 读写
   钩（授予自旋）+ frames z1f2a/z1f2b 列，P18 主前置。
8. **【第二十二轮追加】v14 实测发现 Z80 域钩全部注册失败**（6 个
   W_Z1FFx/W_Z1F2x 报 "Z80 RAM is not an available scope for
   Genplus-gx"）。BizHawk gpgx64 源码级定位：
   `GPGX_IDebuggable.cs: _memoryCallbacks = new(["M68K BUS"])`
   —— 回调 scope 白名单仅 M68K BUS，且三路回调派发 scope 恒为
   "M68K BUS"（Z80 访存无埋点），与 BizHawk 版本无关。v15 已发布
   （探测 + 自动降级为逐采样变化检测，详见脚本头注）。

## 二、当前量化状态

| 观测 | P16 | **P17** | GPGX v12 |
|---|---|---|---|
| 链闭合 | ~150 行（粗估） | **299 行** | 262 行 |
| 忙轮/笔 | — | 0.49 | ~0-1 |
| 大编程相位 | — | **196 行 ✓** | ~194 行 |
| bit6 首现 | f735 l206 | **f735 l204 ✓** | f744 l204 |
| 链首（开→首写） | — | 55 行（+8） | ~47 行 |
| 链尾（末笔→闭） | — | 47 行（+26） | ~21 行 |
| ready 帧级重合 | 21.7%（v9/v10） | 18.4% @lag=-13（v12 口径） | — |
| 游戏时钟 | +5 快 | +9 快（链开锚；待精标） | 基准 |

## 三、P18 工作序（串行前台）

1. **v15 dump（用户侧，P18 主前置）**：跑
   `bizhawk_p17_z80rhythm_v15.lua` 到 f1800，回传 `md_diag_v15_*`。
   钉死：① GPGX Z80 $1F2A 40↔00 切换频率与回显节奏（W_Z1F2A 事件 +
   frames z1f2a_chg 列；POLL 模式 = 帧级粒度值变化，下界口径）
   ② 每笔 YM 写授予自旋圈数（窗口帧 743-747 R_A11100 全量）。
   注：v14 已实测不可用（Z80 域钩注册被核心拒绝），勿再用。
2. **链首 +8**：v15 事件序确认大链帧 H-int#1 实际行位（bootstrap 紧随
   V-int，P16 l9 为稳态推导）→ 对齐引擎 drain（f735 l17）。
3. **链尾 +26**：v15 Z80 侧节奏 + 引擎 p15_instr_trace f735 l214→l261
   窗口 → 定位 $2F6E 前最后工作（F564 释放/$1FFF 窗口/Z80 完成等待）。
4. **ready ≥90% 攻坚**：v15 逐采样口径（POLL 降级，帧级粒度，为下界）
   vs 引擎 p10 READY 行（帧级口径已证相位噪声主导；若 v15 粒度
   不足，以引擎 p17_chain_probe 周期级轨迹为真值锚定，GPGX 侧仅
   帧级对齐）。
5. **游戏时钟精标**：v15 事件重映射锚点（$F500 bit0 首写、$F510/$F512
   首帧）→ 重测偏差；>3 帧才评估 fill 2→2.4 周期/字节。
6. **回归纪律**：cargo test + golden（第九次固化 = 新基线）。
7. **验收**：ready ≥90% → VRAM 逐字节比对 → 2.2 人工关卡前置 → M3。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0039-busreq-no-bank-during-grant.md` | **本轮决策（accepted）** |
| `verification/p17-busreq-nobank-20261211/report.md` | 本轮报告 |
| `verification/p17-.../data/` | 修复前/后周期级轨迹 + 探针 + VRAM 快照 |
| `crates/md-runtime/examples/p17_chain_probe.rs` | 新探针（周期级） |
| `crates/md-runtime/examples/p17_frames_probe.rs` | 新探针（帧界快照） |
| `crates/md-runtime/src/system.rs` | ADR-0039 修复本体 |
| `project/md-recomp/bizhawk_p17_z80rhythm_v15.lua` | **v15 dump 脚本（P18 主前置，待用户运行；Z80 侧自动降级）** |
| `project/md-recomp/bizhawk_p17_z80rhythm_v14.lua` | v14 脚本（已被 v15 取代：Z80 域钩注册被核心拒绝） |
