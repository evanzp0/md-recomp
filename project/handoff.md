# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-10（**第十六轮·P12 定位轮**：v9 dump 已在仓库
> `dump/v9/` 且有效（script=v9.0，17 钩子 OK），本轮无需用户回传；
> 用完整 Z80 反汇编 + 引擎逐行 `$F50E`/H-int 探针，把 P11 遗留的
> "块相位漂移 / $1FFB 分歧"上游真因定位为 **`$F50E` bit6 从未置位**
> （GPGX f745=C0，引擎恒 0）→ 声音 VM `$307C` 永不运行 → `$F510/$F512`
> 恒 0 → 命令/块相位上游分叉；根因 = 稳态 H-int（行 204）早于 V-int
> （行 224）执行，`$32D6` 以 bit7=0 进入；单点强制实验证伪，需整体
> 对齐 raster 链。ADR-0035 open。）
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮实测（第十六轮）**：
   `rsproxy.cn` 最快（19.2 MB/s；USTC 9.4 MB/s 且 dist 路径 403；
   官方 17 KB/s）。装法：
   `curl -sL https://rsproxy.cn/rustup/dist/x86_64-unknown-linux-gnu/rustup-init -o rustup-init`
   → `chmod +x` → `RUSTUP_DIST_SERVER=https://rsproxy.cn
   RUSTUP_UPDATE_ROOT=https://rsproxy.cn/rustup ./rustup-init -y
   --profile minimal --default-toolchain stable --no-modify-path`。
   cargo 源用 `sparse+https://rsproxy.cn/index/`（见 §4）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。本轮 v9 dump 已在仓库内且有效，**无需新
   dump**；v9 脚本 `project/md-recomp/bizhawk_p11_mailbox_v9.lua` 仍随包。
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
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl`（第七次重固化）+ golden_frames.rs 护栏 |
| 第二阶段 P2（Z80 子任务）+ ADR-0019 | 已完成 | `verification/p2-oracle-20261208/` |
| P3-GATE-001 / P4 栈窗验证 | 已完成 | `verification/p3-gate-20261208/`、`verification/p4-stack-20261209/` |
| P5 根因十闭环 | 已完成 | `verification/p5-recomp-fix-20261209/` + ADR-0023/0024/0025 |
| P6 Z80 驱动真路径 | 已完成 | `verification/p6-hint-z80-20261209/report.md` + ADR-0026/0027/0028 |
| P7 首分歧事件定位 + DMA 计费 | 已完成 | `verification/p7-dma-stall-20261210/report.md` + ADR-0029 |
| P8 v5 对拍 + 双校准 | 已完成 | `verification/p8-cycle-cal-20261210/report.md` + ADR-0030/0031 |
| P9 ADDQ-on-An 根因修复 | 已完成 | `verification/p9-addq-an-20261210/report.md` + ADR-0032 |
| P10 ready 节奏对拍 + 声音架构逆向 | 已完成 | `verification/p10-ready-rhythm-20261210/report.md` + ADR-0033 |
| P11 $1FFD 解除链 + ADR-0034 双修复 | 已完成 | `verification/p11-mailbox-release-20261210/report.md` + ADR-0034 |
| **P12 $F50E bit6 门控定位** | **已定位（未修复），ADR-0035 open** | `verification/p12-f50e-hint-20261210/report.md` + ADR-0035 |

**本轮（P12）核心成果**：

1. **v9 dump 免回传**：`dump/v9/` 已含 `script=v9.0`、17/17 钩子 OK、
   1801 帧 × VS/VE、6 帧 Z80 快照；P12 全部对拍基于它。
2. **完整 Z80 反汇编器**：`tools/z80dis_full.py` 修正旧 `tools/z80dis.py`
   的 DD/FD 前缀错位（旧版把 `DD 7E 00` 拆成两条）；四通道入口
   `$02DA/$0346/$0515/$0581` 全文可复现。
3. **bit6 门控定位**：`$F50E` bit6 = 主循环 `$2F74` 的声音 VM 门控；
   唯一置位点 `$32DC bset #6`，需 bit7 已置位；引擎 745 帧写者 PC 统计
   无 `0032DE`，GPGX f745 `$F50E=C0/$F510=0004/$F512=0002`，引擎
   `$F510/$F512=0000`。
4. **相位证据**：引擎稳态 H-int 在行 204（`h_counter` 行 203 归零、行 204
   重载 223），早于 V-int（行 224）；行 224 `h_counter=204` → VBlank
   入口 H-int 漏触发。GPGX 的 C0 要求 `$32D6` 在 V-int 写 0x80 之后执行。
5. **单点强制实验证伪**：行 224 强制 `h_counter=0` → fire 3/帧坍缩为
   1/745 帧，且仍无 bit6；已回滚。修正需整体对齐 raster 链。
