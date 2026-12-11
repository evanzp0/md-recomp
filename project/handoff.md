# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-10（**第十七轮·P13 逆向轮**：ADR-0035 四候选点证伪
> —— 引擎 H-int/h_counter 模型（ADR-0027）与 GPGX `system_frame_gen`
> 源码逐行一致，光栅链不是分歧源；P12 "$F510/$F512=0000/VM 永不运行"
> 为单字节误读（低字节在 $F511/$F513），引擎 VM 实测
> `F50F=01 F510=0004 F512=0002` 与 GPGX 同态、相位早 1 帧；声音 VM
> 使能链全图钉死（$2EA0→$3054→$3084/$3090 分发、$F50F=$F6D1 bit4、
> $32D6 全 ROM 唯一调用点=WRAM 09 态尾）；bit6 缺失机制收窄为
> **09 态 H-int 进入时 bit7=0**，bit7 存活窗口由 V-int $2EE4→$2F6E
> 链路时长决定（引擎 76 行 vs GPGX ≥242 行或跳过）。本轮零运行时
> 改动，回归全绿。**P14 前置 = 用户回传 v10 dump**（脚本已备好）。
> ADR-0036 accepted，ADR-0035 superseded。）
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第十七轮）复测**：
   `rsproxy.cn` 最快（rustup-init 完整 21.3MB / 1.08s ≈ 19.8 MB/s；
   tuna 11.4 MB/s；官方 0.8 MB/s；crates.io 官方下载点 27 KB/s）。
   cargo 源用 `sparse+https://rsproxy.cn/index/`（见 §4）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。本轮 P14 需要 **v10 dump**：脚本
   `project/md-recomp/bizhawk_p13_vmchain_v10.lua` 已随包，请用户运行
   后回传 `md_diag_v10_*` 文件（v9 无需重跑）。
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
| **P13 VM 使能链钉死 + 光栅模型验证** | **已完成（零运行时改动，等 v10 数据）** | `verification/p13-vm-chain-20261210/report.md` + **ADR-0036（accepted）** |

**本轮（P13）核心成果**：

1. **ADR-0027 源码级验证**：GPGX `system_frame_gen`（system.c L351-693）
   四段 H-int 逻辑与引擎 run_line 逐一一致；ADR-0035 §五候选点
   (a)(b)(c)(d) 全部证伪。
2. **P12 误读修正**：$F510/$F512 是大端字，引擎 = 0004/0002（SNAP 实测
   f738-f746），VM 使能链是通的，仅相位早 1 帧（$F512→2: f731 l=246 ↔
   GPGX span743；$F510→4: f732 l=230 ↔ span744）。
3. **VM 使能链全图**：$3054 每帧调用 → $3084 状态迁移分发（$F512=0→
   $30A0 关 / 2→$30BA 开，$F510=4）→ $3090 逐帧分发（$F512=2 → $313E:
   reg#10=0x09 + clr $F516 + btst#6,$F50E）→ $F50F=$F6D1 bit4。
4. **H-int WRAM 状态机**：按 $F516 分派 B8（reg#10=B8）/DF（=DF，直接
   rte）/09（bset#0,$F50E + **jsr $32D6**）三态；$32D6 全 ROM 唯一调用点
   = $32CA；$F516 由 VM $313E 每帧 clr → 每帧恰一次 $32D6。
5. **bit6 缺失机制**：09 态 $32D6 进入时 bit7=0；bit7 存活窗口 =
   V-int $2EE4(0x80)→$2F6E(clr) 链路跨度 —— 引擎 76 行（f731 链跨帧至
   f732 l=39），GPGX f745/f746 边界值要求 ≥242 行或 clr 被任务切换跳过。
6. **新工具**：`p13_vm_writer_trace.rs`（引擎 VM 链写者 PC + 帧末 SNAP）、
   `bizhawk_p13_vmchain_v10.lua`（GPGX 对应物，**P14 前置输入**）；
   `cargo test --workspace` 全绿（91+1+4+1）；ready 基线复现
   （129 帧 / 21.7% @ lag=-19）。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经
  `rsproxy.cn` 安装（≈19.8 MB/s，最快；tuna 11.4；官方 0.8）。本轮装在
  `~/.rustup`/`~/.cargo`（默认位置；回收后按 §1 第 0 步重装即可，装到
  项目根或 HOME 均可，PATH 对上就行）。cargo 配置 `~/.cargo/config.toml`：
  `[source.crates-io] replace-with='rsproxy-sparse'` +
  `sparse+https://rsproxy.cn/index/` + `[net] git-fetch-with-cli=true`。
