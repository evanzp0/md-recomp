# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十三轮·P18 链结构同构解码 + 时钟 -10 精标
> + v16 HV 锚定脚本发布**：用户回传 v15（z80cb=N POLL 确认）与 v13
> dump。本轮以引擎指令级轨迹 ×5 窗口 + ROM 反汇编完成**链结构两侧完全
> 同构解码**（开链 V-int→嵌套 H-int#1→pad+VM 调用→队列清空→装载→
> H-int#2 仅 bootstrap→主上下文 VM 大编程→嵌套闭链 V-int→VM 任务表→
> 停止任务→$2F6E），全部关键 pc 两侧一致；P17"链首 ~47 行"证伪（循环
> 倒推值），引擎链首实测 55-56 行；剩余 +37 = 大编程末笔行位差 ~10 +
> 闭链 V-int 内 VM 任务表工作量差 ~26；时钟双锚精标 -3/-10（fill 假说
> 否证，头号嫌疑 YM Timer 速率/Z80 预算，本轮零引擎语义改动）；ready
> 帧级口径饱和确认（口径改引擎锚定式）；VRAM 比对 VSRAM 0 差异/
> CRAM 3-7B/VRAM 11→48% 递增分歧（2.2 关卡未就绪）。**P19 主前置 =
> v16 dump（HV 锚定）**：`bizhawk_p17_z80rhythm_v16.lua` 已随包（v15
> 全钩保留 + events/frames hv 列 + md_diag_v16_hv.csv + 自适应降级，
> lupa 桩冒烟全过）。回归：cargo test 全绿（4+1+91+1），golden 第九次
> 基线未动。P17 结论（链 299/262 行、写相位对齐）与 ADR-0039 全部保持。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第二十三轮）复测**：
   `mirrors.aliyun.com/rustup` 最快（channel 文件分片实测 9.1 MB/s；
   ustc 2.9；tuna 1.5；sjtu 1.1；bfsu/nju 的 rustup dist 路径 404）。
   rustup 1.29.0 + stable 1.96.0 前台装毕。cargo 源仍用
   `sparse+https://rsproxy.cn/index/`（见 §4）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮直接成功。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。**P19 必需用户 dump**：v16（HV 锚定）——
   `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua` 已备好随包
   （v15 全钩保留，新增 events/frames hv 列 + md_diag_v16_hv.csv，
   HV peek 失败自动降级 hvpk=N 不报错）。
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
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl`（第九次重固化）+ golden_frames.rs 护栏 |
| 第二阶段 P2-P9 | 已完成 | `verification/p2-*` ~ `p9-*`（见 P17 报告 §3 汇总） |
| P10-P16 | 已完成 | `verification/p10-*` ~ `p16-*` + ADR-0033~0038 |
| P17 链闭合标定 + ADR-0039 | 已完成 | `verification/p17-busreq-nobank-20261211/` |
| **P18 链结构同构解码 + 时钟精标 + v16 发布** | **已完成（分析轮，零引擎语义改动）** | `verification/p18-clock-tail-20261211/` + `bizhawk_p17_z80rhythm_v16.lua` |

**本轮（第二十三轮）核心成果**：

1. **链结构两侧完全同构**（pc 级）：开链 V-int ISR（$2E5E→$2EE4
   F50E=80→7×fill DMA stall=2052）→ 嵌套 H-int#1 蹦床（reg#10=B8+
   F516=02 → **pad $2514** → **$219AC VM 调用**=drain 2 笔+**544B 队列
   清空 $38A58**（136 次 clr.l，l20-28）+装载 6 笔 → rte）→ H-int#2
   **仅 bootstrap（reg#10=DF+F516=04）+rte** → V-int ISR 尾 **$2F2C 降
   IPL → $2F30 $219AC VM 调用（主上下文 IPL0）= 大编程 150 笔**（每笔
   $38A7A ori#$700/$38B98 恢复 SR；H-int#3 在笔间建数段 $38C0A 嵌入）
   → 嵌套闭链 V-int（**$2EA4: $F510.w≠0 → $2F74 bit6 门 → VM $313E**）
   → VM 任务表（$3592 遍历 $8000-$A000）→ 停止任务 $2300/$2F3C →
   **$2F6E clr $F50E 闭**。
2. **P17 链首 ~47 行证伪**（262-194-21 循环倒推值）；引擎链首实测
   **55-56 行**（ISR 尾 l10 → H-int#1 取指 l11（硬件 fire l9 被 ISR 阻塞）
   → pad l11-15 → drain l18-19）。剩余 +37 = **大编程末笔行位差 ~10**
   （引擎 l214 vs GPGX ~l204；逐笔 ~560 vs ~537 周期）+ **闭链 VM 任务
   表工作量差 ~26**（引擎 37 行 vs GPGX ~1-2 行）。
3. **时钟双锚精标**：$F500 bit7 首写 引擎 f11 ↔ GPGX f14（**-3**）；
   $4520 `move.w #$2,$FFF512`（=F512 00/F513 02，"VM 运行态"）引擎
   f733 ↔ GPGX f743（**-10**）。漂移 +7 帧≈0.96%/帧全部累计于音乐期。
   **fill 2→2.4 否证**（音乐期每帧仅 2-3 次 8-260 周期 DMA）。嫌疑 =
   YM Timer A/B 速率（首）+ Z80 预算分数化（228 vs 227.7 仅 +0.11%）。
   **本轮未动引擎常量**。
