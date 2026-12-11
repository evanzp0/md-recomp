# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十七轮·P19d：v17 验收否证 + HV 回调语义
> 钉死 + Z80 通道状态机写点全图 + $1FFC 全时间线对拍**）：用户已回传
> v17 dump，本轮验收否证（hv 列恒 "-"）→ 引擎普查钉死 BizHawk 读回调
> value 语义（= 基地址首字节；本 ROM HV 区只读 $C00008 偶槽 = V 行号
> 字节）→ 修复脚本 v18 入包；任务 2 引擎侧先行完成（通道状态机写点
> 5 处全图 + $1FFC 全时间线两侧对拍：引擎相位 C 持续 $81 / 结束路径
> 全程未触发，GPGX 反复回 00，D/E +193/194 偏移逐点对应）→ 因果链
> 候选统一 P19c §4 流分叉与 $F809 命令流差；任务 4 引擎半完成（链
> 探针当前构建重采）。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第二十七轮）实测**：TUNA
   最快（1MB 采样 12.14 MB/s），aliyun 8.72、ustc 2.72 MB/s，rsproxy
   路径 404 无效（与前两轮名次不同——镜像速度按会话波动，每次重测
   即可，路径口径不变：`<base>/rustup/dist/<arch>/rustup-init` +
   `<base>/dist/channel-rust-stable.toml`）。rustup 1.29.3 + stable
   1.100.1 前台装毕（`RUSTUP_DIST_SERVER=<base>` +
   `RUSTUP_UPDATE_ROOT=<base>/rustup`；默认 ~/.cargo，非持久化，新
   会话按 §6 第 0 步重装）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮 github 直连超时，
   **gh-proxy.com 前缀加速克隆成功**（ghfast.top 无响应卡死）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。**P19d 行位任务必需用户 dump**：v17 已
   验收否证（hv 恒 "-"），本轮修复版 **v18**（`project/md-recomp/
   bizhawk_p17_z80rhythm_v18.lua`）随包，待用户运行重捕获。
   **注意：v17 dump 其余列（events/frames/z80）有效且本轮已消费**
   （$1FFC 时间线、W_F809 流），仅 hv 列不可用。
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
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl`（第十二次固化 = 当前基线）+ golden_frames.rs 护栏 |
| 第二阶段 P2-P9 | 已完成 | `verification/p2-*` ~ `p9-*` |
| P10-P16 | 已完成 | `verification/p10-*` ~ `p16-*` + ADR-0033~0038 |
| P17 链闭合标定 + ADR-0039 | 已完成 | `verification/p17-busreq-nobank-20261211/` |
| P18 链结构同构解码 + 时钟精标 + v16 发布 | 已完成 | `verification/p18-clock-tail-20261211/` |
| P19a 时钟记账修复 + 否证 + VRAM 定位 | 已完成（ADR-0040） | `verification/p19a-engine-clock-vram-20261211/` |
| P19b 引擎侧：VDP 端口地址层 GPGX 同构 | 已完成（ADR-0041） | `verification/p19b-vdp-port-addressing-20261211/` |
| P19c 引擎侧：VM 门写者定位 + 命令流/Z80 对拍 | 已完成（ADR-0042，零行为影响） | `verification/p19c-vm-gate-20261211/` |
| **P19d v17 否证 + 回调语义钉死 + 状态机写点全图 + $1FFC 对拍** | **已完成（无新 ADR；长期结论入 §4）** | `verification/p19d-hv-census-20261211/` |

**本轮（第二十七轮）核心成果**：

1. **v17 验收否证（用户 dump 不可消费 hv）**：hooks/回调全部正常
   （mirrors C00008=142742、hvcb_first `addr=12582920 val=9 rest=4096`、
   hvcb_final=Y cbseen=Y），但 events/frames hv 列恒 "-"（44,688 行
   0 条）、hv.csv 仅表头。根因 = v17 hv_assemble 的 v<0x100 分支等待
   **奇槽（$C00009）回调配对**拼 H 字节，而本 ROM 奇槽从不被读 →
   HV_LAST 永 nil。v17 events/frames/z80 其余列有效（本轮已消费）。
2. **P19d-1（长期有效，写入 §4）**：BizHawk gpgx64 M68K BUS 域读回调
   **每次总线访问派发一次、addr=基地址、value=基地址首字节**。引擎
   普查（新探针 p19_hvread_census + TraceKind::HvRead）1800 帧
   156,903 笔 HV 读全部在 $C00008 偶槽（游戏只 `move.b $C00008` 读
   V 计数字节），首笔 f761/line9/byte=09 pc=FFFFF032 与 GPGX val=9
   吻合；读帧均值引擎 154.4 vs GPGX 140.6 笔/帧（时序漂移内同形状）。
   **H 计数在本 ROM 不可经回调获取。**
3. **v18 修复脚本入包**：偶槽回调值直接 = V 行号字节（v≥0x100 取高位
   防御），hv 列格式 **Vxxx（十进制 0-255）**，hv.csv 按 V 行变化折叠；
   诊断增味 hvfirst8=/minmax= INFO 行 + console [HV前8笔]/[HV值域]；
   验收口径更新（§6.2）。lupa 2.7 语法校验通过；钩子集合与 v17 一致。
4. **任务 2 引擎侧先行完成（handoff 第二十六轮 §5.1）**：Z80 通道状态
   机写点全图（f0730 快照反汇编）：**007C**=$0079 主循环门接收回显、
   **01FA**=$01F7 冷启动受理（YM 启动序列 + 流指针 $1FC2/$1F92=$0D00、
   $1FC6=$0C00）、**06A6**=$06A3 受理路径（SP $1FA0↔$1FBA 换位搬运
   上下文 + ready=0 + JP $057F）、**046B**=$0468 第二通道受理（$1FC1=
   $80/$1F90=1/ready=1/SP $1F80）、**$06F5** 通道结束清零（$06CE 入口：
   YM $2B=00 停声 + $1FFC/$1FFD=0/ready=0）、**$069D** 完成路径
   ready=1（$0689 入口）。$1FFC = $1FFB 逐笔回显（44 门写 ↔ 45 回显）。
5. **$1FFC 全时间线对拍（新证据）**：引擎 f801-f1193 **持续 $81**
   （06A6 受理 ×32；68k 门写者 038038×37/03770A×4/037F88×2/boot
   000370×1），**通道结束路径全程 1800 帧未触发**；GPGX 反复回 00
   （f829/f865/f985/f1496）+ 41(f897)/C1(f1265)/01(f1343)/41(f1453)；
   **相位 D/E +193/194 偏移逐点对应**（C1: f1458↔f1265、41:
   f1646↔f1453）→ P19c "内容收敛 + 恒定偏移"复证。
6. **因果链候选（统一 P19c 三观测，待 v18 定谳）**：Z80 流内容分叉
   （P19c §4 f755+）→ 通道完成条件（流尾标记）不满足 → $1FFC 持续
   $81 → 仲裁（$1FFC/F87/FA7 &C0）被 $80 占位 → 5 槽扫描器持续重选
   $77/$79（$77×176 压制 + $79→$81 门写 ×32）→ $F809 命令流差。
   GPGX 侧 $1FFC→00 的写者归属（$06F5 结束路径 vs $1FFB=00 回显）
   可用 v18 行位判别：结束路径必有同帧同行 YM $2B=00 停声笔。
7. **任务 4 引擎半完成**：p17_chain_probe 当前构建（ADR-0040/41/42）
   重采 1800 帧 = `p19d_chain_1800_post42.csv`（388,933 行，f700-1799）。
   与 P17 轮旧采同窗（f730-739）对比：VINT/YM0W 不变，Z80W 4604→929
   等 = ADR-0040 Z80 2.44× 超速修复的量化体现（非回归）。
8. **引擎设施**：TraceKind::HvRead（纯诊断，HV 区逐字节读事件）+
   探针 p19_hvread_census；golden 第十二次基线全绿（91 单元 +
   golden_frames_600 + oracle 4+1）。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经
  **TUNA**（`https://mirrors.tuna.tsinghua.edu.cn/rustup`）前台安装；
  名次按会话波动（二十六轮 aliyun 最快 / 本轮 tuna 最快），**每次
  重测即可**，路径口径：init = `<base>/rustup/dist/x86_64-unknown-
  linux-gnu/rustup-init`，工具链清单 = `<base>/dist/channel-rust-
  stable.toml`。装在默认 `~/.cargo`/`~/.rustup`（沙盒回收后不持久，
  新会话重装，全程 <2 分钟）。cargo 源未配置镜像（crates.io 直连
  可用；如需镜像用 `sparse+https://rsproxy.cn/index/`）。
