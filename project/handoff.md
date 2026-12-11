# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第十九轮·P15 v11 声音命令相位轮**：v11 音乐态
> 时间线钉死（f733 淡出 → f741 停乐 → f743/744 VM 起始 → f765 重启）；
> bit6 仍缺席，但根因从"Z80 命令队列"**前移到 68k 游戏侧声音请求链**：
> 引擎 760 帧仅 6 次 `$A01FFE` 写（GPGX 0-1800 帧 54 次），Z80 驱动 740/760 帧
> 停在 `$005D` 等待 `$1FFE`，ready 脉冲直到 f733 才出现。大编程命令
> 因此落到 V-int 链外（f733 l=73 主循环队列调用），链长仍 92 行。
> **P16 前置 = 用户回传 v12 dump**（脚本 `bizhawk_p15_cmdsource_v12.lua`
> 已备好，新增 `$F560-$F564/$F80A/$F809` 声音请求门控钩）。回归全绿、
> golden 不变、ready 重合率按帧最大值口径 18 帧 / 33.3% @ lag=21。
> ADR-0037/0036/0034 保持 accepted；ADR-0035 superseded。）
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第十九轮）复测**：
   `mirrors.cloud.tencent.com/rustup` 最快（rustup-init 21.3MB /
   0.53s ≈ 40.6 MB/s；rsproxy 18.8 MB/s；ustc 12.0；tuna 7.2；
   aliyun 该路径 404）。cargo 源仍用 `sparse+https://rsproxy.cn/index/`
   （见 §4）。**注意：腾讯镜像的 rustup-init 路径可用，但
   `rustup default stable` 需显式执行一次（安装后默认工具链未自动
   激活）**。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。**网络备注**：本沙盒
   github.com 的 git 传输端点（`/info/refs?service=git-upload-pack`）
   超时，`git clone` 失败；改用 `codeload.github.com/.../tar.gz/
   refs/heads/master` 下载同一提交快照解包（等价 `--depth 1`）。
   下轮若网络恢复可直接 clone。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。v11 dump 已随仓库回传（`dump/v11/`，
   无需重跑）；**P16 需要 v12 dump**：脚本
   `project/md-recomp/bizhawk_p15_cmdsource_v12.lua` 已随包，请用户
   运行后回传 `md_diag_v12_*` 文件（v9/v10/v11 无需重跑）。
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
| P14 v10 对拍 + YM2612 busy 模型 | 已完成（bit6 仍待驱动时序） | `verification/p14-v10-bit6-20261211/report.md` + ADR-0037（accepted） |
| **P15 v11 声音命令相位对拍** | **已完成（根因前移到 68k 请求链）** | `verification/p15-v11-cmdphase-20261211/report.md` |

**本轮（P15）核心成果**：

1. **v11 音乐态时间线钉死**：f733 淡出启动（`W_F501=81`、`W_F504=
   0x0200`）→ f740 淡出完成 → f741 停乐（`W_F500=80→00`）→ f743
   VM 起始（`W_F512=02`）→ f744 VM 运行（`W_F514=02`、`W_F510=04`）
   → f765 音乐重启。按 VM 起始对齐（偏移 +12）后，引擎的停乐/VM
   起始相对顺序与 GPGX 一致（先停乐、后 VM 起始）。
2. **大命令落点钉死**：GPGX f744 在 V-int 链内处理邮箱命令 + 158 次
   YM 写；引擎对应窗口的链在 f733 l=54 结束（92 行），大命令由主循环
   队列调用 `$219F0` 在 f733 l=73 开始（99+65 次 YM 写，链外）。
3. **根因前移**：引擎 760 帧仅 6 次 `$A01FFE` 写（GPGX 0-1800 帧 54 次）；
   Z80 驱动 740/760 帧停在 `$005D` 等待 `$1FFE`；ready 非零帧仅
   18（GPGX 140，从 f8 起）。游戏侧 `$F80A` 760 帧仅 8 次写、有效
   歌曲号仅 f731 的 0x8B 一次。**bit6 是声音请求链缺失的下游症状**。
4. **新工具**：`p15_sound_gate`（$F560-$F564 门控逐行）、
   `p15_channel_probe`（通道块 + Z80 游标逐行）、`p15_song_request`
   （$F80x 请求链）、`p15_instr_trace`（窗口逐指令）、
   `bizhawk_p15_cmdsource_v12.lua`（v11 全钩 + 请求门控钩）。
5. **回归**：`cargo test --workspace` 全绿（4+1+91+1）；`golden_frames_600`
   哈希不变；bit6 仍无；ready 重合率按帧最大值口径 18 帧 / 33.3% @ lag=21。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经
  `mirrors.cloud.tencent.com/rustup` 前台安装（40.6 MB/s，最快；
  rsproxy 18.8；ustc 12.0；tuna 7.2；aliyun 该路径 404）。装在
  `~/.rustup`/`~/.cargo`（本轮沙盒为 `/home/z/my-project/.rustup`/
  `.cargo`，回收后按 §1 第 0 步重装即可）。**安装后必须
  `rustup default stable`**（腾讯镜像安装不会自动激活默认工具链）。
  cargo 配置 `~/.cargo/config.toml`：`[source.crates-io]
  replace-with='rsproxy-sparse'` + `sparse+https://rsproxy.cn/index/` +
  `[net] git-fetch-with-cli=true`。
