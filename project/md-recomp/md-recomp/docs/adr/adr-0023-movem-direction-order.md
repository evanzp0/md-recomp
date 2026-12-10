# ADR-0023：MOVEM 存储方向迭代顺序修复（-(An) 布局镜像化）

- 状态：已采纳（2026-12-09，P5 轮）
- 关联：根因十（f294/f708 野跳 STOP）、ADR-0014（absw 符号扩展）
- 位置：`crates/md-runtime/src/cpu.rs` `movem_to_mem`

## 背景

引擎 f294（P4 轮）/f708（P5 轮初）两次"野跳 → 非法指令 → STOP $3FE 永久停机"。
f294 现场（engine_exec13 + p5_exc_trace 实测）：

- 校验和步（$415E 系列，IPL7）完成后，V-int 恰在 $41BC 打断，ISR 嵌套两层后
  `movem.l (a7)+,d0-d7/a0-a5`（$2E9A，掩码 $3FFF）恢复现场；
- 恢复后的寄存器呈**14 槽全反转**：`d0 ← 旧 a5`、`a5 ← 旧 d0`、`a0 ← 旧 d5`、
  `a1 ← 旧 d4`、`a2 ← 旧 d3`、`a3 ← 旧 d2`（EX 行 d0=$FFFF8000=旧 a5，
  a5=$002FFFFF=旧 d0，与入口快照逐一对照吻合）；
- 被打断的脚本步需要 a5（`tst.b $1A(a5)`）与 TD 分发器的任务槽指针，
  a5=$002FFFFF → TD `jsr (a0)` 取到垃圾任务指针 → 非法指令 → STOP #$2700
  （IPL=7，无中断可唤醒）→ f743/f744 装配触发永不达成。

## 根因

68000 PRM 的 MOVEM 规范：

- **存储方向（regs→mem）**：掩码为常规编码（bit0=A7、bit15=D0）；
  `-(An)` 形式自 bit0 向 bit15 迭代（A7/A6... 先传落**高**地址，D0 最后传落
  **最**低地址）——canonical 布局"D0 在块内最低地址"；
- **加载方向（mem→regs）**：掩码按规范**反转**编码（bit0=D0、bit15=A7），
  自 bit0 向 bit15 迭代（D0 先从最低地址弹出）。

游戏 ISR 对（$2E88/$2E9A）= push $FFFC（常规编码）+ pull $3FFF（反转编码），
两者在真机/GPGX 上是自洽的对称对。

旧引擎实现的错误组合：

| 方向 | 掩码解读 | 迭代顺序 | 布局 |
|---|---|---|---|
| push（旧） | 常规（正确） | bit15→bit0（**反**） | D0 落最高地址（镜像 ✗） |
| pull | 反转（正确） | bit0→bit0=D0（正确） | D0 从最低地址弹（✓） |

push 布局镜像 × pull 正确 = 恢复时全反转，与 f294 实测逐一吻合。
旧引擎push/pull 各自"看起来"自洽，但 push 相对真机镜像化；被中断现场只要
有跨 V-int 的活跃寄存器即损坏（f0-f293 因主循环寄存器均死值而潜伏）。

## 决策

`movem_to_mem` 的 predec 分支改为自 bit0 向 bit15 迭代（A7 先传→高地址，
D0 最后→最低地址）；non-predec 分支（直接/(An)+ 存储）自 bit15 向 bit0
（D0 先传落最低地址）。加载方向 `movem_from_mem` 维持不变（反转掩码解读
正确）。单测新增 `test_movem_isr_roundtrip`（游戏 ISR 掩码对全恢复）与
`test_movem_predec_layout`（canonical 布局）。

## 后果

- 被修正的寄存器现场改变了 f3 起的内部轨迹（指令数/PC 流），M1 基线
  frames-600.jsonl 已按回归纪律重固化（见 P5 报告 §5）；
- oracle 六列（ready/F807/F512/F510/F563/z80ram_sum）中除已知时序类残差外
  不受影响（ram_fff807/fff563 0-1800 全一致）。