- **github 直连超时**（本轮实测）：clone 用 **gh-proxy.com 前缀**
  （`https://gh-proxy.com/https://github.com/...`）；ghfast.top 无响应。
- **Python 依赖**：`capstone 5.0.7`（dis68k.py）、`lupa 2.7` 已装
  （lupa 兼作 Lua 脚本语法校验器）。
- **GPGX 源码获取**：jsdelivr CDN 可用
  （`https://cdn.jsdelivr.net/gh/ekeeke/Genesis-Plus-GX@master/core/<file>`，
  文件树 = `data.jsdelivr.com/v1/packages/gh/ekeeke/...`）。
- **dump 现状**：`dump/v17/`（events 44712 行/frames 3602 行/z80 ×45
  + hv.csv 空表头）——**events/frames 有效列与 z80 快照有效且本轮已
  消费；hv 列恒 "-" 不可消费**。**P19 行位分析必须 v18 重捕获**
  （验收 = §6.2）。
- **BizHawk gpgx64 回调结论（长期有效，本轮升级）**：MemoryCallbackSystem
  白名单 = `["M68K BUS"]`；Z80 访存无埋点 → Lua 只能对 M68K BUS 域
  挂回调；M68K BUS 域对 VDP 寄存器区 peek = open-bus 0xFF（读值只能
  从回调取）；**读回调每次总线访问派发一次、addr=访问基地址、
  value=基地址首字节（P19d-1）**——对本 ROM HV 区 = V 行号字节
  （$C00008），H 计数不可获取；R_A01F2A 等既有读钩 value 口径与此
  一致，历史数据不受影响。
