# 运行时验证报告 M1（md_yuyusfws.BIN）

> 日期：2026-12-07（接续 session）
> 关联契约：docs/task-contract-M1-CORE.md
> ROM：/home/z/my-project/upload/md_yuyusfws.BIN（不入库，见 recon-report §1 元数据）

## 1. 契约验收结论

| 验收项 | 命令 | 结果 |
|---|---|---|
| 全量单元测试 | `cargo test --workspace` | **55 passed / 0 failed** |
| headless 600 帧 | `cargo run -p md-game -- --headless 600 --rom <path> --dump frames.jsonl` | 正常退出，帧哈希非空，exc=0，无 STOP/地址错误风暴 |
| 指令吞吐 | — | ≈5.8M 指令 / 600 帧（≈9700 指令/帧），3390 fps 模拟速率 |

契约**通过**。

## 2. 本阶段发现并修复的 3 个总线级缺陷

三个缺陷均为 M1 范围内（stub 语义）的真实缺陷，修复后全部补回归测试。

### 2.1 YM2612 状态口返回 0xFF（忙）→ 死锁

- 现象：游戏 68k 直写辅助函数（ROM 0x38B7E：`TST.B (A0); BMI` 等待环，A0=$A04000）永久卡死。
- 根因：`z80.read8()` 对 `$A04000`（YM2612 状态口）落到默认分支返回 0xFF → bit7=忙 恒置位。
- 修复：stub 阶段返回 0x00（ready，计时器溢出位也清零）。
- 回归：`z80::tests::test_ym2612_status_ready`、`system::tests::test_ym2612_status_via_bus`。

### 2.2 VDP 寄存器文件"奇字节丢弃"→ VDP 永远无法初始化

- 现象：boot 的 VDP 初始化（JSR $0412，23 个寄存器写经 $C00004）全部丢失，regs 全 0。
- 根因：bus 的 VDP 分支按 `a & 0x1F` 只匹配 0x00/0x02/0x04/0x06/0x08/0x0A（偶 lane）。
  字写 `MOVE.W #$8104,$C00004` 分解为 `$C00004`(hi, latch) + `$C00005`(lo → **丢弃**)。
  数据口 `$C00001`、控制口 `$C00005`/`$C00007` 奇 lane 全部落入 `_ => {}`。
- 修复：lane 化模型 —— `lane = (a >> 1) & 7`：lane 0/1=数据（含镜像）、2/3=控制、4/5=HV；
  偶字节锁存、奇字节触发完整写入；读路径对称，并引入 16 位访问快照
  （data_latch/status_latch/hv_latch），保证字读两次 read8 看到同一快照、
  vint_pending 只在偶字节读时清除一次。
- 回归：`system::tests::test_vdp_ctrl_word_write_odd_lane`（寄存器写+VRAM 写+双口对）、
  `test_vdp_status_word_read_snapshot`。

### 2.3 VDP 状态 bit1（FIFO full）恒 1 → boot FIFO 空轮询死等

- 现象：boot $314-$31E `MOVE.W $C00004,D0; BTST #1,D0; BNE 轮询` 依赖 bit1=0（FIFO 空）。
- 根因：`status_read()` 基值误含 0x0002（FIFO full 位）。M1 无 FIFO 模型，full 应恒 0。
- 修复：基值改为 0x0001 | 0x0200 | 0x0400（bit0=1、bit2=FIFO empty=1、bit9/10=open bus=1）。
- 注：修复 2.2 之前该轮询因奇字节丢读"侥幸"通过（$C00005 读回 0），两个缺陷互相掩盖；
  必须同时修复。

## 3. 运行时行为验证（修复后）

Boot 流程实测（trace_instr + pc 采样直方图，`md-game --trace-pc`）：