- **Python 依赖**：`capstone`（dis68k.py）、`lupa`（Lua 编译检查）已装。
- **dump 现状**：`dump/v9/`、`dump/v10/`、`dump/v11/` 均已随仓库回传，
  有效。v11 = 1801 帧 × VS/VE + 38433 条事件（`W_F50E` 6153、
  `W_F500` 1502、`W_F501` 1421、`W_A01FFE` 54、`W_A01FFD` 54）+
  720-760 逐帧 Z80 快照。P15 全部对拍基于 v11。**P16 需要 v12**
  （声音请求门控 `$F560-$F564/$F80A/$F809`），脚本已备好。
- **沙盒工具链**：`tools/z80dis_full.py`（完整 Z80 反汇编）、
  `tools/dis68k.py`（68k 反汇编，capstone）、`tools/p12_v9_compare.py`
  已入仓。GPGX 源码参照：`core/system.c` + `core/sound/sound.c`。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动恢复；
  遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 当前工作副本根（`rom/` 已放置 ROM 副本（**打包时
    排除**）、`dump/v9+v10+v11/` 用户 dump、`project/md-recomp/` lua 脚本
    （v2-v12.0.1）+ Cargo 工作区、`skill/`）。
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
    VM 运行态（$3084 分派置位）。
  - **reg#10 三写点 = $315E(09)/$31AC(B8)/$3236(DF)**，全在 VM/WRAM
    代码内；WRAM 间隔状态机按 $F516 分派（$3166 每帧 clr）。
  - **YM2612 busy（ADR-0037）**：数据口写后 busy 保持 32 个 YM 采样周期
    = 192 个 68k 周期（向上取整到 6 周期边界）；地址口写不置位；
    Z80 侧写暂不置位。
  - **音乐态（P15 已核）**：$F500 bit0 = 音乐链总开关；$F501 = 淡出
    0x81 / 重启 0x80；$F502 = 淡出音量步进（+0x200/帧）；$F504 =
    淡出倒计数（$43FC 写 0x0200，到 0 触发停乐）；$F506 = 总步数 0x0FFF。
  - **声音请求门控（P15 新钉）**：$219AC 按 $F560（节拍倒计数）与
    $F564（忙标志）决定是否调用 $375A6；$F562 = 请求字节（$21960
    存入 $F80A-$F80D 队列）；$F563 = 排队深度；$F809 = 当前命令。
  - goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
    相对 `../../../../../rom/md_yuyusfws.BIN`（五级）；重固化 =
    `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：P15 把 bit6 缺失根因从"Z80 命令队列"前移到**"68k 游戏侧
声音请求链几乎不工作"**：引擎 760 帧仅 6 次 `$A01FFE` 写（GPGX 54），
Z80 驱动 740/760 帧停在 `$005D` 等待命令，ready 脉冲直到 f733 才出现。
VM 起始窗口的大编程命令因此落到链外，V-int 链仍 92 行，bit6 不出现。

1. **bit6 缺失 = 68k 声音请求链缺失（P16 最高优先，等 v12）**：
   需要定位游戏侧 `$F562`/`$F80A` 的写者为何在 f8-f730 几乎不置位。
   候选：游戏脚本/场景状态未推进、`$F562` 通过结构体指针写入（静态
   扫描找不到）、`$F500` 音乐链早期未开启、输入/定时器偏差。
2. **歌曲请求处理调用点差异**：引擎 f732 l=256 的 V-int 链调用
   `$219AC→$375A6→$38C2E→$384E2` 处理歌曲请求；`$38618` 的
   `addq #4,a7` 跳过通道循环，新通道要到下一次调用才处理。GPGX
   f744 的请求在主循环队列调用中处理，V-int 链看到已装载通道。
   这是"大命令落在链内 vs 链外"的直接机制；**不要改 ROM 行为**，
   应先修请求链时序。
3. **$1FFB 上游分歧**：引擎 e789 起 0x81，GPGX f805 起 0x01/0x41/0xC1；
   随请求链修复复核（VM 门 $2F74 选路）。
4. **VM 相位早 1 帧**：引擎 $F512→2/$F510→4 比 GPGX（lag=11 对齐后）
   早 1 帧。P15 新证据：引擎 f731 l=246 才写 F512=02（主循环，V-int
   链后），GPGX f743 的写者在 V-int 链前；随请求链修复复核。
