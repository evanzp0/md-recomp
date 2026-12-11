# P16 报告：v12 请求链对拍 + ADR-0038 DMA 语义修复 —— bit6 首次出现

> 日期：2026-12-11（第二十轮 / P16）｜ 输入：`dump/v12/`（用户随仓库回传，
> 47 文件与 v11 同规格）+ GPGX `vdp_ctrl.c` 逐行比对 + ROM 反汇编 +
> 引擎探针 `p15_song_request` / 新探针 `p16_hint_probe` / `p16_boot_regs`。
> 全程串行前台。数据留存：本目录 `data/`。

## 1. 结论（五句话）

1. **P15 的"引擎命令流缺失"是对拍窗口错位**：GPGX $A01FFE 命令在
   0-760 帧内同样是零（首个真实命令 f744 值 03）；按 +12 对齐，引擎
   f733 命令 03 ↔ GPGX f744 命令 03，两侧命令流在可比窗口内一致。
   f8 的 ready=0x0100 也是瞬态（Z80 引导码 $0008 写 01、$005A 进等待
   环前清零），引擎引导更快（f3 vs f8）落在采样点之间，非功能分歧。
2. **P15 的"$F562 请求字节"模型作废**：v12 显示 GPGX 1800 帧内 $F562
   仅 1 笔 init 写（f1 pc=00025E）、$F561/$F563 零写；真实请求 =
   $021970 直写 $F80A（引擎同指令 02196C，PC 差 4 字节 = 两侧钩子
   指令内/后口径差）。$21960 = 4 槽队列写入器（bit7=占用），117 处
   游戏调用点；引擎与 GPGX 的请求链**完全一致**。
3. **bit6 机制逐指令钉死**（GPGX f744 帧 250 事件 + BizHawk 帧边界 =
   VBLANK 起点 l224 重映射）：8B 请求主循环写（f743）→ f744 链
   （VBLANK）VM 启动 → **H-int#1（次屏 l9，B8 态）抢先：门控调用完成
   drain + 通道装载（8 笔 YM）** → 链内门控调用完成邮箱命令
   （FFD=01/FFE=03/FFB=00 @ $376EC-$37710）+ 大编程（158 笔 YM，
   $A01F2A 握手轮询交错）→ **H-int#3（l204，09 态）→ $32D6
   tst.w $F50E（bit15 = $F50E bit7，字测试高位即 $F50E 自身 bit7）
   → bit7=1（链仍开）→ $32DC bset#6 → C1 → $3308 bclr#0 → C0**。
4. **根因 = 引擎 VDP DMA 三处语义错误（ADR-0038）**：触发点应为第二
   地址字（CD5）而非 reg#23 写；使能位应为 reg#1 bit4（0x10）而非
   bit5；类型应按 reg#23>>6（0/1=68k 总线源、2=fill、3=copy）而非
   mode&0x80/0x40。修复后 $614 冲刷停摆 17→34 行，链内门控调用推后，
   **H-int#1 抢先 drain（f735 l17）→ 链内大编程 → f735 l206
   F50E=81→C1→C0 —— bit6 首次在引擎出现**；f736 起稳态 81→80→00
   与 GPGX ×1055 帧模式同构。
5. **回归**：cargo test --workspace 全绿（4+1+91+1）；golden_frames_600
   按回归纪律第八次重固化（帧 3 起漂移 = DMA 语义修正的预期传播，
   instr_count 0-600 帧 35780 → 30656，停摆变长的直接体现）。

## 2. 证据链

### 2.1 v12 请求链对拍（data/p16a_v12_request_chain.txt、p16b_engine_f80x.txt）

| 观测 | GPGX v12（0-1800） | 引擎（0-760） | 判读 |
|---|---|---|---|
| $F562 写 | 1（f1 init 00） | 0 | P15 模型作废 |
| $F563 写 | 0 | 0 | busy 路径从未走 |
| $F564 busy | 1495 置 + 1495 清 | 对称 | 每帧恰好 1 次门控调用 |
| $F80A 请求 | 62 笔（f8 init 04、f743 8B、f798+ SFX 流） | 8 笔（f5 init 04、f733 8B） | 同构 |
| $F809 消费 | 1529 笔（037CC0=FF） | 477 笔（037CBA=FF） | 同构 |

### 2.2 BizHawk 帧边界重映射（data/p16a2_v12_mailbox_timeline.txt）

BizHawk 帧 N = [screen N l224-261] + [screen N+1 l0-223]（V-int 在帧首
事件）。此映射下 v12 事件序与 GPGX 源码（VBLANK 循环无 H-int 逻辑，
active 行首 H-int 检查）完全自洽；f744 的 H-int#1/#2/#3 = screen 745 的
l9/l19/l204。ADR-0027 模型四条全部成立，无需修改。

### 2.3 ADR-0038 修复前后（data/p16_hint_probe*.csv、p16_engine_song_request*.csv）

| 事件 | 修复前 | 修复后 |
|---|---|---|
| f734 链 $614 冲刷 | 8×1026 周期（错类型错地址） | 8×2052 周期（from-ROM 正确长度） |
| 8B drain | f732 l257（链内） | f735 l17（H-int#1 门控） |
| $F50E bit6 | 无 | **f735 l206 C1 → l207 C0** |
| 引导 VRAM 清零 fill | from-ROM 误执行（错数据） | fill 262144 周期（f3） |
| 游戏时钟 | VM 启动 V-int #732 | VM 启动 V-int #739 |

