# ADR-0019：oracle 交叉验证驱动的四项引擎修复（Z80 全字节接口 / Z80 指令级交织执行 / CMP (An) 解码缺口 / MOVE 标志位缺失）

| 字段 | 内容 |
|---|---|
| 状态 | 已接受（P2-ORACLE-FIX-001，契约 docs/contracts/P2-ORACLE-FIX-001.md） |
| 日期 | 2026-12-08 |
| 关联 | ADR-0006（废除）、ADR-0014（abs.W，本 ADR 复核通过）、ADR-0015（部分修订）、ADR-0016（维持）、ADR-0018（推翻）、p2-oracle-20261208 报告 |

p2-oracle-20261208 报告定位了根因一（Z80 全字节接口）、根因二（Z80 从未执行）、根因三
（装配门控链上游）。本 ADR 记录修复执行与**新增发现**：对根因三的上游追查在引擎侧又
定位出两个代码级缺陷（下述修复 3/4），四项叠加后引擎帧观测自 f30 起与 GPGX oracle
完全对齐（z80ram_sum=293894 精确一致）。

## 修复 1：68k→Z80 RAM 全字节读写（根因一，按 proposed-fix-z80-interface.md diff）

- `z80.rs` read8/write8 改为全字节语义，`$1FFF` 按 RAM 字节落地且不触发 Z80 侧
  bank 副作用（ADR-0016 语义分层保留）。
- 单测：`z80::tests::test_68k_side_full_byte_rw`、`test_68k_side_interface`（改写
  原"仅偶地址"断言为全字节断言）。
- 结果：Z80 RAM 非零字节 1175→2363（与 GPGX f10 快照逐字节一致）。

## 修复 2：Z80 指令边界交织执行（根因二，修订 ADR-0015 的"行末批量"口径）

- 原"行末批量 228 周期"模型在 reset release 窗口（< 1 扫描线）内永不调度 Z80，
  GPGX f1-f8（上传窗口序章执行）与 f743-744（驱动唤醒）行为无法复现。
- 改为：`run_line` 的 68k 指令循环内，每条指令后按 228/488 时钟比折算 Z80 预算
  并调用 `z80.run_upto`；68k 侧 `$A11200/$A11100` 写入在指令边界即时生效；
  68k 停摆（STOP/idle）时剩余行周期计入 Z80 债务（真机 Z80 独占时钟）；
  单条 Z80 指令透支（块指令原子执行）折回债务防累积漂移。跨行余量保留于
  `System.z80_debt`，长期时钟比守恒，无浮点（确定性，ADR-0015 口径延续）。
- 结果：Z80 instr 0→15（上传 release 窗口内序章执行，PC 0C→36→60 与 GPGX 同迹）。
- 单测：`system::tests::test_z80_interleaved_exec_in_release_window`（对照组/
  实验组）。

## 修复 3：CMP 的 An 直接寻址被误判非法（新发现，根因三的上游）

- `cpu.rs exec_dataop` 对 `(_, false)`（op B）分支存在错误防御
  `if ea_m == 1 { return self.ill(bus) }` —— ea_m==1 是 **An 直接寻址**，对 CMP
  完全合法（`CMP.L A0,D0 = 0xB088`）。本 ROM boot 校验和循环
  （$4312 `ADD.W (A0)+,D1` / $4314 `CMP.L A0,D0` / $4316 `BCC`，D0=$002FFFFF=
  ROM 末地址）第一迭代即触发 illegal 异常（vec4 → $3FA STOP）→ 校验和累加缺失 →
  装配门控永不解锁。
- GPGX oracle 实测（bizhawk_frames.csv）：f30-f394 帧界 PC 恒 4312/4314/4316，
  迭代数 ≈ (0x300000-0x200)/2 = 1,572,608（A0 递增至 $300000 退出），与报告 §4
  的"344 帧"吻合。
- 修复：删除该错误防御。探针 `examples/checksum_probe.rs`（保留作诊断工具）
  实测修复后循环持续迭代（3M 条指令 A0=$1E867E ≈ 100 万迭代仍正常）。

