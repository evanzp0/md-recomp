# next-steps-P10（取代 next-steps-P9.md）

> 日期：2026-12-10（P10 轮产出）｜ 输入：用户 v7.3 dump（`dump/v7/`，
> INFO 行 `script=v7.3`，`mbus_peek_ram=N`——ym_st68 不可信，Q14 按 §4
> 降级为帧级差分 + YM 事件计数）。全程串行前台。

## 一、本轮做了什么

1. **环境恢复**：rsproxy 镜像前台装 rustup（1.29.3/rustc 1.100.1），
   `cargo test --workspace` 基线全绿（91+1 golden）。
2. **v7 对拍**（Q12/Q13/Q14/Q15/Q17 全部落地，详见 verification/p10-ready-rhythm-20261210/report.md）：
   - Q12：ready 置位/清除时刻两侧提取完成；**W_A01F2A 全程 0 条**
     （GPGX 下 68k 从不写 $A01F2A，清除方 = Z80，候选③证伪）。
   - Q14：`mbus_peek_ram=N` → ym_st68 降级；**引擎侧实测 YM Timer A/B
     从未使能（reg#24-27 恒 0、ovf 计数恒 0）——候选①（YM Timer 模型
     差）证伪**：本驱动不用 YM 定时器打拍。
   - Q15：f733↔e722 逐字节 0 差异（驱动代码与状态完全一致）；差异
     集中于 $0C00-$0D07 音乐缓冲（GPGX 有数据、引擎 0xFF）与
     z80ram_sum（lag=0 口径音乐期持续分歧，尾差 ~30,144）。
   - Q17：BANK68K 事件/bank 终态 12 一致。
3. **ADR-0033 实现**：中断挂起双级化（V-int 不再覆盖挂起的 H-int）。
   回归全绿；本 ROM 装配窗口内无行为差异（deferred 从未置位——fire 的
   pending 均在行 224 前消费），语义修正保留。
4. **观测插桩**（全部纯 additions，不影响语义）：YM 分侧写计数 +
   Timer 溢出计数/访问器（ym2612.rs）、$A01F2A 读/写监视 + Z80 RAM
   写监视（system.rs/z80.rs）、`h_counter` 公开。新探针：
   `p10_ready_rhythm`（主探针：逐行 ready + 逐帧计数器 + Lua 同口径
   R_A01F2A/W_A01F2A 事件流）、`p10_pc_count`（关键 PC 计数）、
   `p10_pending_flow`（逐线中断挂起流）等。

## 二、P10 核心结论：声音架构全景图（本轮首次逆向完成）

本 ROM 的声音链（两侧同代码）：

```
68k 主循环 V-int 帧例程 $2E5E → $2EA0（bsr）→ $2F74 声音路径
  → bit6($F50E) 门控 → VM $307C/$3054→$3090（$F512 跳表）
  → 提交点 $376C0-37722（busreq 下写 $1FE6-$1FFE + $1FFD=1）
  → Z80 驱动分发 $005D-$00D0：邮箱自旋 → echo 命令字节到 $1F2A($0064)
    → $6000 bank 写 ×9 → 清 ready($009F) → 128 字节拷贝到 $0C00
      （每字节自旋 $1FFF==0，$00AE）→ $1F2A=$80($00D0)
  → 音乐引擎 = DAC 流（$0100-$01ED 主循环）：$0C00 缓冲逐字节写
    YM DAC 口($4001)，每字节延迟环 LD B,C; DJNZ（C=命令字节=节拍）
  → 4 个 FM 通道处理器（$02DA/$0346/$0515/$0581）：每次通道字节写
    前后写 $1F2A=0x40/0x00（ready 锁），$069D-$06FB 尾部更新
    $1FFC/$1FFD/$1F2A
  → $1FFF 信号量：68k 写 1（V-int $2E6C / H-int 稳态 $3254）与 0
    （$2FD6 等，bit0 门控），Z80 每块拷贝/每通道块自旋 $1FFF==0
  → YM Timer A/B 全程未使能（reg#24-27 恒 0）——音乐节拍纯软件延迟环
```

**ready 字 $1F2A 的语义 = ①分发 echo（命令字节）②每通道字节级 ready 锁
（0x40/0x00，~158 次/帧）③$80=命令完成**。VE 采样口径的"脉冲"=高频
锁翻转的混叠。

## 三、P10 真因定位（P11 入口）：e789 后邮箱命令流死亡

