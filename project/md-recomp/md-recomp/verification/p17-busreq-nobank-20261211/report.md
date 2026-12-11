# P17 报告：链闭合时长标定 + ADR-0039 busreq 不积账 —— 链 372→299 行，写相位对齐

> 日期：2026-12-11（第二十一轮 / P17）｜ 输入：`dump/v12/`（GPGX 基准，
> 含 f744 大链 158 笔 YM 写全序 + R_A01F2A 采样流）+ ROM 反汇编
> （$38B42/$38B9C 握手例程、Z80 驱动 $005D 主循环 / $0120-$017C YM 写段）
> + 新探针 `p17_chain_probe`（周期级）/ `p17_frames_probe`。全程串行前台。
> 数据留存：本目录 `data/`。

## 1. 结论（五句话）

1. **链闭合时长首次精标**：GPGX 大链 = f744 V-int 开（screen 744 l224，
   $2EEA 写 80）→ f745 V-int [4] $2F72 闭 = **恰好 262 行**（P16 的
   "~500 行" 为粗估失准；引擎 "~150 行" 同为粗估）。引擎修复前 = f734
   l224 → f736 l72 = **372 行**（+110）。
2. **每笔写成本分解**（p17_chain_probe 周期级）：基路径 ~420 周期两侧
   同构；引擎忙轮 1.5 次/笔（每笔写前轮询 {1:77, 2:4, 3:5, 4:65, 5:7}，
   60% 轮询抓到 $1F2A=40）vs GPGX 每笔 ~0-1 次 → 引擎 ~858 周期/笔 vs
   GPGX ~600-660。
3. **根因 = busreq 授予期间 z80_debt 照常积账**（ADR-0019 偶然行为）：
   释放窗口内 Z80 以数倍速率补跑、总冲到下一个 $1F2A=40 写点被冻结，
   68k 轮询相位锁定抓忙标。修复（ADR-0039：授予期停摆不积账）后忙轮
   0.49 次/笔、间隔中位数 1004→420。
4. **修复后链 = 299 行（差 +110 → +37）**：大编程 158 笔 f735 l18→l214
   = 196 行与 GPGX ~194 对齐；bit6 C1/C0 = f735 l204/l205 与 GPGX l204
   对齐；剩余 +37 = 链首 +8（H-int#1 行位，需 GPGX 侧证）+ 链尾 +26
   （末笔写→$2F6E 47 行 vs 21 行）+ 链长口径零头。
5. **回归**：cargo test --workspace 全绿（4+1+91+1）；golden 第九次重固化
   （帧 3 起漂移 = 预期传播，instr_count 30656→30681）。8B 请求 f733 l245
   （$02196C 与 GPGX 同指令）、drain 在 H-int#1（f735 l17）验证不变。

## 2. 证据链

### 2.1 GPGX 基准提取（v12 events.csv，脚本 `scripts/p17_gpgx_baseline.py`）

f744（BizHawk 帧 = screen 744 VBLANK + screen 745 活动行）事件序：

- [0]-[3] V-int：$2E74 $1FFF=01 → $2EEA F50E=80（链开）→ $316A F516=00
  → $2FDE $1FFF=00；
- [4] F516=02（H-int bootstrap）→ [5]-[26] gated call：F564=1、F80A/F809、
  **drain 2 笔（27/00）+ 通道装载 6 笔（28/xx）**（轮询 R_A01F2A=00 交错）；
- [27] F516=04（次 H-int bootstrap）→ [30]-[32] 链邮箱命令 FFD=01/FFE=03/
  FFB=00 → [33]-[34] R_A01F2A=03→00 命令握手；
- **[35]-[243] 大编程 158 笔 YM 写**（YM0W@038B90 100 笔 + YM1W@038C00
  58 笔；寄存器 27/28/B0-B5/30-3C/40-8C/A0-A6 编程序），R_A01F2A 采样
  62 次（40 忙 25 / 00 就绪 35 / 03 命令回显 1 / 80 忙标 1）；
- [244] F0B0 F50E=81（H-int#3 bootstrap，screen 745 l204）→ [246] $32E2
  C1 → [248] $330E C0 —— **大编程末笔紧贴 H-int#3**；
- f745 [4] $2F72 F50E=00 —— **链闭合于次屏 V-int**（262 行）。

