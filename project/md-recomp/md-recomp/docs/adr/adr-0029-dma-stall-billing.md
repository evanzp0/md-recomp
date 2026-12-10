# ADR-0029：DMA 停摆周期真实计费（run_dma 返回值入行预算）

| 字段 | 内容 |
|---|---|
| 状态 | 已接受（P7 运行时验证） |
| 日期 | 2026-12-10 |
| 关联 | tech-pitfalls #5（DMA 停摆时长）、P7 报告 §2、ADR-0015（确定性口径）、ADR-0019（Z80 交织） |

## 背景

P7 定位声音命令链 ~26 帧滞后的首个分歧事件：装配帧 V-int tick 的 `$3A2E`
执行时长与落点。排查中发现 `BusParts::trigger_dma()` 调用
`vdp.run_dma()` 后**丢弃返回的停摆周期**（只 emit DmaStart 事件）——即
DMA 期间 68k 零停摆，`run_dma` 的 `cycles` 注释（"返回 CPU 停摆折算周期
（2/byte）"）从未生效。

实测（e708 装配帧）：单帧 8 笔 copy DMA × 1026cy + 514cy ≈ 8,722 周期
（≈18 行）从未计入；GPGX 同帧 DMA 真实占据 VDP 数据带宽并使 68k 停摆。
这是命令链相位与 GPGX 无法对齐的确定性因素之一（P7 报告 §2 的量化：
引擎 tick 全长 ~37 行 vs GPGX ≥242 行，DMA 计费贡献其中 ~18 行）。

## 决策

1. `trigger_dma()` 将 `run_dma()` 返回的周期累积到
   `vdp.dma_stall_pending`；`run_line` 在**指令边界**取出并计入行预算：
   `line_cycle += d`，同步入 Z80 债务（停摆期间真实时间流逝）。
2. 超出行末的停摆结转 `stall_debt`，次行先行消费（68k 不执行，
   VDP tick / V-int / H-int 检查照常推进）；整行停摆时 Z80 预算按
   ADR-0019 halted 口径一次性结算。
3. DMA 停摆期间的 Z80 预算不即时逐笔结算，而是按债务累积、行末/
   停摆结束点一次结清（与 halted 分支同口径，保持确定性）。

## 后果

- 帧哈希自 f6 起全变（DMA 停摆改变中断落点）→ M1 基线 frames-600
  第四次重固化；黄金对拍未自动化（tests/golden/ 空壳）属流程遗留，
  本轮以 headless 600/1800 对拍代替并记录。
- ready 首脉冲 e771 → e769（滞后 26 → 24 帧）；z80ram_sum ±1 翻转
  方向（293,894/293,895 → 引擎侧多 1 变少 1）；终点 PC 变化
  （$303A → $15C6A）——下游路径更接近 GPGX 但未收敛。
- 一次性装配命令（$32D6 bit6 路径）仍未在装配后首帧发出（首现
  f801，原 f800）——门翻转还需 GPGX 侧 ~80k 周期的 FIFO 背压 +
  握手延迟 + 周期表校准（P8 立项，见 next-steps-P7.md）。
- `run_dma` 现行费率（from-ROM 4cy/word、copy 2cy/word、fill 2cy/byte）
  维持不变；费率校准与 FIFO 背压模型随 P8 周期表校准单独立项。
