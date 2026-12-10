# P6 报告：Z80 驱动真路径攻坚（reset 极性 / ctrl 门 / H-int 模型 / 立即数源 EA）

> 日期：2026-12-09（第六轮 / P6）｜ 方法：v4 dump 逐帧/逐事件对拍 + 引擎探针
> （p6_z80_trace / p6_wram_watch / p6_wram_writers / p6_exc_first /
> p6_illegal_trace / p6_vram_dump）+ ROM 反汇编（capstone + ADR-0012 基址口径
> 手工复核）+ GPGX 源码核对（mem68k.c / system.c / vdp_ctrl.c）。
> 全程串行前台。输入：`rom/md_yuyusfws.BIN`、`dump/md_diag_*`（v4，无新 dump 需求）。

## 1. 结论（一句话）

**Z80 驱动真路径已打通**：四项引擎缺陷（reset 线极性反置 / VDP 控制字寄存器
写判定过宽 / H-int 模型双缺陷 / `<ea>,Dn` 立即数源误判非法）修复后，Z80 驱动
主循环 + 命令处理器全速运行（1800 帧 2400 万条指令、YM 寄存器写 28.7 万次）、
ready $4000 脉冲出现（引擎 e771 起，GPGX g745 起，滞后 26 帧）、`ram_fff563`
六列分歧清零（1091→0 帧）、全程无停机（终点 pc=$303A）。剩余分歧 =
①声音命令链 ~26 帧滞后（$F516 光栅状态机相位）②z80ram_sum ±1（f10 起，
存量）③f8 ready 瞬态（存量，ADR-0015 口径）。

## 2. 四项缺陷与证据链

### 2.1 Z80 reset 线极性反置（ADR-0026，P6 根因十一第一层）

- 引擎探针（p6_z80_trace）：900 帧 Z80 instr=15、`reset_line=true` 恒定；
  握手 trace：f3 $38ACA 写 0x01 后**再无任何 $A11200 写**。
- ROM 反汇编：`$38AA6` 写 0x00（断言）→ 14 NOP → `$38ACA` 写 0x01（**释放，
  驱动引导**）→ `$38AD2` 释放 busreq。真机/GPGX 极性：0x00=断言、0x01=释放
  （Sega 手册 / SGDK / GPGX `gen_zreset_w`）。旧引擎极性反置 → 驱动上传完成
  即被冻结。

### 2.2 VDP 控制字寄存器写判定（ADR-0027 一）

- GPGX `vdp_68k_ctrl_w` 源码：寄存器写判定 `(data & 0xC000) == 0x8000`。
- 旧引擎仅检 bit15：`$3022`（写 $C000，地址设置字）与 `$314C`（写 $C000）
  被误读为 reg#0 := 0 → 每帧清掉 `$470`（$46A 影子回放）置位的 H-int 使能位。
- 修复后逐帧 VdpRegWrite trace：`r0=0x14($470) → r10=0x00($48C) → r10=0x09($315E)`
  三笔，与 GPGX 行为一致。

### 2.3 H-int 模型（ADR-0027 二，P6 根因十一第二层）

- 引擎 reg#0=0x14（IE0 使能）、reg#10=0x09 期间 `hint_fire` 恒 0——旧实现
  两处缺陷：① `line < VINT_LINE` 门使 VBLANK 入口（行 224）永不检查，而
  本 ROM 的使能窗口恰在 V-int ISR 内；② interval==0 当"禁用"（真机/GPGX
  reg#10=0 → 每行）。
- GPGX `system_frame_gen` 源码核对：VBLANK 入口 fire 检查 + 活动行计数
  （归零触发并重载）+ vblank 末行重载 + vblank 其余行不触发。
- 修复后 $FFF000 蹦床（H-int 向量 $70）光栅状态机运行：每帧 reg#10 写
  `$B8 → $DF → 00 → 09`（$F516 自调度 184/223 行间隔），$32D6 管理
  $F50E bit7/bit6 → 主循环 $2F74 bit6 门控声音 VM → $37xxx 命令块 →
  Z80 $1FFE 邮箱 → 驱动 echo $1F2A → ready 脉冲，全链贯通。

### 2.4 `<ea>,Dn` 立即数源误判非法（ADR-0028，P6 根因十一第三层）

- H-int 链激活后声音 VM 首次执行 `$1BE38: ADD.W #$20,D0（$D07C，源 7.4）`
  → exec_dataop `(_,false)` 分支误用 ADR-0025 目的 EA 规则 → vec4 → STOP
  （f1523 实测，p6_illegal_trace 定位 op_pc=$1BE38、saved_pc=$1BE3A）。
- 修复：源分支全接受（GPGX/Musashi 口径——$D08C mode=1 源亦是 ADR-0025
  已验证的 Musashi 宽容形式，PRM 严格口径与之冲突时按项目约定采信 oracle）。

## 3. 修复后对拍结果（headless 1800，oracle 六列）