f745-f747 稳态结构：$316A/$2F72（V-int）→ 8 笔泵写 → F0B0 01（l9）→
$331A 81 / $335A 80（l204-205）→ $3396 00（VBLANK 区）——与引擎稳态
同构（P16 结论保持）。

### 2.2 引擎修复前（data/p17_chain_probe_prefix.csv）

- 链界：f734 l224 V-int（$2EE4 80）→ f736 l72 $2F6E 闭 = 372 行。
- 大编程 158 笔：f735 l18 → f736 l27 = 271 行；间隔 n=157，min=342，
  max=6480，均值 858，中位 1004；双峰 {<500:61, 500-999:12, ≥1000:84}。
- 轮询：POLL 395（259 POLL0 + 151 POLL1... 含跨段），R_1F2A 读值
  {00:158, 40:236, 80:1}；忙轮 237（BUSY0 151 + BUSY1 86）；**BUSY 轮
  成本恒 192 周期**（释放+13 nop 延时+重断言+授予+轮询的 ROM 路径长）。
- Z80 侧 $1F2A 写 1052 笔（zpc=012E/0138 与 016D/0177 成对 40↔00，
  ≈526 次 Z80 YM 写，~69 z80 周期/次）——Z80 驱动在自己每次 $4001 写
  前后置 40（$012D）/清 00（$0137）。

### 2.3 修复后（data/p17_chain_probe_postfix.csv）

| 指标 | 修复前 | 修复后 | GPGX |
|---|---|---|---|
| 链闭合 | f736 l72（372 行） | **f735 l261（299 行）** | f745 [4]（262 行） |
| 大编程 158 笔 | l18→f736 l27（271 行） | **l18→l214（196 行）** | ~194 行 |
| 间隔中位数 | 1004 | **420** | ~600 |
| 忙轮/笔 | 1.5 | **0.49** | ~0-1 |
| 每笔轮询数 | {1:77, 2:4, 3:5, 4:65, 5:7} | **{1:102, 2:31, 3:25}** | — |
| bit6 C1/C0 | f735 l206/l207 | **f735 l204/l205** | f744 l204 |
| 链尾（末笔→闭） | 45 行 | 47 行 | 21 行 |

### 2.4 验证链（串行，全部通过）

1. `p15_song_request`：8B 请求 f733 l245（$F80A=8B @02196C，与 GPGX
   021970 同指令，4 字节钩子口径差）；drain 消费 f735 l17（H-int#1 门控）
   ✓（handoff §6 第 3 条第 1 项）。
2. `p16_hint_probe`：稳态 H-int fire 行 l9/l19/l204 不变；bit6 时间线
   C1/C0 在位 ✓。
3. `p17_frames_probe`（1800 帧，对齐 v12 VE/VS 口径）：ready word
   （$1F2A<<8|$1F2B 大端，v7/v12 同口径）帧界脉冲 = 引擎 206 帧 vs v12
   139 帧，最优重合率 18.4% @ lag=-13（帧采样相位噪声主导；≥90% 目标
   需 v14 逐访问口径数据，见 §4）。
4. `p6_vram_dump` 重跑（ADR-0039 后 VRAM 必然漂移）：f240/f700/f744/
   f750/f760 五快照 VRAM/CRAM/VSRAM 已导出（`data/p17_vram_*.bin`），
   待用户侧 v13 lua 回传后逐字节比对（2.2 人工关卡前置）。
5. `cargo test --workspace`：全绿（4+1+91+1）；golden 第九次重固化。

## 3. 当前量化状态

| 观测 | P16 | **P17** | GPGX v12 |
|---|---|---|---|
| 链闭合时长 | ~150 行（粗估） | **299 行（实测）** | 262 行（实测） |
| 大编程相位 | — | **196 行（对齐）** | ~194 行 |
| 忙轮/笔 | — | 0.49 | ~0-1 |
| bit6 首现 | f735 l206 | **f735 l204** | f744 l204 |
| 游戏时钟 | +5 快 | +9 快（链开 f734↔f744；时钟锚待 P18 精标） | 基准 |
| ready 帧级重合 | 21.7% @lag=-19（v9/v10 口径） | 18.4% @lag=-13（v12 口径，样本 206/139） | — |
| golden | 第八次 | **第九次重固化** | — |

## 4. P18 工作序（串行前台）