5. **块相位漂移**：`$1FE2-3`（读游标）与 `$1FE4-5`（源指针）相位差
   0x300（6×0x80 块）；P15 实测引擎 f733 后游标按 ~0x80/帧推进，
   与 GPGX 一致（Z80 侧正常），随请求链修复复核。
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
12. **网络遗留**：github.com git 传输端点在沙盒超时，本轮用
    codeload 快照替代 clone；下轮重试 `git clone --depth 1`。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **用户侧前置（本轮唯一需要的用户操作）**：BizHawk 打开 ROM
   （gpgx64 核心，NTSC，MAME_YM2612）→ Lua Console → 运行
   `project/md-recomp/bizhawk_p15_cmdsource_v12.lua` → 跑满 f=0..1800
   自动停止（约 3-6 分钟）→ 把输出目录全部 `md_diag_v12_*` 文件回传。
   脚本钩子清单与输出格式见脚本头注释；v9/v10/v11 数据无需重跑。
1. **环境恢复**：cargo 若不在 PATH → 腾讯镜像前台装 rustup（§1
   第 0 步，装后 `rustup default stable`）→ `pip install capstone lupa`
   → 工具脚本均已入仓。
2. **声音请求链对拍（P16 主任务）**：v12 `W_F562/W_F80A/W_F809/
   W_F560-W_F564` 写者序列（68k PC + 帧号）↔ 引擎 `p15_song_request`；
   定位引擎 f8-f730 为何几乎不发请求。判读要点：
   a) GPGX 首次有效请求的帧号与写者 PC；
   b) 引擎对应帧的游戏状态（场景/脚本指针）；
   c) `$F562` 是否被结构体指针写入（静态扫描无果，需 v12 写者 PC）。
3. **按对拍结果改引擎（每次只改一处）**，每步 `p15_song_request`
   验证请求序列，再 `p10_ready_rhythm` 验证 ready 重合率，最后
   `p12_f50e_trace` 验证 bit6 是否出现。
4. **回归纪律**：cargo test --workspace（golden 自动护栏；若哈希变 →
   MD_RECOMP_REGEN=1 重固化 + ADR 记录）。
5. **验收**：ready 重合率 ≥90%（P11 §6 口径）→ bit6 出现 →
   装配相位 11 帧重评 → VRAM 重对拍。
6. **收尾**：更新 docs/next-steps-P15.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v11/md_diag_v11_*` | **v11 dump（P15 对拍输入，已随仓库回传）**|
| `dump/v10/md_diag_v10_*` | v10 dump（历史，仍有效）|
| `project/md-recomp/bizhawk_p15_cmdsource_v12.lua` | **v12 dump 脚本（P16 前置，待用户运行）** |
| `project/md-recomp/bizhawk_p14_cmdstream_v11.lua` | v11 dump 脚本（已产出，随包）|
| `verification/p15-v11-cmdphase-20261211/report.md` | **P15 报告（命令相位 + 请求链缺失）** |
| `verification/p15-v11-cmdphase-20261211/data/` | v11 音乐态 + 引擎探针数据 |
| `docs/adr/adr-0037-ym2612-busy-model.md` | P14 决策（accepted） |
| `docs/adr/adr-0036-vm-enable-chain-and-hint-model-verified.md` | P13 决策（accepted） |
| `docs/adr/adr-0035-f50e-bit6-hint-order.md` | P12 决策（superseded，保留证据）|
| `docs/next-steps-P15.md` | **P16 工作序（取代 next-steps-P14.md）** |
| `crates/md-runtime/examples/p15_sound_gate.rs` | **$F560-$F564 门控探针** |
| `crates/md-runtime/examples/p15_channel_probe.rs` | **通道块 + Z80 游标探针** |
| `crates/md-runtime/examples/p15_song_request.rs` | **$F80x 请求链探针** |
| `crates/md-runtime/examples/p15_instr_trace.rs` | **窗口逐指令探针** |
| `crates/md-runtime/examples/p14_chain_profile.rs` | 链路时长/YM 写节奏探针 |
| `crates/md-runtime/examples/p13_vm_writer_trace.rs` | VM 链写者 PC 探针 |
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（第七次固化）|
| `crates/md-runtime/src/system.rs` | ADR-0027/0029/0031/0033 + 观测插桩 |
| `crates/md-runtime/src/ym2612.rs` | ADR-0037 busy 模型 + 寄存器/定时器 |
| `crates/md-runtime/src/z80.rs` | ADR-0034 双修复 + 观测插桩 |
| `tools/z80dis_full.py` | 完整 Z80 反汇编器（DD/FD 修正）|
| `tools/dis68k.py` | 68k 反汇编（capstone；PC 相对渲染有 -2 偏差）|
| `tools/p12_v9_compare.py` | 引擎 p11 探针 vs v9 对拍 |

## 8. 交付物现状

- 本轮交付包（第十九轮·P15 v11 声音命令相位轮）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v12.0.1）+ verification 数据含
  p11/p12/p13/p14/p15 + dump/v9+v10+v11 + 第七次重固化 m1 基线 +
  golden 自动护栏；**不含 ROM**（约定）、不含 `target/`、不含 `.git/`）。
- 上一包：`md-recomp-20261210-135751.tar.gz`（第十四轮 P11）；更早
  075921（第十三轮 v7.3）、065332/074458 均留在 download/ 供回溯。
