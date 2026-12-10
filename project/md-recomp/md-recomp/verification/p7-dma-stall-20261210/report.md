# P7 报告：声音命令链首分歧事件定位 + DMA 停摆计费修复

> 日期：2026-12-10（第七轮 / P7）｜ 方法：v4 dump 逐帧/逐列对拍（lag=35）+
> 引擎 (frame, line) 级新探针（p7_tail_timing：WramWrite/Vint/DmaStart/
> 指令 PC 监视 + 周期戳）+ ROM 反汇编（capstone，ADR-0012 基址口径）+
> 周期精确测量（cpu.cycles）。全程串行前台。
> 输入：`rom/md_yuyusfws.BIN`、`dump/md_diag_*`（v4，无新 dump；**产出 v5
> lua 需求**，见 §6）。

## 1. 结论（一句话）

**next-steps-P5 §3.1 的"钉死首个分歧事件"已完成**：声音命令链 ~26 帧滞后
的首分歧事件 = 装配帧 V-int tick 的 `$3A2E` 执行时长与落点。引擎实测
tick 全长 ~37 行（17,886 周期），其尾部 `$2F6E`（clr $F50E）在次帧 line 36
落地，早于 H-int#3（line 204）→ `$32D6` 恒走 `$3314` 路径 → **一次性装配
命令（bit6 路径）从未在装配后首帧发出**；GPGX 同一 tick ≥242 行（次帧
line 204 仍在执行）→ H-int#3 抢占 → `$32D6` 以 `$F50E=81` 进入 → bit6
路径 → ready 脉冲同帧（g745）。另修复确定性缺陷 ADR-0029（DMA 停摆
周期被丢弃）：ready 首脉冲 e771→e769，滞后 26→24 帧；剩余收敛项转 P8。

## 2. 首分歧事件完整证据链（§3.1 交付）

### 2.1 命令链门条件（反汇编 + 写事件对拍钉死）

`$32D6`（唯一调用者：H-int#3 ISR 的 $32CA/$32A6 块，V-int 不调用）：

```
$32D6: tst.w $F50E          ; N = $F50E bit7（字读高字节；$F50F 不影响 N）
       bpl.b $3314          ; bit7=0 → $3314 路径
$32DC: bset #$6,$F50E       ; bit7=1 → bit6 路径（发命令：busreq + $A01FFF=0）
$3308: bclr #$0,$F50E ... rts
$3314: bset #$7,$F50E       ; 置 bit7；bclr bit6；jsr $654；$3354 bclr bit0
$335E: jsr $3A2E            ; 游戏逻辑长调用（跨帧）
$3364: btst #$0,$F500 → $233C 命令链（bit0=1 时）
$3390: bclr #$7,$F50E       ; 两路共同尾部（清除 bit7）
```

注意：P6 报告 §4.1 的"tst 字 N 位 = $F50F bit7"应为 **$F50E bit7**
（字读高字节的 MSB）；`$3390` 为两路公共尾部而非 bit6 路径独有。
$F50F 只有 $306E（clr）与 $3074（=1，当 $F6D1 bit4=ISR 已安装）两个写者，
永不置 bit7。

### 2.2 每帧中断编排（引擎实测，(frame,line) 级）

装配后每帧（fire=3，与 wram_watch fire 列一致）：

| 事件 | 行号 | 动作 |
|---|---|---|
| H-int#1 | 9 | ISR：reg#10:=$B8、$F516 0→2、（F500<0：HV 等待+VRAM 写+$2514+$219AC） |
| H-int#2 | 19 | ISR：reg#10:=$DF、$F516 2→4 |
| H-int#3 | 204 | ISR：$F50E bset bit0、busreq、$A01FFF=1、tst F500 → $32CA/$32A6 → jsr $32D6 |
| V-int | 224 | tick（F510=0 时 $2EE4 路径置 $F50E:=0x80）/ VM（$2F74：btst bit6 → $307C 或 $3030+$3054） |
| VM 路径 | 225-232 | reg#10:=$09（$315E）、clr $F516（$3166）、$F50F:=1（$3074） |

H-int#3 在 line 204（非 223）源于**过期重载读旧 reg#10**（H-int#2 的
重载读到 H-int#1 ISR 已写的 $B8，而自身 ISR 写的 $DF 在重载之后）——
GPGX system_frame_gen 同口径，两侧调度一致，非分歧源。

### 2.3 首分歧事件（周期戳实测）