引擎邮箱提交序列（ZW 监视）：e733 cmd=0x03、e747 cmd=0x03、e761 cmd=0x0C、
e782 cmd=0x03（全部正常处理，$06FB 清 $1FFD）、**e789 cmd=0x80
（`$37DF0: move.b #$80,$A01FFD`，bit7 类初始化命令）→ $1FFD=0x80
此后永久置位**（0x80 类命令的驱动处理路径 $01F0-$0240 不清 $1FFD，
通道处理器 $06FB 清除点不再到达）→ **VM 提交门
`tst.b $A01FFD; bmi $37718` 永久阻塞** → 音符命令（0x03/0x0C 类）
不再下发 → 通道处理器空转等待 → 音乐流/缓冲与 GPGX 分叉
（z80ram_sum 尾差 ~30,144；Q15 $0C00 引擎 0xFF）→ ready 脉冲
节奏分歧（重合率 lag=12 最优 15.1%，验收 ≥90% 未达）。

GPGX 侧同代码流持续（重试读中 0x03×102/0x0C×100 echo）——**GPGX 必有
$1FFD bit7 的解除机制（$06FB 尾部 A=0 或 $376E4=1 重写），引擎缺失的
正是这一环**。P11 首个任务：钉死 GPGX 下 $1FFD=0x80 → 清零的触发链
（候选：通道状态机推进到 $06FB 的条件 = $1FC0-$1FCF 通道块状态，
其推进依赖 0x80 初始化写入的参数/音乐数据——与 $1FFF 窗口和 busreq
交错时序的相互作用）。

## 四、当前量化状态（ADR-0033 后）

| 观测 | 引擎 | GPGX(v7) |
|---|---|---|
| ready 脉冲帧数(>f100, VE 口径) | 105 | 139 |
| 最优 lag 重合率 | **15.1%（lag=12）** | — |
| 邮箱提交 | 5（4+1×0x80 后死） | 持续（0x03/0x0C echo 200+） |
| $1FFD 终态 | 0x80（bit7 挂死） | 待 P11 观测 |
| 68k YM 直写 | 10,437 | 10,319 |
| Z80 YM 写 | 285,082 | 不可观测 |
| YM Timer 溢出 | 0（从未使能） | — |
| z80ram_sum 尾差（lag=0） | 356,264 vs 386,408 | — |
| cargo test --workspace | 全绿（golden 未变） | — |

## 五、P11 工作序（串行前台）

1. **$1FFD 解除链钉死**：GPGX 下 $1FFD=0x80 → 0x00 的触发（读 $37B60
   （`tst $1FFD; beq` 分支）、$37DF0 提交点上下文、通道 $069D-$06FB
   尾部条件）；引擎侧加 $1FFD/$1FFC 逐帧快照（沿用 ZW 监视）。
2. **通道状态机对拍**：$1FC0-$1FCF 通道块逐帧（Q15 扩展）+ $0C00 缓冲
   填充节奏；对齐口径用 lag=0（z80ram_sum）+ lag=11（68k 侧）双轨。
3. **修复**（预计 ADR-0034）：按 1/2 结论修引擎侧（候选：0x80 命令的
   处理路径、$1FFF 窗口时序、busreq 交错细节）。
4. **回归纪律**：cargo test --workspace + headless 1800 对拍
   （oracle_gpgx_vs_engine_p9.txt 基线 + z80ram_sum 双轨）。
5. **验收**：ready 脉冲序列 lag 对齐重合率 ≥90%。
6. 收尾：更新 handoff.md → 清理 /tmp/p10* → 打包（不含 rom/、target/）。

## 六、本轮产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0033-int-pending-dual-level.md` | 中断挂起双级化决策 |
| `verification/p10-ready-rhythm-20261210/report.md` | 本轮对拍报告 |
| `crates/md-runtime/examples/p10_ready_rhythm.rs` | 主探针（节奏+事件流） |
| `crates/md-runtime/examples/p10_pc_count.rs` | 关键 PC 计数探针 |
| `crates/md-runtime/examples/p10_pending_flow.rs` | 逐线中断挂起流探针 |
| `crates/md-runtime/examples/p10_hint_line.rs` | 逐线 H-int 状态探针 |
| `crates/md-runtime/src/system.rs` | ADR-0033 + 观测插桩 |
| `crates/md-runtime/src/z80.rs` | RAM 写监视插桩 |
| `crates/md-runtime/src/ym2612.rs` | 分侧计数/Timer 访问器插桩 |
