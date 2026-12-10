# P9 下一步处理方案（next-steps-P9）

> 日期：2026-12-10（P9 轮产出，取代 next-steps-P8.md）｜ 状态：**ADDQ-on-An
> 根因修复落地（ADR-0032）**——ready 首脉冲 e829 → e736（95 帧延迟归零，
> 残差 2 帧）；剩余收敛 = ready 脉冲节奏分歧（引擎 64 vs GPGX 118，v7
> dump 定位，**脚本 v7.2 已产出待用户执行**——v7.0 越界告警、v7.1 的
> Z80 域钩子 FAIL 刷屏均已修复；用户实测证死 BizHawk 2.11.1 GPGX 回调
> scope 仅支持 M68K BUS，v7.2 的 Z80 侧观测改走替代通道（轮询带值 +
> 逐帧 YM 状态 peek + 快照加密）；**v7.0/v7.1 输出作废勿用**。

## 一、本轮做了什么（一句话版）

v6 dump 四问（Q6-Q10）全部落地：任务表 f744 起逐字节一致（候选①证伪）、
$F7D1 写者钉死为分派循环 bset（经通道 1）、$A060 模式两侧一致、VDP 计数
无 boot 费率异常；逐指令轨迹 + capstone 实证揪出 **exec_group5 的
ADDQ/SUBQ-on-An `size*data` 步进翻倍根因**（分派循环槽步进 $10 跳过
$F728 pad2 槽 → $F7D1 永不置位 → ready 链 95 帧延迟），同步修复 Z80 块
指令 BC=0 下溢；M1 基线第六次重固化，97 测试全绿。

## 二、当前引擎状态（headless 1800，ADR-0032 后）

| 观测 | 值 | 与 oracle 关系 |
|---|---|---|
| $F512=2 装配命令首帧 | e733 | GPGX g744 → lag=11 保持 ✓ |
| $F510=4 装配标志首帧 | e734 | GPGX g745 → lag=11 保持 ✓ |
| f512/510/807 分歧帧数 | 全 0 | ✓ |
| ready 首脉冲 | e736 | GPGX g745 → 残差 2 帧（原 95）✓ |
| ready 脉冲数(>f100) | 64 | ⚠ GPGX 118（节奏未收敛）|
| YM 寄存器写 | 295,519 | +15,238 = 通道 1 发声 ✓ |
| Z80 bank 终态 | 12 | 驱动 bank 窗口首次切换 ✓ |
| Z80 instr | 23,662,836 | — |
| z80ram_sum ±1 | **证伪为采样相位差** | GPGX f0010 ↔ 引擎 e0010 逐字节一致 |
| cargo test --workspace | 97 通过（含 golden 第六次）| ✓ |

## 三、下一轮工作（P10，串行前台，按序）

1. **v7 dump 对拍（依赖用户执行 bizhawk_p9_ready_train_v7.lua，v7.2）**：
   a. Q12 ready 字 $1F2A：置位时刻 = 轮询读首次读到非 0（R_A01F2A 事件
      带值，回调内嵌读 Z80 RAM 域 $1F2A，总线级精度；Z80 侧写钩子被核心
      scope 拒绝不可用）；清除时刻 = W_A01F2A 事件（带值+M68K PC）；
      Z80 侧写本身不可钩，以逐帧 ready_1f2a 列 + Q15 快照差分兜底。
      引擎侧怀疑：Z80 完成置位但 68k 清除时机不同，或 YM Timer 打拍节奏
      不同导致命令消费速率差。
   b. Q13 68k $A01F2A 轮询（计数精确，常规每帧限 8 条 + 值翻转无条件记）
      /清除写（全量）事件。
   c. Q14 YM：68K 侧数据口事件（YM0W/YM1W 带寄存器号，
      $A04001/$A04003）+ 逐帧 ym_w_68k 计数 + **ym_st/ym_st68 逐帧
      YM status TOF 序列**（Timer A/B 溢出锁存位 = GPGX 侧 Timer 打拍
      代理；Z80 侧 YM 写在本核心不可观测，若 n_ym_w=0 属正常）。
   d. Q15 Z80 RAM 快照（f733-f750 逐帧 + f8/800/900/1200/1800）→ 驱动
      内部状态对拍（音序位置/命令队列头尾指针）。
   e. Q17 bank 观测：BANK68K 事件（$A06000）+ bank_peek 列（预期恒
      FF=写-only）；z80_bank_hint 列=最近一次 68K 侧 bank 写原始值。
2. **节奏收敛修复**（v7 数据到位后单独立项 + ADR-0033）：候选 =
   ①YM Timer A/B 模型与 MAME_YM2612 的间隔差 ②Z80 burst 时间分配
   ③ready 清除方语义（Z80 自动清 vs 68k 清）。验收 = ready 脉冲序列
   lag 对齐重合率 ≥90%。
3. **回归纪律**：任何修复后 cargo test --workspace（golden 第七次）+
   headless 1800 对拍（对照 verification/p9-addq-an-20261210/data/）。
4. **装配相位差 11 帧重评**（ready 链收敛后）：体机制根因已除，剩余
   11 帧=boot 期欠账构成重评（校验和路径残差 / DMA 计费细化）。
5. **VRAM 重对拍 + 2.2 关卡前置**（滞后收敛后重跑 p6_vram_dump）。
6. **M3 决策点**：命令链收敛 + 2.3 音频推进后显式决策。

## 四、风险与止损

- **已证死**：GPGX 核心回调 scope 仅 M68K BUS（Z80 RAM/Z80 BUS 被拒，
  2.11.1 用户实测）——未来脚本勿再尝试 Z80 域钩子；Z80 侧只能逐帧
  采样/总线 peek/快照差分；
- ym_st 列依赖 Z80 BUS 总线 peek 真实分发 IO 读（INFO 行 zbus_peek_ram
  自检判定；=N 则以 ym_st68 或帧级差分兜底）；
- 若节奏分歧确认为 YM Timer 模型差，修复涉及 ym2612.rs 重写（对照
  MAME 口径），预算一整轮，勿与其它修复并行；对拍前引擎侧 oracle
  需增列 ovf_a/ovf_b 逐帧（小改 + 重固化 oracle）。

## 五、本轮产物清单

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0032-addq-an-quick-data.md` | ADDQ-on-An + Z80 BC=0 决策 |
| `verification/p9-addq-an-20261210/report.md` | 本轮验证报告（证据链十环）|
| `verification/p9-addq-an-20261210/data/*` | P9 oracle CSV + diff 快照 + 逐指令轨迹 + Z80 快照 |
| `verification/m1/frames-600.jsonl` | M1 基线第六次重固化 |
| `crates/md-runtime/src/cpu.rs` | ADR-0032 修复点（exec_group5 An 分支）|
| `crates/md-runtime/src/z80.rs` | BC=0 回绕修复（LDI/CPI/INI/OUTI ×4）|
| `crates/md-runtime/examples/p9_dispatch_trace.rs` | 逐指令轨迹探针（自制）|
| `crates/md-runtime/examples/p9_z80_dump.rs` | Z80 RAM 快照探针（自制）|
| `crates/md-runtime/examples/p9_hook_coverage.rs` | 钩子覆盖率自检探针（自制）|
| `project/md-recomp/bizhawk_p9_ready_train_v7.lua` | **v7.2 dump 脚本（用户执行；scope 限制消刷屏 + 轮询带值/ym_st TOF/快照加密）** |
