# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十二轮·v14 Z80 域钩失效根因钉死 + v15 发布轮**：
> 用户实测 v14 发现 6 个 Z80 RAM 域写钩注册全部失败（"Z80 RAM is not
> an available scope for Genplus-gx"）。BizHawk gpgx64 源码级钉死：核心
> 回调 scope 白名单仅 "M68K BUS"（GPGX_IDebuggable.cs:70
> `_memoryCallbacks = new(["M68K BUS"])`，且 Exec/Read/Write 三路派发
> scope 恒为 "M68K BUS"，Z80 访存无埋点），与 BizHawk 版本/脚本无关——
> **任何版本都注册不上 Z80 域回调**；而 peekb 直读 Z80 RAM 域不受影响
> （v14 帧采样/快照全正常即为证）。v15 已发布 = v14 全部 43 个
> M68K BUS 钩子原样保留 + 启动时探测 Z80 域回调可用性（仅 1 次探测）
> + 不可用自动降级为逐采样变化检测（VS/VE 双采样，事件 pc='P' 标记，
> frames 末尾新增 6 列 z*_chg），未来核心支持时自动升回真回调。
> lupa 桩环境 POLL/CB 双路径冒烟测试全部通过。**P18 主任务不变 =
> 链首 +8 / 链尾 +26 标定（改用 v15 dump）+ ready ≥90% 攻坚；Z80 侧
> 时序口径从逐访问降为逐采样（帧级粒度、写下界），见 §5.0**。
> P17 结论（链 299 行、写相位/bit6 对齐）与 ADR-0039（accepted）
> 全部保持。ADR-0037 保持；ADR-0031 保持。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第二十一轮）复测**：
   `mirrors.tuna.tsinghua.edu.cn/rustup` 最快（rustup-init 二进制 10MB
   分片实测 46.7 MB/s；ustc 10.9；rsproxy 8.6 但其 rustup dist 镜像
   404 已下线；sjtu 连接失败。注意：tuna 的 rustup-init.sh 脚本路径
   404，但 rustup-init 二进制与 dist 数据均有效——本轮经验：官方
   `sh.rustup.rs` 脚本（30KB）+ `RUSTUP_DIST_SERVER/RUSTUP_UPDATE_ROOT`
   指向 tuna，实际下载全走镜像，一步到位）。cargo 源仍用
   `sparse+https://rsproxy.cn/index/`（见 §4）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮直接成功。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。**P18 必需用户 dump**：v15（Z80 侧 $1F2A
   节奏 + 授予自旋）——`project/md-recomp/bizhawk_p17_z80rhythm_v15.lua`
   已备好随包（**v14 实测 Z80 域钩被核心拒绝，勿再用**）；可选：
   v13 VRAM/CRAM（2.2 关卡比对用，引擎侧五快照已导出待对齐）。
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
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl`（**第九次重固化**）+ golden_frames.rs 护栏 |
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
| P14 v10 对拍 + YM2612 busy 模型 | 已完成 | `verification/p14-v10-bit6-20261211/report.md` + ADR-0037（accepted）|
| P15 v11 声音命令相位对拍 | 已完成（两个结论被 P16 修正） | `verification/p15-v11-cmdphase-20261211/report.md` |
| P16 v12 请求链对拍 + ADR-0038 DMA 修复 | 已完成 | `verification/p16-v12-reqchain-20261211/report.md` + ADR-0038（accepted）|
| **P17 链闭合标定 + ADR-0039 busreq 不积账** | **已完成（写相位对齐）** | `verification/p17-busreq-nobank-20261211/report.md` + ADR-0039（accepted） |
| **第二十二轮 v15 发布（v14 Z80 域钩失效根因 + 自动降级）** | **已完成（脚本 + 双路径冒烟测试）** | `project/md-recomp/bizhawk_p17_z80rhythm_v15.lua`（lupa POLL/CB 全过） |

**本轮（第二十二轮）核心成果**：

1. **v14 Z80 域钩失效根因钉死（源码级）**：BizHawk gpgx64 核心的
   回调 scope 白名单仅 "M68K BUS"（`GPGX_IDebuggable.cs:70
   _memoryCallbacks = new(["M68K BUS"])`），且 Exec/Read/Write 三路
   派发 scope 恒为 "M68K BUS"、Z80 访存无埋点 → Z80 RAM 域回调在
   任何 BizHawk 版本都注册不上；peek 直读不受影响。换版本不可修。
2. **v15 发布**：v14 全部 43 个 M68K BUS 钩子/采样/快照原样保留 +
   启动时 1 次 Z80 域回调探测 + 不可用自动降级为逐采样变化检测
   （VS/VE 双采样点，事件 pc='P'、kind 不变；frames 末尾新增
   z1f2a/z1f2b/z1ffb/z1ffd/z1ffe/z1fff_chg 6 列 = 采样窗口内变化
   次数；未来核心支持时自动升回真回调）。输出文件名 md_diag_v15_*。
3. **lupa 桩环境冒烟测试**（POLL=模拟 2.11.1 真实行为 / CB=未来核心
   双路径）：CSV 47 列/3601 行、事件帧/值/标记、同值重写吞没语义、
   快照字节、reboot 对齐、[完成] 统计行全部断言通过。

**上轮（P17）核心成果**：

1. **链闭合时长首次精标**：GPGX = 262 行（f744 V-int 开 → f745 V-int
   [4] $2F72 闭）。P16 的 "~500 行" 与引擎 "~150 行" 均粗估失准。
   引擎修复前 = 372 行（+110）。
2. **逐笔分解**：大编程 158 笔两侧一致；基路径 ~420 周期/笔同构；
   引擎忙轮 1.5 次/笔（BUSY 轮恒 192 周期 = ROM 释放+延时+重断言路径）
   → ~858 周期/笔 vs GPGX ~600-660。
3. **根因 = busreq 授予期 z80_debt 积账**：Z80 释放窗口数倍速补跑、
   总停在各 $1F2A=40 写点（驱动 $012D/$016C）→ 轮询相位锁定。修复后
   Z80 侧 $1F2A 写 1052→620 笔/链。
4. **ADR-0039 修复效果**：链 299 行；忙轮 0.49；大编程 196 行（对齐）；
   bit6 f735 l204/l205（对齐）；间隔中位数 420；8B 请求 f733 l245 与
   drain H-int#1（f735 l17）验证不变。
5. **回归**：cargo test 全绿（4+1+91+1）；golden 第九次重固化（帧 3 起
   漂移 = 预期传播，instr_count 30656→30681）。VRAM 引擎侧五快照
   （f240/700/744/750/760）重导出待用户比对。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.x + stable 1.100.1 经
  `mirrors.tuna.tsinghua.edu.cn/rustup` 前台安装（46.7 MB/s；ustc 10.9；
  rsproxy rustup dist 404 已下线；sjtu 失败）。**tuna 的 rustup-init.sh
  脚本路径 404，但 rustup-init 二进制与 dist 数据有效**——用官方脚本 +
  环境变量指向 tuna 即可。cargo 配置 `~/.cargo/config.toml`：
  `[source.crates-io] replace-with='rsproxy-sparse'` +
  `sparse+https://rsproxy.cn/index/` + `[net] git-fetch-with-cli=true`。