- **引擎 HV 读模型（P19d 补充）**：引擎 HV 区读 = V 字节
  `line & 0xFF`、H 字节恒 0（`line_cycle_hint()=0`，hv_counter_read
  见 vdp.rs）；本 ROM 只做 `move.b $C00008` → 引擎与 GPGX 回调语义
  完全同构。引擎 HV 读分布：行 9-15 与 204-206 等待环（CD/0A/0B/0C/
  0E/09 为主），首读 f761（H-int 链 bootstrap 起点）。
- **GPGX 调度模型（长期有效）**：`m68k_run(deadline)` +
  `z80_run(MCYCLES_PER_LINE=3420)`；cz80 周期表预乘 15；zstate==1 才跑
  Z80。ADR-0040 后两 CPU 记账与 GPGX 精确同构。
- **GPGX VDP 地址层模型（长期有效，ADR-0041）**：控制字两阶段；
  `addr += reg[15]` 字节；目标 = code&0x0F（写 01=VRAM/03=CRAM/05=
  VSRAM）；DMA 源 = (reg23<<17)|((reg22<<8|reg21)<<1)，类型 = reg23>>6；
  计费 VBLANK 102 字/行 / active 9 字/行 / fill 203 字节/行（引擎维持
  4 周期/字 + fill 2 周期/字节，ADR-0029/P16）。
