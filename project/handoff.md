# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-10（第十三轮：P10 ready 节奏对拍轮——声音架构全景
> 逆向完成，真因定位至 e789 后 $1FFD=0x80 门控死锁；ADR-0033 落地；
> 验收 ≥90% 未达，P11 继续）｜
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；此步
   无需在任务完成报告中说明）。镜像复测结论（第十三轮复测）：**rsproxy.cn
   最快可用**；装法：先 `curl -o rustup-init.sh https://rsproxy.cn/rustup-init.sh`
   （不要管道进 shell，沙盒策略禁止），再以
   `RUSTUP_DIST_SERVER=https://rsproxy.cn RUSTUP_UPDATE_ROOT=https://rsproxy.cn/rustup`
   执行脚本。注意：tuna/aliyun/ustc 的 rustup-init.sh 路径均不可用（404/
   重定向残页）。装完若 rustc 未就绪补 `rustup default stable`。
2. 解压 `md-recomp.tar.xz`，阅读其中的 `README.md`（五阶段计划 + 里程碑
   M0-M5）。用户已回传 v7.3 dump（`dump/v7/md_diag_v7_*` ✓，
   INFO 行 `script=v7.3` 已核验有效）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua 脚本
   一并打包在产物中**（本轮**无需新 dump**——P11 修复所需观测全部可用
   引擎侧探针完成；若 P11 需要 GPGX 侧 $1FFD/$1FFC 逐帧观测，届时按
   §6.2 产出 v8 Lua 脚本）。
4. **不要并发执行，不要后台执行**——所有构建、对拍、打包一律串行、前台。
5. 如果不得不产生待办和遗留问题，必须在 CHAT 中详细描述（每次收尾时照做）。
6. 完成后：更新 handoff.md，清理临时文件，把 `md-recomp/` 目录打成 `tar.gz`
   包，发送给用户下载。

## 2. 项目是什么

把目标游戏（ROM：`rom/md_yuyusfws.BIN`）静态重编译为 Rust/x86：构建阶段
ROM → 重编译器 → Rust 源码（每基本块一函数）；运行时重编译代码主路径 +
68000 解释器兜底 + VDP/音频后端。图形/音频数据不翻译，由运行时后端消费
原始字节。仓库结构与里程碑地图见 README.md。

## 3. 当前进度：已完成项（含证据指针）

| 阶段 | 状态 | 关键证据/文件 |
|---|---|---|
| 第〇阶段 侦察 | 已完成 | `docs/recon-report.md`；`tools/recon_scan.py` |
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl`（第六次重固化）+ golden_frames.rs 自动护栏 |
| 第二阶段 P2（Z80 子任务）+ ADR-0019 | 已完成 | `verification/p2-oracle-20261208/` |
| P3-GATE-001 / P4 栈窗验证 | 已完成 | `verification/p3-gate-20261208/`、`verification/p4-stack-20261209/` |
| P5 根因十闭环 | 已完成 | `verification/p5-recomp-fix-20261209/` + ADR-0023/0024/0025 |
| P6 Z80 驱动真路径 | 已完成 | `verification/p6-hint-z80-20261209/report.md` + ADR-0026/0027/0028 |
| P7 首分歧事件定位 + DMA 计费 | 已完成 | `verification/p7-dma-stall-20261210/report.md` + ADR-0029 |
| P8 v5 对拍 + 双校准 | 已完成 | `verification/p8-cycle-cal-20261210/report.md` + ADR-0030/0031 |
| P9 ADDQ-on-An 根因修复 | 已完成 | `verification/p9-addq-an-20261210/report.md` + ADR-0032 |
| **P10 ready 节奏对拍 + 声音架构逆向** | **真因定位（e789 后 $1FFD=0x80 门控死锁）；验收未达，P11 继续** | `verification/p10-ready-rhythm-20261210/report.md` + ADR-0033 + `docs/next-steps-P10.md` |

**本轮（第十三轮：P10）核心成果**：

1. **v7.3 dump 全面核验**：INFO 行 `script=v7.3` ✓；`mbus_peek_ram=N` →
   ym_st68 降级（Q14 走帧级差分 + YM 事件计数）。Q12/Q13/Q14/Q15/Q17
   全部落地。
2. **候选①③证伪**：③ 68k 全程不写 $A01F2A（W_A01F2A=0 条，清除方=Z80）；
   ① **YM Timer 全程未使能（reg#24-27 恒 0、溢出恒 0）**——音乐节拍 =
   DAC 软件延迟环（LD B,C; DJNZ），Timer 模型与分歧无关。
3. **声音架构全景逆向（首轮，两侧同代码）**：V-int 帧例程 → VM（$307C/
   $3054→$3090，$F512 跳表）→ 提交 $376C0-37722（门：tst $1FFD bit7 +
   $1FFC&$C0 比较）→ Z80 驱动分发 $005D-$00D0（echo→bank 写→128B 拷贝
   →$80）→ DAC 流引擎 $0100-$01ED + 4 通道处理器（$02DA/$0346/$0515/
   $0581，字节级 $1F2A=0x40/0x00 锁）；$1FFF 信号量（V-int $2E6C=1 /
   $2FD6 等=0）；ready 字语义 = echo + 字节锁 + $80。**VE 口径"脉冲"
   = 高频锁翻转的混叠**。全文见 `docs/next-steps-P10.md` §二。
4. **真因链钉死（P11 入口）**：引擎邮箱提交 e733/0x03 → e747/0x03 →
   e761/0x0C → e782/0x03（正常）→ **e789/0x80**（`$37DF0:
   move.b #$80,$A01FFD`）→ 0x80 类走驱动 bit7 路径（$01F0，不清 $1FFD）
   → **$1FFD=0x80 永久挂起 → VM 提交门 `tst.b $A01FFD; bmi $37718`
   死锁** → 音符命令断流 → 通道处理器空转（$06FB 清零点不再到达）
   → 音乐流相位分叉（z80ram_sum 尾差 ~30,144；Q15 $0C00 引擎 0xFF）
   → ready 脉冲节奏分歧（最优 lag=12 重合 15.1% < 验收 90%）。
   GPGX 同代码流持续（0x03×102/0x0C×100 echo）——**其 $1FFD bit7 解除
   机制是 P11 首个任务**。