- **Python 依赖**：`capstone`（dis68k.py）、`lupa 2.7`（Lua 编译检查 +
  v15 桩环境冒烟测试 `/home/z/my-project/scripts/v15_smoke_test.py`，
  沙盒侧、不入包）已装。
- **dump 现状**：`dump/v11/`、`dump/v12/`、`dump/v13/`（v13 已含用户
  回传的 VRAM/CRAM/regs 快照）随仓库回传；**v9/v10 已不在本轮仓库**
  （历史包可回溯）。v12 = GPGX 基准（f744 大链 158 笔 YM 写全序 +
  R_A01F2A 采样流 + 720-760 Z80 快照）。**P18 必需 v15 dump**（用户
  侧运行 `bizhawk_p17_z80rhythm_v15.lua`，见 §5；v14 已废弃）。
- **BizHawk gpgx64 回调结论（本轮源码级钉死，长期有效）**：核心
  `MemoryCallbackSystem` 白名单 = `["M68K BUS"]`，三路派发 scope 恒
  "M68K BUS"，Z80 访存无埋点 → **Lua 只能对 M68K BUS 域挂回调**；
  Z80 RAM/VRAM/68K RAM 等域仅可 peek/poke（读路径不受白名单限制）。
  v15 探测机制使同一脚本在未来核心支持 Z80 回调时自动升回真回调。