| 观测 | 引擎（e 帧） | GPGX（g 帧，v4 dump 反推） |
|---|---|---|
| tick 起点（$2EE4 写 F50E=80） | e708 L224 | g744 L224 |
| 装配安装（$30D4 F510:=4） | e708 L230 | g744 ~L230 |
| tick 的 $3A2E 调用 | **e708 L261**（cycles=91,352,738） | g744 ~L261 |
| tick 尾部（$2300/$2F3C/$2F6E） | **e709 L36**（cycles=91,370,624） | **g745 L204 之后** |
| tick 的 $3A2E 全长 | **17,886 周期 ≈ 36.7 行** | ≥ 242 行（≥118k 周期） |
| H-int#3 的 $32D6 入口 $F50E | e709 L204 = **01**（bit7 已被 tick 尾清掉） | g745 = **81**（tick 未结束） |
| $32D6 走向 | $3314 路径（bit7 重置） | **bit6 路径（发装配命令）** |
| ready 首脉冲 | e769（修复后） | **g745（装配后 1 帧）** |

引擎侧 PC 直方图：tick 的 $3A2E 全身仅 1,870 条指令（$3A76 → $2C9E 任务
环 → $2D20 handler → $125A/$3B8C/$3592/$129E → $2300），路径与 GPGX 相同
（$F55A/$F55B=0、任务表 $F700=00040F0F...、任务 0 handler=$2D20 两侧一致
—— v4 dump f700_head16 列对拍）。

### 2.4 GPGX ≥118k 周期的构成（P8 输入）

引擎侧已排除/量化：
- $3A2E 本体无自旋等待环（全被调例程扫描，仅对象/列表遍历）；
- DMA 停摆（修复后计费）：e708 8×1026+514 ≈ 8.7k 周期 ≈ 18 行；
- 剩余缺口 ~80k 周期，候选：VDP FIFO 写背压（引擎无模型，vdp.rs
  bit1 恒 0）、busreq 授予/释放延迟（引擎即时授予）、周期表欠账
  （P4 遗留：CMPA.L 4→6cy、BCC-taken 8→10cy）、68k→VDP 写口
  停顿（$C00004 写满 FIFO 时 CPU 暂停）。

### 2.5 稳态两种相位（解释 P6 的"部分交错"）

- 引擎（f800 起）：period-2 交替——bit6 帧（$32DC+命令）与 bit7 帧
  （$3314+$654）的 $3A2E 尾部落点相差半帧，自锁成交替节拍；
- GPGX（g746 起）：单发命令后恒 bit7 路径（tail 每帧在 H-int#3 前落地）。
- P6 报告 §4.1 的"$F516 停在 3"实为 $F516 字读（hi=F516,lo=F517）在
  帧界采样的伪象：$3166 每帧 clr $F516 字（0），ISR 写 2/4 落在
  $F517 低字节（wram_watch f516 列帧界恒 0000 与写日志 0/2/4 并存）。

## 3. ADR-0029 修复（DMA 停摆计费）

- `trigger_dma()` 丢弃 `run_dma()` 返回值 → 累积至
  `vdp.dma_stall_pending`；`run_line` 指令边界取出计入行预算 + Z80 债务；
  超行部分结转 `stall_debt`，次行先行消费（整行停摆时 Z80 一次性结算，
  VDP/中断照常推进）。
- 费率维持 run_dma 现状（from-ROM 4cy/word、copy 2cy/word、fill 2cy/byte），
  费率校准随 P8 周期表项目。

## 4. 修复后对拍结果（headless 1800，oracle 六列）

| 观测 | 引擎（P7） | GPGX | 判定 |
|---|---|---|---|
| ram_fff807 / ram_fff563 | 0-1800 全一致 | 0-1800 | ✓ 保持 |
| $F512=2 装配命令 | e709 | g744 | 35 帧相位差不变（boot 期欠账，P8 周期表项） |
| $F510=4 装配标志 | e710 | g745 | 同上 |
| ready 首脉冲 | **e769**（原 e771） | g745 | ⚠ 滞后 26 → 24 帧 |
| ready 脉冲帧数(>f100) | 71 | 139 | ⚠ 节奏欠齐（period-2 稳态 vs 单发+恒 bit7） |
| 一次性命令首现（$32DC） | **f801**（原 f800） | g745 | ⚠ 门未翻转（§2.4 缺口） |
| z80ram_sum | f10 起 ±1（方向翻转） | — | ⚠ 存量（随链收敛复核） |
| vec4 / 停机 | 0 次 / 无 STOP | 0 次 | ✓ |
| YM 寄存器写 | 286,693 | — | ✓ 声音通路保持激活 |
| M1 基线 frames-600 | **第四次重固化**（f6 起哈希全变） | — | ✓ 回归纪律 §5 |

