# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十轮·P16 v12 请求链对拍 + ADR-0038 DMA
> 语义修复轮**：v12 对拍推翻 P15 两个结论（命令流缺失 = 窗口错位；
> $F562 模型作废）；BizHawk 帧边界钉死 = VBLANK 起点；bit6 机制逐指令
> 钉死（09 态 H-int @l204 → $32D6 字测试 → 链仍开 → bset#6）；根因 =
> 引擎 VDP DMA 触发点/使能位/类型解码三处语义错误（ADR-0038）。
> **修复后 bit6 首次出现（f735 l206 F50E=81→C1→C0）**，f736 起稳态
> 81→80→00 与 GPGX 同构。golden 第八次重固化，回归全绿。
> **P17 主任务 = 链闭合时长标定（引擎 ~150 行 vs GPGX ~500 行，大编程
> YM 写节奏 / $A01F2A 握手 / Z80 响应时序）**。本轮无需用户 dump：
> v12 已随仓库回传并消费完毕。ADR-0038 accepted；ADR-0035 superseded、
> ADR-0036/0037 保持（0037 可能被 P17 修订）。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第二十轮）复测**：
   `mirrors.ustc.edu.cn/rust-static` 最快（rustup-init 21.3MB 分片实测
   8.34 MB/s；rsproxy 8.64 但其 rustup-init.sh 内部路径 404、channel
   数据不全导致 `no release found for 'stable'`；官方 static 3.0；
   tuna 路径失效）。cargo 源仍用 `sparse+https://rsproxy.cn/index/`
   （见 §4）。**本轮经验：USTC 镜像直接下载 rustup-init 二进制 +
   `-y --profile minimal --default-toolchain stable` 一步到位，装后
   无需再手动 `rustup default stable`**。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。**本轮网络已恢复**，
   `git clone --depth 1` 直接成功（上轮的 codeload 快照替代法不再
   需要）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。v12 dump 已随仓库回传（`dump/v12/`，
   本轮已消费完毕，无需重跑）；**P17 无必需的用户 dump**（可选：
   BizHawk VRAM/CRAM dump 用于 VRAM 重对拍，见 §5 第 9 条）；
   **脚本已备好**：`project/md-recomp/bizhawk_p16_vramdump_v13.lua`
   （快照帧 240/700/744/750/760，输出 `md_diag_v13_*`，独立运行不与
   v12 事件流混包）。