- **GPGX Z80 空间模型（长期有效，ADR-0042）**：$0000-$3FFF = zram 8K
  镜像（$1FFF 无 bank 副作用）；$6000-$60FF = bank 串行口；$7F00-$7FFF
  = Z80 侧 VDP 请求路径（引擎暂以忽略+$7F11-$7F1F PSG 直通近似）；
  $8000-$FFFF = zbank|addr&0x7FFF；68k→Z80 窗口 $A00000-$A01FFF →
  zram[addr&0x1FFF]。
- **Z80 通道状态机（本轮钉死，长期有效）**：$1FFC = $1FFB 门字节
  逐笔回显；写点五处 = $0079（主循环接收）/ $01F7（冷启动受理 + YM
  启动序列）/ $06A3（受理 + 上下文换位 SP $1FA0↔$1FBA + ready=0 +
  JP $057F）/ $0468（第二通道受理 + ready=1）/ $06F5（结束清零，
  $06CE 入口，YM $2B=00 停声同帧）；完成 ready=1 = $069D（$0689 入口
  清 $1FC4/$1FC6/$1FB2、$1FC5=$80、$1FB0=1）。mailboxz80.csv 的 zpc
  口径 = **写指令后 PC**。
- **引擎轨迹对口径**：debug 构建（dev profile）为权威口径（release 仅
  大帧数对拍提速，两者确定性一致）。
- **探针 pc 口径**：引擎探针 pc = 指令起始；GPGX 钩子 pc = 指令后属性
  （映射：03770A↔037710(+6)、037F88↔037F90(+8)、038038↔038040(+8)、
  002E6C↔002E74(+8)、0006B6↔0006BE(+8)）。
- **GPGX v15+ 采样口径（长期有效）**：frames.csv 为 VE/VS 双相位行
  （3601 数据行 = 1800 帧 × 2），里程碑/锚点分析必须按 phase=VS
  过滤后取帧号；VS 采样 ≈ 事件帧 +1。
- **语义备忘（ADR-0027~0042）**：ADR-0042 Z80 $1FFF 普通 RAM + bank 口
  $6000-$60FF；ADR-0041 VDP 端口地址层 GPGX 同构（一切 VRAM/CRAM/
  VSRAM 内容类对比必须用 ADR-0041 后构建）；ADR-0040 双 CPU 主时钟
  精确记账；ADR-0039 busreq 授予期不积账；ADR-0027 H-int 模型；链每帧
  开闭：$2EE4 写 F50E=80（开）→ $2F6E 清（闭），逐帧循环。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动
  恢复；遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 工作副本根（`rom/` ROM 副本（**打包排除**），
    `dump/v17/`（v17 dump：events/frames/z80 有效、hv 无效），
    `project/md-recomp/` lua 脚本（v2-v17 + **v18**）+ Cargo 工作区，
    `skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM
    参数相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角），
    或 `MD_RECOMP_ROM=/home/z/my-project/md-recomp/rom/md_yuyusfws.BIN`。
- **本轮新工具**：`crates/md-runtime/examples/p19_hvread_census.rs`
  （用法 `cargo run --release -p md-runtime --example p19_hvread_census
  -- <rom> <frames> <out_prefix>`，输出 `_hvread.csv` =
  frame,line,addr,byte,pc）。
- goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
  相对 `../../../../../rom/md_yuyusfws.BIN`；重固化 =
  `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
  （**第十二次固化 = 当前基线；HvRead 加入后全绿已验证**）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：f700 之前引擎与 GPGX VRAM/CRAM/VSRAM 逐字节一致 + Z80 RAM
f720-f736 逐字节一致；剩余分歧 = boot -4 + 校验和段 +4/+194 偏移
（时序漂移累积率，待归因）+ ready 脉冲 -23（P11 口径）+ f738+ Z80
缓冲区/tile 流内容差（**头号嫌疑升级为因果链候选**：流内容分叉 →
Z80 通道完成条件不满足 → $1FFC 持续 $81 → 仲裁占位 → $77 重请求
×176，见 P19d 报告 §4.2）+ 任务 3/4/5/6/7 待 v18。P19d 报告与
P19c 报告 §3/§4 为当前权威口径。

