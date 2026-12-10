# ADR-0025：valid_data_ea 接受 (An) 直接寻址（mode=1）

- 状态：已采纳（2026-12-09，P5 轮）
- 关联：根因十（f708 野跳的第三个叠加因素）、P2-ORACLE-FIX-001（CMP 分支
  同类误判的前例，ADR-0019）
- 位置：`crates/md-runtime/src/cpu.rs` `valid_data_ea`

## 背景

修复 ADR-0023/0024 后，引擎在 f708 出现新的野点：通道 VM 命令分发表
（$384EE `lea $3A492(pc,d7.w),a4` 取命令例程）后第一条指令
`$38500: ADD.L (A4),D0`（$D08C）触发 illegal 异常（vec4）→ STOP $3FE。

$D08C = ADD.L (A4),D0：数据类操作的 (An) 直接寻址（EA mode=1），完全合法。
旧判据 `mode != 1 && !(mode == 7 && reg >= 4)` 误拒 mode=1。

## 分析

数据类操作（ORI/ANDI/EORI/BTST 族/BCLR/BSET/TST/TAS/NEGX/OR-AND-EOR-SUB-ADD
`<ea>,Dn` 及 Dn→ea 形式）的有效 EA 类别 = data addressing：mode 0-6 与
7.0-7.3（绝对字/长、PC 相对、PC 变址），仅 7.4（立即数）非法（立即数形式
有专属 opcode）。mode=1（(An)）对上述全部指令合法。

游戏在用实例（误拒即炸）：

- `$38500: ADD.L (A4),D0`（$D08C，通道 VM 命令分发后首条，f708）；
- `$50A: OR.W (pc,d1.w),D0`（$807B，mode=7.3——本决策同时确认 7.0-7.3
  保留合法，reg>=4 的立即数拒绝不变；曾试验把拒绝线提到 reg>=2，
  f9 即炸，已回退）。

## 决策

`valid_data_ea(mode, reg) = !(mode == 7 && reg >= 4)`——即维持旧判据的
7.4 拒绝线不变，仅删除 `mode != 1` 项。全部 20 处调用点（数据类指令）
逐一复核：mode=1 对它们均合法，无一处依赖旧误拒行为。

P2 轮对 CMP 分支（o=0xB）绕过校验的前例修复（P2-ORACLE-FIX-001）与本决策
语义一致，保留不动。

## 后果

- f708 野点消除；1800 帧全程无 vec4 非法异常（p5_exc_trace 实测）；
- 引擎终点 pc=$3048（主循环 $3030 命令处理器），1800 帧不再停机。
