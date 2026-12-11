# next-steps-P18（P19 工作序）

> 日期：2026-12-11（P18 轮产出）｜ 输入：v15 dump（用户回传）+ v13 dump
> （用户回传）+ 引擎指令级轨迹 ×5 窗口 + ROM 反汇编。全程串行前台。
> 取代 next-steps-P17.md。

## 一、本轮做了什么（P18）

1. **链结构两侧完全同构解码**（本轮核心成果）：开链 V-int ISR → 嵌套
   H-int#1（pad + $219AC VM 调用 = drain/装载 + 544B 队列清空 $38A58）
   → H-int#2 仅 bootstrap+rte → V-int ISR 尾部降 IPL → $2F30 VM 调用
   （主上下文）= 大编程 150 笔（每笔 SR 屏蔽包裹，H-int#3 笔间嵌入）
   → 嵌套闭链 V-int（$2EA4: $F510.w≠0 → $2F74 bit6 门 → VM $313E）→
   VM 任务表 → 停止任务 $2300/$2F3C → $2F6E 闭。全部关键 pc 两侧一致。
2. **P17"链首 ~47 行"证伪**（循环倒推值）；引擎链首实测 55-56 行
   （ISR 尾 l10 → H-int#1 取指 l11 → pad l11-15 → drain l18）。
3. **剩余 +37 重新归因**：大编程末笔行位差 ~10（引擎 l214 vs GPGX
   ~l204，逐笔 ~560 vs ~537 周期）+ 闭链 V-int 内 VM 任务表工作量差
   ~26（引擎 37 行 vs GPGX ~1-2 行）。
4. **时钟双锚精标**：音乐开（$F500 bit7）引擎 f11 ↔ GPGX f14（-3）；
   VM 运行态字写（$4520）引擎 f733 ↔ GPGX f743（-10）；漂移 +7 帧
   ≈0.96%/帧全部累计于音乐期；**fill 2→2.4 假说否证**；头号嫌疑 =
   YM Timer A/B 速率 + Z80 预算分数化。本轮零引擎语义改动。
5. **ready 帧级口径饱和确认**（GPGX 139 vs 引擎 206 脉冲帧，单 lag
   不可对齐）→ 口径改引擎锚定式（P11 §6）。
6. **VRAM 比对**：VSRAM 5/5 帧 0 差异；CRAM 近一致（3-7B）；VRAM
   11→48% 递增分歧 → 2.2 关卡未就绪。
7. **工具修复**：p17_frames_probe/p16_hint_probe 的 f5xx 列 WRAM 索引
   bug（读 $FF05xx → 改 $FFF5xx）+ frames probe 补 f500/f513 列。
8. **v16 dump 脚本发布**（P19 主前置）：v15 全钩 + events/frames hv 列
   （$C00008 HV peek）+ md_diag_v16_hv.csv（R_C00008 行变化折叠流）+
   自适应降级。lupa 桩冒烟全过。

## 二、当前量化状态

| 观测 | P18 | GPGX |
|---|---|---|
| 链闭合 | 299 行（结构解码完成） | 262 行 |
| 链首 | 引擎 55-56 行（实测）；GPGX 待 v16 | 待 v16 |
| 大编程末笔 | f735 l214 | ~l204（事件序推定） |
| 逐笔节奏 | ~560 周期 | ~537 周期（推算） |
| 闭链 VM 工作量 | 37 行 | ~1-2 行 |
| 游戏时钟 | -3（音乐开）/ -10（停链） | 基准 |
| ready | 帧级口径饱和；改引擎锚定 | — |
| VRAM (f744) | 29.6% 分歧 | — |
| golden | 第九次（未动） | — |

## 三、P19 工作序（串行前台）

1. **v15→v16 数据**（用户侧）：跑 `bizhawk_p17_z80rhythm_v16.lua`
   （v15 全钩 + HV 锚定；5-15 分钟；预期 成功=50 失败=0 Z80=POLL
   hvpk=Y），回传全部 md_diag_v16_*（含 hv.csv）。
2. **GPGX 行位实测**：hv 列钉死链首 bootstrap/首笔 drain 行、大编程
   首末笔行位、闭链 VM 各任务行位 → 修正链首/链尾数字。
3. **大编程节奏差审计**：~23 周期/笔的构成（轮询/BUSY 轮/授予自旋）。
4. **闭链 VM 任务表对齐**：对齐任务调度（引擎 37 行 → GPGX ~1-2 行）。
5. **时钟漂移归因实验**：a) Z80 预算分数化（228→227.7）；b) YM Timer
   A/B 速率审计。每步独立重测双锚（f11↔f14 / f733↔f743）；接受的
   改动重固化 golden + ADR。
6. **VRAM 分歧定位**：块 8-10 内容反解 + DMA 记录探针，区分游戏状态
   分歧与 DMA 语义分歧。
7. **回归纪律**：cargo test --workspace；golden 第九次 = 基线。
8. **验收**：ready（引擎锚定口径）→ VRAM 逐字节 → 2.2 人工关卡前置
   → M3 决策点。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `verification/p18-clock-tail-20261211/report.md` | 本轮报告 |
| `verification/p18-.../data/` | 指令级轨迹 ×5 + v15 事件全序 ×2 + 修复版 frames probe + 度量输出 |
| `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua` | **v16 dump 脚本（P19 主前置）** |
| `crates/md-runtime/examples/p17_frames_probe.rs` | 索引修复 + f500/f513 列 |
| `crates/md-runtime/examples/p16_hint_probe.rs` | 索引修复 |
