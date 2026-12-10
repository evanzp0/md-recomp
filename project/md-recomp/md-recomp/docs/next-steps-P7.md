# P7 下一步处理方案（next-steps-P7）

> 日期：2026-12-10（P7 轮产出，取代 next-steps-P5.md）｜ 状态：**首分歧
> 事件已钉死**（装配 tick 的 $3A2E 时长/落点，P7 报告 §2）；ADR-0029
> DMA 停摆计费已修（ready 滞后 26→24 帧）；剩余收敛 = GPGX 侧 ~80k
> 周期缺口的构成项校准（P8 立项）。

## 一、本轮做了什么（一句话版）

以 (frame,line) 级探针 + 周期戳把命令链门条件钉死：H-int#3（每帧
line 204）的 $32D6 入口 $F50E bit7 决定一次性装配命令是否发出；引擎
tick 尾部 $2F6E 在次帧 line 36 早于 H-int#3 落地 → bit7 被清 → 命令
丢失（f800 起陷入 period-2 交替）；GPGX 同一 tick ≥242 行 → g745 发出
命令 + ready 同帧。顺手修复确定性缺陷：trigger_dma 丢弃 run_dma 返回的
停摆周期（ADR-0029，18 行/帧的账从未计入）。

## 二、当前引擎状态（headless 1800，ADR-0029 后）

| 观测 | 值 | 与 oracle 关系 |
|---|---|---|
| 终点 PC | $15C6A 运行中 | ✓ 无停机 |
| Z80 instr | 23,998,603 | ✓ |
| YM 寄存器写 | 286,693 | ✓ |
| ready $4000 首脉冲 | e769 | ⚠ GPGX g745（滞后 24 帧） |
| ram_fff563 / ram_fff807 | 0-1800 全一致 | ✓ 零分歧 |
| ram_fff512/510 | e709/e710 起 | 35 帧相位差不变（boot 期欠账） |
| vec4 / 停机 | 0 次 | ✓ |

## 三、下一轮工作（P8，串行前台，按序）

1. **GPGX 时序构成项校准（单独立项，先探针后改码）**：
   a. **VDP FIFO 写背压**：`$C00004/$C00000` 写入建模 4 长字 FIFO，
      满时 68k 暂停（GPGX vdp_68k_data_w 同源）；状态位 bit1（FIFO
      full）从恒 0 改为真实呈现——注意 boot 轮询 bit1==0 的回归
      （vdp.rs test 断言）需同步改写。
   b. **周期表校准**（P4 遗留）：CMPA.L 4→6cy、BCC-taken 8→10cy 嫌疑
      起，用 checksum 迭代（21.9cy vs 24cy）做标定基准。
   c. **busreq 授予延迟**：引擎即时授予 → 至少一条 Z80 指令边界。
   验收 = tick 全长 ≥242 行 → 一次性命令在装配后 1-2 帧发出（e709/e710）
   → ready 首脉冲对齐 g745-35=e710 附近。
2. **v5 dump 对拍**（依赖用户执行 bizhawk_p7_tick_phase_v5.lua）：
   VS/VE 双采样 $F50E bit7 相位 + 写事件值序列，证实 GPGX tick 落点
   假设（P7 报告 §6）。
3. **黄金对拍自动化**：补 `tests/golden/golden_frames.rs`——无 ROM 时
   `cargo test` skip，有 ROM 时 diff `verification/m1/frames-600.jsonl`；
   本轮"593/600 帧哈希变了但 cargo test 绿"的流程缺口由此堵死。
4. **回归纪律**：任何修复后 `cargo test --workspace` 全量 +
   `--headless 1800 --oracle-csv` 对拍（对照
   `verification/p7-dma-stall-20261210/data/oracle_gpgx_vs_engine_p7.txt`）。
5. **z80ram_sum ±1 复核**（方向已翻转，随链收敛复核）。
6. **VRAM 重对拍 + ready 脉冲逐脉冲对齐**（滞后收敛后）。
7. **收尾**：更新本文件 → 清理临时文件 → 重新打包 → CHAT 描述遗留。

## 四、风险与止损

- FIFO 背压牵动 VDP 状态位语义，按 ADR 流程单独决策（ADR-0030 候选）；
- 周期表校准会再次改变全部帧哈希 → M1 基线第五次重固化 + frames-600
  自动对拍先行落地，避免基线漂移失控；
- 若 FIFO 背压 + 周期表 + 握手延迟三项校准后 tick 仍 <242 行，
  用 v5 dump 的写事件时序反推 GPGX 剩余停顿源（可能是 68k→VDP 写口
  每字停顿模型）。

## 五、本轮产物清单

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0029-dma-stall-billing.md` | DMA 停摆计费决策 |
| `verification/p7-dma-stall-20261210/report.md` | 本轮验证报告（首分歧事件证据链） |
| `verification/p7-dma-stall-20261210/data/*` | P7 oracle CSV + diff 快照 |
| `verification/m1/frames-600.jsonl` | M1 基线第四次重固化 |
| `crates/md-runtime/examples/p7_tail_timing.rs` | (frame,line) 级探针 |
| `crates/md-runtime/src/system.rs` | ADR-0029 修复点 |
| `crates/md-runtime/src/vdp.rs` | dma_stall_pending 字段 |
| `project/md-recomp/bizhawk_p7_tick_phase_v5.lua` | v5 dump 脚本（用户执行） |