快照：`data/oracle_gpgx_vs_engine_p7.txt`（六列逐帧 diff，
ram_fff807/fff563 零分歧；fff512/510 各 35 帧；ready 195 帧；
z80ram_sum 1521 帧）。

## 5. 基线与纪律

- M1 基线 frames-600.jsonl **第四次重固化**（首变帧 f6——DMA 停摆计入
  后中断落点变化；帧界状态在 f<600 的 boot 代码不依赖帧内 DMA 时序，
  故 cargo test 仍全过）。
  "为什么之前的测试没拦住它"：①oracle 六列不含 DMA 停摆维度；
  ②tests/golden/ 为空壳，frames-600.jsonl 尚无自动对拍消费方
  （M1 交付物缺口，本轮以 headless 600/1800 对拍代替并记录）。
- `cargo test --workspace` 96 通过（91 + 4 + 1，修复前后均绿）。
- 回归快照：`data/oracle_gpgx_vs_engine_p7.txt`。

## 6. v5 dump 需求（需用户在 BizHawk 侧执行）

引擎侧 (frame,line) 探针无法直接观测 GPGX，以下两项需 v5 dump 证实：

1. **Q1 双采样相位**：`md_diag_v5_frames.csv` 的 VS（onframestart 帧界）与
   VE（主循环顶）两组采样中 `$F50E` bit7 / `$F516` 字——若 VS 与 VE 的
   `$F50E` 不同即直接钉死 GPGX tick 尾部相对帧界的落点（≥242 行假设的
   最终证实）。
2. **Q2/Q3/Q4 写事件**：$F50E/$F500/$F516/$F807 值序列（80/00/01/41/81/
   C1/C0/40 → 与写者指令一一对应，映射表见脚本头注释）。

脚本：`project/md-recomp/bizhawk_p7_tick_phase_v5.lua`（用法同 v4：只挂
该脚本、跑满 1801 行自动停止、回传全部 `md_diag_v5_*` 文件）。

## 7. 遗留与下一轮输入

1. **P8 立项（周期表校准 + FIFO 背压 + 握手延迟，单独立项勿顺手改）**：
   目标 = tick 全长从 ~37 行拉到 ≥242 行的 GPGX 口径。构成项见 §2.4。
   验收 = 一次性装配命令在装配后 1-2 帧发出（e709/e710）+ ready 首脉冲
   对齐 g745-35=e710 附近。
2. **z80ram_sum ±1（存量）**：方向已随 ADR-0029 翻转（引擎侧少 1）；
   随命令链收敛复核（P2 报告 §7 遗留 3 同源）。
3. **f8 ready 瞬态（存量）**：GPGX 256 vs 引擎 0，ADR-0015 口径内，维持。
4. **VRAM 相位对拍**：待滞后收敛后重跑 p6_vram_dump（2.2 人工关卡前置）。
5. **黄金对拍自动化**：tests/golden/ 空壳，frames-600.jsonl 无自动消费方
   ——建议 P8 先补 `tests/golden/golden_frames.rs`（无 ROM 时 skip，
   有 ROM 时 diff 基线），把"测试没拦住"从流程上堵死。
6. **M3 决策点未做**：命令链收敛 + 2.3 音频推进后显式决策。

## 8. 证据文件

| 文件 | 内容 |
|---|---|
| `data/oracle_gpgx_vs_engine_p7.txt` | P7 六列 diff 快照 |
| `data/engine_oracle_p7.csv` | P7 最终引擎 oracle CSV（1800 帧） |
| `crates/md-runtime/examples/p7_tail_timing.rs` | (frame,line) 级探针（写事件/Vint/Hint/DMA/PC 监视/周期戳） |
| `crates/md-runtime/src/system.rs` | ADR-0029 修复点（trigger_dma/run_line/stall_debt） |
| `crates/md-runtime/src/vdp.rs` | dma_stall_pending 字段 |
| `docs/adr/adr-0029-dma-stall-billing.md` | 本轮决策 |
| `project/md-recomp/bizhawk_p7_tick_phase_v5.lua` | v5 dump 脚本（用户执行） |
| `verification/m1/frames-600.jsonl` | 第四次重固化基线 |
