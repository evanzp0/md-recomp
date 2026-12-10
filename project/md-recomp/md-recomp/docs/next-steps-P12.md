# next-steps-P12（P13 工作序）

> 日期：2026-12-10（P12 轮产出）｜ 输入：v9 dump（仓库 `dump/v9/`）+
> 引擎逐行探针。全程串行前台。

## 一、本轮做了什么

1. **v9 dump 免回传**：`dump/v9/` 已含有效 dump（script=v9.0，17 钩子
   OK，1801 帧×VS/VE，6 帧 Z80 快照），P12 对拍全部基于它。
2. **完整 Z80 反汇编器**：`tools/z80dis_full.py` 修正 DD/FD 前缀错位；
   四通道入口 `$02DA/$0346/$0515/$0581` 反汇编入报告。
3. **$F50E bit6 门控定位**：bit6 = 声音 VM 门控（`$2F74`）；唯一置位点
   `$32DC`，需 bit7 已置位；引擎 745 帧写者 PC 无 `0032DE`；GPGX
   f745 `$F50E=C0/$F510=0004/$F512=0002`，引擎 `$F510/$F512=0000`。
4. **H-int 相位证据**：引擎稳态 H-int 在行 204（早于 V-int 行 224），
   `$32D6` 以 bit7=0 进入；行 224 `h_counter=204` → VBlank 入口 H-int
   漏触发。单点强制实验证伪（fire 坍缩 + 仍无 bit6），已回滚。
5. **回归**：`cargo test --workspace` 全绿（91+1+4+1）；golden 未变。

## 二、当前量化状态

| 观测 | P11 | **P12** | GPGX |
|---|---|---|---|
| ready 重合率 | 21.7% | 未重测（根因未修） | ≥90% 未达 |
| `$F50E` bit6 | 未识别 | **引擎恒 0；GPGX f745=C0** | 应一致 |
| `$F510/$F512` | 未识别 | 引擎 0000；GPGX 0004/0002 | 应一致 |
| `$1FFB` 首值分歧 | e789 0x81 | 确认上游 = VM 未启动 | — |
| e0722↔f0733 快照 | 0 差异 | **0 差异（保持）** | — |
| cargo test --workspace | 全绿 | **全绿** | — |

## 三、P13 工作序（串行前台）

1. **H-int raster 链整体对齐（最高优先）**：逐行对比引擎与 GPGX 的
   `h_counter` 衰减/重载与 reg#10 写时序；按 ADR-0035 §五 候选点逐个
   试（每次只改一处），每步 `p12_f50e_trace` 验证 0x40 出现，再
   `p10_ready_rhythm` 验证重合率。
2. **$1FFB 上游复核**：bit6 修复后重跑 e789-f805 对拍，确认
   0x81→0x01/0x41/0xC1 收敛。
3. **块相位复核**：`$1FE2-3/$1FE4-5` 与 `$0C00` 缓冲首块对齐；若仍
   漂移，再查 DAC 延迟环周期（`LD B,C; DJNZ`，C=命令字节）。
4. **修复 + ADR-0035 收尾**：回归 = cargo test --workspace + headless
   1800 对拍（lag=11 六帧全量快照 + z80ram_sum 双轨）+ golden 重固化
   （若哈希变）。
5. **验收**：ready 重合率 ≥90%（lag ±30，|E∩(G-L)|/|E|）→ 装配相位
   11 帧重评 → VRAM 重对拍。
6. 收尾：更新 handoff.md → 清理临时文件 → 打包（不含 rom/、target/、
   .git/）。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0035-f50e-bit6-hint-order.md` | 决策记录（open） |
| `verification/p12-f50e-hint-20261210/report.md` | 本轮报告 |
| `verification/p12-f50e-hint-20261210/data/` | 逐行 $F50E/h_counter/reg#10 日志 |
| `tools/z80dis_full.py` | 完整 Z80 反汇编器 |
| `tools/p12_v9_compare.py` | 引擎 vs v9 对拍脚本 |
| `crates/md-runtime/examples/p12_state_trace.rs` | 状态区/DAC 探针 |
| `crates/md-runtime/examples/p12_f50e_trace.rs` | $F50E 逐行探针 |
| `crates/md-runtime/examples/p12_hint_trace.rs` | H-int/raster 探针 |
