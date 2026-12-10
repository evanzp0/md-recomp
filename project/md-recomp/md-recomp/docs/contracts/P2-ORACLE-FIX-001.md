# 任务 ID：P2-ORACLE-FIX-001

## 一句话目标
按 p2-oracle-20261208 报告修复根因一（68k→Z80 RAM 全字节读写）与根因二（Z80 指令级交织执行，reset release 窗口内可执行），复跑 1800 帧与 GPGX oracle 对拍；根因三（装配门控上游）若仍未解开，产出 BizHawk Lua v3 对拍脚本交用户 dump。

## 输入
- 数据：`verification/p2-oracle-20261208/data/bizhawk_oracle_dump.csv`（GPGX oracle 1800 帧）、`data/md_diag_z80_f0010.bin`（GPGX f10 Z80 RAM 快照）、`data/md-engine-snapshots/md_game_z80_f0010.bin`（引擎同帧快照）
- 规格：`verification/p2-oracle-20261208/oracle-verification-report.md` §2/§3/§5/§6/§7；`verification/p2-oracle-20261208/proposed-fix-z80-interface.md`（根因一 diff）
- 依赖任务：P2-ORACLE（已完成，即上表报告）

## 输出
- 代码：
  - `md-runtime::z80::read8/write8`（全字节语义，根因一）
  - `md-runtime::system::run_line`（Z80 交织执行：68k 指令边界按周期比例折算步进 Z80，reset/busreq 状态变化即时生效，根因二）
  - `md-runtime::z80` 新增 `run_upto(cycles, bus)` 公开接口（供交织调用，行为与 run 一致）
- 测试：`z80::tests::test_68k_side_full_byte_rw`（奇地址读/写 + $1FFF 写）、`system::tests::test_z80_interleaved_exec_in_release_window`（release 窗口内 Z80 必须获得执行）
- 文档：
  - 新增 `docs/adr/adr-0019-z80-full-byte-and-interleave.md`（合并记录根因一+二修复决策）
  - 修订 `docs/adr/adr-0018-rom-z80-never-started.md`（状态改"被 oracle 推翻"）
  - `verification/p2-oracle-20261208/oracle-verification-report.md` 追加"修复执行记录"节
  - 新增 `docs/next-steps-P3.md`（下一步处理方案与用户 dump 流程）
  - 新增 BizHawk Lua 对拍脚本 `project/md-recomp/bizhawk_p3_gate_trace_v3.lua`

## 验收命令（可运行，逐条）
```bash
cargo test -p md-runtime z80::tests::test_68k_side_full_byte_rw
cargo test -p md-runtime system::tests::test_z80_interleaved_exec_in_release_window
cargo test --workspace
cargo run -p md-game -- --headless 1800 --rom ../../../rom/md_yuyusfws.BIN --oracle-csv /tmp/fix_oracle.csv
diff /tmp/fix_oracle.csv verification/p2-oracle-20261208/data/bizhawk_oracle_dump.csv | head -40
```
验收标准：
1. 全部测试通过；
2. f10 z80ram_sum 与 oracle 残差消除（293895→293894，遗留项 3 关闭）；
3. f744 起 ram_fff512=2、ram_fff510=4、ready_1f2a 出现 0x4000 翻转（根因二修复后装配触发达成；若仍未达成则如实记录为根因三待定位，不虚报）。

## 回归范围
- [x] cargo test --workspace（87 项基线 + 新增 ≥2 项）
- [x] `--headless 600 --dump` 重固化 `tests/golden/` 与 `verification/m1/frames-600.jsonl`（提案 §四.3：根因一合入使旧帧哈希全部失效）

## 许可证
- 新依赖：无

## 完成定义（DoD）
- [x] 验收命令全部通过（第 3 条如实记录：f744 装配触发未达成，根因八待用户 dump，见 docs/next-steps-P3.md）
- [x] 全量回归通过（cargo test --workspace 90 项：85 md-runtime + 4 oracle_csv + 1 集成）
- [x] 契约文件与代码一起提交
- [x] 若触及精度取舍：ADR-0019 已写（含 Z80 交织执行对 ADR-0015 的修订）
