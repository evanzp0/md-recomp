# P10 报告：ready 脉冲节奏对拍（v7 dump）+ 声音架构逆向 + ADR-0033

> 日期：2026-12-10（第十轮 / P10）｜ 输入：v7.3 dump（`dump/v7/`，INFO 行
> `script=v7.3` ✓ 有效；`mbus_peek_ram=N` → ym_st68 降级）。方法：Lua
> 同口径事件流镜像探针（自制）+ 逐线中断流探针 + 关键 PC 计数 + Z80
> 驱动反汇编（自制 mini-z80dis）+ Q15 快照差分。全程串行前台。
> 数据留存：本目录 `p10_ready_rhythm.csv`（节奏探针输出）、
> `p10_events.csv`（R_A01F2A/W_A01F2A/ZW 事件流）。

## 1. 结论（一句话）

**ready 节奏分歧的真因不在 68k 侧中断模型（候选③证伪）也不在 YM Timer
模型（候选①证伪——驱动从不使能 Timer），而在声音命令链的驱动-VM 握手：
引擎在 e789 提交 0x80 类初始化命令后 $1FFD=0x80（bit7）永久挂起，VM 提交
门 `tst.b $A01FFD; bmi` 死锁，音符命令（0x03/0x0C）断流，驱动通道处理器
空转，音乐流相位与 GPGX 分叉**（z80ram_sum 尾差 ~30,144；ready 脉冲重合率
15.1% < 验收 90%）。附带成果：声音架构全景逆向（首轮）、ADR-0033（中断
挂起双级化，语义修正）、全套 P10 观测探针。验收未达，P11 按下节继续。

## 2. v7 dump 对拍结果

### 2.1 Q12/Q13：ready 置位/清除与轮询流（两侧同口径）

- INFO 行核对：`script=v7.3` ✓、doms=（9 域，无 Z80 BUS ✓）、
  `mbus=M68K BUS zbus=- zbus_peek_*=-`（GEN 预期 ✓）、**`mbus_peek_ram=N`**
  → ym_st68 不可信 → Q14 降级执行。
- **W_A01F2A：0 条**——68k 全程不写 $A01F2A；ready 清除方 = Z80
  （候选③"68k 清除"证伪）。
- R_A01F2A 重试读流（68k YM 直写例程 $38B56/$38BCE 的就绪轮询）：
  GPGX 1,457 非零 / 引擎 1,344 非零（限流口径）——碰撞率同量级；
  值分布：GPGX 0x40×1218 + **0x03×102 / 0x0C×100 / 0x80×27**（命令
  echo 被重试环采样），引擎 0x40×1333 + 0x01×8（echo 窗口太窄采样不到）。

### 2.2 Q14：YM Timer 证伪 + 分侧计数

- 引擎 1800 帧：**reg#24/25/26/27 恒 0、Timer A/B 溢出计数恒 0**——
  驱动从不使能 YM 定时器；音乐节拍 = DAC 延迟环（LD B,C; DJNZ，
  C=命令字节）纯软件打拍。**候选①（Timer 模型与 MAME 差）证伪**。
- 分侧 YM 写：68k=10,437（GPGX 10,319 ✓）/ Z80=285,082（≈ DAC 流 +
  4 通道字节锁总量）。

### 2.3 Q15：快照差分 + z80ram_sum 双轨

- f733↔e722：**逐字节 0 差异**（驱动代码/状态完全一致——分歧不在代码）。
- f750↔e739 起：差异集中 $0C00-$0D07 音乐缓冲（GPGX 有数据、引擎 0xFF）
  + f1200 快照 ready 字（GPGX=0x40，引擎=0x00）。
- z80ram_sum（lag=0 口径）：一致段 f30-319；音乐期持续分歧，
  终值 GPGX 386,408 vs 引擎 356,264（差 ~30,144）。

### 2.4 Q17：bank

BANK68K 事件 / bank 终态 12 两侧一致（P9 结论保持）。

## 3. 声音架构逆向（本轮首次完成，两侧同代码）

