# ADR-0032：ADDQ/SUBQ 寄存器直接（An）quick data 不乘尺寸权重 + Z80 块指令 BC=0 回绕

| 字段 | 内容 |
|---|---|
| 状态 | 已接受（P9 运行时验证） |
| 日期 | 2026-12-10 |
| 关联 | ADR-0002（确定性周期表）、ADR-0019（Z80 交织执行）、P8 报告 §5（体机制缺口候选）、P9 报告 §3 |

## 背景

P8 遗留"装配 tick 体 31 行 vs GPGX ≥231 行"缺口（~80-90k 周期）在 v6
dump 对拍中定位到真根源，与"体更长"假设相反——**是引擎分派循环步进
翻倍把该做的事做漏了**：

游戏输入分派循环（WRAM $F700-$F74F 命令槽 ×2 手柄，每帧由 pad 读取
器填槽）位于 ROM `$2CA2-$2D0A`：

```
$2CA2: lea $F700.w,a0        ; 槽基址（绝对字 → $FFFFF700 WRAM，ADR-0014）
$2CA6: lea $F780.w,a1        ; 通道结构基址（字节交错布局，ADR-0019 同源）
$2CAA: move.w $F554,d0 / cmp.w $F552,d0 / bcc $2D0A   ; 通道数上界
$2CB4: move.w (a0),d0        ; 命令字（pad cmd：$0004=音符 on）
$2CB6: movea.l $2d0c(pc,d0.w),a2   ; 扩展字 $0054：scale=×1（字节索引表）
$2CBA: jsr (a2)              ; → $2D20（bset #7,$50(a1) + $2D5E 字段写入）
$2CBC: ADDQ.W #8,A0          ; 下一槽（$5048）
```

引擎旧实现（cpu.rs `exec_group5` An 直达分支）：

```rust
self.a[ea_r] = a.wrapping_add(size as u32 * data)   // size=1<<s
```

对 `$5048`（ADDQ.W #8,A0）加 **16** 而非 8：槽步进翻倍
（$F700→$F710→…），奇数槽 $F708/$F718/**$F728**/$F738/$F748 全部跳过；
对 `$5249`（ADDQ.W #1,A1）加 **2** 而非 1：通道基址同样翻倍。

**后果链**：pad2 命令槽 $F728（每帧被 pad 读取器 $2644 写入 cmd $0004，
两侧行为一致）永不分派 → `$2D20: bset.b #$7,$50(a1)` 在 a1=$F781 时
本应写的 **$F7D1 成为永不可达地址**（GPGX 每帧 bset+bclr ×2，引擎 0 写）
→ Z80 驱动通道 1 音符路径死 → ready 首脉冲 e829（GPGX g745，
lag=11 对齐期望 e734，滞后 95 帧）、ready 脉冲 67 vs 118。
该分歧对 oracle 四列（512/510/807/563）不可见（均为 68k 侧装配量），
故 P5-P8 五轮对拍未暴露——golden 600 帧基线也仅含 68k/总线状态哈希。

**语义依据（capstone 实证，与 Musashi 同源解码表）**：

- group5 size 字段（bits 7-6）：00→B、01→W、10→L、11→Scc/DBcc（EA=Dn
  细分 DBcc），无重叠。`$5341`（SUBQ.W #1,D1，MD 计数器惯用式）→ ss=01=W
  ✓；`$5200`（ADDQ.B #1,D0）→ ss=00=B ✓。
- **An 直达目标：操作数视为长字、quick data 即数值，尺寸字段不改变
  数值本身**（PRM：ADDQ/SUBQ/ADDA on An 全 32 位寄存器受影响）。
  `$5048 = ADDQ.W #8,A0` → +8；`$5488 = ADDQ.L #2,A0` → +2。
- ss=00 + An 组合 ISA 无定义（capstone 五例全部 invalid）→ 保留 ill()。
- Dn/存储器目标分支原实现正确（`add_flags(v, data, size)` 直接用 data），
  不改动。

## 决策

1. `exec_group5` An 直达分支改为 `a ± data`（data=0→8 已有），周期
   保持 8cy（ADDQ.W/L on An），注释锚定 ADR-0032 与依赖指令地址。
2. **连带修复**：Z80 块指令 LDI/LDIR、CPI/CPIR、INI/INIR、OUTI/OTIR
   的 `bc -= 1` 改 `wrapping_sub`——真实 Z80 语义 BC=0 = 0x10000 次
   回绕（21×65536 ≈ 1.376M 周期）。ADDQ 修复后通道 1 路径首次可达，
   驱动在 z80pc=$0560/$0325 以 BC=0 发 LDIR（三次实录），旧行为为
   subtract-with-overflow panic。
3. 诊断探针新增（`examples/`）：p9_dispatch_trace（逐指令轨迹）、
   p9_z80_dump（Z80 RAM 快照）、p9_hook_coverage（钩子覆盖率自检）。
   z80.rs 内 BC=0 LDIR 的 eprintln 诊断保留（低频、利于回归定位）。

## 后果

- 帧哈希自 f4 起漂移（分派循环每帧执行）→ M1 基线 frames-600
  **第六次重固化**（MD_RECOMP_REGEN=1，golden 自动护栏）。
- ready 首脉冲 e829 → **e736**（期望 e734，残差 2 帧）；ready 脉冲
  节奏仍稀疏（64 vs 118）——首脉冲后的节奏主体待 v7 dump 定位
  （候选：Z80 执行时间分布 / YM Timer 打拍 / ready 清除方），见
  next-steps-P9。
- YM 寄存器写 280,281 → 295,519（+15,238，通道 1 发声）；Z80 bank
  终态 00 → 12（驱动 bank 窗口首次切换）；Z80RAM 非零字节 2,407 →
  2,895。
- `cargo test --workspace` 97 项全绿（含 golden 第六次基线）。
- z80ram_sum ±1 存量经直接逐字节对拍证伪为**采样相位差**（GPGX
  f0010 ↔ 引擎 e0010 零字节差）；oracle 列的 ±1 噪声不再视为真实分歧。
- v4 任务 dump 对拍记录中"通道数 n：引擎 2、GPGX 1"**反向更正**：
  实际分派行为 GPGX 处理 2 通道（F7D0+F7D1 每帧）、引擎 1 通道；
  $F57D/$F57F 的 10/08 差异为另一语义（通道数指针低字节），与分派
  上界 $F552（两侧均 =4，boot $2C86 写入）无直接关系。
