# P8 下一步处理方案（next-steps-P8）

> 日期：2026-12-10（P8 轮产出，取代 next-steps-P7.md）｜ 状态：**装配相位差
> 35→11 帧**（ADR-0030/0031 双校准）；v5 对拍证实 tick ≥242 行假设；剩余
> 收敛 = GPGX 装配 tick 体 ≥231 行 vs 引擎 31 行的体机制缺口（v6 dump
> 定位，脚本已产出待用户执行）。

## 一、本轮做了什么（一句话版）

v5 dump 双采样把 GPGX 装配 tick 尾部落点钉死在下一 pass VBLANK
（L204-L224），g744 事件序 80→81→C1→C0 证实命令由 H-int#3 在体执行中发出；
顺手完成两项校准（校验和标定 CMP.L reg-direct LONG 4→6cy；busreq 授予延迟）
+ 黄金对拍自动化落地，装配相位差 35→11、四列 oracle 零分歧、M1 基线第五次
重固化（自动护栏）。

## 二、当前引擎状态（headless 1800，ADR-0030/0031 后）

| 观测 | 值 | 与 oracle 关系 |
|---|---|---|
| $F512=2 装配命令首帧 | e733 | GPGX g744 → 相位差 11（原 35）✓ |
| $F510=4 装配标志首帧 | e734 | GPGX g745 → 11（原 35）✓ |
| f512/510/807/563 分歧帧数 | 全 0 | ✓ lag=11 零分歧 |
| ready 首脉冲 | e829 | ⚠ GPGX g745（体缺口未收敛） |
| checksum cy/迭代 | 24.00 | = GPGX 24 ✓ |
| z80ram_sum | 引擎多 1（存量再翻转） | ⚠ 随链复核 |
| cargo test --workspace | 99 通过（含 golden） | ✓ |

## 三、下一轮工作（P9，串行前台，按序）

1. **v6 dump 对拍（依赖用户执行 bizhawk_p8_tick_body_v6.lua）**：
   a. Q6 任务表快照：GPGX WRAM $8000-$A000 的活跃槽 vs 引擎（slot0
      fn=$0044AC）。重点：装配帧窗口 GPGX 是否有**额外活跃槽**
      （引擎仅 1 槽，若 GPGX 有 2+ 槽 = 体缺口直接来源）。
   b. Q7 PC 归因：$F7D1=0x80 的 GPGX 写者（引擎无 bit7 写者）；$F798-F79B
      bit7 状态（$44B8 快进检查的输入）。
   c. Q8 $A060 模式邮箱序列：两侧驱动模式是否一致。
   d. Q9/Q10：VDP 口窗口事件 + 逐帧计数 → boot FIFO/DMA 费率标定
      （若 v6 计数显示 boot 期 GPGX VDP 写显著多于引擎，重启 FIFO
      背压建模评估——本轮已排除其对 tick 体的影响，但 boot 欠账
      的剩余 11 帧可能由此构成）。
2. **体机制修复**（v6 数据到位后单独立项）：候选 = ①GPGX 侧额外任务
   槽（补注册路径）②$44AC 状态机成本差（某状态的 HV/Z80 等待）③
   Z80 驱动模式差。验收 = tick 体 ≥206 行（$3A2E 跨度）→ 一次性命令
   装配后 1-2 帧发出 → ready 首脉冲对齐 g745-11=e734 附近。
3. **回归纪律**：任何修复后 cargo test --workspace（含 golden）+
   headless 1800 对拍（对照 verification/p8-cycle-cal-20261210/data/）+
   M1 基线重固化（golden 自动护栏，MD_RECOMP_REGEN=1）。
4. **z80ram_sum ±1 复核**（方向已随 ADR-0031 再翻转）。
5. **VRAM 重对拍 + ready 逐脉冲对齐**（滞后收敛后）。
6. **收尾**：更新本文件 → 清理临时文件 → 重新打包 → CHAT 描述遗留。

## 四、风险与止损

- v6 dump 若 PC 列不可用（getregisters 回调受限），降级为事件时序 +
  快照列分析（Q6/Q10 不受影响）；
- 体机制若为 GPGX 侧额外任务槽，修复方向是注册路径（$3576 调用链），
  涉及 WRAM 状态机初始化，需 ADR-0032 单独决策；
- 周期表延伸（字/字节 reg-reg）无标定数据，勿盲改（P4 教训）。

## 五、本轮产物清单

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0030-cmp-long-cycle-calibration.md` | CMP.L reg-direct LONG 4→6cy |
| `docs/adr/adr-0031-busreq-grant-delay.md` | busreq 授予延迟 |
| `verification/p8-cycle-cal-20261210/report.md` | 本轮验证报告 |
| `verification/p8-cycle-cal-20261210/data/*` | P8 oracle CSV + diff 快照 |
| `verification/m1/frames-600.jsonl` | M1 基线第五次重固化 |
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化 |
| `crates/md-runtime/examples/checksum_probe.rs` | 计周期版标定工具 |
| `crates/md-runtime/examples/p8_wram_dump.rs` | 多帧 WRAM 快照探针 |
| `crates/md-runtime/examples/p8_state_probe.rs` | F5xx-F7xx 写监视探针 |
| `project/md-recomp/bizhawk_p8_tick_body_v6.lua` | **v6 dump 脚本（用户执行）** |
