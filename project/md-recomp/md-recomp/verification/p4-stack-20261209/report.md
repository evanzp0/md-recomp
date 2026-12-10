# P4 栈窗验证报告：全 WRAM watch 重跑（通道 VM 覆写假设验证）

> 日期：2026-12-09（第四轮续 / 第五次会话）
> 方法：`p4_exec_trace` wram_watch 扩至全 WRAM `(0x0000,0xFFFF)`，debug 构建，
> 400 帧（f0-f399），前台串行。与上一轮 engine_exec9 EX 事件流逐行 diff 完全
> 一致（0 差异），确认同一引擎轨迹上的有效重跑。
> 输入：`rom/md_yuyusfws.BIN`；输出：`data/engine_exec13.csv`（10.9MB，251,765+ 行）。

## 1. 验证目标（用户上一轮结论待验证假设）

> "主任务 rts（a7=$FFFE2C）与 movem（a7=$FFFE64）之间 a7 变了 0x38——说明 bsr
> 返回地址槽 $FFFE28 被通道 VM 覆写，rts 弹到了别处再绕回。"

## 2. 关键发现一：trace 回调语义陷阱（本轮最重要修正）

`cpu.rs step()`（L308-316）：

```rust
let op = BusAccess::read16(bus, self.pc);
let op_pc = self.pc;
self.pc = self.pc.wrapping_add(2);
let cyc = self.execute(bus, op);          // ← 先执行
if self.trace_instr.is_some() {
    t(op_pc, op, self);                   // ← 后回调：寄存器快照 = 执行【后】
}
```

**EX 行打印的全部寄存器（含 a7）是指令执行后的状态，不是执行前。**
此前（含上一轮）把 "MT_RET2 a7=$FFFE2C" 解读为 "rts 执行前 a7=$FFFE2C"，进而
推出 "rts 弹出 [$FFFE2C]=$FFFF8000 野跳"——**该解读为误判**。全 WRAM watch 的
逐字节栈写重建证明 [$FFFE2C]=$FFFF8000（movem 压栈的 D 残值）从未被弹出。

## 3. 关键发现二：f294 主任务窗口完整调用链重建（双 ISR 嵌套，全部正常）

栈写逐字节重建（p4_stack_rebuild.py）+ 反汇编闭环：

```
第一段 V-int ISR（异常点：主循环，压栈后 a7=FFFEA6）
  $2E5E ori #700,sr → busreq 等待循环（$F807≠$FF 走 $2E7E）
  $2E88 movem.l #FFFC,-(a7)  14 长（D2-D7/A0-A6）→ 写 [FE6E-FEA2]，a7=FFFE6E
  $2E8C-$2E96 等 VDP 帧标志（$C00004 bit3）
  $2E98 bsr.b $2EA0          → 压 [FE6A]=$00002E9A   （写者 pc=2E98 ✓）
  $2EA0 move.w $F510,d0      （$F510=0 继续）
  $2EAE jsr $307C            → 压 [FE66]=$00002EB4   （写者 pc=2EAE ✓）
  $307C 主循环钩子执行，rts 弹回 $2EB4
  $2EDA andi.w #$F8FF,sr     ← 解除中断屏蔽 → 允许嵌套
  —— 第二段 V-int 在 $2EDE 执行前应答（异常压栈 PC=$2EDE SR=$2011，写 [FE64-69]，a7=FFFE64）
第二段 V-int ISR
  $2E5E-$2E7A：$F807=$FF → 直接 movem
  $2E88 movem 14 长          → 写 [FE2C-FE60]，a7=FFFE2C
  $2E98 bsr.b $2EA0          → 压 [FE28]=$00002E9A   （写者 pc=2E98 ✓）
  $2EAE jsr $307C            → 压 [FE24]=$00002EB4   （写者 pc=2EAE ✓）
  $307C rts → $2EB4 → $2EDE jmp $219AC              （ISR_JMPMT）
主任务（第一遍，a7=FFFE28）
  $219DE jsr $375A6          → 压 [FE24]=$000219E4   （写者 pc=219DE ✓）
  $375A6 通道 VM：4×jsr（$38C2E/$389A8/$3893A/$37CB4）全部压 [FE20] 且配对 rts
  $37656 rts 弹 [FE24] → $219E4 clr.b $F564
  $219E8 rts（MT_RET2）      → 弹 [FE28]=$00002E9A   → 直接回第二段 ISR $2E9A
第二段 ISR 收尾
  $2E9A movem.l (a7)+ 14 长  → a7 = FFFE2C + 0x38 = FFFE64（ISR_MOVEM ✓）
  $2E9E rte                  → 弹回第一段 ISR 的 $2EDE，a7=FFFE6A
第一段 ISR 继续
  $2EDE jmp $219AC → 主任务（第二遍，a7=FFFE6A）
  $219DE jsr $375A6          → 压 [FE66]=$000219E4   （第二遍 ✓）
  …… 同构 → MT_RET2 弹 [FE68]=$00002E9A → rte → 回主循环 → TD 步
```

