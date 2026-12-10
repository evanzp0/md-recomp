# P5 根因十闭环报告：三引擎缺陷修复（movem / low_ram / valid_data_ea）

> 日期：2026-12-09（第五轮 / P5）｜ 方法：v4 dump 逐事件对拍 + 引擎侧探针
> （p5_exc_trace / p5_cksum_trace / p4_exec_trace）+ Python 逐字累加对照。
> 全程串行前台。输入：`rom/md_yuyusfws.BIN`、`dump/md_diag_*`（v4，无需新 dump）。

## 1. 结论（一句话）

**根因十的"野跳 → STOP $3FE → f743/f744 装配永不触发"链条已闭环**：引擎
存在三个互相叠加的缺陷（MOVEM 存储布局镜像化 / ADR-0022 low_ram 遮蔽 ROM /
valid_data_ea 误拒 (An) 寻址），修复后 1800 帧不再停机（终点 pc=$3048 主循环），
装配链于引擎 f709/f710 触发（GPGX 为 f743/f744，34 帧差 = 校验和迭代周期
折算偏差，ADR-0015 口径，见 §4）。

## 2. 三个缺陷与证据链

### 2.1 MOVEM 存储方向迭代反序（ADR-0023）

- f294（P4 trace）：校验和步后 V-int 于 $41BC 打断，ISR 双层嵌套恢复现场
  时 14 槽全反转（d0←旧a5、a5←旧d0、a0←旧d5…，EX 行寄存器逐一对照）；
- 脚本步 `tst.b $1A(a5)` 与 TD 分发器依赖 a5 → 拿到 $002FFFFF（校验和 d0 值）
  → `jsr (a0)` 取垃圾指针 → 非法 → STOP #$2700（IPL7 不可唤醒）→
  f743/f744 装配触发永不达成；
- 真机规范：存储方向掩码常规编码 + `-(An)` 自 bit0 向 bit15 迭代（D0 落最低
  地址）；加载方向掩码反转编码 + bit0 向上（D0 先弹）。旧引擎 push 迭代反序。
- 游戏 ISR 对（$2E88 push $FFFC / $2E9A pull $3FFF）在真机上自洽。

### 2.2 ADR-0022 low_ram 遮蔽 ROM $8000-$9FFF（ADR-0024，撤销）

- 校验和 $4302 逐字累加 ROM $200-$2FFFFF（1,572,608 字）应为 $D13B
  （= ROM[$18E] 头部校验和字段；Python 全 ROM 仿真一致）；
- 引擎得 $8CFF；逐帧（p5_cksum_trace，K=256）首个坏迭代恰在 a0 跨 $8000：
  差值 $A060 = ROM word[$8000]，即读到了 low_ram 的 0；
- 任务表（$3576/$3584 安装、$3522 清零）全部走 `$8000.W` 符号扩展 → WRAM
  （ADR-0014），与 $008000 无关——ADR-0022 系把 BizHawk WRAM 偏移写事件
  误读为绝对地址写。GPGX 校验和通过 ⇒ 其必然把 $8000-$9FFF 读作 ROM。

### 2.3 valid_data_ea 误拒 (An)（ADR-0025）

- 修复 2.1/2.2 后暴露 f708 新野点：通道 VM 命令分发后首条
  `$38500: ADD.L (A4),D0`（$D08C）被判 illegal → vec4 → STOP；
- 数据类操作有效 EA = 除 7.4（立即数）外全部模式，含 mode=1 与 7.0-7.3
  （游戏 $50A `OR.W (pc,d1.w),D0` 在用——曾试拒绝线提到 7.2，f9 即炸回退）；
- 修正 = 旧判据仅删除 `mode != 1` 项。

## 3. 修复后对拍结果（headless 1800，oracle 六列）

