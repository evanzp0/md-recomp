# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十四轮·P19a 时钟记账修复 + 双假说否证
> + VRAM 分歧定位**：本轮以 v15/v13 数据完成 P19 任务 5/6（引擎侧）。
> ①发现并修复引擎时钟模型重大缺陷（ADR-0040）：轮询密集段 Z80 实测
> **2.44 倍超速**（透支回补被 saturating_sub 豁免）+ 68k 行末超射不结
> 转（+0.7%），修复 = 双 CPU 主时钟精确记账（对齐 GPGX m68k_run/
> z80_run 绝对 deadline 语义，GPGX core/system.c + core/z80/z80.c 逐行
> 核实）；②P19 预设实验 a) Z80 预算分数化 228→227.7 **否决**（GPGX
> 实为 228/行整）、b) YM Timer **正式否证**（全程未使能，P10 交叉确认）；
> ③漂移分解：boot -4（与 Z80 无关）+ 校验和段 +5（修复前 +8），其后
> 段长两侧全等；④"音乐期"证伪（f11-f733 无音频活动）；⑤VRAM 分歧
> = 游戏状态分歧（引擎热块 = 原始 ROM tile、处理 tile 流 CPU 写仅
> 72 笔 ≪ 所需数千笔），非 DMA 语义分歧。修复效果：ready 误差 ±67→
> ±23、双锚 -11→-8、VRAM f760 48.4%→44.5%。golden 第十次重固化
> （4+1+91+1 全绿）。**P19b 主前置 = v16 dump（不变）**：v16 脚本
> 未改动，冒烟本轮重建并通过（编译/48 列/50 钩清单/R_C00008）。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第二十四轮）复测**：
   `rsproxy.cn` 最快（rustup-init 分片实测 11.7 MB/s；tuna 2.8KB/s、
   ustc 0.7KB/s、sjtu 超时——注意与 P18 轮 aliyun 9.1 MB/s 结论不同，
   以本轮实测为准）。rustup 1.29.3 + stable 1.100.1 前台装毕（安装至
   `tools/cargo`+`tools/rustup`，随工作区持久化）。cargo 源仍用
   `sparse+https://rsproxy.cn/index/`（见 §4）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮直接成功（全新克隆）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。**P19b 必需用户 dump**：v16（HV 锚定）——
   `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua` 已随包（与 P18
   发布版一致未改动；本轮 lupa 冒烟重建并通过）。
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
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl`（**第十次重固化**）+ golden_frames.rs 护栏 |
| 第二阶段 P2-P9 | 已完成 | `verification/p2-*` ~ `p9-*`（见 P17 报告 §3 汇总） |
| P10-P16 | 已完成 | `verification/p10-*` ~ `p16-*` + ADR-0033~0038 |
| P17 链闭合标定 + ADR-0039 | 已完成 | `verification/p17-busreq-nobank-20261211/` |
| P18 链结构同构解码 + 时钟精标 + v16 发布 | 已完成 | `verification/p18-clock-tail-20261211/` |
| **P19a 时钟记账修复 + 否证 + VRAM 定位** | **已完成（ADR-0040，引擎语义改动）** | `verification/p19a-engine-clock-vram-20261211/` |

**本轮（第二十四轮）核心成果**：

1. **Z80 2.44× 超速缺陷发现并修复（ADR-0040）**：标题等待段 Z80 空闲
   循环（$005D `LD A,($1FFE)`/`OR A`/`JP Z`，27 周期/迭代）实测 5369
   次/帧 vs 预算 2228 次/帧。根因 = `run_upto` 透支回补
   `saturating_sub` 豁免债务（每 68k 指令透支一条完整 Z80 指令）；
   次因 = 68k 行末超射不结转（+0.7% 供给虚高）。修复 = ①z80_debt 改
   i64 主时钟单位（×7/÷15 精确回扣、允许负债务）②line_carry 超射结转
   （行壁钟恒 488、总 cycle 不再虚高）。
2. **修复效果**：ready 脉冲 206→116（GPGX 139，误差 ±67→±23）；双锚
   f733→f736（GPGX 744，-11→-8）；链帧 735→738；VRAM f760 分歧
   48.4%→44.5%；Z80 空闲循环 5369→2228 次/帧（=预算精确值）。
3. **预设实验否决/否证**：a) Z80 预算分数化 228→227.7 否决（GPGX
   `z80_run(MCYCLES_PER_LINE)` = 228 整，3420/15）；b) YM Timer 正式
   否证（v15 全程仅 f8/f744 各 2 笔 reg27=00、24-26 从未写、无 load 位；
   f9-f744 两侧 YM 写零增量 → **"音乐期"f11-f733 无音频活动**，P18
   "漂移累计于音乐期"修正为"boot + 标题校验和段"）。
4. **漂移分解**：boot 段 -4（f10/14 即已存在；修复前后 f0-f15 逐帧
   一致 → 与 Z80 速率无关）+ 校验和段 +5（f29→f330；~5371 次求和/
   帧，f319 帧内完成退出）；a3 之后段长两侧全等（242/17/9/146）。
5. **VRAM 分歧定位（任务 6）＝游戏状态分歧**：VSRAM 5/5 帧 0 差异、
   CRAM 3-4B；非地址错位（265 特征串 0 命中）；引擎热块 #8-#10 =
   原始 ROM tile（95% ROM 命中、0 WRAM 命中、VRAM@X←ROM@X-0x1E0），
   GPGX = 处理后数据（5%）；引擎 DMA 全 ROM 模式（3033 笔、热块仅
   10 笔 42%）、CPU 数据口写仅 72 笔 ≪ 数千笔 → **处理 tile 流缺失**
   （上游 = P15 $1FFB/$1FFD 遗留同源嫌疑）。
6. **v16 冒烟重建并通过**（lupa 编译 + 48 列/7 字段 + 50 钩清单 +
   R_C00008 新钩 + POLL 降级检查），脚本与 P18 发布版逐字节一致。

**上轮（P18）核心成果**（保持有效）：链结构两侧完全同构解码；P17
"链首 ~47 行"证伪（引擎实测 55-56 行）；时钟双锚 -3/-10（本轮口径
修正为 VS 采样 -4/-11 → ADR-0040 后 -4/-8）；ADR-0039 busreq 保持。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经
  `rsproxy.cn` 前台安装（rustup-init 8MB 分片 11.7 MB/s 最快；tuna
  2.8KB/s、ustc 0.7KB/s、sjtu 超时）。安装位置 =
  `/home/z/my-project/tools/cargo`（CARGO_HOME）+
  `/home/z/my-project/tools/rustup`（RUSTUP_HOME），**每次 bash 需
  `export PATH=/home/z/my-project/tools/cargo/bin:$PATH RUSTUP_HOME=... CARGO_HOME=...`**。
  cargo 配置 `tools/cargo/config.toml`：
  `[source.crates-io] replace-with='rsproxy-sparse'` +
  `sparse+https://rsproxy.cn/index/` + `[net] git-fetch-with-cli=true`。
  （若新会话 PATH 丢失：重新 export 即可，工具链已持久化；或按 §1
  第 0 步重装。）
