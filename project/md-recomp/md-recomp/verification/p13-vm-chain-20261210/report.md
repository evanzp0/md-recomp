# P13 报告：声音 VM 使能链钉死 + ADR-0027 光栅模型 GPGX 源码级验证

> 日期：2026-12-10（第十七轮 / P13）｜ 输入：v9 dump（仓库 `dump/v9/`，
> 无需用户回传）+ GPGX `system.c`（ekeeke master，逐行比对）+ ROM 反汇编
> （`tools/dis68k.py`）+ 引擎写者 PC 级新探针 `p13_vm_writer_trace`。
> 全程串行前台。数据留存：本目录 `data/`。

## 1. 结论（三句话）

1. **ADR-0035 的四个候选修正点全部证伪**：引擎的 H-int/h_counter 模型
   （ADR-0027）与 GPGX `system_frame_gen` 源码逐行一致（帧首入口检查 /
   VBlank 225-260 不衰减 / 末行 261 重载 / 活动行行首判 0+重载），引擎
   稳态 fire 行 9/19/204 与该模型 + 游戏 reg#10 动态重编程的推演完全
   吻合 —— **光栅链不是分歧源，禁止按候选点修改**。
2. **P12 "引擎 $F510/$F512=0000 / VM 永不运行" 是单字节误读**：$F510/
   $F512 是大端字，低字节在 $F511/$F513。引擎实测 `F50F=01 F510=0004
   F512=0002`（f738-f746 每帧帧末 SNAP），与 GPGX 一致、相位早 1 帧。
   引擎的 VM 使能链是通的。
3. **真正的分歧收窄到 68k 链路时长**：bit6 唯一产生窗口 = 每帧一次的
   09 态 H-int 内 `jsr $32D6`（全 ROM 唯一调用点 $32CA），且要求进入时
   bit7=1；bit7 的存活由 V-int `$2EE4` 写 0x80 与 `$2F6E` clr 的跨度
   决定 —— 引擎链约 76 行完成（f731 链跨帧至 f732 l=39），GPGX 边界值
   （f745 VS=C0 → f746 VS=80）要求其链 ≥242 行或 clr 被跳过。

## 2. 证据链

### 2.1 GPGX system_frame_gen 源码逐行比对（ADR-0035 候选证伪）

GPGX L470-480：帧首 `if(h_counter==0) 触发（不重载）`；L539-570：VBlank
循环**无 H-int 逻辑**；L582：末行 `h_counter = reg[10]` 重载（先于该行
68k）；L643-660：活动行行首 `if(h_counter==0){h_counter=reg[10];触发}else
h_counter--`。与引擎 `system.rs run_line` 四点逐一相同。候选点
(a) VBlank 衰减 —— 两侧都无；(b) 行 223 重载 —— 两侧都无（重载在 261）；
(c) 行 224 入口条件 —— 两侧同为 `h_counter==0`；(d) reg#10 写与重载先后
—— 两侧同为"重载取当时 reg[10]，写在处理器内生效于下一帧"。

### 2.2 引擎稳态 H-int 全回路（写者 PC 级验证，data/p13_vm_writer_trace.txt）

| 帧/行 | 写者 PC | 事件 |
|---|---|---|
| l=9 | FFFFF01A | WRAM B8 态 `addq#2,$F516`（reg#10=0xB8 同时写入）|
| l=19 | — | DF 态（reg#10=0xDF 后**直接 rte，不调 $32D6**）|
| l=204 | FFFFF0AA | 09 态 `bset#0,$F50E`（→0x01）|
| l=204/205 | 003314/00331A/003354 | $32D6 bpl 路径（81→81→80）|
| l=224 | — | V-int（$2F7C 路径：$F510=4、bit6=0）|
| l=225-227 | 003048/003013E区/003074 | $3030/$313E/$3074（$F50F=01 逐帧刷新）|
| l=241 | 003390 | $32D6 尾 bclr#7（音乐链跨 36 行后才到尾）|

### 2.3 VM 使能链（ADR-0036 §2.3 全图，此处只列引擎实测时点）

| 事件 | 引擎 | GPGX（v9 frames f50x 列） |
|---|---|---|
| $F512→0002 | f731 l=246（pc 004520）| span 743 内 |
| $F510→0004 + bset#4/$F6D1 | f732 l=230（pc 0030D4/0030DA）| span 744 内 |
| $F50F→01 | f732 l=232（pc 003074）| span 744 内 |
| 逐帧 $F50F=01 刷新 | f733 起 l≈227 | f745 起 |

