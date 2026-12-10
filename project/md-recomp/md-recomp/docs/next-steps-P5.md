# P5 下一步处理方案（next-steps-P5）

> 日期：2026-12-09（P6 轮更新，取代 next-steps-P4.md）｜ 状态：**Z80 驱动真路径
> 已打通**（ADR-0026/0027/0028 四缺陷修复）；声音命令链贯通但滞后 ~26 帧。
> 剩余分歧 = ①命令链相位滞后 ②z80ram_sum ±1（存量）③f8 瞬态（存量）。

## 一、本轮做了什么（一句话版）

p6 探针族定位并修复四项引擎缺陷：① `$A11200` reset 极性反置（上传后驱动被
永久冻结，ADR-0026）；② VDP 控制字寄存器写判定过宽（$C000/$8000 地址字误写
reg#0=0，每帧清 H-int 使能，ADR-0027 一）；③ H-int 模型双缺陷（VBLANK 入口
不检查 + interval==0 当禁用，ADR-0027 二）；④ `<ea>,Dn` 立即数源误判非法
（ADR-0028）。修复后 Z80 驱动全速运行、ready $4000 脉冲出现、`ram_fff563`
分歧清零。

## 二、当前引擎状态（headless 1800，四修复后）

| 观测 | 值 | 与 oracle 关系 |
|---|---|---|
| 终点 PC | $303A 运行中 | ✓ 无停机 |
| Z80 instr | 24,018,568（主循环 + 命令处理器） | ✓（P5 恒 15） |
| YM 寄存器写 | 287,332 | ✓ 声音通路激活 |
| ready $4000 首脉冲 | e771 | ⚠ GPGX g745（滞后 26 帧） |
| ram_fff563 | 0-1800 全一致 | **分歧清零** |
| ram_fff512/510 | e709/e710 起 | 34 帧相位差不变（39 帧窗口） |
| vec4 / 停机 | 0 次 | ✓ |

## 三、下一轮工作（串行前台，按序）

1. **声音命令链相位收敛（最高优先）**：以 $F516/$F500/$F50E 三列逐帧对拍
   钉死引擎侧状态机相位分歧（$F516 停在 3；bit7 首现 e730 = 装配后 21 帧，
   GPGX 仅 2 帧）。工具：p6_wram_watch（已含 f516/f500w 列）+
   p6_illegal_trace 扩展为全量 trace_instr。候选疑点：$F517 交叉写、
   $32D6 steady 分支 $F500 测试路径、$654/$2514 链副作用。
2. **ready 脉冲序列对齐**：滞后收敛后按"引擎 e(745-34)+i vs GPGX 745+i"
   逐脉冲对齐（v4 frames.csv ready_hi 列）。
3. **VRAM 重对拍**：滞后收敛后重跑 p6_vram_dump（当前 e716 vs g750 相位
   失配下 9,662 字节"滞后型"差异，见 P6 报告 §4.4）。
4. **z80ram_sum ±1 存量**：随命令链收敛复核（P2 §7 遗留 3 同源）。
5. **周期表校准（单独立项，勿顺手改）**：CMPA.L/BCC-taken 修正 + 全量复跑
   （P4 遗留，34 帧装配相位差即源于此）。
6. **回归纪律**：任何修复后 `cargo test --workspace` 全量 +
   `--headless 1800 --oracle-csv` 对拍（对照
   `verification/p6-hint-z80-20261209/data/oracle_gpgx_vs_engine_p6.txt` 快照）。

## 四、风险与止损

- 命令链收敛若牵动 H-int 模型改动，按 ADR-0027 流程单独决策；
- $F516 相位若需 GPGX 侧更细采样，出 v5 lua（v3 基础加 f516 字列）；
- M3 决策点（解释器路径可玩 → 继续重编译 or 交付模拟器）待命令链收敛 +
  2.3 音频推进后做。

## 五、本轮产物清单

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0026-z80-reset-polarity.md` | reset 极性修正决策 |
| `docs/adr/adr-0027-vdp-ctrl-gate-and-hint-model.md` | ctrl 门 + H-int 模型决策 |
| `docs/adr/adr-0028-addimm-source-ea.md` | 源 EA 立即数决策 |
| `verification/p6-hint-z80-20261209/report.md` | 本轮验证报告（含证据索引） |
| `verification/p6-hint-z80-20261209/data/*` | 最终 oracle CSV + diff 快照 |
| `verification/m1/frames-600.jsonl` | M1 基线第三次重固化 |
| `crates/md-runtime/src/z80.rs` | ADR-0026 修复点（reset_write 极性） |
| `crates/md-runtime/src/system.rs` | ADR-0027 修复点 + Z80Reset 事件 + 诊断计数 |
| `crates/md-runtime/src/cpu.rs` | ADR-0028 修复点（exec_dataop 源 EA） |
| `crates/md-runtime/examples/p6_*.rs` | 探针六件（z80_trace/wram_watch/wram_writers/exc_first/illegal_trace/vram_dump） |
