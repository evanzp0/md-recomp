# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第十八轮·P14 v10 对拍轮**：GPGX v10 的 bit6
> 产生窗口钉死——f744 `W_F50E`: `80@002EEA`（V-int）→ `81@FFFFF0B0`
> （09 态 bset#0，bit7 仍为 1）→ **`C1@0032E2`（bset#6，bit6 首次置位）**
> → `C0@00330E`（bclr#0）；该帧 V-int 链 ≥242 行，链内 **158 次 68k YM
> 写 + 邮箱命令投递**（命令泵把"大编程命令"放在链内处理）。引擎对应帧
> f732 链内只处理 2 次 YM 写，大编程命令晚 1-2 帧（f733=99/f734=65 次，
> 均在链外）→ 链 92 行 → bit7 已被 `$2F6E` 清 → 无 bit6。**P14 落地
> ADR-0037（YM2612 busy 位按 GPGX MAME OPN2：数据口写后 192 个 68k
> 周期）**，回归全绿、golden 不变、ready 重合率不变（21.7% @ lag=-19）。
> **P15 前置 = 用户回传 v11 dump**（脚本已备好，本轮唯一需要的用户操作）。
> ADR-0037 accepted；ADR-0036 保持 accepted；ADR-0035 superseded。）
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第十八轮）复测**：
   `rsproxy.cn` 最快（rustup-init 21.3MB / 1.17s ≈ 18.3 MB/s；官方源
   3.55 MB/s；ustc/tuna/aliyun/tencent 的该路径 404）。cargo 源用
   `sparse+https://rsproxy.cn/index/`（见 §4）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。本轮 v10 dump 已随仓库回传（`dump/v10/`，
   无需重跑）；**P15 需要 v11 dump**：脚本
   `project/md-recomp/bizhawk_p14_cmdstream_v11.lua` 已随包，请用户运行后
   回传 `md_diag_v11_*` 文件（v9/v10 无需重跑）。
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
| **P14 v10 对拍 + YM2612 busy 模型** | **已完成（bit6 仍待驱动时序）** | `verification/p14-v10-bit6-20261211/report.md` + **ADR-0037（accepted）** |

**本轮（P14）核心成果**：

1. **bit6 产生窗口钉死**：v10 f744 事件流 `W_F50E` 逐条
   （data/v10_events_f740_746.csv）—— `80@002EEA` → `81@FFFFF0B0`
   （09 态 bset#0，**bit7 仍为 1**）→ `C1@0032E2`（bset#6，**bit6 首次
   置位**）→ `C0@00330E`（bclr#0）；f745 VS/VE `F50E=C0`。09 态 H-int
   固定 l≈204，距 V-int 写 0x80 ≥242 行 → 该帧链长 ≥242 行。
2. **链长成因**：f744 链内 **158 次 68k YM 写**（稳态每帧仅 8 次）+
   邮箱命令投递（`W_A01FFD/FFE/FFB` @`$376CA-$37710`）——命令泵把
   "大编程命令"放在 V-int 链内处理。
3. **引擎对应帧链短根因改判**：f732 链内只处理 2 次 YM 写（命令泵
   `$37CCC/$38B9A` 只写 2 次），大编程命令拆到 f733（99 次）/f734
   （65 次）链外；链 92 行（V-int l=224 → clr @f733 l=39）→ 09 态
   H-int 进入时 bit7=0 → 无 bit6。**P13 的"链路时长差"改判为"命令处理
   落在链内 vs 链外"**。
4. **YM2612 busy 模型落地（ADR-0037）**：GPGX MAME OPN2 逐行口径——
   数据口写后 32 采样 × 42 主时钟 / 7 = **192 个 68k 周期** busy（写入
   向上取整到 6 周期边界）；地址口写不置位；68k 侧 `$A04001/$A04003`
   写置位、`$A04000` 读呈现；Z80 侧写暂不置位（驱动不读状态口）。
   实测：`cargo test --workspace` 全绿（4+1+91+1）、golden 哈希不变、
   ready 重合率 129 帧 / 21.7% @ lag=-19 不变。
5. **新工具**：`p14_chain_profile.rs`（链路时长/YM 写节奏逐行剖析）、
   `bizhawk_p14_cmdstream_v11.lua`（v10 超集 + 音乐态 `$F500/$F501/
   $F502/$F504/$F506` 写钩 + Z80 命令块游标列 + 720-760 每帧 Z80 快照）。
6. **回归**：`cargo test --workspace` 全绿；`golden_frames_600` 通过
   （哈希不变，无需重固化）。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经
  `rsproxy.cn` 前台安装（18.3 MB/s，最快；官方 3.55 MB/s；ustc/tuna/
  aliyun/tencent 的 rustup-init 路径 404）。装在 `~/.rustup`/`~/.cargo`
  （回收后按 §1 第 0 步重装即可）。cargo 配置 `~/.cargo/config.toml`：
  `[source.crates-io] replace-with='rsproxy-sparse'` +
  `sparse+https://rsproxy.cn/index/` + `[net] git-fetch-with-cli=true`。