- **沙盒工具链**：`tools/z80dis_full.py`（完整 Z80 反汇编）、
  `tools/dis68k.py`（68k 反汇编，capstone）、`tools/p12_v9_compare.py`、
  `tools/p14_ready_overlap.py`（v9/v10 口径）已入仓。**Z80 驱动二进制
  = ROM 偏移 $393FE 起 0xC00 字节**（68k 上传例程 $38A92 lea $393FE(pc)
  → $A00000；P17 反汇编分析用）。
- **本轮新工具**：`crates/md-runtime/examples/p17_chain_probe.rs`
  （YM 写/轮询/忙轮周期级轨迹）、`p17_frames_probe.rs`（帧界快照，
  ready word = $1F2A<<8|$1F2B 大端，对齐 v7/v12 口径）。探针跑法：
  `cargo run --release --example p17_chain_probe -- ../../../rom/
  md_yuyusfws.BIN 740 730 /tmp/out.csv`（rom 参数相对工作区根）。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动恢复；
  遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 当前工作副本根（`rom/` 已放置 ROM 副本（**打包时
    排除**）、`dump/v11+v12+v13/` 用户 dump、`project/md-recomp/`
    lua 脚本（v2-v15）+ Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM 参数
    相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角）。
- 引擎轨迹对口径：**debug 构建（dev profile）为权威口径**（release 仅做
  大帧数对拍提速，两者确定性一致）。