每一条栈写都有对应的反汇编指令，写者 PC、槽地址、值三者全部吻合；
两条嵌套 ISR 的 4 个 jsr/bsr 压栈全部配对 rts/rte。

## 4. 结论

1. **"bsr 返回地址槽 $FFFE28 被通道 VM 覆写"假设：证伪。**
   [$FFFE28]=$00002E9A 的唯一写者是 ISR 自身的 `bsr.b $2EA0`（$2E98）。通道 VM
   （$375A6 及其子函数 $37CB4/$38C2E/$389A8/$3893A/$37656 链）只写 [FE20]
   （第一遍）/ [FE64-FE66]（第二遍）两个临时槽，且全部配对，**从未触碰 [FE28]**。
2. **"rts 弹到别处再绕回"：不存在。** 主任务 $219E8 的 rts 弹出的正是 ISR 预压
   的 trampoline $2E9A，直接返回 ISR 收尾（movem+rte），无野跳。
3. **"a7 变了 0x38"的真正来源**：`movem.l (a7)+`（$2E9A，14 长字 = 56 = 0x38 字节）
   的正常弹栈 + trace 回调"执行后"语义的叠加假象。两处 MT_RET2 → ISR_MOVEM 的
   a7 差值恒为 0x38，与 movem 长度精确吻合，属正常行为。
4. **trace 后语义修正波及面**：仅影响 EX 行寄存器值的解读；WR 行（写者 PC/
   地址/值）是执行中实时记录，不受影响。P3 报告的写事件链分析全部有效。
   "根因十"（分支状态机提前运行，$F54E 时序分歧）的结论基于 WR/快照对比，
   仍然成立；但其中对"主任务 rts 异常"的任何描述须按本报告修正。

## 5. 遗留问题

1. **f294 后引擎 STOP**（pc=$0003FE，f295-f400 无 EX 事件，exc 23→26）：
   TD 步之后的稳态循环里引擎再次进入长循环并最终 STOP。与本验证目标无关，
   但属于 boot 链下一个卡点，随根因十修复一并处理。
2. 上一轮遗留（z80ram_sum ±1 残差、f8 ready_1f2a 瞬态、第 5 个 release 点）
   维持原状，随根因十修复后复核。
3. 通道 VM 分发路径 $F809 旧值的每帧演化未在 trace 中留证（d7 无界标快照）；
   后续若需可加 $37CB6 读点。

## 6. 证据文件

| 文件 | 内容 |
|---|---|
| `data/engine_exec13.csv.gz` | 400 帧全 WRAM watch trace（EX 140 条尾环版） |
| `data/p4_stack_rebuild.py` | 栈窗逐字节重建脚本（WR 事件 → 时间线/槽布局） |
| `scripts/dis68k.py` | 反汇编工具（capstone，ROM 总线地址=文件偏移） |