- **Python 依赖**：`capstone`（dis68k.py）、`lupa`（Lua 冒烟）已装。
- **dump 现状**：`dump/v9/` 与 `dump/v10/` 均已随仓库回传，有效。
  v10 = 1801 帧 × VS/VE + 35378 条事件（`W_F50E` 6153 条，含 f744
  bit6 序列）+ 6 帧 Z80 快照。P14 全部对拍基于 v10。**P15 需要 v11**
  （音乐态/命令流/Z80 命令块游标），脚本已备好。
- **沙盒工具链**：`tools/z80dis_full.py`（完整 Z80 反汇编）、
  `tools/dis68k.py`（68k 反汇编，capstone）、`tools/p12_v9_compare.py`
  已入仓。GPGX 源码参照：`core/system.c`（P13 已核读）+ **`core/sound/
  sound.c`（P14 新核读：YM2612 busy 模型与 YM2612_CLOCK_RATIO）**。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动恢复；
  遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 当前工作副本根（`rom/` 已放置 ROM 副本（**打包时
    排除**）、`dump/v9+v10/` 用户 dump、`project/md-recomp/` lua 脚本
    （v2-v11.0）+ Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM 参数
    相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角）。
- 引擎轨迹对口径：**debug 构建（dev profile）为权威口径**（release 仅做
  大帧数对拍提速，两者确定性一致）。