- **Python 依赖**：`capstone 5.0.7`（dis68k.py）、`lupa 2.7`（v16 冒烟
  `scripts/v16_smoke_test.py`，沙盒侧、不入包）已装。
- **dump 现状**：`dump/v13/`（五帧 f240/700/744/750/760 全量快照）+
  `dump/v15/`（events 44710 行/frames 3601 行/z80 快照 45 份）。
  `dump/v16/`（git 仓库自带）**经检验无效**：INFO 行名义 hvpk=Y，但
  events/frames 的 hv 列恒为 `FFFF`（$C00008 peek 返回垃圾值，无变化），
  hv.csv 仅 1 行且 pc 乱码 —— **无任何可用行位数据，不得消费**；P19b
  必须以本包 v16 脚本重新捕获（验收标准补充：hv 列必须随行号变化，
  非常值）。v11/v12 中 v12 在仓库（2.2MB，P17 基准口径可用）。
- **BizHawk gpgx64 回调结论（长期有效）**：核心 MemoryCallbackSystem
  白名单 = `["M68K BUS"]`，Z80 访存无埋点 → Lua 只能对 M68K BUS 域挂
  回调；Z80 RAM/VRAM 等域仅可 peek/poke。v15/v16 探测机制自动降级。
- **GPGX 调度模型（本轮源码钉死，长期有效）**：`m68k_run(deadline)` +
  `z80_run(MCYCLES_PER_LINE=3420 主时钟)` 逐行调用，双 CPU 绝对
  deadline 记账（透支自动占下一行预算，帧末 `Z80.cycles -= mcycles_vdp`
  重基）；cz80 周期表预乘 15（主时钟），BUSY_LOOP_HACKS/TIME_LOOP_
  HACKS 未启用；zstate==1 才跑 Z80（busreq 冻结 = ADR-0039 等价）。
  **引擎 ADR-0040 后两 CPU 记账与 GPGX 精确同构。**