4. **ready 帧级口径饱和确认**（139 vs 206 脉冲帧；单 lag 不可对齐）→
   口径改引擎锚定式（P11 §6）。
5. **VRAM 比对**：VSRAM 5/5 帧 0 差异；CRAM 3-7B；VRAM 11→48% 递增
   真实 tile 分歧（CRAM 对齐排除时钟错位）→ 2.2 未就绪。
6. **工具修复**：p17_frames_probe/p16_hint_probe f5xx 列 WRAM 索引 bug
   （读 $FF05xx → $FFF5xx）+ frames probe 补 f500/f513 列。
7. **v16 发布 + lupa 桩冒烟全过**（编译/钩子注册/事件 hv 列/frames
   48 列/行变化折叠 4×/降级路径）。

**上轮（P17）核心成果**（保持有效）：链 372→299 行（GPGX 262）；大编程
相位 196 行对齐；bit6 l204/205 对齐；ADR-0039 busreq 授予期不积账；
golden 第九次重固化。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.0 + stable 1.96.0 经
  `mirrors.aliyun.com/rustup` 前台安装（9.1 MB/s 最快；ustc 2.9；
  tuna 1.5；sjtu 1.1；bfsu/nju rustup dist 404）。安装口径：
  `RUSTUP_DIST_SERVER=https://mirrors.aliyun.com/rustup` +
  `RUSTUP_UPDATE_ROOT=https://mirrors.aliyun.com/rustup/rustup` +
  官方 rustup-init 二进制直下。cargo 配置 `~/.cargo/config.toml`：
  `[source.crates-io] replace-with='rsproxy-sparse'` +
  `sparse+https://rsproxy.cn/index/` + `[net] git-fetch-with-cli=true`。
- **Python 依赖**：`capstone 5.0.7`（dis68k.py）、`lupa 2.7`（Lua 编译
  检查 + v16 桩冒烟 `/home/z/my-project/scripts/v16_smoke_test.py`，
  沙盒侧、不入包）已装。
- **dump 现状**：`dump/v13/`（用户回传 VRAM/CRAM/VSRAM/Z80/regs 五帧
  快照 f240/700/744/750/760）+ `dump/v15/`（用户回传 P18 基准，
  events 44709 行/frames 3601 行/z80 快照 45 份，INFO 确认 z80cb=N
  POLL 模式）。**v11/v12 已不在本轮仓库**（历史包可回溯；P18 用 v15
  代替 v12 无阻塞——v15 事件钩 ⊇ v12 所需口径）。**P19 必需 v16
  dump**（用户侧运行 `bizhawk_p17_z80rhythm_v16.lua`，见 §5）。
- **BizHawk gpgx64 回调结论（长期有效）**：核心 MemoryCallbackSystem
  白名单 = `["M68K BUS"]`，Z80 访存无埋点 → Lua 只能对 M68K BUS 域挂
  回调；Z80 RAM/VRAM 等域仅可 peek/poke。v15/v16 探测机制自动降级。
- **引擎轨迹对口径**：debug 构建（dev profile）为权威口径（release 仅
  大帧数对拍提速，两者确定性一致）。
- **探针 pc 口径**：引擎探针 pc = 指令本身；GPGX v15+ 钩子 pc = 指令
  后属性（+2~6 字节）——对齐时注意（如 $2EE4 ↔ $2EEA、$2F6E ↔ $2F72、
  $32DC ↔ $32E2、$303A ↔ $3040）。