| 观测 | 引擎 | GPGX | 判定 |
|---|---|---|---|
| $F512=2（装配命令） | f709 | f744 | ✓ 达成（34 帧早，§4） |
| $F510=4（装配标志） | f710 | f745 | ✓ 达成（同步粘滞） |
| ram_fff807 | 0-1800 | 0-1800 | **全一致** |
| ram_fff563 基值 | 0-1800 | 0-1800 | **全一致**（f710 起 ±1 级相位差异见 §4） |
| vec4 非法异常 | 0 次（f0-1800） | 0 次 | ✓ 消除 |
| 终点 PC | $3048 运行中 | $2D0A 运行中 | ✓ 不再停机（帧界采样点不同） |
| VDP DMA copy | 2,978 次 | — | ✓ 装配 VRAM 拷贝已跑 |
| ready_1f2a | f8 瞬态 + f745+ 无脉冲 | f8 瞬态 + f745+ $4000 脉冲 ×140 | ⚠ Z80 驱动层（§4） |
| z80ram_sum | f10 起 ±1；f750 起差 19,607 | — | ⚠ Z80 驱动层（§4） |

## 4. 遗留与量化（下一轮输入）

1. **34 帧装配提前**：校验和循环 `add.w (a0)+,d1`(8cy) + `cmp.l a0,d0`(6cy)
   + `bcc.b`(10cy) ≈ 24cy/迭代，GPGX 5,251 迭代/帧（≈126K 周期帧预算吻合）；
   引擎 5,846 迭代/帧 ≈ 21.9cy/迭代 —— 引擎周期表少记约 2cy/迭代（CMPA.L
   与 BCC-taken 嫌疑最大）。**本轮未改周期表**：ADR-0015/0019 的 Z80 release
   窗口模型按现行周期表调平（f807/F700/F7D0 现全对齐），顺手改有回归风险，
   按"不顺手改"纪律单独立项。若修：预期装配对齐 f743/f744，z80ram ±1 亦可能
   随之收敛，需全量复跑。
2. **Z80 驱动运行层**：引擎 Z80 累计仅 15 条指令（驱动初始化），主循环未跑：
   ready_1f2a=$4000 脉冲（GPGX f745/f748/f750/…/f1799 共 140 帧）不出现；
   f750 起 z80ram_sum 差 19,607（GPGX 驱动运行态写入）。属 2.3 音频后端
   "Z80 驱动真路径"范围（next-steps-P4.md §2）。
3. **f8 ready 瞬态**（GPGX 256 vs 引擎 0）：维持 P3 结论（上传窗口 Z80 执行
   进度近似差异，ADR-0015 口径内）。
4. **f563 相位差**（f710 起 1091 帧 ±1 级差异）：$F563 计数与装配后 ISR
   $F000 链每帧 +1/-1 的相位差，随 §4.1 周期表收敛复核。

## 5. 基线与纪律

- M1 基线 frames-600.jsonl **已重固化**（首变帧 f3——movem 修复后首个 V-int
  即改变现场恢复，旧基线对应带缺陷引擎；帧 0 哈希两版完全一致）；
- `cargo test --workspace` 96 通过（含新增 test_movem_isr_roundtrip /
  test_movem_predec_layout）；
- 回归纪律声明（每个修复附"为什么之前的测试没拦住它"）：movem——潜伏寄存器
  死值路径，oracle 六列不敏感；low_ram——校验和列不在 oracle 六列；
  valid_data_ea——同前。

## 6. 证据文件

| 文件 | 内容 |
|---|---|
| `data/engine_exc_fixed.csv.gz` | 修复后 1800 帧 EXC+WR trace（p5_exc_trace，零 vec4） |
| `data/engine_ck_engine.csv.gz` / `data/engine_ck_dense.csv.gz` | 校验和循环逐帧/加密采样（p5_cksum_trace） |
| `data/oracle_gpgx_vs_engine_final.txt` | 最终 oracle 六列 diff 摘要 |
| `data/gpgx_exec_seq_f0-30.txt` 等 | GPGX/引擎 EX 序列与写事件提取（对拍中间产物） |
| `data/engine_exec14.csv.gz` | 仅 ADR-0023/0024 修复时 760 帧 trace，含 f708 野跳（ADR-0025 证据） |
| `../../tools/p5_*.py`、`../../tools/dis68k.py` | 本轮分析脚本（可对任意帧重跑） |