1. **用户侧 v14 dump（P18 主前置）**：运行
   `project/md-recomp/bizhawk_p17_z80rhythm_v14.lua`（随包，v12 全钩 +
   Z80 侧 $1F2A/$1F2B/$1FFx 写钩 + $A11100 读写钩 + frames z1f2a/z1f2b
   列 + 720-760 逐帧 Z80 快照），回传 `md_diag_v14_*`。用它能钉死：
   ① GPGX Z80 驱动的 $1F2A 40↔00 切换频率（帧计数）与命令回显节奏；
   ② 每笔 YM 写的授予自旋圈数（窗口帧 743-747 全量）。
2. **链首 +8 行标定**：v14 事件序重映射后确认 GPGX H-int#1 实际行位
   （P16 的 l9 是稳态推导值；大链帧 bootstrap 在 V-int 后立即出现），
   对齐引擎 drain 时点（f735 l17）。
3. **链尾 +26 行标定**：v14 的 Z80 侧 $1F2A/$1FFE 写节奏 + 引擎侧
   p15_instr_trace 跑 f735 l214→l261 窗口，定位 68k 链收尾路径
   （$2F6E 前的最后工作）与 GPGX 差异。
4. **ready ≥90% 攻坚**：v14 逐访问 ready 序列 vs 引擎 p10 READY 行，
   按 P11 §6 口径重算（帧级口径已证是相位噪声主导，样本 206/139）。
5. **游戏时钟精标**：以 v14 事件序重映射 GPGX 锚点（$F500 bit0 音乐链
   开关首写、VM 运行态 $F510/$F512 首帧），重测引擎偏差；若 >3 帧再
   评估引导期 fill 成本 2→2.4 周期/字节（ADR-0038 口径微调，避免盲调）。
6. **回归纪律**：cargo test --workspace + golden（第九次固化为新基线；
   哈希变 → MD_RECOMP_REGEN=1 + ADR）。
7. **验收**：ready ≥90% → VRAM 逐字节比对（用户 v13/v14 回传）→
   2.2 人工关卡前置 → M3 决策点。

## 5. 用户侧请求（P18）

- **主**：BizHawk 运行 `bizhawk_p17_z80rhythm_v14.lua` 到 f1800 自动
  停止，回传全部 `md_diag_v14_*` 文件（frames/events/z80 快照）。
- **可选（VRAM 比对用）**：`bizhawk_p16_vramdump_v13.lua` 仍随包有效
  （快照帧 240/700/744/750/760，输出 `md_diag_v13_*`）；引擎侧同帧
  快照已备好（`verification/p17-.../data/p17_vram_*.bin`），回传后即
  可逐字节比对。
- 不回传也不阻塞引擎侧 2/3/5/6（口径见 §4）。

## 6. 产物

| 文件 | 说明 |
|---|---|
| `verification/p17-busreq-nobank-20261211/report.md` | 本报告 |
| `verification/p17-.../data/p17_chain_probe_prefix.csv` | 修复前周期级轨迹（6825 行） |
| `verification/p17-.../data/p17_chain_probe_postfix.csv` | 修复后周期级轨迹 |
| `verification/p17-.../data/p17_hint_probe_postfix.csv` | H-int/链闭合探针（760 帧） |
| `verification/p17-.../data/p17_song_request_postfix.csv` | 请求链探针 |
| `verification/p17-.../data/p17_ready_rhythm_postfix.csv` | ready 逐行脉冲（900 帧） |
| `verification/p17-.../data/p17_frames_probe_1800.csv` | 帧界快照（对齐 v12 VE/VS 口径） |
| `verification/p17-.../data/p17_vram_*.bin` | 引擎侧 VRAM/CRAM/VSRAM 五快照 |
| `crates/md-runtime/examples/p17_chain_probe.rs` | 新探针：YM 写/轮询/忙轮周期级轨迹 |
| `crates/md-runtime/examples/p17_frames_probe.rs` | 新探针：帧界快照（ready word 口径） |
| `docs/adr/adr-0039-busreq-no-bank-during-grant.md` | **本轮决策（accepted）** |
| `crates/md-runtime/src/system.rs` | ADR-0039 修复本体（z80_debt 守卫） |
| `project/md-recomp/bizhawk_p17_z80rhythm_v14.lua` | **v14 dump 脚本（P18 前置，待用户运行）** |
