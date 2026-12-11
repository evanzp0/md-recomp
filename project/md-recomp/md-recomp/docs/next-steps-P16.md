# next-steps-P16（P17 工作序）

> 日期：2026-12-11（P16 轮产出）｜ 输入：v12 dump（仓库 `dump/v12/`）+
> GPGX `vdp_ctrl.c` + 引擎探针 `p16_*`。全程串行前台。取代
> next-steps-P15.md。

## 一、本轮做了什么

1. **推翻 P15 两个结论**：①"引擎命令流缺失" = 对拍窗口错位（GPGX
   0-760 帧内 $A01FFE 同样为零，首命令 f744=03 ↔ 引擎 f733=03 对齐）；
   ②"$F562 请求字节"模型作废（GPGX/引擎两侧 $F562/$F563 实际零写），
   真实请求 = $21970 直写 $F80A，两侧同指令。
2. **BizHawk 帧边界钉死** = VBLANK 起点（l224）：帧 N = screen N 的
   VBLANK + screen N+1 的活动行。此映射下 ADR-0027 四条全部成立。
3. **bit6 机制逐指令钉死**：09 态 H-int（次屏 l204）→ $32D6
   `tst.w $F50E`（bit15 = $F50E 自身 bit7）→ 链仍开 → bset#6（C1）→
   bclr#0（C0）。前置 = 8B drain 由 H-int#1 门控完成 + 大编程在链内
   门控调用。
4. **ADR-0038 修复**：VDP DMA 触发点（第二地址字 CD5）/ 使能位
   （reg#1 bit4）/ 类型解码（reg#23>>6）/ copy 成本（4 周期/字）。
   修复后 bit6 首次出现（f735 l206 C1→C0），f736 起稳态 81→80→00。
5. **回归**：全绿（4+1+91+1）；golden 第八次重固化（帧 3 起漂移，
   预期传播）。

## 二、当前量化状态

| 观测 | P15 | **P16** | GPGX v12 |
|---|---|---|---|
| bit6 | 无 | **f735 起 C1/C0** | f744 起 |
| drain 消费点 | 链内 gate | **H-int#1 gate** | H-int#1 |
| 大编程 | 主循环 | **链内** | 链内 |
| 链闭合 | ~90 行 | **~150 行** | ~500 行 |
| 游戏时钟 | +12 快 | **+5 快** | 基准 |

## 三、P17 工作序（串行前台，无用户前置也可开工）

1. **链闭合时长标定（主任务）**：引擎 ~150 行 vs GPGX ~500 行。差异
   主体 = 大编程 158 笔 YM 写的节奏：GPGX 每笔 ~555 周期（$38BDE 轮询
   $A01F2A 握手：R_A01F2A=40 → =00 一对一笔），引擎 ADR-0037 busy 模型
   192 周期/笔 + Z80 响应时序未标定。步骤：
   a. 用 `data/p16a2_v12_mailbox_timeline.txt` 的 f744 YM0W/YM1W +
      R_A01F2A 事件序做 GPGX 基准（62 对轮询 / ~100 数据写，逐笔间隔
      可从事件密度推算）；
   b. 引擎侧 `p15_instr_trace` 跑 f735 窗口（链内门控调用起点起 250
      行），逐笔对齐 YM 写间隔；
   c. 差值定位到 Z80 侧 $1F2A 置位节奏（Z80 主循环 $005D → 命令处理
      → $1F2A 写）——**先测后改，ADR-0037 可能需要修订**；
   d. 每次只改一处：改后 `p15_song_request`（drain 在 H-int#1）→
      `p16_hint_probe`（链闭合时长）→ bit6 时间线（f50e C1/C0 仍在）。
2. **ready 重合率重测**（P11 §6 口径 ≥90%）：引擎 ready = Z80 RAM
   $1F2A 字；GPGX = v12 frames `ready_1f2a` 列（首帧 f8 瞬态 0x0100
   要剔除，有效心跳 = 0xFA0 系）。lag 对齐基准 = 游戏时钟 -5 帧。
3. **游戏时钟微调（可选）**：引导 fill 成本 2 周期/字节 → 2.4
   （=GPGX 203 字节/行）可收敛 ~0.4 帧；其余 4-5 帧来自累积小项，
   **先做 1/2 再决定**，避免盲调。
4. **VRAM 重对拍（2.2 人工关卡前置）**：ADR-0038 后 VRAM 已变，
   p6_vram_dump 必须重跑；GPGX 侧 oracle = 用户运行
   `project/md-recomp/bizhawk_p16_vramdump_v13.lua`（快照帧
   240/700/744/750/760，输出 `md_diag_v13_*`，脚本随包，独立运行）
   后回传；不跑也不阻塞 1/2/3。
5. **回归纪律**：cargo test --workspace + golden（第八次固化为新基线，
   哈希变 → MD_RECOMP_REGEN=1 + ADR）。
6. **验收**：ready ≥90% → 装配相位重评 → VRAM 重对拍 → 2.2 人工关卡
   前置 → M3 决策点（继续重编译 or 交付模拟器）。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0038-vdp-dma-trigger-semantics.md` | **本轮决策（accepted）** |
| `verification/p16-v12-reqchain-20261211/report.md` | 本轮报告 |
| `verification/p16-v12-reqchain-20261211/data/` | v12 对拍 + 探针数据（修复前/后） |
| `crates/md-runtime/examples/p16_hint_probe.rs` | 新探针：H-int fire 行 + DMA 停摆 |
| `crates/md-runtime/examples/p16_boot_regs.rs` | 新探针：引导期 reg 写观测 |
| `crates/md-runtime/src/vdp.rs` + `src/system.rs` | ADR-0038 修复本体 |