```
V-int $2E5E → bsr $2EA0 → $F510!=0 → $2F74 声音路径（帧例程 $2F42 尾清 $F50E）
  $2F74: bit6($F50E)? → $2FBE: VM $307C；else $2F7C: $3030/$46A/$2FF4/$3054→$3090
  VM($3090 $F512 跳表) → 提交 $376C0-37722（门：tst $1FFD bit7 + $1FFC&$C0 比较）
  → busreq 下写 $1FE6-$1FFE + $1FFD=1
Z80 驱动 $005D-$00D0：邮箱自旋 → echo cmd 到 $1F2A($0064) → $6000 bank×9
  → 清 ready($009F) → 128B 拷贝到 $0C00（每字节自旋 $1FFF==0，$00AE）→ $80($00D0)
音乐引擎 $0100-$01ED：$0C00 逐字节写 DAC($4001)，每字节延迟 LD B,C; DJNZ
4 FM 通道处理器 $02DA/$0346/$0515/$0581：每字节 $1F2A=0x40/0x00 锁；
  尾部 $069D-$06FB 更新 $1FFC/$1FFD/$1F2A
$1FFF 信号量：68k 写 1（V-int $2E6C / H-int 稳态 $3254）与 0（$2FD6 等）；
  Z80 每块拷贝/通道块自旋 $1FFF==0
YM Timer：全程未使能（reg#24-27=0）——节拍纯软件
```

ready 字语义：①分发 echo（命令字节值）②通道字节级锁（0x40/0x00，
~158 次/帧）③$80 完成。VE 口径"脉冲"= 高频锁翻转的混叠。

## 4. 真因链（P11 入口）

1. 引擎邮箱提交：e733/0x03、e747/0x03、e761/0x0C、e782/0x03（正常，
   $06FB 清 $1FFD）→ **e789/0x80**（`$37DF0: move.b #$80,$A01FFD`）。
2. 0x80 类命令走驱动 bit7 路径（$01F0：清邮箱 + $1FFC=($1FFB) + 通道块
   $1FC0-$1FCF 初始化），**不清 $1FFD** → $1FFD=0x80 永久挂起。
3. VM 提交门 `tst.b $A01FFD; bmi $37718`（bit7=skip）→ 永久阻塞 →
   音符命令断流 → 通道处理器空转（70k 锁翻转 = 空转通道字节）→
   $06FB 尾部（唯一 $1FFD 清零点）不再到达——**VM↔驱动握手死锁**。
4. GPGX 同代码流持续（0x03/0x0C echo 200+ 被重试环采样）——其 $1FFD
   bit7 解除机制为 P11 首个任务。
5. 下游：音乐流/缓冲相位分叉（z80ram_sum 尾差；Q15）→ ready 脉冲
   节奏分歧（最优 lag=12 重合 15.1%）。

## 5. ADR-0033（附带修正）

中断挂起双级化（V-int 不覆盖挂起 H-int；deferred + 指令边界 promote）。
本 ROM 装配窗口 deferred 从未置位（fire pending 均在行 224 前消费），
无行为差异；语义对齐真机/GPGX，保留。回归全绿，golden 未变。
（排查笔记：$F516 为 big-endian 字，值=H-int 次数累积（512/1024），
曾误判为 0-4 小状态机。）

## 6. 量化状态与验收

| 观测 | 引擎 | GPGX |
|---|---|---|
| ready 脉冲帧(>f100) | 105 | 139 |
| 最优重合率 | **15.1%（lag=12）** | 验收 ≥90% 未达 |
| 邮箱提交 | 5 后死 | 持续 |
| 68k YM 直写 / Z80 YM 写 | 10,437 / 285,082 | 10,319 / — |

## 7. P11 工作序

见 `docs/next-steps-P10.md` §五（$1FFD 解除链 → 通道状态机对拍 →
ADR-0034 修复 → 回归 → 验收 ≥90%）。

## 8. 产物清单

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0033-int-pending-dual-level.md` | 中断挂起双级化 |
| `docs/next-steps-P10.md` | 本方案（取代 next-steps-P9.md） |
| `crates/md-runtime/examples/p10_ready_rhythm.rs` | 主探针（逐行 ready + 帧计数 + Lua 同口径事件流） |
| `crates/md-runtime/examples/p10_pc_count.rs` / `p10_pending_flow.rs` / `p10_hint_line.rs` | 关键 PC 计数 / 逐线中断流 / 逐线 H-int 状态 |
| `crates/md-runtime/src/system.rs` | ADR-0033 + $A01F2A 读写监视 + 分侧 YM 计数 |
| `crates/md-runtime/src/z80.rs` | Z80 RAM 写监视（wr_mem/write8 双路） |
| `crates/md-runtime/src/ym2612.rs` | ovf/分侧写计数 + Timer 只读访问器 |
| `scripts/z80dis.py`（仓库外 `~/my-project/scripts/`） | 迷你 Z80 反汇编器（本轮逆向用） |
