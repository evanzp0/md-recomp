# ADR-0017：P2 三项运行时正确性修复（V-int 门控 / 总线特判 / imm-SR 位宽）

| 字段 | 内容 |
|---|---|
| 状态 | 已接受（P2-Z80 运行时验证） |
| 日期 | 2026-12-07 |
| 关联 | ADR-0003（V-int）、ADR-0006（Z80 口）、ADR-0012（quirk）、ADR-0014（abs.W）、runtime-verification-M1.md §4 |

本 ADR 记录 P2 阶段由运行时证据链定位并修复的三个 M1 级缺陷。三者叠加
曾使游戏 boot 后永远无法进入主循环（V-int 死锁）。

## 修复 1：V-int 门控位（reg#1 bit5 IE1，原误用 bit6）

- 现象：boot 设 reg#1=0x24（DMA+IE1，display 关）后依赖 V-int 推进；
  旧门控要求 bit6（display enable）→ V-int 永不触发 → 主循环死等 VBLANK 标志。
- 证据：68000 语义标准 —— V-int 由 reg#1 bit5（IE1）门控，display enable（bit6）
  只控制渲染输出；显示关闭期间 V-int 照常产生（游戏加载画面时普遍依赖）。
- 修复：`run_line` 门控改为 `regs[1] & 0x20`。回归 `system::tests::test_vint_gated_by_ie1_bit5`。

## 修复 2：$A11100/$A11200 被总线 IO 分支吞掉

- 现象：68k 的 busreq 断言/释放与 Z80 reset 脉冲写入全部落到 io.write8(0x00)；
  读 $A11100 返回 IO 版本寄存器而非 busreq 状态。上传例程的"等待授予"环
  假通过；V-int handler（0x2E7E BTST 自旋）永久死锁（600 帧 exc=1 后停摆）。
- 根因：bus.rs 映射把 $A10000-$A1FFFF 整段给 IO，但 $A11100/$A11200 在真机上
  按 Z80 总线信号解码（地址区间名义重叠，硬件特判）。
- 修复：`bus_read8/bus_write8` 对 `0xA11100/0xA11200` 先于 IO 区间分支特判。
  回归 `system::tests::test_busreq_ports_not_swallowed_by_io`（三段式断言）。

## 修复 3：ORI/ANDI/EORI-to-SR 立即数位宽（8 位误用 → 16 位）

- 现象：`ANDI.W #$F8FF,SR`（idle 循环 0x3D4，清 IPL）实际执行成 `SR &= 0x00FF`
  —— IPL 位（bit8-10）原样保留 = 7 → level 6 V-int 被永久屏蔽。
- 根因：SR 形式（低 6 位=0x3C 且 s=1）的立即数是 16 位；原实现一律按
  CCR 形式（8 位）读低字节，且 s==1 分支缺失（SR 形式被当 CCR 处理）。
  同时发现 EORI-to-SR 误用 OR 逻辑。
- 修复：s==1 → `op_imm_sr`（字立即数，ImmSrMode::Ori/Andi/Eor 三模式）。
  回归 `cpu::tests::test_imm_sr_word_immediate`（含 EORI XOR 语义验证）。

## 修复后叠加效果

三项修复叠加 + ADR-0014（abs.W）后：V-int 每帧触发（600 帧 exc=597）、
V-int handler 每帧完整执行（含 per-frame DMA copy 597 次）、68k 直写 YM2612
回退路径打通（YM 寄存器写 62 次）、游戏进入稳定主循环（无异常风暴）。

## 后果

- M1 报告 §4"止步点"第 2/3 条（busreq 死锁、邮箱异常）全部失效；
  V-int handler 运行时序与静态解码一致。
- boot 状态机（$FFF512/$FFF510/$FFF54E 调度字节）仍未置位（见 ADR-0018
  与 runtime-verification-P2.md §3），display-on 尚未达成 —— 遗留给下一阶段。