0. **v18 dump（用户侧，P19 全部行位任务的主前置）**：跑
   `project/md-recomp/bizhawk_p17_z80rhythm_v18.lua`（只挂此一个脚本，
   不暂停/不步进/不拖动，跑满 f=0..1800 自动停止，约 5-15 分钟）。
   预期：钩子 成功=57 失败=0；INFO 行 hvpk=Y + hvcb_first= +
   **hvfirst8=** + 结束 hvcb_final=Y cbseen=Y + minmax=；**events/
   frames hv 列 = Vxxx（十进制）随事件推进变化（非恒 "-"）**；
   **hv.csv 行数 >0**；minmax= C00008 值域覆盖 09-0F 与 CC-CE 等待环
   （参考引擎分布）。先删旧 md_diag_v9_*…v17_* 文件再跑，回传全部
   `md_diag_v18_*`。若 hvcb_first 显示 val=nil：把 Lua Console 的
   [HV] 行 + [域清单] 行发回（需换钩子策略，无需改脚本）。
1. **任务 3（GPGX 行位实测，v18 后置）**：hv 列钉死链首 H-int#1
   bootstrap 行位（引擎基准：f761 line 9-15 等待环 + 204-206）、
   大编程首末笔行位、闭链 VM 各任务行位 → 修正 P18 §2.1 表。
2. **任务 2 定谳（$F809 队列差归因收口，v18 后置）**：①GPGX 侧
   $1FFC→00 写者归属（$06F5 结束路径 YM $2B=00 停声笔同帧判别）；
   ②$77 重请求分叉帧行位；③通道 $77 完成状态 vs 68k 入队条件；
   验证 P19d §4.2 因果链。
3. **大编程节奏差审计（任务 4 GPGX 半，v18 后置）**：v18 笔间距对照
   `p19d_chain_1800_post42.csv`（引擎基准已就绪）。
4. **闭链 VM 对齐（任务 5）+ 校验和段 +4/+194 归因（任务 6）**：
   相位 D/E 两侧已收敛（+193/194 恒定偏移，本轮 $1FFC 对拍复证），
   归因只需解释"偏移累积率"（boot -4 + 校验和段 +5 + 后续漂移）。
5. **boot -4 归因（任务 7）**：候选不变 = fill 计费差（2.0 vs 2.4
   周期/字节）+ DMA active 计费口径（9 字/行 vs 恒 4 周期/字）；
   引擎侧事件枚举已就绪（p19b_ctrl_trace），GPGX 侧需 v18 行位。
6. **ready 脉冲 -23**（116 vs 139）：协议相位或 busreq 窗口细节；
   P11 引擎锚定口径维持。
7. **FD/DD H/L 映射真机差异**（ADR-0034b）：维持 GPGX 观测口径。
8. **周期表延伸**（P8 遗留）：维持不动。
9. **fill 字节通道/长度口径**（ADR-0041 §三.1 有意保留）：本 ROM 唯一
   fill = f3 零值清零（观测等价）；未来 ROM 需补齐 GPGX 口径。
10. **Z80 直写 VDP 路径缺口**（ADR-0042 §四）：本 ROM 未用（观测零笔）；
    未来 ROM 使用则需按 vdp_z80_w 口径补齐（新 ADR）。
11. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策。
12. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。
13. **v11/v12 dump 不在仓库**：历史包可回溯；如需 v12 口径复测
    （P17 基准），从用户侧历史包取回。
14. **H 计数缺口（本轮新记录，P19d-1 推论）**：本 ROM HV 区只读
    $C00008（V 字节），H 计数不可经回调获取——若未来任务需要 H
    粒度（如 FIFO/周期级音频节拍），需另想探针策略（如 GPGX 源码
    补丁或 BizHawk 其他回调域）。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **环境恢复**：重装 rustup（重测镜像速度后选最快，见 §4 路径口径；
   装毕 `source $HOME/.cargo/env`）→ `pip install capstone lupa` →
   工具脚本均已入仓 → github 若直连超时用 gh-proxy.com 前缀。
