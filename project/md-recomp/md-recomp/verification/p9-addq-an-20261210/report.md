# P9 报告：ADDQ/SUBQ-on-An 步进翻倍根因修复（ready 链 95 帧延迟归零）

> 日期：2026-12-10（第九轮 / P9）｜ 方法：v6 dump 逐项对拍（Q6/Q7/Q8/Q10）+
> 引擎 WRAM 写监视 PC 归因（p8_state_probe 重跑）+ 逐指令轨迹探针
> （p9_dispatch_trace 自制）+ capstone 指令级语义实证 + Z80 RAM 逐字节对拍
> （p9_z80_dump 自制）。全程串行前台。

## 1. 结论（一句话）

**P9 体机制缺口根因 = 引擎 `exec_group5` 的 ADDQ/SUBQ 寄存器直接（An）分支
把 quick data 乘上了 size 权重（`size*data`），使 `$5048`（ADDQ.W #8,A0）
错加 16、`$5249`（ADDQ.W #1,A1）错加 2**：游戏输入分派循环
`$2CA2-$2D0A` 槽步进翻倍（$F700→$F710→…，跳过全部奇数槽），pad2 命令槽
`$F728` 永不分派 → 通道 1 标志 `$F7D1` 永不置位（GPGX 每帧 bset+bclr
×2）→ Z80 驱动通道 1 音符路径死 → ready 首脉冲 e829（滞后 95 帧）。
修复后 ready 首脉冲 **e736**（GPGX g745，lag=11 对齐期望 e734，残差 2 帧），
装配四列（512/510/807）保持 lag=11 **零分歧**，YM 寄存器写 +15,238（通道 1
真正发声），Z80 bank 首次切换到 $12。附带修复 Z80 块指令 BC=0 下溢 panic
（真实语义 = 0x10000 次）。M1 基线**第六次重固化**，cargo test --workspace
97 项全绿。

## 2. v6 dump 对拍结果（Q6/Q7/Q8/Q10 全部落地）

### 2.1 Q6 任务表：f744 起两侧逐字节一致（候选①证伪）

GPGX v6 `md_diag_v6_lowram_f*.bin` ↔ 引擎 `p8_wram_dump` lag=11 对齐帧
（WRAM $8000-$A000，8KB）：

| 帧 | GPGX slot0 | 引擎 slot0 | 8KB diff |
|---|---|---|---|
| f740↔e729 | fn=$004334 st=10 +$18=FFFF | 空 | 6 字节（G 独有 $4334 任务）|
| f742/743↔e731/732 | **全空** | fn=$44AC st=2/4 | 4-6 字节（时序差）|
| **f744↔e733** | fn=$0044AC st=4 | 同 | **0** |
| f745-750↔e734-739 | 同上 | 同上 | **0** |
| f800↔e789 | slot0 st=8 + 音乐槽 | 同 | 148 字节（音乐数据，下游效应）|

- **装配窗口（f744-750）两侧任务表逐字节一致**：slot0 fn=$0044AC
  param=$0040 state=4 +$10=0001 +$12=000B 完全相同；**GPGX 无额外活跃槽**
  —— P9 候选①（GPGX 侧额外任务槽）**证伪**。
- slot0 状态推进一致：state4（f744-750 挂起）→ state8（f800/e789）。
- f800 音乐槽差异（slot6/16-19/32-35/88-98…）= ready 链节奏分歧的下游
  效应（GPGX g745 起音乐处理，引擎 e736 起，音序位置不同）。
- f740 GPGX 独有任务 fn=$004334（state=10）：引擎 e729 无——装配批次
  （g743/g1171/g1618，见 W_F512 事件）前的过渡任务，引擎侧时序差内
  未观察到，属装配窗口前的次要时序差。

### 2.2 Q7 $F7D1 写者钉死 = 分派循环 bset（经通道 1）

- GPGX：`$F7D1=0x80` 自 f8 起每帧 ~2 次写（bset+bclr RMW），全程 f8-1799。
- 引擎（修复前）：`$F7D1` 仅 boot 3 次（$32C/$2C76/$2C8C），**每帧 0 写**。
- 写者反汇编（引擎 PC 归因）：`$2D20: bset.b #$7,$50(a1)` +
  `$2D26: bclr.b #$6,$50(a1)`——a1=$F780 时写 `$F7D0`，**a1=$F781 时写
  `$F7D1`**。a1 由分派循环的 ADDQ 推进 → 引擎 ADDQ 步进翻倍 →
  a1 从 $F780 直接跳 $F782 → `$F7D1` 成了"永不可达地址"。
- `$F798-$F79B`：两侧每帧写 0（GPGX W_F798/F799 值恒 00）→
  **$44B8 快进检查两侧都不触发**（bit7 恒 0），非分歧源。

### 2.3 Q8 $A060 模式邮箱