- **语义备忘（ADR-0027~0039 + 本轮新增）**：
  - ADR-0027 H-int 模型（VBLANK 入口/活动行计数/末行重载/覆盖）保持；
    稳态 fire = l9/l19/l204（reg#10 序 B8→DF→00→09）。
  - **蹦床 $319A 镜像分支（本轮解码）**：state<2 → reg#10=B8+F516+=2+
    pad+VM 调用；==2 → reg#10=DF+F516+=2+rte；>2 → bset#0,$F50E(81)+
    busreq 握手+tst $F500（bit7=0 跳过 HV 等待 $CE）→ C1/C0 路径
    （$32CA-$3312）。
  - **大编程在主上下文 IPL0**（H-int#3 笔间可嵌入）；每笔写 SR 包裹
    （$38A7A ori#700 / $38B98 恢复）。
  - **闭链 V-int 分支（本轮解码）**：$2EA0 `move.w $F510,d0; bne $2F74`
    （$F510.w=0x0004≠0）→ $2F74 `btst#6,$F50E`（C0 → bit6=1）→ VM
    $307C/$313E（$F512.w=0x0002 → $313E 任务：bclr F6D3.6+VDP 写+
    clr.w $F516+btst#6 → VRAM 读序列）。
  - **"VM 运行态" = 字 $F512.w=0x0002 = F513 字节 02**（GPGX 全程无
    W_F513 事件；v15 frames f510/f512/f514/f516 列 = r16be 字读，
    f50e/f50f/f500 等 = peekb 字节读——口径已核清）。
  - 邮箱五口/ready word 大端/帧边界重映射/BizHawk 帧界（P16 钉死）等
    其余备忘见 P17 handoff 存档（git 历史）。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动
  恢复；遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 工作副本根（`rom/` ROM 副本（**打包排除**）、
    `dump/v13+v15/` 用户 dump、`project/md-recomp/` lua 脚本（v2-v16）
    + Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM
    参数相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角）。
- **本轮新工具**：`crates/md-runtime/examples/p17_frames_probe.rs`
  （索引修复 + f500/f513 列）、`p16_hint_probe.rs`（索引修复）。探针
  跑法不变（见 P17 报告）。
- goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
  相对 `../../../../../rom/md_yuyusfws.BIN`；重固化 =
  `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
  （**第九次固化 = 当前基线，本轮未动**）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：链结构同构解码完成；剩余分歧 = 大编程节奏差（~23 周期/笔）
+ 闭链 VM 任务表差（37 行 vs ~1-2 行）+ 时钟漂移（0.96%/帧，音乐期）
+ VRAM tile 数据分歧（递增）。全部待 v16 HV 数据归因。

0. **GPGX 侧行位未实测（P19 任务 2，v16 前置）**：v15 事件只有帧内序
   无行号。链首 H-int#1 bootstrap 行位（l9 vs l224+ε 之争——本轮已证
   总账上不成立但未实测）、大编程首末笔行位、闭链 VM 各任务行位，
   全部待 v16 hv 列。
1. **大编程节奏差（P19 任务 3）**：引擎 ~560 vs GPGX ~537 周期/笔，
   150 笔累计 ~10 行。候选成分：BUSY 轮成本（恒 192 周期）、YM busy
   等待、授予自旋。p17_chain_probe 分解 + v16 GPGX 笔间距对照。
2. **闭链 VM 任务表差（P19 任务 4）**：引擎闭链 V-int 内 VM 做 37 行
   任务（$126C 通道表重建+$3A60+$3592 遍历+$44AC）vs GPGX ~1-2 行
   直达停止任务。v16 hv 列确认 GPGX 任务表内容后对齐调度。
3. **时钟漂移归因（P19 任务 5）**：音乐期 0.96%/帧。fill 假说已否证。
   实验：a) Z80 预算分数化（228→227.7）；b) YM Timer A/B 速率审计
   （音乐进度 = Timer A 节拍，1% 速率差 = 7 帧/722 量级吻合）。
   每步独立重测双锚；接受的改动重固化 golden + ADR。
4. **VRAM tile 数据分歧（P19 任务 6）**：块 8-10 达 79-97%；VSRAM 0
   差异 + CRAM 近一致 → 非时钟错位。区分"游戏状态分歧"vs"DMA 语义
   分歧"。2.2 人工关卡未就绪。
5. **ready 口径变更落地（P19）**：帧级重叠率降级为回归参考；≥90% 用
   引擎锚定口径（P11 §6）评估。
6. **$1FFB 上游分歧**（P15 遗留）：随链收敛复核。
7. **$1FFD 0x80 二次挂起**（P15 遗留）：随链收敛复核。
8. **FD/DD H/L 映射真机差异**（ADR-0034b）：维持 GPGX 观测口径。
9. **周期表延伸**（P8 遗留）：维持不动。
10. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策。
11. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。
12. **v11/v12 dump 不在本轮仓库**：历史包可回溯；如需 v12 口径复测
    （P17 基准），从用户侧历史包取回。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **用户侧前置（P19 必需）**：BizHawk 运行
   `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua`（只挂此一个脚本，
   不暂停/不步进/不拖动，跑满 f=0..1800 自动停止，**约 5-15 分钟**（比
   v15 慢属正常——C00008 读钩开销）；预期 [钩子] 成功=50 失败=0
   Z80=POLL，INFO 行 hvpk=Y），先删除旧版本遗留的 md_diag_v14_*/v15_*
   等文件再跑，回传全部 `md_diag_v16_*` 文件（frames/events/**hv**/
   z80 快照）。若 hvpk=N：把 Lua Console 的 [域清单]/INFO 整行发回。
1. **环境恢复**：cargo 若不在 PATH → 最快镜像前台装 rustup（§1
   第 0 步，本轮最快 = aliyun；`--default-toolchain stable` 一步到位）
   → `pip install capstone lupa` → 工具脚本均已入仓。
2. **GPGX 行位实测（P19 任务 2）**：v16 hv 列 → 链首 bootstrap/首笔
   drain 行、大编程首末笔行位、闭链 VM 任务行位 → 修正数字（对照
   `verification/p18-clock-tail-20261211/report.md` §2.1 表）。
3. **节奏差审计（P19 任务 3）**：p17_chain_probe 分解 vs v16 GPGX
   笔间距 → 定位 ~23 周期/笔。
4. **闭链 VM 对齐（P19 任务 4）**：v16 hv 列确认任务表 → 对齐调度。
5. **时钟漂移实验（P19 任务 5）**：Z80 预算分数化 → YM Timer 审计，
   每步重测双锚（f11↔f14 / f733↔f743）。
6. **VRAM 定位（P19 任务 6）**：块 8-10 反解 + DMA 内容探针。
7. **每步验证**：cargo test --workspace（golden 第九次 = 基线；哈希变
   → MD_RECOMP_REGEN=1 重固化 + ADR）。
8. **收尾**：更新 docs/next-steps-P18.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v15/md_diag_v15_*` | **v15 dump（P18 已消费：链结构/时钟/ready 基准）**|
| `dump/v13/md_diag_v13_*` | **v13 dump（P18 已消费：VRAM 比对）**|
| `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua` | **v16 dump 脚本（P19 必需前置，HV 锚定，待用户运行）**|
| `project/md-recomp/bizhawk_p17_z80rhythm_v15.lua` | v15 脚本（已被 v16 取代：无行位数据）|
| `verification/p18-clock-tail-20261211/report.md` | **P18 报告（链结构同构 + 时钟 -10 + v16 发布）** |
| `verification/p18-.../data/p18_instr_trace_f735_*.csv` | **引擎指令级轨迹 ×5 窗口** |
| `verification/p18-.../data/p18_v15_f744_events.txt` | v15 大链帧事件全序 |
| `verification/p18-.../data/p18_frames_probe_1800_fixed.csv` | 修复版引擎帧界快照（f500/f513 列） |
| `verification/p18-.../data/p18_metrics.txt` | ready/时钟/VRAM 度量输出 |
| `verification/p17-busreq-nobank-20261211/report.md` | P17 报告（链标定 + ADR-0039） |
| `docs/adr/adr-0039-busreq-no-bank-during-grant.md` | P17 决策（accepted） |
| `docs/next-steps-P18.md` | **P19 工作序（取代 next-steps-P17.md）** |
| `crates/md-runtime/examples/p17_chain_probe.rs` | YM 写/轮询/忙轮周期级轨迹 |
| `crates/md-runtime/examples/p17_frames_probe.rs` | **帧界快照（本轮修复索引 + f500/f513 列）** |
| `crates/md-runtime/src/system.rs` | ADR-0039 修复本体（本轮未动） |
| `tools/dis68k.py` | 68k 反汇编（capstone，本轮链解码主工具）|

## 8. 交付物现状

- 本轮交付包（第二十三轮·P18 分析轮）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v16）+ verification 数据含 p11-p18
  + dump/v13+v15 + 第九次固化 m1 基线 + golden 自动护栏 + 修复版探针 +
  **v16 dump 脚本（P19 主前置）**；**不含 ROM**（约定）、不含 `target/`、
  不含 `.git/`）。
- 上一包：第二十二轮（v15 发布轮）；更早各轮均留在 download/ 供回溯。