1. **用户侧前置（P19 全部行位任务必需）**：按 §5.0 运行 v18 并回传
   `md_diag_v18_*` 全部文件（先删旧版本遗留文件）。
2. **v18 有效性验收**：hv 列 = Vxxx 且随事件变化（非恒 "-"）+
   hv.csv 行数 >0 + hvcb_final cbseen=Y + hvfirst8/minmax 行在；
   不通过 → 按 §5.0 把 Console 行发回。
3. **任务 3（GPGX 行位实测）**：v18 hv 列 → 链首/大编程/闭链 VM 行位
   → 修正 P18 §2.1 表。
4. **任务 2 定谳（$F809 队列差归因收口）**：v18 行位验证因果链
   （P19d 报告 §4.2）+ 引擎 p19c_vm_gate/p19d_chain 重采数据对齐。
5. **任务 4/5/6/7**：按 §5.3-5.5 逐项（全部 v18 后置）。
6. **每步验证**：cargo test --workspace（golden 第十二次 = 基线；
   哈希变 → MD_RECOMP_REGEN=1 重固化 + ADR）。
7. **收尾**：更新 docs/next-steps-P19.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v17/md_diag_v17_*` | v17 dump（events/frames/z80 有效；**hv 列无效**）|
| `project/md-recomp/bizhawk_p17_z80rhythm_v18.lua` | **v18 dump 脚本（P19d 主前置，HV=V 行号字节，待用户运行）**|
| `project/md-recomp/bizhawk_p17_z80rhythm_v17.lua` | v17 脚本（留档：奇槽死锁缺陷样本）|
| `verification/p19d-hv-census-20261211/report.md` | **P19d 报告（v17 否证 + 回调语义 + 状态机写点全图 + $1FFC 对拍）** |
| `verification/p19d-hv-census-20261211/data/p19d_census_1800_hvread.csv` | HV 读普查（156,903 行） |
| `verification/p19d-hv-census-20261211/data/p19d_chain_1800_post42.csv` | 链探针当前构建重采（388,933 行） |
| `verification/p19c-vm-gate-20261211/report.md` | P19c 报告（VM 门机制 + 命令流/Z80 对拍） |
| `verification/p19c-vm-gate-20261211/data/` | 探针数据（mailbox68/mailboxz80/f809/wramalias CSV + Z80 快照 ×44）|
| `docs/adr/adr-0042-z80-1fff-ram-and-bank-port.md` | ADR-0042（accepted，零行为影响） |
| `docs/adr/adr-0041-vdp-port-addressing.md` | P19b 决策（accepted） |
| `docs/adr/adr-0040-clock-exact-master-accounting.md` | P19a 决策（accepted） |
| `docs/next-steps-P19.md` | **P19d 剩余工作序（本轮已更新）** |
| `crates/md-runtime/src/z80.rs` | ADR-0042 修复本体 |
| `crates/md-runtime/src/system.rs` | MailboxWrite + wram_watch_b + **HvRead（本轮）** |
| `crates/md-runtime/examples/p19_hvread_census.rs` | **本轮新探针** |
| `crates/md-runtime/examples/p19c_vm_gate.rs`、`p19b_ctrl_trace.rs` | 沿用探针 |
| `tools/dis68k.py`、`tools/z80dis.py` | 68k/Z80 反汇编 |

## 8. 交付物现状

- 本轮交付包（第二十七轮·P19d）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v17 + **v18**）+ verification 数据
  含 p11-p19d + dump/v17 + 第十二次固化 m1 基线 + 新探针
  p19_hvread_census + TraceKind::HvRead + **v18 dump 脚本（P19d
  主前置）**；**不含 ROM**（约定）、不含 `target/`、不含 `.git/`）。
- 上一包：第二十六轮（P19c）；更早各轮均留在 download/ 供回溯。
