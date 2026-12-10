# P4 下一步处理方案（next-steps-P4）

> 日期：2026-12-09（P5 根因十闭环轮更新）｜ 状态：**根因十已闭环**（三引擎
> 缺陷修复，ADR-0023/0024/0025）；boot 链走通至装配后主循环，无停机。
> 剩余分歧全部为时序/Z80 驱动层（ADR-0015 口径类 + 2.3 音频后端范围）。

## 一、本轮做了什么（一句话版）

v4 dump 逐事件对拍 + 引擎探针定位并修复三个引擎缺陷：① MOVEM `-(An)` 存储
迭代反序（ISR 现场恢复全反转，f294/f708 野跳直接原因，ADR-0023）；② ADR-0022
low_ram 遮蔽 ROM $8000-$9FFF（校验和 $8CFF≠$D13B，ADR-0024 撤销）；③
valid_data_ea 误拒 (An) 寻址（通道 VM 命令分发首条 ADD.L (A4),D0 被判非法，
ADR-0025）。修复后 1800 帧无 vec4、无停机，装配链 f709/f710 触发（GPGX
f743/f744，34 帧差 = 校验和迭代周期折算，未顺手改周期表）。

## 二、当前引擎状态（headless 1800，三修复后）

| 观测 | 值 | 与 oracle 关系 |
|---|---|---|
| 装配命令 $F512=2 | f709 起 | GPGX f744 起（34 帧早）✓ 粘滞一致 |
| 装配标志 $F510=4 | f710 起 | GPGX f745 起 ✓ |
| $F807 / $F563 基值 | 0-1800 | **全一致** |
| vec4 非法异常 | 0 次 | ✓（修复前 f294/f708/f9 三处野点） |
| 终点 PC | $3048 运行中 | ✓ 停机消除 |
| VDP DMA copy | 2,978 次 | ✓ 装配 VRAM 拷贝已执行 |
| ready_1f2a 脉冲 | 无 | ⚠ GPGX f745+ 共 140 帧 $4000 脉冲（Z80 驱动层） |
| z80ram_sum | f10 起 ±1；f750 起差 19,607 | ⚠ Z80 驱动运行态缺失 |

## 三、下一轮工作（串行前台，按序）

1. **Z80 驱动真路径（2.3 前置）**：引擎 Z80 累计仅 15 条指令（上传后主循环
   未跑）。排查方向：busreq 释放窗口的 Z80 调度（z80_debt 折算）+ Z80 中断
   （YM2612 Timer A/B → IRC）是否投递。目标：ready_1f2a=$4000 脉冲序列与
   GPGX 对齐（f745/f748/f750/…）、z80ram_sum f750+ 增量对齐。
2. **周期表校准（单独立项，勿顺手改）**：校验和迭代实测引擎 21.9cy vs 真机
   24cy，CMPA.L（引擎 4cy vs 真机 6cy）与 BCC-taken（8cy vs 10cy）嫌疑最大。
   修正后装配预期对齐 f743/f744、z80ram ±1 可能收敛；但 ADR-0015/0019 release
   窗口模型需全量复跑（f0-f8 上传对齐、F700/F7D0 结构、f807）。
3. **VRAM 逐字节对拍**：装配后（引擎 f709+ vs GPGX f744+，按 34 帧相位差
   对齐采样）比对 md_diag_vram_f*.bin 快照与引擎 VRAM 哈希，验证 tile/调色板
   装载内容一致（2.1/2.2 人工关卡前置）。
4. **2.3 音频后端**：Z80 驱动真路径打通后按 README §2.3 推进（VGM 回放 +
   寄存器逐帧 dump 两层比对）。

## 四、风险与止损

- 周期表校准若引起 f0-f8 上传对齐回归，按 ADR-0015 流程单独决策，不与本轮
  三修复绑定回退；
- Z80 驱动层若需 GPGX 侧更细采样（busreq 窗口逐行），再出 v5 lua dump 脚本
  （现 v4 数据对本轮已足，未新增 dump）；
- M3 决策点（解释器路径可玩 → 继续重编译 or 交付模拟器）待 2.3 完成后做。

## 五、本轮产物清单

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0023-movem-direction-order.md` | MOVEM 方向迭代修复决策 |
| `docs/adr/adr-0024-lowram-shadow-reversal.md` | 撤销 ADR-0022 遮蔽决策 |
| `docs/adr/adr-0025-valid-data-ea-an.md` | valid_data_ea (An) 修复决策 |
| `verification/p5-recomp-fix-20261209/report.md` | 本轮验证报告（含证据索引） |
| `verification/p5-recomp-fix-20261209/data/*` | EXC/校验和/对拍证据（gz 压缩） |
| `verification/m1/frames-600.jsonl` | M1 基线重固化（首变帧 f3，帧 0 哈希不变） |
| `crates/md-runtime/src/cpu.rs` | ADR-0023/0025 修复 + movem 单测 ×2 |
| `crates/md-runtime/src/system.rs` | ADR-0024 修复（low_ram 分支移除） |
| `crates/md-runtime/examples/p5_exc_trace.rs` | 异常逐笔记录探针 |
| `crates/md-runtime/examples/p5_cksum_trace.rs` | 校验和循环对拍探针 |
| `tools/p5_gpgx_exec_seq.py` / `p5_engine_seq.py` / `p5_cmp_exec.py` | GPGX/引擎事件序列提取与对比脚本 |
| `tools/dis68k.py` | ROM 路径参数化（可移植） |