6. **新探针**：`p12_state_trace`（$1FE0-$1FEF + DAC 寄存器）、
   `p12_f50e_trace`（$F50E/$F510/$F512 逐行）、`p12_hint_trace`
   （reg#10/h_counter/fire）；`cargo test --workspace` 全绿（91+1+4+1）。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经
  `rsproxy.cn` 安装（19.2 MB/s，最快）；`RUSTUP_HOME=/home/z/my-project/.rustup`、
  `CARGO_HOME=/home/z/my-project/.cargo`（项目根，回收后按 §1 第 0 步重装）。
  cargo 配置 `/home/z/my-project/.cargo/config.toml`：
  `[source.crates-io] replace-with='rsproxy-sparse'` +
  `sparse+https://rsproxy.cn/index/`。
- **Python 依赖**：`capstone`（dis68k.py）、`lupa`（Lua 冒烟）已装；
  `luaparser` 未装（v9 已冒烟过，本轮未用）。
- **v9 dump（本轮对拍输入，已核验）**：`dump/v9/md_diag_v9_frames.csv`
  3602 行（1801 帧×VS/VE）、`md_diag_v9_events.csv` 24,547 行、
  `md_diag_v9_z80_f0733/0750/0800/0900/1200/1800.bin` 各 8KB。
  INFO：`script=v9.0`、17 钩子 OK、`mbus_peek_ram=N`。
- **沙盒工具链**：`tools/z80dis_full.py`（完整 Z80 反汇编）、
  `tools/p12_v9_compare.py`（引擎 p11 探针 vs v9 对拍）已入仓。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动恢复；
  遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 当前工作副本根（`rom/` 已放置 ROM 副本（**打包时
    排除**）、`dump/v9/` 用户 dump、`project/md-recomp/` lua 脚本 +
    Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM 参数
    相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角）。
- 引擎轨迹对口径：**debug 构建（dev profile）为权威口径**（release 仅做
  大帧数对拍提速，两者确定性一致）。
- **语义备忘（ADR-0032/0033/0034/0035）**：
  - ADDQ/SUBQ on An：quick data 直接 ±（不乘 size 权重）；Z80 块指令
    BC=0 = 0x10000 次（wrapping）。
  - 中断挂起双级化：V-int 断言时挂起 H-int 转 deferred，指令边界
    ipl<4 时补取；本 ROM 装配窗口 deferred 从未置位（P10 结论）。
  - **$6000 bank 寄存器 = 9-bit 串行移位**（每写 bit0 移入最高位；
    9 写后首写位落 bit0）——勿再沿"最后写直取"方向排查 bank 问题。
  - **DD/FD 页 0x66/0x6E 目标 = 主寄存器 H/L**（GPGX 观测行为，有意
    偏离真机未文档化 IXH/IYL）——指针装载对 FD 6E 00/FD 66 01 =
    HL=[$IY..+1]，基准 IY 不变。
  - **$1FFD 运行期唯一清零点 = 停止路径 $06CE**（三入口：DAC 流终结
    / 通道全完成）；$1FFE = 命令 ready 标志（68k 写命令字节，Z80 分发
    后清零）；$1FFF = 信号量（68k 写 1/0，Z80 只读自旋）。
  - **$F50E bit6 = 声音 VM 门控**（主循环 `$2F74 btst #6`）；唯一置位点
    `$32DC`，需 bit7 已置位；引擎侧从未置位（P12，ADR-0035 open）。
  - goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
    相对 `../../../../../rom/md_yuyusfws.BIN`（五级）；重固化 =
    `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：P11 的 Z80 侧修复保持有效（e0722↔f0733 逐字节 0 差异）；
P12 把剩余分歧的上游定位到 **68k 侧 `$F50E` bit6 门控缺失**，属 H-int
raster 链相位问题，尚未修复。

1. **H-int raster 链相位（P13 最高优先）**：引擎稳态 H-int 在行 204
   触发（早于 V-int 行 224），`$32D6` 以 bit7=0 进入 → 只置/清 bit7，
   永不置 bit6；GPGX 的 `$F50E=C0` 要求 `$32D6` 在 V-int 之后执行。
   候选修正点见 ADR-0035 §五（VBlank 行 225-260 是否衰减、行 223/261
   重载点、行 224 入口条件、reg#10 写与重载先后）。
2. **VBlank 入口 H-int 漏触发**：行 224 `h_counter=204`（非 0），ADR-0027
   第 ① 条不成立。单点强制 `h_counter=0` 实验证伪（fire 坍缩 + 仍无
   bit6），必须整体对齐。
3. **$1FFB 上游分歧**：引擎 e796 起 0x81，GPGX f805 起 0x01/0x41/0xC1；
   是 VM 未启动的下游表现，bit6 修复后复核。
4. **块相位漂移**：`$1FE2-3`（缓冲读游标）与 `$1FE4-5`（源指针）两侧
   相位不同（e0739：E $0C6D/$872A vs G $0CC4/$8382），`$0C00` 缓冲
   首块差 0x300（6×0x80）；随 bit6 修复复核。
5. **$1FFD 0x80 二次挂起**：GPGX f0900→f1200 间被清；引擎 e789 后
   0x80 持续；随 1/3 收敛复核（v9 W/R_A01FFD + z1ffd 列可裁决）。
6. **FD/DD H/L 映射真机差异（ADR-0034b）**：以 GPGX 观测为 oracle，
   有意偏离真机未文档化 IXH/IYL；如未来真机测试 ROM 验证不符，改回
   并重固化 golden。
7. **周期表延伸（P8 遗留）**：字/字节 reg-reg 无标定数据——维持现状，
   勿盲改（P4 教训）。
8. **VRAM 相位对拍**：ready 链收敛后重跑 p6_vram_dump（2.2 人工关卡
   前置）。
9. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策"继续第三
   阶段重编译 or 就此交付模拟器"。
10. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

1. **环境恢复**：cargo 若不在 PATH → rsproxy 镜像前台装 rustup（§1
   第 0 步）→ `rustup default stable`（如未就绪）→ `pip install
   capstone`（dis68k.py 依赖）→ z80dis_full.py 已入仓。
2. **H-int raster 链对齐（P13 最高优先）**：用 `p12_hint_trace` 逐行
   对比引擎 `h_counter`/reg#10/fire；按 ADR-0035 §五 候选点逐个试
   （每次只改一处），每步跑 `p12_f50e_trace` 验证 `$F50E` 是否出现
   0x40，再跑 `p10_ready_rhythm` 验证重合率。
3. **$1FFB 上游复核**：bit6 修复后重跑 e789-f805 对拍，确认
   0x81→0x01/0x41/0xC1 收敛。
4. **块相位复核**：`$1FE2-3/$1FE4-5` 与 `$0C00` 缓冲首块对齐；若仍
   漂移，再查 DAC 延迟环周期（`LD B,C; DJNZ`，C=命令字节）。
5. **修复 + ADR-0035 收尾**：按 2/3/4 结论修引擎；每步 headless 对拍
   （lag=11 六帧全量快照 + z80ram_sum 双轨）。
6. **回归纪律**：cargo test --workspace（golden 自动护栏；若哈希变 →
   MD_RECOMP_REGEN=1 重固化 + ADR 记录）。
7. **验收**：重合率 ≥90%（P11 报告 §6 口径：lag 搜索 ±30，
   |E∩(G-L)|/|E|）→ 装配相位 11 帧重评 → VRAM 重对拍。
8. **收尾**：更新 docs/next-steps-P12.md/handoff.md → 清理临时文件
   （/tmp/p11*、/tmp/render、tmp/）→ 重新打包 `md-recomp/` 为 tar.gz
   （**不含 rom/、target/、.git/**）→ 发送下载 → **CHAT 中详细描述
   本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v9/md_diag_v9_*` | **v9 dump（本轮对拍输入，有效）** |