- **Python 依赖**：`capstone`（dis68k.py）、`lupa`（Lua 冒烟）已装。
- **v10 dump（P14 前置，待用户回传）**：v9 dump（`dump/v9/`）仍有效
  （script=v9.0、17 钩子 OK、1801 帧 × VS/VE、6 帧 Z80 快照）——本轮
  全部静态/动态对拍基于它。P14 需要用户跑 v10 脚本回传 `md_diag_v10_*`。
- **沙盒工具链**：`tools/z80dis_full.py`（完整 Z80 反汇编）、
  `tools/dis68k.py`（68k 反汇编，capstone）、`tools/p12_v9_compare.py`
  已入仓。GPGX 源码参照 `core/system.c`（ekeeke master）已核读完。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动恢复；
  遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 当前工作副本根（`rom/` 已放置 ROM 副本（**打包时
    排除**）、`dump/v9/` 用户 dump、`project/md-recomp/` lua 脚本
    （v2-v10）+ Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM 参数
    相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角）。
- 引擎轨迹对口径：**debug 构建（dev profile）为权威口径**（release 仅做
  大帧数对拍提速，两者确定性一致）。
- **语义备忘（ADR-0032/0033/0034/0036）**：
  - ADDQ/SUBQ on An：quick data 直接 ±（不乘 size 权重）；Z80 块指令
    BC=0 = 0x10000 次（wrapping）。
  - 中断挂起双级化：V-int 断言时挂起 H-int 转 deferred，指令边界
    ipl<4 时补取；本 ROM 装配窗口 deferred 从未置位（P10 结论）。
  - **$6000 bank 寄存器 = 9-bit 串行移位**（每写 bit0 移入最高位）。
  - DD/FD 页 0x66/0x6E 目标 = 主寄存器 H/L（GPGX 观测行为，有意偏离）。
  - **$1FFD 运行期唯一清零点 = 停止路径 $06CE**；$1FFE = 命令 ready；
    $1FFF = 信号量。
  - **$F50E bit6 = 声音 VM 门控**（$2F74 btst#6）；唯一置位点 $32DC
    （09 态 $32D6 早退路径，需进入时 bit7=1）；$F50F = $F6D1 bit4
    （$3054 每帧刷新）= VM 使能（$307C tst 门控）；$F510=4/$F512=2 =
    VM 运行态（$3084 分发置位）。
  - **reg#10 三写点 = $315E(09)/$31AC(B8)/$3236(DF)**，全在 VM/WRAM
    代码内；WRAM 间隔状态机按 $F516 分派（$3166 每帧 clr）。
  - goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
    相对 `../../../../../rom/md_yuyusfws.BIN`（五级）；重固化 =
    `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：P11 的 Z80 侧修复保持有效（e0722↔f0733 逐字节 0 差异）；
P13 把分歧源从"光栅相位"改判为 **"68k 链路时长"**（V-int $2EE4→$2F6E
链的行数差），修复需要 v10 dump 数据支撑，本轮未改运行时。

1. **bit6 缺失 = 链路时长差（P14 最高优先，等 v10）**：引擎 $2EE4 链
   76 行完成 clr（bit7 在 l=204 前清零）；GPGX 要求 ≥242 行或跳过。
   引擎侧短耗候选：① busreq 授予延迟（ADR-0031 口径 vs GPGX busreq
   语义）；② YM 等待环 `cmp.b ($C00008),d0/bhi`（$C00008 读缓冲推进
   语义）；③ $2514/$3A2E 音乐链分支（$F500 bit0）。
2. **$1FFB 上游分歧**：引擎 e789 起 0x81，GPGX f805 起 0x01/0x41/0xC1；
   随 bit6 修复复核（VM 门 $2F74 选路：bit6=0 走 $2F7C —— 引擎每帧
   多跑 $3030/$46A/$2FF4，GPGX 走 $2FBE 只调 VM —— **每帧多余 VDP
   寄存器写是可观测硬差异**，ADR-0036 §2.6）。
3. **VM 相位早 1 帧**：引擎 $F512→2/$F510→4 比 GPGX（lag=11 对齐后）
   早 1 帧。是否为独立问题待 v10 对拍裁决。
4. **块相位漂移**：`$1FE2-3`（读游标）与 `$1FE4-5`（源指针）相位差
   0x300（6×0x80 块）；随 bit6 修复复核。
5. **$1FFD 0x80 二次挂起**：GPGX f0900→f1200 间被清；引擎 e789 后
   持续；随 1/3 收敛复核。
6. **FD/DD H/L 映射真机差异（ADR-0034b）**：以 GPGX 观测为 oracle，
   有意偏离真机；如未来真机测试 ROM 验证不符，改回并重固化。
7. **周期表延伸（P8 遗留）**：字/字节 reg-reg 无标定数据——维持现状。
8. **VRAM 相位对拍**：ready 链收敛后重跑 p6_vram_dump（2.2 人工关卡
   前置）。
9. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策"继续第三
   阶段重编译 or 就此交付模拟器"。
10. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **用户侧前置（本轮唯一需要的用户操作）**：BizHawk 打开 ROM
   （gpgx64 核心，NTSC，MAME_YM2612）→ Lua Console → 运行
   `project/md-recomp/bizhawk_p13_vmchain_v10.lua` → 跑满 f=0..1800
   自动停止（约 3-6 分钟）→ 把输出目录全部 `md_diag_v10_*` 文件回传。
   脚本钩子清单与输出格式见脚本头注释；v9 数据无需重跑。
1. **环境恢复**：cargo 若不在 PATH → rsproxy 镜像前台装 rustup（§1
   第 0 步）→ `pip install capstone lupa` → 工具脚本均已入仓。
2. **v10 对拍**：v10 `W_F50E`/`W_F5xx` 写者序列（68k PC + 帧号）↔
   引擎 `p13_vm_writer_trace` 逐帧对齐；判读要点见
   `docs/next-steps-P13.md` §三.1。
3. **链路时长标定（P14 主任务）**：按对拍结果改引擎（每次只改一处），
   每步 `p12_f50e_trace` 验证 $F50E 出现 0x40/0xC0，再
   `p10_ready_rhythm` 验证重合率。
4. **$1FFB 上游复核**：bit6 修复后重跑 e789-f805 对拍，确认
   0x81→0x01/0x41/0xC1 收敛。
5. **块相位复核**：`$1FE2-3/$1FE4-5` 与 `$0C00` 缓冲首块对齐；若仍
   漂移，再查 DAC 延迟环周期（`LD B,C; DJNZ`，C=命令字节）。
6. **回归纪律**：cargo test --workspace（golden 自动护栏；若哈希变 →
   MD_RECOMP_REGEN=1 重固化 + ADR 记录）。
7. **验收**：重合率 ≥90%（P11 报告 §6 口径）→ 装配相位 11 帧重评 →
   VRAM 重对拍。
8. **收尾**：更新 docs/next-steps-P13.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v9/md_diag_v9_*` | v9 dump（有效，P13 静态对拍输入）|
| `project/md-recomp/bizhawk_p13_vmchain_v10.lua` | **v10 dump 脚本（P14 前置，待用户运行）** |
| `project/md-recomp/bizhawk_p11_mailbox_v9.lua` | v9 dump 脚本（已产出，随包）|
| `verification/p13-vm-chain-20261210/report.md` | **P13 报告（VM 链钉死 + 模型验证）** |
| `verification/p13-vm-chain-20261210/data/` | 引擎 VM 链写者序列 + ready 节奏基线 |
| `docs/adr/adr-0036-vm-enable-chain-and-hint-model-verified.md` | **P13 决策（accepted）** |
| `docs/adr/adr-0035-f50e-bit6-hint-order.md` | P12 决策（superseded，保留证据）|
| `docs/next-steps-P13.md` | **P14 工作序（取代 next-steps-P12.md）** |
| `crates/md-runtime/examples/p13_vm_writer_trace.rs` | **VM 链写者 PC 探针** |
| `crates/md-runtime/examples/p12_state_trace.rs` 等 | P12 三探针（保留复用）|
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（第七次固化）|
| `crates/md-runtime/src/system.rs` | ADR-0027/0029/0031/0033 + 观测插桩 |
| `crates/md-runtime/src/z80.rs` | ADR-0034 双修复 + 观测插桩 |
| `tools/z80dis_full.py` | 完整 Z80 反汇编器（DD/FD 修正）|
| `tools/dis68k.py` | 68k 反汇编（capstone；PC 相对渲染有 -2 偏差）|
| `tools/p12_v9_compare.py` | 引擎 p11 探针 vs v9 对拍 |

## 8. 交付物现状

- 本轮交付包（第十七轮·P13 逆向轮）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v10.0）+ verification 数据含
  p11/p12/p13 + dump/v9 用户快照 + 第七次重固化 m1 基线 + golden 自动
  护栏；**不含 ROM**（约定）、不含 `target/`、不含 `.git/`）。
- 上一包：`md-recomp-20261210-135751.tar.gz`（第十四轮 P11）；更早
  075921（第十三轮 v7.3）、065332/074458 均留在 download/ 供回溯。