- **语义备忘（ADR-0032/0033/0034/0036/0037）**：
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
  - **YM2612 busy（ADR-0037）**：数据口写后 busy 保持 32 个 YM 采样周期
    = 192 个 68k 周期（向上取整到 6 周期边界）；地址口写不置位；
    Z80 侧写暂不置位。
  - **音乐态（P14 新钉）**：$F500 bit0 = 音乐链总开关（$3030 每帧按
    bit0 重写 0x81/00；$2312 bclr#0 停乐；$45FA bset#0 重启）；
    $F501 = $43FC 淡出 0x81 / $45F4 重启 0x80；$F502 = 淡出音量步进；
    $F504 = 淡出倒计数（$43FC 写 0x0200，到 0 触发停乐）。
  - goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
    相对 `../../../../../rom/md_yuyusfws.BIN`（五级）；重固化 =
    `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：P14 把 bit6 缺失根因从"链路时长/光栅/busreq"收窄到
**"命令处理落在 V-int 链内 vs 链外"**：GPGX f744 链内处理 158 次 YM
编程写（大命令），引擎对应帧 f732 链内只处理 2 次，大命令晚 1-2 帧
（f733/f734）→ 链短 → bit7 已清 → 无 bit6。YM2612 busy 模型已落地
（ADR-0037），但 busy 只拉长单条写，弥补不了命令时序差。

1. **bit6 缺失 = 命令处理时序（P15 最高优先，等 v11）**：需要钉死
   Z80 驱动命令队列的处理时序——为何"大编程命令"在引擎晚 1-2 帧进入
   命令泵。候选：Z80 命令块读游标推进（$1FE2-3/$1FE4-5）、$1FFD
   解除时序、bank 切换串行、$A01F2A ready 门控。
2. **音乐态相对顺序**：引擎 f730 停乐（$2312，淡出 $43FC 于 f721 启动）
   → f731/732 VM 起始 → f755 重启（$45FA）；GPGX 的 VM 起始窗口处于
   "音乐态"（f744 链内跑音乐分支与泵）。停乐/重启/VM 起始三者的相对
   顺序是 bit6 的真正开关（v11 的 $F500/$F501/$F502/$F504/$F506 写者
   序列可直接读出）。
3. **$1FFB 上游分歧**：引擎 e789 起 0x81，GPGX f805 起 0x01/0x41/0xC1；
   随命令时序修复复核（VM 门 $2F74 选路：bit6=0 走 $2F7C —— 引擎每帧
   多跑 $3030/$46A/$2FF4，GPGX 走 $2FBE 只调 VM —— 每帧多余 VDP
   寄存器写是可观测硬差异，ADR-0036 §2.6）。
4. **VM 相位早 1 帧**：引擎 $F512→2/$F510→4 比 GPGX（lag=11 对齐后）
   早 1 帧。P14 新证据：引擎命令投递在 f733 l=76（VM 起始后一帧），
   GPGX 在 f744 链内（同帧）。随命令时序修复复核。
5. **块相位漂移**：`$1FE2-3`（读游标）与 `$1FE4-5`（源指针）相位差
   0x300（6×0x80 块）；随命令时序修复复核（v11 已加
   `$1FE2/$1FE4/$1FE6/$1FE8/$1FEA` 逐帧列）。
6. **$1FFD 0x80 二次挂起**：GPGX f0900→f1200 间被清；引擎 e789 后
   持续；随 1/3 收敛复核。
7. **FD/DD H/L 映射真机差异（ADR-0034b）**：以 GPGX 观测为 oracle，
   有意偏离真机；如未来真机测试 ROM 验证不符，改回并重固化。
8. **周期表延伸（P8 遗留）**：字/字节 reg-reg 无标定数据——维持现状。
9. **VRAM 相位对拍**：ready 链收敛后重跑 p6_vram_dump（2.2 人工关卡
   前置）。
10. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策"继续第三
    阶段重编译 or 就此交付模拟器"。
11. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **用户侧前置（本轮唯一需要的用户操作）**：BizHawk 打开 ROM
   （gpgx64 核心，NTSC，MAME_YM2612）→ Lua Console → 运行
   `project/md-recomp/bizhawk_p14_cmdstream_v11.lua` → 跑满 f=0..1800
   自动停止（约 3-6 分钟）→ 把输出目录全部 `md_diag_v11_*` 文件回传。
   脚本钩子清单与输出格式见脚本头注释；v9/v10 数据无需重跑。
1. **环境恢复**：cargo 若不在 PATH → rsproxy 镜像前台装 rustup（§1
   第 0 步）→ `pip install capstone lupa` → 工具脚本均已入仓。
2. **音乐态对拍**：v11 `W_F500/W_F501/W_F502/W_F504/W_F506` 写者序列
   （68k PC + 帧号）↔ 引擎同窗口；判读要点见
   `docs/next-steps-P14.md` §三.2/3。
3. **命令队列定位（P15 主任务）**：v11 Z80 命令块游标列
   （`$1FE2/$1FE4/$1FE6/$1FE8/$1FEA`）+ 720-760 逐帧快照 ↔ 引擎
   `p11_mailbox_trace`；定位"大编程命令"晚 1-2 帧的机制。按对拍结果
   改引擎（每次只改一处），每步 `p12_f50e_trace` 验证 $F50E 出现
   0x40/0xC0，再 `p10_ready_rhythm` 验证重合率。
4. **$1FFB 上游复核**：命令时序修复后重跑 e789-f805 对拍，确认
   0x81→0x01/0x41/0xC1 收敛。
5. **块相位复核**：`$1FE2-3/$1FE4-5` 与 `$0C00` 缓冲首块对齐；若仍
   漂移，再查 DAC 延迟环周期（`LD B,C; DJNZ`，C=命令字节）。
6. **回归纪律**：cargo test --workspace（golden 自动护栏；若哈希变 →
   MD_RECOMP_REGEN=1 重固化 + ADR 记录）。
7. **验收**：重合率 ≥90%（P11 报告 §6 口径）→ 装配相位 11 帧重评 →
   VRAM 重对拍。
8. **收尾**：更新 docs/next-steps-P14.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v10/md_diag_v10_*` | **v10 dump（P14 对拍输入，已随仓库回传）**|
| `dump/v9/md_diag_v9_*` | v9 dump（历史，仍有效）|
| `project/md-recomp/bizhawk_p14_cmdstream_v11.lua` | **v11 dump 脚本（P15 前置，待用户运行）** |
| `project/md-recomp/bizhawk_p13_vmchain_v10.lua` | v10 dump 脚本（已产出，随包）|
| `verification/p14-v10-bit6-20261211/report.md` | **P14 报告（bit6 窗口 + busy 模型）** |
| `verification/p14-v10-bit6-20261211/data/` | v10 关键窗口 + 引擎剖析数据 |
| `docs/adr/adr-0037-ym2612-busy-model.md` | **P14 决策（accepted）** |
| `docs/adr/adr-0036-vm-enable-chain-and-hint-model-verified.md` | P13 决策（accepted） |
| `docs/adr/adr-0035-f50e-bit6-hint-order.md` | P12 决策（superseded，保留证据）|
| `docs/next-steps-P14.md` | **P15 工作序（取代 next-steps-P13.md）** |
| `crates/md-runtime/examples/p14_chain_profile.rs` | **链路时长/YM 写节奏探针** |
| `crates/md-runtime/examples/p13_vm_writer_trace.rs` | VM 链写者 PC 探针 |
| `crates/md-runtime/examples/p12_state_trace.rs` 等 | P12 三探针（保留复用）|
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（第七次固化）|
| `crates/md-runtime/src/system.rs` | ADR-0027/0029/0031/0033 + 观测插桩 |
| `crates/md-runtime/src/ym2612.rs` | **ADR-0037 busy 模型 + 寄存器/定时器** |
| `crates/md-runtime/src/z80.rs` | ADR-0034 双修复 + 观测插桩 |
| `tools/z80dis_full.py` | 完整 Z80 反汇编器（DD/FD 修正）|
| `tools/dis68k.py` | 68k 反汇编（capstone；PC 相对渲染有 -2 偏差）|
| `tools/p12_v9_compare.py` | 引擎 p11 探针 vs v9 对拍 |

## 8. 交付物现状

- 本轮交付包（第十八轮·P14 v10 对拍轮）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v11.0）+ verification 数据含
  p11/p12/p13/p14 + dump/v9+v10 + 第七次重固化 m1 基线 + golden 自动
  护栏；**不含 ROM**（约定）、不含 `target/`、不含 `.git/`）。
- 上一包：`md-recomp-20261210-135751.tar.gz`（第十四轮 P11）；更早
  075921（第十三轮 v7.3）、065332/074458 均留在 download/ 供回溯。