| 观测 | 引擎（P6） | GPGX | 判定 |
|---|---|---|---|
| ram_fff563 | 0-1800 全一致 | 0-1800 | **分歧清零（P5 为 1091 帧）** |
| ram_fff807 | 0-1800 全一致 | 0-1800 | ✓ |
| $F512=2 装配命令 | e709 | g744 | ✓ 达成（34 帧相位差不变） |
| $F510=4 装配标志 | e710 | g745 | ✓ |
| ready $4000 首脉冲 | **e771** | **g745** | ⚠ 滞后 26 帧（§4） |
| ready 脉冲总数 | 74 帧 | 140 帧 | ⚠ 节奏欠齐（§4） |
| z80ram_sum | f10 起 ±1；f750 起驱动运行态（296,451 vs 313,501） | — | ⚠ 随命令滞后（§4） |
| vec4/停机 | 0 次 / 终点 pc=$303A | 0 次 | ✓ |
| YM 寄存器写 | 287,332 次 | — | ✓ 声音通路激活 |
| M1 基线 frames-600 | **已重固化**（ctrl 门随附，frame 0 起变化） | — | ✓（回归纪律 §5） |

## 4. 遗留与量化（下一轮输入）

1. **声音命令链 ~26 帧滞后（新，最高优先）**：装配 e709 后引擎需 62 帧
   （e771）才发首个命令，GPGX 仅 1 帧（g745）。已定位链条：
   H-int 光栅状态机（$F516 计数 0→2→4→steady）→ $32D6（$F50E bit7@e730、
   bit6 粘滞）→ $2F74 bit6 → $307C → VM。引擎侧 $F516 修复后停在 3
   （0→2→3，而非 0→2→4），且 bit7 首现 e730（装配后 21 帧）vs GPGX
   （装配后 2 帧）。疑点：$F517 字节（$F516 字读低半）在引擎侧有
   $F501 式倒计时交叉写、或 $32D6 steady 分支的 $F500 测试路径在引擎侧
   走偏。**建议下一轮以 $F516/$F500/$F50E 三列逐帧对拍 + 68k 逐指令
   trace（p6_illegal_trace 扩展为全量 trace_instr）钉死首个分歧事件。**
2. **z80ram_sum ±1（存量，f10 起）**：随命令链收敛后复核（P2 报告 §7 遗留 3
   同源）。
3. **f8 ready 瞬态**（存量，GPGX 256 vs 引擎 0）：ADR-0015 口径内，维持。
4. **VRAM 相位对拍（§6.4 执行记录）**：e716 vs g750 逐字节 9,662 字节不同，
   其中 9578 字节为"GPGX 非零/引擎零"、87 字节反向——即引擎**滞后**而非
   内容损坏，与命令链 26 帧滞后同根因。滞后收敛后需重跑（2.2 人工关卡
   前置）。
5. **非阻塞澄清**：VdpRegWrite 事件现携带写者 PC（emit_pc）；`hint_counter`
   字段更名 `h_counter: i32` 并新增 `hint_fire_count/hint_gate_hit/
   hint_gate_blocked` 诊断计数；`TraceKind::Z80Reset` 新增（$A11200 写事件，
   pc=写者指令）。

## 5. 基线与纪律

- M1 基线 frames-600.jsonl **第三次重固化**（首变帧 frame 0——ctrl 门修正
  使 boot 期 $C000/$8000 地址字不再误写 reg#0；旧基线带缺陷引擎）。
  "为什么之前的测试没拦住它"：oracle 六列不覆盖 VDP reg#0/H-int 路径，
  M1 基线只在哈希层敏感——本轮哈希层如实反映并重固化。
- `cargo test --workspace` 96 通过（test_busreq_ports_not_swallowed_by_io
  段 3、test_z80_interleaved_exec_in_release_window 按新极性改写）。
- 回归快照：`verification/p6-hint-z80-20261209/data/oracle_gpgx_vs_engine_p6.txt`
  （列级首分歧：ready_1f2a@f8、z80ram_sum@f10、ram_fff512@f709、
  ram_fff510@f710；ram_fff563/fff807 零分歧）。

## 6. 证据文件

| 文件 | 内容 |
|---|---|
| `data/engine_oracle_final.csv` | P6 最终引擎 oracle CSV（1800 帧） |
| `data/oracle_gpgx_vs_engine_p6.txt` | 六列 diff 摘要（P6 快照） |
| `crates/md-runtime/examples/p6_*.rs` | 本轮探针六件（可对任意帧重跑） |
| `docs/adr/adr-0026/0027/0028` | 三项决策记录 |
| `tools/dis68k.py` | 反汇编（capstone 渲染含 -2 偏差，见 ADR-0012） |

## 7. 本轮无新 dump 需求

v4 数据（md_diag_frames.csv 扩列 + oracle + events 剥离副本）已支撑本轮全部
定位；`$F516` 逐帧相位对齐若下一轮仍无法用现有探针钉死，再出 v5 lua
（在 v3 基础上追加 f516/f500 字列——现 v4 frames.csv 已含 f500 列，
f516 缺，届时补）。