GPGX 全程仅 f7 两次写：`0x00` → `0xB7`，此后恒 $B7；装配窗口无写。
引擎侧分派/装配路径同样无 $A060 写（P8 反汇编 $48FA 的 "$A060 设置"
未在运行期触发）。**模式序列两侧一致**，非分歧源。

### 2.4 Q10 VDP 口计数（boot FIFO/DMA 费率标定）

GPGX v6 累计计数（VE 行差分）：boot 头 f0-30 ctrl_w=1033（34.4/帧）、
f30-700 data_w=0（**DMA 不走数据口**）、f300-700 ctrl_w=18,677
（46.7/帧）、稳态 f760-1800 ctrl_w=88/帧 data_w=3.8/帧；全程
data_w=4,092 / ctrl_w=114,000。
装配窗口 Q9：f735-765 共 1,334 条口事件（W_C00004 1260 + W_C00000 43 +
R_C00004 31），f744 单帧 86 条（装配帧 VDP 寄存器设置密集）。
**结论**：boot 期 GPGX VDP 活动以 ctrl 口（DMA 设定）为主，无 data 口
费率异常；剩余 11 帧装配滞后不构成 FIFO 背压重启理由（P8 结论维持）。

### 2.5 z80ram_sum ±1 存量证伪为采样相位差

直接逐字节对拍：GPGX P2 快照 `md_diag_z80_f0010.bin` ↔ 引擎
`p9_z80_dump` e0010 → **0 字节分歧，sum 均 293894**。oracle 列的 ±1
（GPGX 293894 vs 引擎 293895）源于两侧帧界采样点相位差（一帧内 Z80
RAM 变动 ±1 字节的可见性），**非真实状态分歧**。f1750+ 的大差值
（~80k）为音乐期命令队列内容差（ready 链节奏分歧下游），随链收敛复核。

## 3. 根因十证据链（ADDQ-on-An）

1. **异常**（v6 事件）：GPGX `W_F7D1` 2,982 次 vs 引擎 0 次（每帧模式）。
2. **写者 PC**（引擎 p8_state_probe）：`$2D20 bset #$7,$50(a1)` → F7D0
   每帧；F7D1 零写。a1 起点恒 $F780（$2CA6 lea），推进指令 = ADDQ。
3. **反汇编**：`$2CBC: 5048 = ADDQ.W #8,A0`、`$2D44: 5249 =
   ADDQ.W #1,A1`（capstone 实证：ss=01 → W，quick data 即数值）。
4. **逐指令轨迹**（p9_dispatch_trace，钩子覆盖率 100% 实测）：分派循环
   a0 步进 = **$10**（$F700→$F710→$F720→$F730→$F740→$F750，5 槽），
   $F708/$F718/$F728/$F738/$F748 全部跳过；a1 步进 = 2。
5. **槽内容**（引擎 WRAM 快照）：slot0（pad1）= $0004 + slot5 $F728
   （pad2）= $0004，其余 0 —— **cmd 字 $0004 经字节索引表
   `$2CB6: movea.l $2d0c(pc,d0.w)`（扩展字 $0054，scale=×1）命中
   $2D10 → $2D20（bset/bclr = 音符 on 处理器）**。
6. **GPGX 侧印证**：F7D0 ×2/帧 + F7D1 ×2/帧（pad1+pad2 两槽都分派），
   F798 ×1/帧 + **F799 ×1/帧**（= 通道 1 的 $18(a1) 字段，a1=$F781！）
   —— GPGX 每帧处理两个通道，引擎只处理通道 0。
7. **capstone 语义表**（本轮实证，纠正 v4 "引擎 2/GPGX 1" 反向记录）：
   group5 ss=00→B、01→W、10→L、11→Scc/DBcc（无重叠，DBcc 以 EA=Dn
   细分）；**An 直达目标时操作数为长字、quick data 即数值，与尺寸无关**
   （PRM：An 目标全寄存器受影响）。旧实现 `size*data` → B/W 形错 2×。
8. **修复**：`exec_group5` An 分支改 `a ± data`；ss=00+An 组合 ISA 无定义
   （capstone invalid ×5 实测），保留 `ill()`。
9. **连带发现**：Z80 块指令 LDI/CPI/INI/OUTI（及 R 型）`bc -= 1` 在 BC=0
   时下溢 panic——真实语义 BC=0 = 0x10000 次回绕；通道 1 路径首次可达
   后驱动在 z80pc=$0560/$0325/$0560 以 BC=0 发 LDIR（诊断 eprintln 3 次
   实录），改 `wrapping_sub` 修复。
10. **Z80 驱动 boot 状态一致性**：GPGX f0010 ↔ 引擎 e0010 Z80 RAM
    **逐字节一致**（sum 293894）——BC=0 LDIR 两侧同等发生（真实驱动
    行为），非引擎侧分歧。

## 4. 修复后对拍（headless 1800，lag=11）