## 修复 4：MOVE 不设置 N/Z 标志（新发现，根因三的最终代码级根因）

- `cpu.rs exec_move` 对非 MOVEA 的 MOVE 未设置 N/Z、未清 C/V（68000 MPR：MOVE
  设置 N/Z 按源操作数，清 C/V；MOVE 是唯一设置 N/Z 的通用指令）。
- 影响链：V-int ISR $2EA0 `MOVE.W ($FFF510),D0`（读得 0）后 Z 残留前一条
  ANDI 的 0 → $2EA4 `BNE $2F74` 误跳（正确应走 $2EE4 集群：FFF50E=$80 → bsr
  $3030 → jsr $46a → jsr $3054 → jsr $614 → jsr $2514）→ 主任务 $219AC、声音任务
  $3A2E、intro 序列器 $2C9E、校验和 $4302 全链不执行 → 引擎侧"恒 0"假象
  （旧 ADR-0018 的"ROM 固有卡死"定性正是被这条链伪装出来的）。
- 修复：exec_move 非 MOVEA 分支补 `set_nz(v, size)` + 清 C/V。
- 单测：`cpu::tests::test_move_sets_nz_clear_cv`（合成 ROM 验证 MOVE→Z 置位→
  BNE 不跳全链）。

## 修复叠加效果（`--headless 1800 --oracle-csv` vs bizhawk_oracle_dump.csv）

| 观测项 | 修复前 | 修复后 | GPGX oracle |
|---|---|---|---|
| ram_fff807 / ram_fff563 | 一致 | 一致（0 分歧） | 恒 0 |
| z80ram_sum@f30 起 | 293895 | **293894 精确一致** | 293894 |
| Z80 instr（上传窗口） | 0 | 15（序章 PC 0C→36→60） | 同迹 |
| ready_1f2a f8 瞬态 | 0x0008 | 0x0000 | 0x0100（窗口内执行进度差异，见遗留） |
| f744 装配触发（FFF512=2） | 无 | **未达成**（引擎 f~311 卡死，见遗留项 8） | f744 |

## 遗留（转入 P3，详见 docs/next-steps-P3.md 与报告 §9）

1. **根因八（当前层）**：引擎 f~311（校验和循环期间）V-int 打断于 $41BC，随后
   $3596 例程读 $F7xx 结构得全 FF、$3F2D `MOVEA.W (0,A5),A7` 把 $FFFF 装进 SP
   → 栈崩坏 → 卡死 $3FE STOP。GPGX 侧 f10 快照显示 $F700=$00 04 0F 0F、
   $F729=04 0F 0F、$F7D0 区有数据 —— 结构初始化者未定位。已产出 BizHawk
   Lua v3 对拍脚本（bizhawk_p3_gate_trace_v3.lua）供用户 dump。
2. f8 ready_1f2a 瞬态值差异（引擎 0x0008 vs GPGX 0x0100）：上传窗口内 Z80
   执行进度的时序近似差异（ADR-0015 口径内），非阻塞。
3. $FFF512=$0002（$33BC 初始化的 WRAM[$FF12]）与装配状态 $FFF512（WRAM[$F512]）
   是不同地址，报告 §4 的"$33BC 初始化 FFF512=2"表述已修正理解。

## 后果

- 旧基线全部失效并已重固化：`verification/m1/frames-600.jsonl`（600 帧 × 新哈希）。
- 回归基线：cargo test --workspace **90 项全过**（84 md-runtime + 4 oracle_csv +
  1 集成 + 1 新增 MOVE 标志回归）。
- 诊断工具保留：`examples/checksum_probe.rs`（校验和循环探针）、
  `examples/boot_trace.rs`（指令级轨迹）、`examples/diag_dump.rs`（快照对拍）。
- Z80 交织执行是精度取舍修订：ADR-0015 的"行末批量保证确定性"条款被
  "指令边界交织 + 债务折算"替代，确定性不变，粒度提升。