5. **ADR-0033 实现**（中断挂起双级化：V-int 不覆盖挂起 H-int；deferred
   + 指令边界 promote）。本 ROM 装配窗口 deferred 从未置位（无行为差异），
   语义对齐真机/GPGX，保留。回归全绿，golden 未变。
6. **观测插桩**（纯 additions）：YM 分侧写计数/Timer 溢出计数/只读访问器
   （ym2612.rs）、$A01F2A 读/写监视（system.rs）、Z80 RAM 写监视
   （z80.rs wr_mem/write8 双路）、h_counter 公开。新探针：
   p10_ready_rhythm（主探针）、p10_pc_count、p10_pending_flow、
   p10_hint_line。数据留存 `verification/p10-ready-rhythm-20261210/`。

## 4. 环境状态（下次执行必读）

- **内存域实测+源码结论（BizHawk 2.11.1 GPGX, Genesis, 用户机器）**：
  - "M68K BUS"：存在（0x1000000）；"Z80 RAM"：存在（0x2000）；
    "Z80 BUS"：Genesis 下不存在；回调 scope 仅 "M68K BUS" 可用；
    `emu.getregister("M68K PC")` 可用；Z80 PC 键不可用。
  - **本 ROM 的 v7.3 实测：`mbus_peek_ram=N`**——M68K BUS 总线 peek 不
    真实分发 RAM 镜像读 → 任何依赖 M68K BUS peek 读 RAM/IO 的列
    （ym_st68 等）不可信；未来写探针只用事件钩子（bus_read/write 回调）
    与 Z80 RAM 域直读。
- **待用户回传**：本轮**无需新 dump**（P11 修复所需观测可用引擎侧探针
  完成）。若 P11 需要 GPGX 侧 $1FFD/$1FFC/$1FFB 逐帧观测，需产出 v8
  Lua 脚本（在 v7.3 基础上加 Z80 RAM 域 $1FFB-$1FFF 逐帧采样列 +
  W_A01FFD/W_A01FFB 事件钩子——M68K BUS scope 下 68k 侧写可钩）。
- **沙盒工具链**：本轮重装 rustup 1.29.3（rustc/cargo 1.100.1，
  PATH=$HOME/.cargo/bin）。**上一轮记录的 RUSTUP_HOME/CARGO_HOME 项目
  目录路径已失效**（本轮装在默认 ~/.rustup/~/.cargo）；下次回收后照
  §1 第 0 步重装即可。capstone 已装（dis68k.py 依赖；回收后重装）。
