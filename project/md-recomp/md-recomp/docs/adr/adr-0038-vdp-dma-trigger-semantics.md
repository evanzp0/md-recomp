# ADR-0038：VDP DMA 触发语义修正（触发点/使能位/类型解码/成本）

| 字段 | 内容 |
|---|---|
| 状态 | accepted（运行时语义修复，golden 第八次重固化） |
| 日期 | 2026-12-11（P16） |
| 关联 | ADR-0027/0029（H-int 模型与 DMA 计费）、ADR-0036/0037 |
| 证据 | `verification/p16-v12-reqchain-20261211/report.md`、GPGX `vdp_ctrl.c vdp_68k_ctrl_w` 逐行比对、v12 dump（`dump/v12/`）、探针 `p16_hint_probe` / `p16_boot_regs` / `p15_song_request` |
| 影响 | bit6（$F50E bit6）首次在引擎出现；游戏时钟对齐偏差 +12 帧 → +5 帧 |

## 一、背景

P13/P14/P15 把 bit6 缺失归因于"68k 声音请求链缺失"（P15）与"链路时长不足"
（P13 §2.5：bit6 出现当且仅当 09 态 H-int（l204）进入时 $F50E bit7=1，即
V-int 链跨度 ≥242 行）。P16 用 v12 dump（GPGX 侧新增 $F560-$F564/$F80A/
$F809 写钩）对拍后推翻"P15 请求链缺失"表述（对拍窗口错位 + $F562 模型
错误），并把分歧定位到 V-int 链与 H-int#1 的消费顺序：

- **GPGX（v12 证据 + BizHawk 帧边界 = VBLANK 起点 l224）**：8B 请求在
  主循环写入（f743）；f744 V-int 链：入口 → VM 启动 → $614 DMA 冲刷 →
  **H-int#1（下一屏 l9）抢先**：B8 态门控调用完成 8B drain + 通道装载；
  链继续 → 链内门控调用完成邮箱命令（FFD/FFE/FFB）+ 大编程（158 笔 YM）；
  H-int#3（l204）09 态 → $32D6 看到 bit7=1 → **bit6 置位 C1→C0**；链在
  次屏 VBLANK 才闭合。
- **引擎（修复前）**：链的 $614 冲刷仅 ~17 行（GPGX ~40+ 行），链的门控
  调用在 H-int#1 之前（f732 l256）就完成了 drain → H-int#1 门控发现
  $F564 忙 → 仅 $F563++ 排队 → 大编程落到主循环 $219F0（链外）→ 链在
  l54 闭合 → l204 的 09 态 H-int 看到 bit7=0 → bit6 永不置位。

## 二、根因：引擎 VDP DMA 三处语义错误（对照 GPGX `vdp_68k_ctrl_w` 原文）

1. **触发点错误**：引擎在 `reg#23 写入` 时触发 DMA；GPGX 在**第二地址字
   完成（code CD5 = bit5 置位）**时触发。游戏的 DMA 块按 [长度/源寄存器]
   → [地址字对] → [触发] 顺序写入，旧实现在 reg#23 写入时用**旧地址/旧
   长度**执行 DMA（数据落点错乱），而真正的触发字从未生效。
2. **使能位错误**：引擎用 `reg#1 bit5（0x20，IE1/显示域）`；GPGX 用
   `reg#1 bit4（0x10，DMA 使能）`。游戏围绕每次 DMA 突发临时置
   reg#1=0x34（bit5+bit4+bit2）再回到 0x24 —— 旧判定在 reg#1=0x24 稳态
   下误触发、在 0x34 突发窗口语义与 GPGX 不一致。
3. **类型解码错位**：GPGX `reg#23>>6`：0/1 = 68k 总线源（ROM，VDP 自取，
   68k 冻结）；2 = fill（挂起到首个数据口写，填充值 = 首写数据字高字节）；
   3 = copy。引擎旧解码 `mode&0x80 / mode&0x40`：type 2/3 都当 from-ROM、
   type 0/1 当 fill —— 游戏 $614 冲刷的 8 笔 512 字 from-ROM DMA 被当
   fill/copy 误执行，**VRAM 数据错乱且停摆成本错**。
4. **成本偏差**：copy 旧实现 2 周期/字（=1 字节/字）；GPGX 空槽模型
   blanking H40 = 204 字节/行 ≈ 2.4 周期/字节，copy/rom 均为 ~4 周期/字。
   修正后 from-ROM/copy 均 4 周期/字（fill 保持 2 周期/字节 ≈ 203 字节/行）。

## 三、修复内容（`vdp.rs` + `system.rs`）

1. `Vdp` 新增 `code`（CD0-CD5，GPGX 同源：阶段 1 低 2 位 + 阶段 2 高 4 位）、
   `dmafill_pending`、`fill_value`（数据字高字节）。
2. `ctrl_phase2`：维护 code；CD5 + reg#1 bit4 + `reg#23>>6==2` → 置
   `dmafill_pending`（fill 挂起）。
3. `phase2_dma_trigger()`：CD5 + reg#1 bit4 + type≠2 → system.rs 在
   phase2 后立即 `trigger_dma()`。
4. **删除**旧 `reg == 23` 触发块。
5. 数据口写（lane 0/1 完成字写时）：`dmafill_pending` → 触发 fill，
   `fill_value = w>>8`。
6. `run_dma`：类型按 `regs[23]>>6` 分派（0/1 from-ROM 4/字；3 copy 4/字；
   2 fill 2/字节）。

## 四、验证结果

| 观测 | 修复前 | **修复后** | GPGX v12 |
|---|---|---|---|
| $614 冲刷停摆（f734，8 块） | 8×1026 = 17 行 | **8×2052 = 34 行** | ~40 行（同源模型） |
| 8B drain 位置 | f732 l257（链内 gate） | **f735 l17（H-int#1 门控）** | f744 链后 H-int#1（BizHawk 帧） |
| 邮箱命令 + 大编程 | 主循环 f733 l73（链外） | **链内门控调用** | 链内 |
| **bit6（$F50E bit6）** | 从未出现 | **f735 l206 C1 → l207 C0** | f744 C1@32E2 → C0@330E |
| 稳态 09 态 H-int | bpl（无 bit6） | **f736 起每帧 81→80→00** | ×1055 帧同模式 |
| 游戏时钟对齐（VM 启动 V-int 计数） | 732（GPGX 744，+12 快） | **739（−5 快）** | 744 |
| golden_frames_600 | 第七次固化 | **第八次重固化（帧 3 起漂移，预期内）** | — |
| cargo test --workspace | 全绿 | **全绿（4+1+91+1）** | — |

## 五、后果与遗留

1. bit6 门控（$2F74 btst#6）现在按 GPGX 节奏开合；VM 路径选择逐帧可对拍。
2. VRAM 内容随 DMA 语义修正而变（引导帧 3 起漂移）——**p6_vram_dump 重对拍
   从"待办"升级为"必做"**（2.2 人工关卡前置）。
3. 遗留（P17）：链闭合时长引擎 ~150 行 vs GPGX ~500 行（大编程 YM 写节奏
   = $A01F2A 握手轮询驱动，Z80 侧响应时序待标定）；ready 重合率重测；
   引擎仍快 5 帧（引导期 fill 成本 2 周期/字节 vs GPGX 203 字节/行 口径微差
   + 其他小项累积）。
4. `p16_hint_probe` / `p16_boot_regs` 入 examples（诊断工具随包）。