4. **不要并发执行，不要后台执行**——所有构建、对拍、打包一律串行、前台。
5. 如果不得不产生待办和遗留问题，必须在 CHAT 中详细描述（每次收尾照做）。
6. 完成后：更新 handoff.md，清理临时文件，把 `md-recomp/` 目录打成
   `tar.gz` 包（**不含 rom/、不含 target/、不含 .git/**），发送给用户下载。

## 2. 项目是什么

把目标游戏（ROM：`rom/md_yuyusfws.BIN`）静态重编译为 Rust/x86：构建
阶段 ROM → 重编译器 → Rust 源码（每基本块一函数）；运行时重编译代码
主路径 + 68000 解释器兜底 + VDP/音频后端。图形/音频数据不翻译，由运行
时后端消费原始字节。仓库结构与里程碑地图见 README.md。

## 3. 当前进度：已完成项（含证据指针）

| 阶段 | 状态 | 关键证据/文件 |
|---|---|---|
| 第〇阶段 侦察 | 已完成 | `docs/recon-report.md`；`tools/recon_scan.py` |
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl` + golden_frames.rs 护栏 |
| 第二阶段 P2（Z80 子任务）+ ADR-0019 | 已完成 | `verification/p2-oracle-20261208/` |
| P3-GATE-001 / P4 栈窗验证 | 已完成 | `verification/p3-gate-20261208/`、`verification/p4-stack-20261209/` |
| P5 根因十闭环 | 已完成 | `verification/p5-recomp-fix-20261209/` + ADR-0023/0024/0025 |
| P6 Z80 驱动真路径 | 已完成 | `verification/p6-hint-z80-20261209/report.md` + ADR-0026/0027/0028 |
| P7 首分歧事件定位 + DMA 计费 | 已完成 | `verification/p7-dma-stall-20261210/report.md` + ADR-0029 |
| P8 v5 对拍 + 双校准 | 已完成 | `verification/p8-cycle-cal-20261210/report.md` + ADR-0030/0031 |
| P9 ADDQ-on-An 根因修复 | 已完成 | `verification/p9-addq-an-20261210/report.md` + ADR-0032 |
| P10 ready 节奏对拍 + 声音架构逆向 | 已完成 | `verification/p10-ready-rhythm-20261210/report.md` + ADR-0033 |
| P11 $1FFD 解除链 + ADR-0034 双修复 | 已完成 | `verification/p11-mailbox-release-20261210/report.md` + ADR-0034 |
| P12 $F50E bit6 门控定位 | 已完成（机制部分被 P13 修正） | `verification/p12-f50e-hint-20261210/report.md` + ADR-0035（superseded）|
| P13 VM 使能链钉死 + 光栅模型验证 | 已完成 | `verification/p13-vm-chain-20261210/report.md` + ADR-0036（accepted）|
| P14 v10 对拍 + YM2612 busy 模型 | 已完成 | `verification/p14-v10-bit6-20261211/report.md` + ADR-0037（accepted，P17 可能修订） |
| P15 v11 声音命令相位对拍 | 已完成（两个结论被 P16 修正） | `verification/p15-v11-cmdphase-20261211/report.md` |
| **P16 v12 请求链对拍 + ADR-0038 DMA 修复** | **已完成（bit6 首次出现）** | `verification/p16-v12-reqchain-20261211/report.md` + ADR-0038（accepted） |

**本轮（P16）核心成果**：

1. **P15 两结论修正**：①引擎命令流"缺失" = 对拍窗口错位（GPGX 0-760
   帧 $A01FFE 同样为零，首命令 f744=03 ↔ 引擎 f733=03）；②"$F562
   请求字节"作废（两侧 $F562/$F563 零写），真实请求 = $21970 直写
   $F80A，两侧同指令，请求链完全一致。
2. **BizHawk 帧边界钉死** = VBLANK 起点 l224（帧 N = screen N VBLANK +
   screen N+1 活动行）；此映射下 ADR-0027 四条全部成立。
3. **bit6 机制逐指令钉死**：09 态 H-int（次屏 l204）→ $32D6
   `tst.w $F50E`（bit15 = $F50E 自身 bit7）→ 链仍开（bit7=1）→
   bset#6（C1）→ bclr#0（C0）。前置 = 8B drain 由 H-int#1 门控完成 +
   大编程在链内门控调用。
4. **ADR-0038 修复**：VDP DMA 触发点（第二地址字 CD5）/ 使能位
   （reg#1 bit4=0x10）/ 类型解码（reg#23>>6：0/1=68k 总线源、2=fill、
   3=copy）/ copy 成本 4 周期/字。**修复后 bit6 首次出现**（f735 l206
   F50E=81→C1→C0；GPGX 对应 f744 C1@32E2→C0@330E），f736 起稳态
   81→80→00 同构。游戏时钟对齐 +12 帧 → +5 帧。
5. **回归**：cargo test --workspace 全绿（4+1+91+1）；golden_frames_600
   第八次重固化（帧 3 起漂移 = DMA 语义修正预期传播；instr_count
   35780→30656）。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.x + stable 1.100.1 经
  `mirrors.ustc.edu.cn/rust-static` 前台安装（8.34 MB/s；rsproxy
  rustup-init.sh 内部路径 404、channel 不全；tuna 失效）。**经验：直接
  `curl -fsSL -o /tmp/rustup-init https://mirrors.ustc.edu.cn/rust-static/
  rustup/dist/x86_64-unknown-linux-gnu/rustup-init` + `RUSTUP_DIST_SERVER=
  https://mirrors.ustc.edu.cn/rust-static RUSTUP_UPDATE_ROOT=.../rustup`
  + `--profile minimal --default-toolchain stable` 一步到位**，装后无需
  手动 default。cargo 配置 `~/.cargo/config.toml`：
  `[source.crates-io] replace-with='rsproxy-sparse'` +
  `sparse+https://rsproxy.cn/index/` + `[net] git-fetch-with-cli=true`。
- **Python 依赖**：`capstone`（dis68k.py）、`lupa`（Lua 编译检查）已装。
- **dump 现状**：`dump/v9/`、`dump/v10/`、`dump/v11/`、`dump/v12/` 均随
  仓库回传。v12 = 1801 帧 × VS/VE + 43019 事件（含 $F560-$F564/
  $F80A/$F809 写钩）+ 720-760 逐帧 Z80 快照。**P16 已消费完毕；
  P17 无必需 dump**（可选 VRAM/CRAM dump，见 §5 第 9 条）。
- **沙盒工具链**：`tools/z80dis_full.py`（完整 Z80 反汇编）、
  `tools/dis68k.py`（68k 反汇编，capstone）、`tools/p12_v9_compare.py`、
  `tools/p14_ready_overlap.py` 已入仓。GPGX 源码参照（本轮逐行比对）：
  `core/vdp_ctrl.c vdp_68k_ctrl_w`（DMA 触发/类型/fill 语义）、
  `core/system.c system_frame_gen`（H-int/V-int 行结构）。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动恢复；
  遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 当前工作副本根（`rom/` 已放置 ROM 副本（**打包时
    排除**）、`dump/v9+v10+v11+v12/` 用户 dump、`project/md-recomp/`
    lua 脚本（v2-v12.0.1）+ Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM 参数
    相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角）。
- 引擎轨迹对口径：**debug 构建（dev profile）为权威口径**（release 仅做
  大帧数对拍提速，两者确定性一致）。
- **语义备忘（ADR-0032/0033/0034/0036/0037/0038）**：
  - ADDQ/SUBQ on An：quick data 直接 ±（不乘 size 权重）；Z80 块指令
    BC=0 = 0x10000 次（wrapping）。
  - 中断挂起双级化：V-int 断言时挂起 H-int 转 deferred，指令边界
    ipl<4 时补取；本 ROM 装配窗口 deferred 从未置位（P10 结论）。
  - **$6000 bank 寄存器 = 9-bit 串行移位**（每写 bit0 移入最高位）。
  - DD/FD 页 0x66/0x6E 目标 = 主寄存器 H/L（GPGX 观测行为，有意偏离）。
  - **$1FFD 运行期唯一清零点 = 停止路径 $06CE**；$1FFE = 命令 ready；
    $1FFF = 信号量。
  - **$F50E bit6 = 声音 VM 门控**（$2F74 btst#6）；**bit6 置位窗口 =
    09 态 H-int（次屏 l204）进入时 $F50E bit7=1（V-int 链未闭合）**
    （P16 钉死）；$F50F = $F6D1 bit4 = VM 使能；$F510=4/$F512=2 =
    VM 运行态。
  - reg#10 三写点 = $315E(09)/$31AC(B8)/$3236(DF)；H-int 状态机
    $F516：0→B8（栅格+门控）、2→DF（短）、4→09（$32D6 bit6 判定）；
    稳态 fire 行 = l9/l19/l204（reg#10=09 → 10 行间隔 + l261 重载）。
  - **DMA（ADR-0038，本轮）**：触发 = 第二地址字 CD5 置位 + reg#1
    bit4（0x10）；类型 = reg#23>>6（0/1=68k 总线源 ROM 4 周期/字、
    2=fill 挂起到数据口首写（填充值 = 首写数据字高字节）2 周期/字节、
    3=copy 4 周期/字）；reg#23 写入**不是**触发点；游戏围绕 DMA 突发
    临时置 reg#1=0x34 再回 0x24。
  - **音乐态**：$F500 bit0 = 音乐链总开关；$F501 = 淡出 0x81 / 重启
    0x80；$F504 = 淡出倒计数；$F560/$F564 = 请求门控（$219AC）；
    $F80A-$F80D = 4 槽命令队列（bit7=占用）；**$F562/$F563 实际零写
    （P16 钉死）**。
  - goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
    相对 `../../../../../rom/md_yuyusfws.BIN`（五级）；重固化 =
    `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
    （**第八次固化 = 本轮新基线**）。
- **BizHawk 帧边界（P16 钉死）**：帧 N = screen N 的 l224-261 +
  screen N+1 的 l0-223（V-int 在帧首）。对拍 v12 事件序时必须按此
  重映射，否则会得出"VBLANK 期发 H-int"的错误结论。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：ADR-0038 修复后 **bit6 已出现**（f735 l206 C1→C0），
VM 门控按 GPGX 节奏开合；drain 已由 H-int#1 门控完成、大编程已回链内。
剩余主分歧 = **链闭合时长（引擎 ~150 行 vs GPGX ~500 行）**，其机制
主体 = 大编程 158 笔 YM 写的节奏（$A01F2A 握手轮询驱动）。

1. **链闭合时长标定（P17 主任务）**：GPGX 链 f744 开 → 次屏 VBLANK
   闭合（~500 行）；引擎 f734 开 → f736 l~0-72 闭合（~150 行）。差异
   主体 = 大编程 YM 写节奏：GPGX 每笔 ~555 周期（$38BDE 轮询
   $A01F2A：=40 忙 → =00 应答，一对一笔），引擎 ADR-0037 busy 模型
   192 周期/笔 + Z80 $1F2A 响应时序未标定。**不要盲调**：先 v12 YM
   事件序逐笔对齐（data/p16a2 已有 GPGX 侧），再 p15_instr_trace 跑
   引擎 f735 窗口，差值定位到 Z80 侧，按差值改（ADR-0037 可能修订）。
2. **ready 重合率重测**：bit6 链路收敛后重跑（P11 §6 口径 ≥90%）。
   GPGX 侧 = v12 frames `ready_1f2a` 列（f8 的 0x0100 是引导瞬态，
   有效心跳 = 0xFA0 系）；对齐基准 = 游戏时钟 -5 帧。
3. **游戏时钟 +5 快**：VM 启动引擎 V-int #739 vs GPGX #744。引导期
   fill 成本（引擎 2 周期/字节 ≈ 244 字节/行 vs GPGX 203 字节/行 ≈
   2.4 周期/字节）只解释 ~0.4 帧，其余为累积小项。**先做 1/2 再决定
   是否微调**，避免盲调破坏 golden。
4. **VM 相位早 1 帧**（P15 遗留）：随 1/3 收敛复核。
5. **$1FFB 上游分歧**（P15 遗留）：引擎 e789 起 0x81，GPGX f805 起
   0x01/0x41/0xC1；随请求链/链时长收敛复核（VM 门 $2F74 选路）。
6. **$1FFD 0x80 二次挂起**（P15 遗留）：随 1/3 收敛复核。
7. **FD/DD H/L 映射真机差异（ADR-0034b）**：以 GPGX 观测为 oracle，
   有意偏离真机；如未来真机测试 ROM 验证不符，改回并重固化。
8. **周期表延伸（P8 遗留）**：字/字节 reg-reg 无标定数据——维持现状。
9. **VRAM 相位对拍（2.2 人工关卡前置，本轮升级为必做）**：ADR-0038 后
   VRAM 内容已变（引导帧 3 起漂移），`p6_vram_dump` 必须重跑。需要
   用户侧 BizHawk VRAM/CRAM dump（可选，不阻塞 1/2）。
10. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策"继续第三
    阶段重编译 or 就此交付模拟器"。
11. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。
12. **网络遗留（已解决）**：本轮 `git clone --depth 1` 直接成功；上轮
    的 codeload 快照替代法仅作历史记录。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **用户侧前置**：本轮**无必需操作**（v12 已消费）。可选：BizHawk
   VRAM/CRAM dump（P17 第 4 条用）。
1. **环境恢复**：cargo 若不在 PATH → USTC 镜像前台装 rustup（§1
   第 0 步，`--default-toolchain stable` 一步到位）→
   `pip install capstone lupa` → 工具脚本均已入仓。
2. **链闭合时长标定（P17 主任务）**：按 next-steps-P16.md §三.1 的
   a-d 步执行（v12 YM 事件序基准 → 引擎 p15_instr_trace f735 窗口 →
   Z80 $1F2A 节奏差值 → 逐项修复）。
3. **每步验证**：`p15_song_request`（drain 在 H-int#1）→
   `p16_hint_probe`（链闭合时长）→ bit6 时间线（C1/C0 仍在）→
   ready 对拍（≥90%）。
4. **回归纪律**：cargo test --workspace（golden 第八次固化为新基线；
   哈希变 → MD_RECOMP_REGEN=1 重固化 + ADR 记录）。
5. **验收**：ready ≥90% → 装配相位重评 → VRAM 重对拍 → 2.2 人工关卡
   前置。
6. **收尾**：更新 docs/next-steps-P16.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v12/md_diag_v12_*` | **v12 dump（P16 对拍输入，已消费）**|
| `dump/v11/md_diag_v11_*` | v11 dump（历史，仍有效）|
| `project/md-recomp/bizhawk_p15_cmdsource_v12.lua` | v12 dump 脚本（已产出，随包）|
| `project/md-recomp/bizhawk_p16_vramdump_v13.lua` | **v13 VRAM/CRAM/VSRAM 快照脚本（P17 可选前置，待用户运行）**|
| `verification/p16-v12-reqchain-20261211/report.md` | **P16 报告（请求链对拍 + ADR-0038 + bit6）** |
| `verification/p16-v12-reqchain-20261211/data/` | v12 对拍 + 探针数据（修复前/后）|
| `verification/p16-v12-reqchain-20261211/data/p16_f50e_bit6_timeline.csv` | **bit6 出现的 F50E 逐行时间线** |
| `docs/adr/adr-0038-vdp-dma-trigger-semantics.md` | **P16 决策（accepted）** |
| `docs/adr/adr-0037-ym2612-busy-model.md` | P14 决策（accepted，P17 可能修订） |
| `docs/adr/adr-0036-vm-enable-chain-and-hint-model-verified.md` | P13 决策（accepted） |
| `docs/next-steps-P16.md` | **P17 工作序（取代 next-steps-P15.md）** |
| `crates/md-runtime/examples/p16_hint_probe.rs` | **新探针：H-int fire 行 + DMA 停摆** |
| `crates/md-runtime/examples/p16_boot_regs.rs` | **新探针：引导期 reg 写观测** |
| `crates/md-runtime/examples/p15_song_request.rs` | 请求链探针 |
| `crates/md-runtime/src/vdp.rs` | **ADR-0038 DMA 语义修复本体** |
| `crates/md-runtime/src/system.rs` | ADR-0038 触发接线 + ADR-0027/0029/0031/0033 |
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（第八次固化）|
| `tools/z80dis_full.py` | 完整 Z80 反汇编器（DD/FD 修正）|
| `tools/dis68k.py` | 68k 反汇编（capstone）|

## 8. 交付物现状

- 本轮交付包（第二十轮·P16 v12 请求链对拍 + ADR-0038 DMA 语义修复轮）：
  `md-recomp-<交付日时分秒>.tar.gz`（完整代码 + 文档 + lua 脚本
  （v2-v12.0.1）+ verification 数据含 p11/p12/p13/p14/p15/p16 + dump/
  v9+v10+v11+v12 + 第八次重固化 m1 基线 + golden 自动护栏 + 新探针
  p16_*；**不含 ROM**（约定）、不含 `target/`、不含 `.git/`）。
- 上一包：第十九轮（P15）；更早各轮均留在 download/ 供回溯。
