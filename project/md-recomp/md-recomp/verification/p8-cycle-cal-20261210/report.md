# P8 报告：v5 对拍钉死 tick 落点 + 周期表/busreq 双校准（装配滞后 35→11 帧）

> 日期：2026-12-10（第八轮 / P8）｜ 方法：v5 dump 逐帧/逐事件对拍（Q1/Q2 相位
> 与写事件解码）+ 引擎 (frame,line) 级探针（p7_tail_timing 复用 + p8 探针族）
> + ROM 反汇编（capstone）+ 校验和周期标定（checksum_probe 计周期版）。
> 全程串行前台。

## 1. 结论（一句话）

**v5 dump 证实 P7 假设**：GPGX 装配 tick 全长 ≥242 行（尾部落点在下一 pass
VBLANK L204-L224 之间），命令在装配帧窗口内由 H-int#3 L204 以 bit7=1 进入
$32D6 bit6 路径发出（g744 事件序 80→81→C1→C0 完整解码）；P8 双校准
（ADR-0030 CMP.L reg-direct LONG 4→6cy + ADR-0031 busreq 授予延迟）回收
boot 期欠账 **~24.6 帧**，装配命令/装配标志相位差 **35 → 11 帧**，lag=11
对齐下 ram_fff512/510/807/563 四列**零分歧**；黄金对拍自动化
（tests/golden/golden_frames.rs）落地，"哈希漂移但 cargo test 全绿"流程缺口
堵死。**剩余缺口 = GPGX 装配 tick 体 ≥231 行 vs 引擎 31 行**：引擎侧已排除
自旋环/VDP 写/FIFO 候选，已锁定装配序列由任务状态机 $44AC 驱动
（state0 写 F512=2），机制定位转 v6 dump（bizhawk_p8_tick_body_v6.lua）。

## 2. v5 对拍结果（GPGX 侧钉死）

### 2.1 Q1 相位双采样 → tick ≥242 行证实

装配窗口（g743-g746）VS/VE 双采样 `$F50E`（VS=帧界，VE=主循环顶）：