- **新诊断工具**：`/home/z/my-project/scripts/z80dis.py`（迷你 Z80
  反汇编器，覆盖驱动代码常用指令集；**不在 tar 包内，沙盒回收后随
  handoff 重写**——P11 逆向 Z80 驱动必需，建议下轮拷入 `tools/`）。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动恢复；
  遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `upload/md-recomp.tar.xz` — 用户原始档案（勿改动）。
  - `md-recomp/` — 当前工作副本根（`rom/` 已放置 ROM 副本（**打包时
    排除**）、`dump/v7` 用户 dump（**本轮用户上传的包仅含 v7，v6 已被
    用户清理——v6 数据留在旧交付包 20261210-075921 中**）、
    `project/md-recomp/` lua 脚本 + Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM 参数
    相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角）。
- 引擎轨迹对口径：**debug 构建（dev profile）为权威口径**（release 仅做
  大帧数对拍提速，两者确定性一致）。
- **语义备忘（ADR-0032/0033）**：
  - ADDQ/SUBQ on An：quick data 直接 ±（不乘 size 权重）；Z80 块指令
    BC=0 = 0x10000 次（wrapping）。
  - 中断挂起双级化：V-int 断言时挂起 H-int 转 deferred，指令边界
    ipl<4 时补取；**本 ROM 装配窗口 deferred 从未置位**（fire pending
    均在行 224 前消费）——勿再沿"V-int 覆盖 H-int"方向排查节奏问题。
  - **$F516 观察口径**：big-endian 字（$F517 高位），值=H-int 次数累积
    （512/1024 量级），不是 0-4 小状态机；每帧 $3166 `clr.w $F516`
    重置。
  - **ready 字 $1F2A 语义**：①分发 echo（命令字节）②通道字节级锁
    （0x40/0x00，~158 次/帧）③$80 完成；VE 采样脉冲=混叠。
  - **YM Timer 全程未使能**（reg#24-27 恒 0）——音乐节拍纯软件延迟环。
  - goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
    相对 `../../../../../rom/md_yuyusfws.BIN`（五级）；重固化 =
    `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：ready 首脉冲对齐保持（±2 帧）；装配四列 lag=11 零分歧保持；
**新定位：邮箱命令流在 e789 的 0x80 初始化命令后死亡（$1FFD=0x80 门控
死锁）**——这是 ready 脉冲节奏分歧（引擎 105 vs GPGX 139 帧口径，
最优重合率 15.1%，验收 ≥90%）的真因。**本轮无新增用户侧待办**
（无需新 dump）。

1. **$1FFD 解除链钉死（P11 最高优先）**：GPGX 下 $1FFD=0x80 → 0x00 的
   触发机制。排查入口：①通道处理器尾部 $069D-$06FB（A=0 时写 $1FFD，
   到达条件 = 通道状态 $1FC0-$1FCF 推进）②$376E4（VM 提交写 $1FFD=1）
   能否在 bit7 置位下到达（$376C0 门的 tst.b bmi 逻辑再核）③$37DF0 类
   0x80 提交点的重复触发条件。引擎侧已有 ZW 监视（$1FFD/$1FFE/$1FFF）
   可直接复跑。
2. **通道状态机对拍（P11 第二项）**：$1FC0-$1FCF 通道块 + $0C00 缓冲
   逐帧（Q15 扩展，lag=0 口径对 z80ram_sum、lag=11 对 68k 侧双轨）。
3. **修复 + ADR-0034**：按 1/2 结论修引擎侧；回归 = cargo test
   --workspace + headless 1800 对拍（oracle_gpgx_vs_engine_p9.txt +
   z80ram_sum 双轨）+ M1 基线重固化（若哈希变，golden 报三元组）。
4. **验收**：ready 脉冲序列 lag 对齐重合率 ≥90%（口径见
   `docs/next-steps-P10.md` §四）。
5. **周期表延伸（P8 遗留）**：字/字节 reg-reg 与存储器形式无标定数据——
   维持现状，勿盲改（P4 教训）。
6. **golden 对拍自动化已落地**：任何语义修复触发测试失败 → 按三元组
   定位 → MD_RECOMP_REGEN=1 重固化 + ADR 记录。
7. **VRAM 相位对拍**：ready 链收敛后重跑 p6_vram_dump（2.2 人工关卡前置）。
8. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策"继续第三阶段
   重编译 or 就此交付模拟器"。
9. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

1. **环境恢复**：cargo 若不在 PATH → rsproxy 镜像前台装 rustup →
   `rustup default stable` → `pip install capstone`（dis68k.py 依赖）→
   重建 `/home/z/my-project/scripts/z80dis.py`（源码见 §4，或从上轮
   tar 包 `tools/` 找——**建议本轮起把 z80dis.py 收编进 `tools/`**）。
2. **$1FFD 解除链钉死**（§5.1）：引擎侧复跑 p10_ready_rhythm（ZW 监视
   已含 $1FFD）+ 反汇编 $37B60/$37DF0/$069D-$06FB 路径条件；必要时产出
   v8 Lua 脚本请用户回传 GPGX 侧 $1FFB-$1FFF 逐帧列。
3. **修复 + ADR-0034**：按结论修引擎；每步 headless 1800 对拍
   `verification/p9-addq-an-20261210/data/oracle_gpgx_vs_engine_p9.txt`
   + z80ram_sum 双轨。
4. **回归纪律**：cargo test --workspace（golden 自动护栏）+ headless
   1800 对拍 + M1 基线重固化（若哈希变）。
5. **验收**：重合率 ≥90%（next-steps-P10 §四口径）→ 装配相位 11 帧重评
   → VRAM 重对拍。
6. **收尾**：更新 `docs/next-steps-P10.md`/handoff.md → 清理临时文件
   （/tmp/p10*、/tmp/render）→ 重新打包 `md-recomp/` 为 tar.gz
   （**不含 rom/、不含 target/**）→ 发送下载 → **CHAT 中详细描述本轮
   待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `upload/md-recomp.tar.xz` | 用户原始档案（含 README 计划全文） |
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单） |
| `md-recomp/dump/v7/md_diag_v7_*` | 用户 v7.3 dump（本轮对拍输入，有效；v6 已被用户清理，留旧包） |
| `verification/p10-ready-rhythm-20261210/report.md` | **P10 报告（真因链 + 声音架构逆向）** |
| `verification/p10-ready-rhythm-20261210/p10_events.csv` | 引擎侧事件流（R_A01F2A/W_A01F2A/ZW） |
| `verification/p9-addq-an-20261210/report.md` | P9 报告（ADDQ 根因十证据链） |
| `docs/adr/adr-0033-int-pending-dual-level.md` | P10 决策（中断挂起双级化） |
| `docs/adr/adr-0032-addq-an-quick-data.md` | P9 决策（ADDQ-on-An + Z80 BC=0） |
| `docs/next-steps-P10.md` | **下一步方案（P11 工作序 + 声音架构全景图）** |
| `project/md-recomp/bizhawk_p9_ready_train_v7.lua` | v7.3 dump 脚本（本轮已消费；v8 待 P11 视需要产出） |
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（自动护栏） |
| `crates/md-runtime/examples/p10_ready_rhythm.rs` | 主探针（逐行 ready + 帧计数 + Lua 同口径事件流） |
| `crates/md-runtime/examples/p10_pc_count.rs` | 关键 PC 计数（声音链执行统计） |
| `crates/md-runtime/examples/p10_pending_flow.rs` | 逐线中断挂起流 |
| `crates/md-runtime/src/system.rs` | ADR-0033 + $A01F2A 监视 + 分侧 YM 计数 |
| `crates/md-runtime/src/z80.rs` | Z80 RAM 写监视 |
| `crates/md-runtime/src/ym2612.rs` | Timer/分侧计数插桩 |
| `tools/dis68k.py` | 68k 反汇编（capstone；PC 相对渲染有 -2 偏差） |

## 8. 交付物现状

- 本轮交付包：`md-recomp-<交付日时分秒>.tar.gz`（完整代码 + 文档 + lua
  脚本（v2-v7.3）+ verification 数据含 p10-ready-rhythm-20261210 + dump/v6
  + dump/v7 用户快照 + 第六次重固化 m1 基线 + golden 自动护栏；**不含
  ROM**（约定）、不含 `target/`）。
- 上一包：`md-recomp-20261210-075921.tar.gz`（第十二轮 v7.3，已被本轮
  取代；更早 065332/074458 两包亦留在 download/ 供回溯）。