f738-f746 SNAP（帧末）：`F50E=00 F50F=01 F510=0004 F512=0002 F514=0002
F6D0=8014 F6D2=8124` 恒定 —— 引擎 VM 层健康运行。

### 2.4 引擎 $2EE4 链的跨帧溢出（bit7 存活窗口的直接测量）

f731 的 V-int 链（$2EE4 写 0x80 @f731 l=224）经 $3030/$46A/$3054/$614/
$2514/busreq/$219AC/$3A2E/音乐链，**$2F6E clr 落在 f732 l=39** —— 链长
约 76 行（≈37k 周期）。因此 f732 l=0-38 窗口 $F50E=0x80（bit7=1），
但该窗口内的 H-int #1/#2（B8/DF 态）**都不调 $32D6**，bit6 无从产生；
l=204 的 09 态进入时 $F50E 已被 l=39 的 clr 清零 → bpl 路径 → 无 bit6。
GPGX f745 VS=C0 要求同样的 clr 不早于 l=204 —— 即 GPGX 链 ≥242 行或
音乐链任务切换跳过 clr。**差异 = 链路时长（busreq 授予延迟 / YM 等待环
(cmp $C00008 读缓冲循环) / 音乐链分支），非光栅模型。**

### 2.5 ready 重合率基线（本轮重测）

| 指标 | P11/P12 存档 | P13 重测 |
|---|---|---|
| 引擎 ready 帧（>f100） | 129 | **129（复现一致）** |
| GPGX ready 帧 | 139 | 139 |
| 最优重合率 | 21.7% @ lag=-19 | **21.7% @ lag=-19（复现一致）** |

数据：`data/p13_ready_rhythm.csv.gz`（60 万行事件流压缩留存）。

## 3. 验收状态

| 指标 | P12 | **P13** | 目标 |
|---|---|---|---|
| ADR-0035 候选点 | 4 个 open | **全部证伪（ADR-0036）** | — |
| ADR-0027 光栅模型 | 嫌疑中 | **GPGX 源码级验证通过** | 一致 |
| $F510/$F512 认知 | "引擎=0000（误读）" | **引擎=0004/0002，与 GPGX 同态** | 一致 |
| bit6 缺失机制 | 未定位到窗口 | **钉死 = 09 态 $32D6 进入时 bit7=0** | 一致 |
| cargo test --workspace | 全绿 | **全绿（本轮零运行时改动）** | 全绿 |
| ready 重合率 | 未重测 | 21.7%（基线复现） | ≥90% |

## 4. P14 工作序（需要用户回传 v10 dump）

1. **用户侧**：BizHawk 运行 `project/md-recomp/bizhawk_p13_vmchain_v10.lua`
   （用法与 v9 完全相同，跑满 f=0..1800 自动停止），回传
   `md_diag_v10_*` 文件。
2. **对拍**：v10 `W_F50E` 写者序列（带 68k PC）↔ 引擎
   `p13_vm_writer_trace` 逐帧对齐 —— 直接读出 GPGX 的 $2EE4/$2F6E/$32DC
   每帧出现行序与帧号，钉死链路时长差。
3. **标定**：按对拍结果定位引擎侧时长短耗点（候选：busreq 授予延迟
   ADR-0031 口径、YM 等待环的 $C00008 读缓冲语义、$2514/$3A2E 音乐链
   分支），每次只改一处，跑 p12_f50e_trace 验证 0x40/0xC0 出现，
   再 p10_ready_rhythm 验证重合率。
4. **回归纪律**：cargo test --workspace + golden（若哈希变 →
   MD_RECOMP_REGEN=1 重固化 + ADR 记录）。

## 5. 产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0036-vm-enable-chain-and-hint-model-verified.md` | 本轮决策（accepted）|
| `docs/adr/adr-0035-f50e-bit6-hint-order.md` | 状态改 superseded（头部注记）|
| `verification/p13-vm-chain-20261210/report.md` | 本报告 |
| `verification/p13-vm-chain-20261210/data/p13_vm_writer_trace.txt` | 引擎 f738-f746 全量 VM 链写者序列 |
| `verification/p13-vm-chain-20261210/data/p13_ready_rhythm.csv.gz` | ready 节奏 1800 帧全量（压缩）|
| `crates/md-runtime/examples/p13_vm_writer_trace.rs` | **新探针**（VM 链写者 PC + 帧末 SNAP）|
| `project/md-recomp/bizhawk_p13_vmchain_v10.lua` | **v10 dump 脚本**（P14 输入，随包交付）|