### 2.4 引导期 DMA 纪律（data/p16_boot_regs_postfix.txt）

游戏围绕 DMA 突发临时置 reg#1=0x34（bit5+bit4+bit2）再回 0x24；
f2 的 VRAM 清零 fill（reg#23=0x80 + 数据口首写触发）验证了 fill 挂起
路径；f734 的 8×2052 验证了 from-ROM 路径与成本。

## 3. 当前量化状态

| 观测 | P15 | **P16** | GPGX v12 |
|---|---|---|---|
| bit6（$F50E bit6） | 无 | **f735 起 C1/C0，稳态开合** | f744 起 |
| 8B drain 消费点 | 链内门控 | **H-int#1 门控** | H-int#1（次屏 l9） |
| 大编程位置 | 主循环（链外） | **链内门控调用** | 链内 |
| 链闭合时长 | ~90 行 | **~150 行** | ~500 行 |
| 游戏时钟对齐 | +12 快 | **+5 快** | 基准 |
| $F562/$F563 写 | 模型存疑 | **0（两侧一致）** | 0 |
| cargo test --workspace | 全绿 | **全绿（4+1+91+1）** | — |
| golden_frames_600 | 第七次固化 | **第八次重固化** | — |

## 4. P17 工作序（串行前台）

1. **链闭合时长标定**：GPGX 链 ~500 行（f744 链跨两屏闭合），引擎
   ~150 行。差异主体 = 大编程 158 笔 YM 写的节奏（$38BDE 轮询
   $A01F2A 握手，GPGX ~555 周期/笔 vs 引擎 ADR-0037 busy 192 周期/笔
   + Z80 响应时序）。**不要盲调**：先跑 v12 对拍（YM0W/YM1W +
   R_A01F2A 事件序，data 已存）与引擎 p15_instr_trace 窗口轨迹逐笔
   对齐，确认引擎 Z80 侧 $1F2A 置位节奏（$005D 主循环 → 命令处理 →
   $1F2A 写）与 GPGX 的差值，按差值修 Z80/邮箱时序（ADR-0037 口径
   可能需要修订）。
2. **ready 重合率重测**：bit6 链路收敛后重跑 ready 对拍（P11 §6 口径
   ≥90%），GPGX 侧用 v12 frames ready_1f2a 列（Z80 RAM $1F2A 字）。
3. **装配相位重评**：游戏时钟 +5 快（VM 启动引擎 V-int #739 vs GPGX
   #744）。引导期差异主体：f3 fill 262144 周期（引擎 2 周期/字节 ≈
   244 字节/行 vs GPGX 203 字节/行 ≈ 2.4 周期/字节）——若需逐帧对齐，
   把 fill 成本调到 2.4 周期/字节并重固化。**先做 1/2 再决定是否动**。
4. **VRAM 重对拍（2.2 前置）**：DMA 语义修正后 VRAM 内容已变，
   `p6_vram_dump` 必须重跑（v12 z80 快照 + BizHawk VRAM dump 需用户
   侧配合，见 §5）。
5. **回归纪律**：cargo test --workspace + golden（第八次固化为新基线）。
6. **收尾**：更新 next-steps-P16/handoff.md → 清理 → 打包 → CHAT 详述。

## 5. 用户侧请求（P17 可选前置）

若 P17 要做 VRAM 重对拍：BizHawk 跑到 f760，导出 VRAM/CRAM dump
（v11/v12 脚本已含 VRAM 采样列，或用 BizHawk Hex Editor 手动导出）。
不跑也不阻塞 1/2/3。

## 6. 产物

| 文件 | 说明 |
|---|---|
| `verification/p16-v12-reqchain-20261211/report.md` | 本报告 |
| `verification/p16-v12-reqchain-20261211/data/p16a_v12_request_chain.txt` | v12 请求链分析 |
| `verification/p16-v12-reqchain-20261211/data/p16a2_v12_mailbox_timeline.txt` | v12 邮箱命令流时间线 |
| `verification/p16-v12-reqchain-20261211/data/p16b_engine_f80x.txt` | 引擎 $F80x 写序列（修复前） |
| `verification/p16-v12-reqchain-20261211/data/p16_hint_probe.csv(.…postfix.csv)` | H-int/DMA 探针（修复前/后） |
| `verification/p16-v12-reqchain-20261211/data/p16_engine_song_request(.…postfix).csv` | 请求链探针（修复前/后） |
| `verification/p16-v12-reqchain-20261211/data/p16_f50e_bit6_timeline.csv` | **bit6 出现的 F50E 逐行时间线** |
| `verification/p16-v12-reqchain-20261211/data/p16_boot_regs_postfix.txt` | 引导期 reg/DMA 观测 |
| `crates/md-runtime/examples/p16_hint_probe.rs` | 新探针：H-int fire/行 + DmaStart 停摆 |
| `crates/md-runtime/examples/p16_boot_regs.rs` | 新探针：引导期 reg#0/1/10/23 写观测 |
| `docs/adr/adr-0038-vdp-dma-trigger-semantics.md` | **本轮决策（accepted）** |