- **引擎轨迹对口径**：debug 构建（dev profile）为权威口径（release 仅
  大帧数对拍提速，两者确定性一致）。
- **探针 pc 口径**：引擎探针 pc = 指令本身；GPGX v15+ 钩子 pc = 指令
  后属性（+2~6 字节）——对齐时注意（如 $2EE4 ↔ $2EEA、$2F6E ↔ $2F72）。
- **GPGX v15 采样口径（本轮钉死）**：frames.csv 为 VE/VS 双相位行
  （3601 行 = 1800 帧 × 2 + 头），**里程碑/锚点分析必须按 phase=VS
  过滤后取帧号**（P19a 曾因相位混淆出过假数据）；VS 采样 ≈ 事件帧 +1。
- **语义备忘（ADR-0027~0040）**：
  - ADR-0040（本轮）：双 CPU 主时钟精确记账（细节见 ADR 文件）；
    **引擎侧一切 Z80/68k 时序类探针数据必须用 ADR-0040 后构建重采**
    （P17/P18 的周期级数据仍有效于结构/pc 层面，周期数字不再可比较）。
  - ADR-0039 busreq 授予期不积账（保持）；ADR-0027 H-int 模型（保持，
    稳态 fire = l9/l19/l204）。
  - 链每帧开闭（本轮 f50x_writers 钉死）：$2EE4 写 F50E=80（开）→
    $2F6E 清（闭），逐帧循环；帧界 f50e=80 只是采样残留。
  - 其余备忘（蹦床镜像分支/大编程主上下文/闭链分支等）见 P18 报告
    §2.1 与 P17 handoff 存档（git 历史）。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动
  恢复；遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 工作副本根（`rom/` ROM 副本（**打包排除**）、
    `dump/v13+v15/` 用户 dump、`project/md-recomp/` lua 脚本（v2-v16）
    + Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM
    参数相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角），
    或 `MD_RECOMP_ROM=/home/z/my-project/md-recomp/rom/md_yuyusfws.BIN`。
- **本轮新工具**：`crates/md-runtime/examples/p19_intro_probe.rs`（引导
  期里程碑）、`p19_wait_probe.rs`（PC 直方图 + Z80 RAM 差分）、
  `p19_phase_probe.rs`（每帧迭代数 + F50x 写者）、`p19_vram_dump.rs`
  （VRAM/CRAM/VSRAM/WRAM/regs 导出）、`p19_dma_log.rs`（DMA 记录，
  事件重构零引擎改动）。跑法：`cargo run --release -p md-runtime
  --example <名> -- <rom> <参数...>`（各探针头部注释有用法）。
- goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
  相对 `../../../../../rom/md_yuyusfws.BIN`；重固化 =
  `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
  （**第十次固化 = 当前基线**）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：时钟记账与 GPGX 精确同构（ADR-0040）；剩余分歧 = boot
-4 + 校验和段 +5（均待归因）+ ready 脉冲 -23（P11 口径）+ VRAM 处理
tile 流缺失（上游状态机）。任务 2/3/4 待 v16。

0. **GPGX 侧行位未实测（P19b 任务 2，v16 前置）**：v15 事件只有帧内
   序无行号。链首 H-int#1 bootstrap 行位、大编程首末笔行位、闭链 VM
   各任务行位，全部待 v16 hv 列。**仓库自带 dump/v16 捕获无效**（hv
   恒 FFFF，见 §4），不得用其冒充 v16 数据。
1. **大编程节奏差（P19b 任务 3）**：P18 数字（引擎 ~560 vs GPGX
   ~537 周期/笔）基于修复前引擎。ADR-0040 后引擎侧须重采（Z80 侧
   时序已变，大编程为 68k 主导预计变化不大，但须实证）。
2. **闭链 VM 任务表差（P19b 任务 4）**：引擎 37 行 vs GPGX ~1-2 行，
   待 v16 hv 列确认 GPGX 任务表内容后对齐调度。
3. **boot -4 帧归因（P19b 新增）**：f0-f10（YM init f3-f5 vs GPGX
   f8、$F504=01 f10 vs 14、音乐开关 f11 vs 15）。已证与 Z80 速率无关
   （修复前后 f0-f15 逐帧一致）。候选：boot 校验和范围/路径、VDP 初始
   化差异、BizHawk 帧计数起点口径。注意 P18 曾把 -3 归入"已知 boot
   偏移"，本轮量化为 -4（VS 口径）且前置到 f3。
4. **校验和段 +4 帧归因（P19b 新增）**：该段 68k 每帧供给已精确对齐
   （ADR-0040），剩余差 = GPGX 每帧 ~3.4k 周期额外开销（链/H-int/
   fill DMA 计费成分），需 v16 hv 列定位。链每帧开闭结构已钉死
   （f50x_writers 数据），可作分解起点。
5. **处理 tile 流缺失（P19b 新增，承接任务 6）**：引擎 CPU 数据口
   VRAM 写 72 笔 vs GPGX 处理数据 ~11.4KB（数千笔）。$C00004/$C00000
   写钩探针 → 对齐驱动状态机分叉点；与 $1FFB/$1FFD（P15 遗留）合并
   排查。
6. **ready 脉冲 -23**（116 vs 139）：ADR-0040 后从 +67 收敛到 -23，
   剩余差 = 协议相位（交织 vs 行末突发）或 busreq 窗口细节；P11
   引擎锚定口径维持，帧级重叠率仅回归参考。
7. **$1FFB 上游分歧**（P15 遗留）：随链收敛复核（与 5 合并）。
8. **$1FFD 0x80 二次挂起**（P15 遗留）：随链收敛复核（与 5 合并）。
9. **FD/DD H/L 映射真机差异**（ADR-0034b）：维持 GPGX 观测口径。
10. **周期表延伸**（P8 遗留）：维持不动。
11. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策。
12. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。
13. **v11/v12 dump 不在本轮仓库**：历史包可回溯；如需 v12 口径复测
    （P17 基准），从用户侧历史包取回。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **用户侧前置（P19b 必需）**：BizHawk 运行
   `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua`（只挂此一个脚本，
   不暂停/不步进/不拖动，跑满 f=0..1800 自动停止，**约 5-15 分钟**；
   预期 [钩子] 成功=50 失败=0 Z80=POLL，INFO 行 hvpk=Y，**且 events/
   frames 的 hv 列随行号变化（非恒 FFFF——仓库自带捕获即此无效态）**），
   先删除旧版本遗留的 md_diag_v9_*/…/v15_*/v16_* 文件再跑，回传全部
   `md_diag_v16_*` 文件（frames/events/**hv**/z80 快照）。若 hvpk=N 或
   hv 恒 FFFF：把 Lua Console 的 [域清单]/INFO 整行发回。
1. **环境恢复**：PATH 加 `tools/cargo/bin`（或按 §1 第 0 步重装
   rustup，本轮最快 = rsproxy.cn）→ `pip install capstone lupa` →
   工具脚本均已入仓。
2. **GPGX 行位实测（P19b 任务 2）**：v16 hv 列 → 链首 bootstrap/
   首笔 drain 行、大编程首末笔行位、闭链 VM 任务行位 → 修正
   `verification/p18-clock-tail-20261211/report.md` §2.1 表。
3. **节奏差审计（P19b 任务 3）**：p17_chain_probe 用 ADR-0040 后构建
   重采 + v16 GPGX 笔间距对照 → 定位 ~23 周期/笔。
4. **闭链 VM 对齐（P19b 任务 4）**：v16 hv 列确认任务表 → 对齐调度。
5. **boot -4 归因（P19b 任务 5）**：f0-f10 逐事件对齐（VDP reg 写序、
   DMA 计费、boot 校验和范围/次数）。
6. **校验和段 +4 归因（P19b 任务 6）**：GPGX 每帧 ~3.4k 周期额外开销
   分解（H-int 频率×成本 / busreq 等待 / fill DMA 计费）。
7. **处理 tile 流定位（P19b 任务 7）**：$C00004/$C00000 写钩探针 +
   $1FFB/$1FFD 合并排查。
8. **每步验证**：cargo test --workspace（golden 第十次 = 基线；哈希变
   → MD_RECOMP_REGEN=1 重固化 + ADR）。
9. **收尾**：更新 docs/next-steps-P19.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v15/md_diag_v15_*` | **v15 dump（P18/P19a 已消费：链结构/时钟/ready 基准；VS 采样口径见 §4）**|
| `dump/v13/md_diag_v13_*` | **v13 dump（P18/P19a 已消费：VRAM 比对）**|
| `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua` | **v16 dump 脚本（P19b 必需前置，HV 锚定，待用户运行；冒烟已过）**|
| `verification/p19a-engine-clock-vram-20261211/report.md` | **P19a 报告（时钟记账修复 + 否证 + VRAM 定位）** |
| `verification/p19a-.../data/` | 探针数据 ×9（idle 直方图/里程碑/DMA 记录 3033 笔等）|
| `verification/p18-clock-tail-20261211/report.md` | P18 报告（链结构同构 + 时钟 -10 + v16 发布） |
| `verification/p17-busreq-nobank-20261211/report.md` | P17 报告（链标定 + ADR-0039） |
| `docs/adr/adr-0040-clock-exact-master-accounting.md` | **P19a 决策（accepted，golden 第十次）** |
| `docs/adr/adr-0039-busreq-no-bank-during-grant.md` | P17 决策（accepted） |
| `docs/next-steps-P19.md` | **P19b 工作序（取代 next-steps-P18.md）** |
| `crates/md-runtime/src/system.rs` | **ADR-0040 修复本体（本轮改动）** |
| `crates/md-runtime/examples/p19_*.rs` | 本轮新探针 ×5 |
| `crates/md-runtime/examples/p17_chain_probe.rs` | YM 写/轮询/忙轮周期级轨迹（P19b 须重采） |
| `tools/dis68k.py`、`tools/z80dis.py` | 68k/Z80 反汇编 |
| `scripts/v16_smoke_test.py` | v16 冒烟脚本（沙盒侧，不入包） |

## 8. 交付物现状

- 本轮交付包（第二十四轮·P19a）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v16）+ verification 数据含 p11-p19a
  + dump/v13+v15 + 第十次固化 m1 基线 + ADR-0040 + 新探针 ×5 +
  **v16 dump 脚本（P19b 主前置）**；**不含 ROM**（约定）、不含
  `target/`、不含 `.git/`）。
- 上一包：第二十三轮（P18 分析轮）；更早各轮均留在 download/ 供回溯。