| GPGX 帧 | f50e(VS/VE) | 事件序解码 |
|---|---|---|
| g743 | 00/00 | 80($2EE4) → F512=02(**装配命令**) → 00(tail) —— 该 tick 在窗口内完成 |
| **g744** | **C0/C0** | **80($2EE4) → 81(H-int#3 bset bit0) → C1($32DC bit6 路径=发命令) → C0($3308)** —— tick 跨窗口未结束 |
| g745+ | 80/80 | 00(tail) → 01 → 81 → 81 → 80 —— 稳态：tail 先于 H-int#3 落地 |

- **g744 窗口内 H-int#3（L204）以 bit7=1 进入 $32D6 → bit6 路径 → 命令发出**
  （C1），ready 同帧（oracle g745 首脉冲）——P7 假设全部证实。
- g745 起稳态：tail（00）落在 H-int#3（01）之前 → GPGX 装配 tick 全长
  ∈ [242, 262) 行（尾部落点 L204-L224 之间），$3A2E 跨度 ≈ 206-226 行。
- 引擎对照（本轮探针实测）：tick 起点 e732 L224 → 尾 e733 L53 ≈ 95 行，
  $3A2E 体 31 行 / 15,226 周期 / 1,421 条指令。

### 2.2 Q2/Q4 写事件解码（写者映射全对上）

g744 窗口 `80 → 81 → C1 → C0` 逐一对应 `$2EE4`（V-int tick 置 0x80）、
H-int#3 ISR `$32CA`（bset bit0）、`$32DC`（bset bit6=发命令）、`$3308`
（bclr bit0）；稳态 `00 → 01 → 81 → 81 → 80` 对应 tick 尾 `$2F6E`、
H-int#3 bset bit0、`$3314` 路径 bset bit7、重复事件（GPGX RMW 口径）、
下一 tick `$2EE4`。ready 首脉冲 g745、$F512=2 @g743（写事件）/g744（oracle
帧界）、$F510=4 @g744/g745 —— 与 P7 报告数字一致。

### 2.3 存量状态分歧（v4 task dump 逐字节对拍）

GPGX f743 ↔ 引擎 e706（lag=35 口径）：**1360 字节任务区仅 4 字节分歧**：

| 地址 | 引擎 | GPGX | 说明 |
|---|---|---|---|
| $F57D/$F57F | 10 | 08 | $F57C/$F57E 字指针低字节 = 通道数 n：引擎 2、GPGX 1（$1274-$128E 建表循环，boot f3/f9 分歧） |
| $F7D1 | 00 | 80 | GPGX 自 f0009 起置 0x80；引擎 f2 写 0 后**恒 0，无 bit7 写者**（state_probe 全程监视） |

任务表真身在 WRAM $8000-$A000（$8000.W 符号扩展 → $FFFF8000，ADR-0024）。
引擎侧（p8 WRAM 快照）：e707 起 slot0 活跃 = **fn $0044AC / param $0040**；
引擎 low_ram 数组为 ADR-0024 后死代码（本轮已确认并记录）。

## 3. 装配序列机制（本轮新钉死）

反汇编 $0044AC = **装配命令状态机**（任务表 slot0，每 tick 由派发器 $3592
调用一次）：

```
$44AC: move.w $6(a5),d0          ; state 字（slot+6，每 tick +2）
$44B8: OR($F798..$F79B) bit7=1 → state 快进 26（跳过路径）
$44D8: lea $44E0(pc,d0.w),a0 / adda (a0),a0 / jmp (a0)   ; 14 态跳表
state0  ($44FE): jsr $21960（FM 通道寄存去重缓存）→ $FF18→$FF1C 命令交接
                 → $A097=1 → state+2 → ★$4520: move.w #$2,$F512（装配命令）
                 → jsr $3436
state2  ($4520 区域续): $A060(Z80 模式邮箱)设置（$48FA）→ $216F0 读 $A060
                 模式派发 → 通道配置拷贝 $27FF68→$E080（0x40 词）
state4..24: 逐态推进（$4552/$45F4/$4628/...）
```

引擎实测（P8 探针）：slot0 于 e707 注册 → e707 L244 state0 写 F512=2；
GPGX 对应 g743（v5 事件 W_F512=02）——注册时刻对齐（lag 口径内），
后续推进同构。

## 4. P8 双校准（ADR-0030 / ADR-0031）

### 4.1 ADR-0030：CMP.L 寄存器直接 LONG 4→6cy

- P4 嫌疑核对：BCC-taken 已是 10cy、CMPA（sz==3 槽）已是 6+ec；真正欠账
  = CMP（op B）reg-direct（mode 0/1）LONG 形 `4+ec`（应为 6）。
- checksum_probe 计周期版实测：修复前 **22.00 cy/迭代**，修复后
  **24.00 cy/迭代**（= GPGX oracle 24）；校验和 $D13B 不变（纯时序修复）。
- 1,572,608 迭代 × 2cy ≈ 3.145M 周期 ≈ **24.6 帧** boot 欠账回收。

### 4.2 ADR-0031：busreq 授予延迟（挂起至下一 Z80 执行边界）

- boot 上传握手（$38A80-$38A90 `bset #0,$A11100/bne` 自旋）在真机存在
  授予延迟窗口；引擎即时授予使自旋零圈通过。
- 实现：`busreq_write(true)` → 挂起；`apply_busreq_pending()` 于
  run_upto burst 返回后生效；释放立即。`busreq_read()` 挂起期读 1。
- 单元测试同步更新（test_busreq_grant / test_busreq_ports_not_swallowed_by_io）。

### 4.3 修复后对拍（headless 1800，lag=11）

| 观测 | 引擎 P7 | 引擎 P8 | GPGX | 判定 |
|---|---|---|---|---|
| $F512=2 首帧 | e709 | **e733** | g744 | **相位差 35→11** ✓ |
| $F510=4 首帧 | e710 | e734 | g745 | **35→11** ✓ |
| f512/510 分歧帧数 | 各 35 | **0** | — | lag=11 下零分歧 ✓ |
| ram_fff807 / fff563 | 0 | **0** | — | 保持零分歧 ✓ |
| ready 首脉冲 | e769 | e829 | g745 | ⚠ 未收敛（体缺口） |
| ready 脉冲数(>f100) | 71 | 67 | 139 | ⚠ 节奏欠齐 |
| Z80 instr | 23,998,603 | 23,691,598 | — | busreq 延迟效应 |
| YM 寄存器写 | 286,693 | 280,281 | — | 同上 |
| z80ram_sum | 引擎少 1 | **引擎多 1**（439/1790 差 1，290 一致） | — | 存量再翻转，随链复核 |
| M1 基线 frames-600 | 第四次 | **第五次重固化**（f2 起漂移） | — | golden 自动护栏 |

快照：`data/oracle_gpgx_vs_engine_p8.txt`（342 行 diff：ready 192、
z80ram_sum 150、其余四列 0）。

## 5. 剩余缺口分析（P9 输入，v6 dump 依赖）

装配 tick 体：引擎 31 行 vs GPGX ≥231 行（缺口 ~80-90k 周期）。

引擎侧已排除（本轮探针+反汇编证据）：
1. **体自旋环**：1,421 条指令热点 = $3596 派发环×128 + $129E 通道上传×64
   + $2300 命令块——无轮询环；
2. **VDP FIFO 写背压**：体内零 VDP 口写（DMA 全在序言：8×1026cy copy），
   FIFO 模型拉不长体（缺口 ~43cy/指令 级别，费率差解释不了）；
3. **周期表欠账**：体内 CMP.L reg-direct 最多数条，2cy/条 量级不够；
4. **busreq 授予延迟**：体无 $A11100 轮询。

已锁定线索（转 v6 证实）：
- 任务状态机 $44AC 各状态处理器成本（state2 含 $A060 模式派发 + 配置
  拷贝；后续状态未逐一审计）；
- GPGX $F7D1=0x80（f0009 起）与其 $44B8 快进检查（OR $F798..F79B bit7）
  的关系；通道数 n=1 vs n=2 的下游效应；
- Z80 模式邮箱 $A060 的模式值序列（两侧驱动模式是否一致）。

## 6. 遗留与下一轮输入

1. **v6 dump（需用户执行 `bizhawk_p8_tick_body_v6.lua`）**：Q6 任务表
   8KB 快照（f9/740/742-747/750/800）+ Q7 PC 归因写事件（钉 $F7D1=0x80
   写者）+ Q8 $A060 模式邮箱 + Q9 VDP 口窗口事件 + Q10 逐帧 VDP 计数
   （boot FIFO/DMA 费率标定）。
2. **P8 周期表延伸**：CMD.L reg-direct 之外的字/字节 reg-reg 与存储器
   形式无标定数据，维持现状；待 v6 Q10 对拍后再评估。
3. **z80ram_sum ±1（存量）**：方向再翻转（引擎多 1）；随链收敛复核。
4. **f8 ready 瞬态（存量）**：维持 ADR-0015 口径。
5. **VRAM 相位对拍**：待滞后收敛后重跑 p6_vram_dump。
6. **M3 决策点**：命令链收敛 + 2.3 音频推进后显式决策。

## 7. 证据文件

| 文件 | 内容 |
|---|---|
| `data/oracle_gpgx_vs_engine_p8.txt` | P8 六列 diff 快照（342 行） |
| `data/engine_oracle_p8.csv` | P8 引擎 oracle CSV（1800 帧） |
| `docs/adr/adr-0030-cmp-long-cycle-calibration.md` | 周期表校准决策 |
| `docs/adr/adr-0031-busreq-grant-delay.md` | busreq 授予延迟决策 |
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（本轮新增） |
| `crates/md-runtime/examples/checksum_probe.rs` | 校验和计周期版（本轮增强） |
| `crates/md-runtime/examples/p8_wram_dump.rs` | 多帧 WRAM 快照探针（本轮新增） |
| `crates/md-runtime/examples/p8_state_probe.rs` | F5xx-F7xx 写监视探针（本轮新增） |
| `crates/md-runtime/src/cpu.rs` | ADR-0030 修复点（exec_dataop CMP 分支） |
| `crates/md-runtime/src/z80.rs` | ADR-0031 修复点（busreq_pending） |
| `crates/md-runtime/src/system.rs` | ADR-0031 接线点（apply_busreq_pending ×2） |
| `project/md-recomp/bizhawk_p8_tick_body_v6.lua` | **v6 dump 脚本（用户执行）** |
| `verification/m1/frames-600.jsonl` | 第五次重固化基线 |