| `verification/p12-f50e-hint-20261210/report.md` | **P12 报告（bit6 门控定位）** |
| `verification/p12-f50e-hint-20261210/data/` | 逐行 $F50E/h_counter/reg#10 日志 |
| `docs/adr/adr-0035-f50e-bit6-hint-order.md` | **P12 决策（open）** |
| `docs/adr/adr-0034-z80-bank-serial-and-fd-hl-mapping.md` | P11 双修复决策 |
| `docs/adr/adr-0033-int-pending-dual-level.md` | P10 中断双级化 |
| `project/md-recomp/bizhawk_p11_mailbox_v9.lua` | **v9 dump 脚本（已产出 dump，随包）** |
| `crates/md-runtime/examples/p12_state_trace.rs` | **P12 状态区/DAC 寄存器探针** |
| `crates/md-runtime/examples/p12_f50e_trace.rs` | **P12 $F50E 逐行探针** |
| `crates/md-runtime/examples/p12_hint_trace.rs` | **P12 H-int/raster 探针** |
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（第七次固化）|
| `crates/md-runtime/examples/p11_mailbox_trace.rs` | P11 主探针（五件套 CSV） |
| `crates/md-runtime/src/system.rs` | ADR-0029/0031/0033 + 观测插桩 |
| `crates/md-runtime/src/z80.rs` | **ADR-0034 双修复 + P12 写监视插桩** |
| `tools/z80dis_full.py` | **完整 Z80 反汇编器（DD/FD 修正）** |
| `tools/p12_v9_compare.py` | 引擎 p11 探针 vs v9 对拍 |
| `tools/dis68k.py` | 68k 反汇编（capstone；PC 相对渲染有 -2 偏差）|

## 8. 交付物现状

- 本轮交付包（第十六轮·P12 定位轮）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v9.0，v8 为拒绝运行桩）+
  verification 数据含 p11/p12 + dump/v9 用户快照 + 第七次重固化 m1
  基线 + golden 自动护栏；**不含 ROM**（约定）、不含 `target/`、
  不含 `.git/`）。
- 上一包：`md-recomp-20261210-135751.tar.gz`（第十四轮 P11）；更早
  075921（第十三轮 v7.3）、065332/074458 均留在 download/ 供回溯。