| 观测 | 引擎 P8 | 引擎 P9 | GPGX v6 | 判定 |
|---|---|---|---|---|
| $F512=2 首帧 | e733 | e733 | g744 | lag=11 保持 ✓ |
| $F510=4 首帧 | e734 | e734 | g745 | lag=11 保持 ✓ |
| f512/510/807 分歧 | 0 | **0** | — | ✓ |
| ready 首脉冲 | e829 | **e736** | g745 | **95 帧延迟归零**（残差 2 帧）✓ |
| ready 脉冲数(>f100) | 67 | 64 | 118 | ⚠ 节奏未收敛（v7 输入）|
| F563 分歧 | 0 | 1（e734 单帧 0x0101 瞬态）| 0 | ⚠ 采样相位类，ADR-0015 口径 |
| YM 寄存器写 | 280,281 | **295,519** | — | +15,238 = 通道 1 发声 ✓ |
| Z80 bank（终态）| 00 | **12** | — | 驱动 bank 窗口首次切换 ✓ |
| Z80 instr | 23,691,598 | 23,662,836 | — | 步进修复 + LDIR 回绕 |
| M1 基线 frames-600 | 第五次 | **第六次重固化** | — | golden 自动护栏 |

快照：`data/oracle_gpgx_vs_engine_p9.txt`（1,695 行：ready 194、
z80ram_sum 1,500（存量 propagation）、f563 1、四列 0）。
逐指令轨迹与 Z80 快照：`data/p9_dispatch_*.csv`、`data/engine_z80_*.bin`。

## 5. 遗留与下一轮输入（P10 候选）

1. **ready 脉冲节奏分歧（最高优先）**：首脉冲已对齐（±2 帧），但后续
   节奏引擎稀疏（64 vs 118，间隔 26/44 帧 vs GPGX 2-13 帧）。已定位
   3 处 BC=0 LDIR（z80pc $0560/$0325，各 1.376M 周期）真实发生；分歧
   主体怀疑 Z80 执行时间分布 / YM Timer A/B 打拍 / ready 清除方
   （68k 侧轮询 vs Z80 自动清）。**需 v7 dump**：
   `bizhawk_p9_ready_train_v7.lua`（已产出，见 §7）——Z80 RAM $1F2A
   写事件（Z80 域钩子）+ YM regs 24-27 逐帧 + Z80 RAM 快照。
2. **f563 单帧瞬态**：引擎 e734 写 0x0101 后即清，GPGX 帧界不可见；
   维持 ADR-0015 口径，随 ready 链收敛复核。
3. **f8 ready 瞬态（存量）**：GPGX 0x100 vs 引擎 0，维持。
4. **装配相位差 11 帧（存量）**：本轮体机制修复未动 boot 期欠账；
   候选①已证伪、②等待/Z80 等待未复现、③模式差已排除——剩余 11 帧
   待 ready 链收敛后重评（可能由 boot 期 DMA 计费/校验和路径残差构成）。
5. **f740 fn=$4334 任务**（GPGX 独有，state=10）：装配批次前过渡任务，
   引擎 e729 未见；低优先，随链收敛自然复核。
6. **z80ram_sum 大差值（f1750+，~80k）**：音乐期命令队列内容差，
   ready 节奏收敛的下游，随链复核。
7. **周期表延伸（P8 遗留）**：字/字节 reg-reg 无标定数据，维持不动。
8. **M3 决策点**：仍未做（2.3 音频推进后显式决策）。

## 6. 证据文件

| 文件 | 内容 |
|---|---|
| `data/oracle_gpgx_vs_engine_p9.txt` | P9 六列 diff 快照（1,695 行）|
| `data/engine_oracle_p9.csv` | P9 引擎 oracle CSV（1800 帧）|
| `data/p9_dispatch_trace_sel.csv` | 分派关键 PC 逐指令轨迹（0..745 帧）|
| `data/p9_dispatch_full_744.csv` | e744 全窗口逐指令轨迹（$2C90-$2DB0）|
| `data/engine_z80_e0010.bin` | 引擎 Z80 RAM 快照（与 GPGX f0010 逐字节一致）|
| `data/engine_z80_e0740.bin` | 引擎 Z80 RAM 快照（音乐启动后）|
| `data/hook_coverage.txt` | trace_instr 钩子覆盖率 100% 实证 |
| `docs/adr/adr-0032-addq-an-quick-data.md` | **本轮决策记录** |
| `crates/md-runtime/src/cpu.rs` | ADR-0032 修复点（exec_group5 An 分支）|
| `crates/md-runtime/src/z80.rs` | BC=0 回绕修复（LDI/CPI/INI/OUTI ×4）|
| `crates/md-runtime/examples/p9_dispatch_trace.rs` | 逐指令轨迹探针 |
| `crates/md-runtime/examples/p9_z80_dump.rs` | Z80 RAM 快照探针 |
| `crates/md-runtime/examples/p9_hook_coverage.rs` | 钩子覆盖率探针 |
| `verification/m1/frames-600.jsonl` | M1 基线第六次重固化 |
| `project/md-recomp/bizhawk_p9_ready_train_v7.lua` | **v7 dump 脚本（用户执行）** |