- **语义备忘（ADR-0032/0033/0034/0036/0037/0038/0039）**：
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
    稳态 fire 行 = l9/l19/l204。
  - **DMA（ADR-0038）**：触发 = 第二地址字 CD5 置位 + reg#1 bit4（0x10）；
    类型 = reg#23>>6（0/1=68k 总线源 ROM 4 周期/字、2=fill 挂起到数据口
    首写 2 周期/字节、3=copy 4 周期/字）；游戏围绕 DMA 突发临时置
    reg#1=0x34 再回 0x24。
  - **busreq（ADR-0039，本轮）**：授予期 Z80 时钟停摆不积账；挂起授予
    在 Z80 执行边界生效（ADR-0031 保持）；**大编程握手 = $38B42/$38B9C
    例程（busreq 断言→$1F2A 轮询→YM busy 等→寄存器/数据写→释放），
    忙轮路径恒 192 周期；Z80 驱动在自身 $4001 写前后置 $1F2A=40（$012D）
    /清 00（$0137）**。
  - **音乐态**：$F500 bit0 = 音乐链总开关；$F501 = 淡出 0x81 / 重启
    0x80；$F504 = 淡出倒计数；$F560/$F564 = 请求门控（$219AC）；
    $F80A-$F80D = 4 槽命令队列（bit7=占用）；$F562/$F563 实际零写。
  - goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
    相对 `../../../../../rom/md_yuyusfws.BIN`（五级）；重固化 =
    `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
    （**第九次固化 = 本轮新基线**）。
- **BizHawk 帧边界（P16 钉死）**：帧 N = screen N 的 l224-261 +
  screen N+1 的 l0-223（V-int 在帧首）。对拍事件序时必须按此重映射。
- **ready word 口径（本轮钉死）**：v7/v12 lua 的 ready_1f2a =
  **($1F2A<<8) | $1F2B 大端组合**；v12 的 "0xFA0"（p16a2 报告文本）
  = 十进制 4000 = 十六进制 $4000 = 帧界瞬间 $1F2A=0x40。引擎侧
  p10 READY 行 = $1F2A 字节逐行转变；`p17_frames_probe` = 帧界 word
  （与 v12 VE/VS 同口径）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：ADR-0039 后链闭合 299 行（GPGX 262，差 +37），写相位与
bit6 行位已对齐。剩余主分歧 = **链首 +8 / 链尾 +26 / ready 脉冲相位**。
本轮（第二十二轮）新增遗留见 §5.0。

0. **Z80 侧时序口径永久降级（本轮新遗留，影响 P18 多项）**：gpgx64
   核心不支持 Z80 域回调（§4 源码级结论），v15 的 Z80 侧观测 =
   VS/VE 双采样点变化检测（帧级粒度）。后果与对策：
   - 同帧内同值重写、半帧内 40→00→40 翻转不可见（计数为下界）；
   - P18 任务 1/3（$1F2A 节奏、链尾定位）用值列 + z*_chg 列 + 快照
     差分 + R_A01F2A 翻转全录联合推断，仍可闭合帧级结论；
   - P18 任务 4（ready ≥90%）原计划的"逐访问口径"不可得 → 改用
     v15 逐采样口径（下界）+ 引擎 p17_chain_probe 周期级轨迹作真值
     锚定；若结论需要访问级 GPGX 侧证据，只能走 BizHawk 之外的
     路径（自编译 gpgx 加埋点等），暂不立项。
1. **链首 +8 行标定（P18 任务 2）**：引擎 drain 在 f735 l17（H-int#1
   bootstrap l11）；GPGX 大链帧的 H-int bootstrap 紧随 V-int（v12
   事件序 [4] F516=02），其实际行位未知（P16 的 l9/l19/l204 为稳态
   推导值）。需 v15 事件序重映射确认；若 GPGX H-int#1 确在 l224+
   ε（VBLANK 入口），需复核引擎 VBLANK 入口 H-int 门控（r0=0x04 vs
   0x14 时序）。
2. **链尾 +26 行标定（P18 任务 3）**：引擎末笔写（f735 l214）→ $2F6E
   闭合（l261）= 47 行 vs GPGX ~21 行。该段 68k 无 YM 写（Z80 继续
   流式输出 40↔00 至 l224 V-int）。候选：$F564 释放路径、$1FFF 信号量
   窗口、$2F6E 前的最后链工作。v15 的 Z80 侧节奏（帧级）+ p15_instr_trace
   f735 l214-261 窗口可定位。
3. **ready ≥90% 攻坚（P18 任务 4，P11 遗留）**：帧级口径已证为相位
   噪声主导（引擎 206 帧 vs v12 139 帧，最优 18.4% @lag=-13；样本
   小、逐帧采样命中 40 窗口概率 ~30-40%）。原计划的 v14"逐访问口径"
   已不可得（§5.0）→ 改用 v15 逐采样口径（下界）+ 引擎周期级轨迹
   锚定后重算（P11 §6 原定义仅在引擎侧可完整复现）。
4. **游戏时钟 +9 快（P18 任务 5，原 +5 快的链开锚重测）**：引擎链开
   f734 ↔ GPGX f744（-10）；drain f735 l17 ↔ GPGX ~l9（-8 行内）。
   时钟锚（$F500 bit0 首写、VM 运行态首帧）待 v15 重映射精标；若
   >3 帧再评估引导期 fill 成本 2→2.4 周期/字节（ADR-0038 微调，
   避免盲调破坏 golden）。
5. **$1FFB 上游分歧**（P15 遗留）：引擎 e789 起 0x81，GPGX f805 起
   0x01/0x41/0xC1；随链收敛复核（VM 门 $2F74 选路）。
6. **$1FFD 0x80 二次挂起**（P15 遗留）：随链收敛复核。
7. **FD/DD H/L 映射真机差异（ADR-0034b）**：以 GPGX 观测为 oracle，
   有意偏离真机；如未来真机测试 ROM 验证不符，改回并重固化。
8. **周期表延伸（P8 遗留）**：字/字节 reg-reg 无标定数据——维持现状。
9. **VRAM 重对拍（2.2 人工关卡前置）**：ADR-0039 后 VRAM 再次漂移，
   引擎侧五快照已重导出（`verification/p17-.../data/p17_vram_*.bin`，
   帧 240/700/744/750/760 与 v13 lua 快照帧一致）；待用户侧 v13 lua
   回传后逐字节比对。
10. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策"继续第三
    阶段重编译 or 就此交付模拟器"。
11. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **用户侧前置（P18 必需）**：BizHawk 运行
   `project/md-recomp/bizhawk_p17_z80rhythm_v15.lua`（只挂此一个脚本，
   不暂停/不步进/不拖动，跑满 f=0..1800 自动停止，约 3-6 分钟；
   预期 [钩子] 成功=43 失败=0 Z80=POLL，不再出现注册失败报错），
   先删除旧版本遗留的 md_diag_v14_* 等文件再跑，回传全部
   `md_diag_v15_*` 文件。可选：`bizhawk_p16_vramdump_v13.lua`
   （VRAM 比对用，引擎侧快照已备好）。
1. **环境恢复**：cargo 若不在 PATH → 最快镜像前台装 rustup（§1
   第 0 步，本轮最快 = tuna；`--default-toolchain stable` 一步到位）
   → `pip install capstone lupa` → 工具脚本均已入仓。
2. **链首/链尾标定（P18 主任务）**：按 next-steps-P17.md §三.2-3
   执行（v15 事件序重映射 → H-int#1 行位确认 → p15_instr_trace
   f735 l214-261 窗口 → 逐项修复）。
3. **每步验证**：`p15_song_request`（drain 在 H-int#1）→
   `p17_chain_probe`（链闭合时长）→ bit6 时间线（C1/C0 仍在）→
   ready 对拍（v15 逐采样口径 + 引擎锚定）。
4. **回归纪律**：cargo test --workspace（golden 第九次固化为新基线；
   哈希变 → MD_RECOMP_REGEN=1 重固化 + ADR 记录）。
5. **验收**：ready ≥90% → VRAM 逐字节比对 → 装配相位重评 → 2.2 人工
   关卡前置 → M3 决策点（继续重编译 or 交付模拟器）。
6. **收尾**：更新 docs/next-steps-P17.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v12/md_diag_v12_*` | **v12 dump（GPGX 基准，P17 已消费）**|
| `project/md-recomp/bizhawk_p17_z80rhythm_v15.lua` | **v15 dump 脚本（P18 必需前置，Z80 侧自动降级，待用户运行）**|
| `project/md-recomp/bizhawk_p17_z80rhythm_v14.lua` | v14 脚本（已被 v15 取代：Z80 域钩被核心拒绝）|
| `project/md-recomp/bizhawk_p16_vramdump_v13.lua` | v13 VRAM/CRAM 快照脚本（可选，待用户运行）|
| `verification/p17-busreq-nobank-20261211/report.md` | **P17 报告（链标定 + ADR-0039 + 相位对齐）** |
| `verification/p17-.../data/p17_chain_probe_prefix/postfix.csv` | **修复前/后周期级全量轨迹** |
| `verification/p17-.../data/p17_vram_*.bin` | 引擎侧 VRAM/CRAM/VSRAM 五快照 |
| `docs/adr/adr-0039-busreq-no-bank-during-grant.md` | **P17 决策（accepted）** |
| `docs/adr/adr-0038-vdp-dma-trigger-semantics.md` | P16 决策（accepted） |
| `docs/adr/adr-0037-ym2612-busy-model.md` | P14 决策（accepted） |
| `docs/next-steps-P17.md` | **P18 工作序（取代 next-steps-P16.md）** |
| `crates/md-runtime/examples/p17_chain_probe.rs` | **新探针：YM 写/轮询/忙轮周期级轨迹** |
| `crates/md-runtime/examples/p17_frames_probe.rs` | **新探针：帧界快照（ready word 口径）** |
| `crates/md-runtime/examples/p15_song_request.rs` | 请求链探针 |
| `crates/md-runtime/src/system.rs` | **ADR-0039 修复本体（z80_debt 守卫）** |
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（第九次固化）|
| `tools/z80dis_full.py` | 完整 Z80 反汇编器（DD/FD 修正）|
| `tools/dis68k.py` | 68k 反汇编（capstone）|

## 8. 交付物现状

- 本轮交付包（第二十二轮·v15 发布轮）：
  `md-recomp-<交付日时分秒>.tar.gz`（完整代码 + 文档 + lua 脚本
  （v2-v15）+ verification 数据含 p11-p17 + dump/v11-v13 + 第九次
  重固化 m1 基线 + golden 自动护栏 + 新探针 p17_* + **v15 dump 脚本
  （P18 主前置）**；**不含 ROM**（约定）、不含 `target/`、不含
  `.git/`）。
- 上一包：第二十一轮（P17，含 v14）；更早各轮均留在 download/ 供回溯。