1. TMSS stub → $A10008=0x00 / $A1000C=0xFF → 0x28C：`MOVE #$2700,SR` → BRA $2FA 真实初始化。
2. $2FA：TST.W $C00004 → Z80 reset 脉冲（$A11200 0→1）→ FIFO bit1 轮询通过（修复 2.3 后）。
3. WRAM $FFFF0000-$FFFFFF 清零（4080×4 unrolled）→ JSR $34DC（WRAM $F518/$F51A 初始化）。
4. JSR $0412 → BSR $4AA（把 ROM $04C8 的 23 字节表复制到 $F6D0，再写 23 个 VDP 寄存器）。
5. JSR $24E2 / $2C6C / $0A44 → busreq 释放确认 → 清 Z80 RAM 2KB。
6. JSR $375AA：Z80 驱动上传（6144 字节 → $A00000-$A017FF，实测 Z80 RAM 1175 个非零区间）。
7. 邮箱命令 4 写 $F80A → JSR $375A6 → 'TREASURE' WRAM 魔数检查（冷启动）→ $3398 全量初始化。
8. $3398：WRAM 变量区清零 → JSR $2C62 / $33BC（变量表初始化）。

**已证实的游戏行为**（帧哈希稳定、无异常）：
- VDP 寄存器写到达硬件：#0={62,6A,88}、#1=00、#15=01（auto-inc）、#18=41、#19=FF、#20=FF、#23=80（DMA-from-ROM 配置就绪，未触发——reg#1 bit5 未置位，与真实硬件语义一致）。
- 声音：boot 上传 Z80 驱动后，68k 进入**无 Z80 回退路径**（$A01F2A 就绪标志==0 → 68k 直写 YM2612）：每帧重复乐器寄存器编程（reg 0x40-0x4E 序列），执行热点 78% 位于 YM 直写例程（0x38B4A-0x38C2C）。

## 4. 当前已知止步点（Phase 2 入口）

游戏在 boot 后期进入 68k 声音回退循环，**未在 600 帧内到达 VDP display-on（reg#1 bit6）**。
关键证据：

1. 邮箱地址异常：声音命令层用 **abs.W $F807/$F809**（→ ROM 区 $0000F807）而非预期的
   Z80 邮箱 abs.L $A01F07；`LEA $FBA0,A0` 乐器表、`LEA $F800,A0` CLR 循环、
   `LEA $FBE0/$FC00` 命令块拷贝全部指向 ROM 低地址区。写 ROM 被忽略（ADR-0001），
   读 ROM 返回静态数据。该模式与"盗版/改编 ROM"头部证据（recon §1：校验和不符、
   字段左移）一致，疑为构建工具链的地址位宽缺陷（abs.W 丢失高位前缀）。
2. 后果：$F807 邮箱轮询（CMP #$FF）读到 ROM 常量 0x80 ≠ 0xFF，永不"空闲"；
   $A01F2A 就绪标志无 Z80 执行恒为 0 → 68k 回退路径自旋。
3. 结论：**必须实现 Z80 解释器（Phase 2）**才能进一步验证：
   - 若真实硬件上该 ROM 可运行，则需要 Z80 驱动执行来推进握手；
   - 若 ROM 自身存在构建缺陷，可用 BizHawk（Genesis Plus GX）oracle dump 对照
     $F807/$A01F2A 运行时值判别（oracle-tools §1）。
4. V-int 依赖：reg#1 bit6 未置位前 V-int 不触发（system.rs 门控正确）；
   调度器/中断链路本身已被 Z80 上传流程与 busreq 握手路径覆盖验证。

## 5. 交付物与工具

- `md-game --trace-pc`：pc 采样直方图（256B 窗口，每 4096 指令采样）——热点诊断工具。
- `md-game --trace-cpu / --trace-vdp`：事件 trace（V-int/busreq/寄存器/DMA）。
- 帧哈希 dump（JSONL，格式见 frame-hash 字段冻结定义）：`/tmp/final_frames.jsonl`（600 帧）。
- 测试基线：55 单元测试（含 3 个本阶段新增回归）。

## 6. 下一步（对齐 plan-v2 Phase 2）

1. Z80 解释器（DI/EI、寄存器、LD/OUT/JP/CALL、银行窗口）→ 驱动执行 → 邮箱握手。
2. YM2612 寄存器模型 + PSG → 命令级 dump 比对（ADR-0006）。
3. 用 oracle dump 验证 $F807 邮箱异常在真实硬件上的行为，落盘 ADR。
4. VDP 渲染后端（tile/sprite/栅格）与 gate-2.2 证据包。
