# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十五轮·P19b 引擎侧：VDP 端口地址层
> GPGX 同构修复（ADR-0041）**：本轮以 P19b 工作序第 7 项（tile 流
> 定位）为入口，DMA 触发时原始寄存器快照揭示疑点，GPGX
> `core/vdp_ctrl.c` 逐行核实后确认并修复引擎地址层三处系统性错误：
> ①DMA 源地址 reg#21/22 颠倒 + reg#23 高位丢失 + 类型 1 误判 ROM
> （真实源 = WRAM $FFDC00 解压缓冲，旧引擎读 ROM 头部 ASCII）；②目的
> 地址解码 `<<1` ×2 + 每字推进 `inc<<1` ×2；③run_dma 无视 code 目标
> 路由（逐帧调色板 DMA ×861 帧被写进 VRAM 而非 CRAM）。修复效果：
> **f240/f700 VRAM 与 GPGX 逐字节一致（0.00%）**、f760 44.5%→14.4%；
> 时序回归零（a1/a3/a4/a9 逐项不变）。golden 第十二次重固化（4+1+91+1
> 全绿）。**P19a §2.4"处理 tile 流缺失"作废**（GPGX 处理数据经
> DMA-from-WRAM 8811 笔到达）；残余 f744+ 分歧 = 内容差（VM 起始窗 +
> $1FFB/$1FFC 门参数嫌疑），P19c 主攻。**P19c 主前置 = v16 dump
> （不变）**：v16 脚本未改动，冒烟结论沿用前轮（本轮未重建，脚本与
> P18 发布版逐字节一致，入包待用户运行）。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第二十五轮）复测**：TUNA
   最快（channel toml 0.106s；ustc 0.29s、sjtu 301、bfsu 快但 404 无效
   ——注意与 P24 轮 rsproxy 11.7MB/s 结论不同，以本轮实测为准）。
   rustup 1.29.3 + stable 1.100.1 前台装毕（默认 ~/.cargo，非持久化，
   新会话按 §6 第 1 步重装即可）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮直接成功（全新克隆）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。**P19c 必需用户 dump**：v16（HV 锚定）——
   `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua` 已随包（与 P18
   发布版一致未改动）。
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
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl`（**第十二次重固化**）+ golden_frames.rs 护栏 |
| 第二阶段 P2-P9 | 已完成 | `verification/p2-*` ~ `p9-*`（见 P17 报告 §3 汇总） |
| P10-P16 | 已完成 | `verification/p10-*` ~ `p16-*` + ADR-0033~0038 |
| P17 链闭合标定 + ADR-0039 | 已完成 | `verification/p17-busreq-nobank-20261211/` |
| P18 链结构同构解码 + 时钟精标 + v16 发布 | 已完成 | `verification/p18-clock-tail-20261211/` |
| P19a 时钟记账修复 + 否证 + VRAM 定位 | 已完成（ADR-0040） | `verification/p19a-engine-clock-vram-20261211/` |
| **P19b 引擎侧：VDP 端口地址层 GPGX 同构** | **已完成（ADR-0041，引擎语义改动）** | `verification/p19b-vdp-port-addressing-20261211/` |

**本轮（第二十五轮）核心成果**：

1. **ADR-0041 三处修复（细节见 ADR）**：DMA 源（reg#21/22 颠倒 +
   reg#23 高位 + 类型 1 = WRAM 内区 64K 回绕 / 类型 0 = ROM 外区
   128K 窗口回绕）；地址解码（阶段 1 无移位 + 保留 A15-14 锁存；
   每访问 `addr += reg[15]` 字节）；目标路由（code&0x0F：
   写 01=VRAM/03=CRAM/05=VSRAM，读 00/04/08）。附带：长度预递减
   （0→0x10000）、完成后 reg#21/22 += 长度、reg#19/20 = 0、copy
   dump 空间直读直写（0 笔使用）。
2. **修复效果（v13 五帧对拍）**：f240 11.1%→**0.00%（0 字节）**、
   f700 22.3%→**0.00%**、f744→10.7%、f750→11.3%、f760 44.5%→
   **14.4%**；VSRAM 五帧恒 0；CRAM f240 28B/f700 102B（上游调色板
   缓冲内容差）、f744+ = 0。
3. **P19a §2.4 作废**："处理 tile 流缺失（CPU 写数千笔）"系地址/
   源错误伪象：GPGX 处理数据经 DMA-from-WRAM 8811 笔 + ROM 源 1562
   笔到达（写者 pc=$0006E4/$000688/$003026），CPU 数据口写 72 笔两侧
   同量级；"0 WRAM 命中"是源地址错误副产品。
4. **残余 f744+ 分歧 = 内容差**：±$100/200/400/800 平移全域零相关；
   分歧窗 = VM 起始（f743/f746）+ f746-751 第二轮 tile 流（6×512 字，
   源 WRAM $FFDC00 流式缓冲）第 3-4 笔起内容分叉；上游嫌疑 = P13/P15
   $1FFB/$1FFC VM 门参数（引擎 $81/$C1 vs GPGX $41/$01）。
5. **时序回归零**：a1 f11 / a5 f10 / a3 f322 / a4 f564 / a6 f581 /
   a9 f736 逐项不变（地址层改动不触碰计费；长度口径 -4 周期/笔为
   唯一计费影响）。DMA 停摆总周期 5,571,824（1800 帧），无失控长度
   （最大 len_raw 1184）。
6. **诊断增强**：TraceKind 新增 VdpDataWrite（pc 归属）；CtrlWord/
   DmaStart 事件补 pc（纯诊断不影响仿真）；新探针 p19b_dma_regs
   （DMA 原始寄存器快照 + CPU 写流）与 p19b_ctrl_trace（控制字两阶段
   轨迹）。

**上轮（P19a）核心成果**（保持有效）：Z80 2.44× 超速修复（ADR-0040，
双 CPU 主时钟精确记账）；YM Timer 否证；漂移分解 boot -4 + 校验和段
+5；AFTER ADR-0041 的 VRAM 定位（其"状态机分叉"结论由本轮修正）。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经 TUNA
  前台安装（channel-rust-stable.toml 0.106s 最快：ustc 0.29s、sjtu
  301 重定向、bfsu 0.03s 但路径 404 无效——测镜像必须用有效路径）。
  本轮装在默认 `~/.cargo`/`~/.rustup`（**沙盒回收后不持久**，新会话
  重装即可，全程 <2 分钟；或按 §1 第 0 步）。cargo 源未配置镜像
  （crates.io 直连可用；如需镜像用 `sparse+https://rsproxy.cn/index/`）。
- **Python 依赖**：`capstone 5.0.7`（dis68k.py）、`lupa 2.7` 已装。
- **dump 现状**：`dump/v13/`（五帧全量快照）+ `dump/v15/`（events
  44710 行/frames 3601 行/z80 快照 45 份）。`dump/v16/`（git 仓库
  自带）**经检验无效**（hv 列恒 FFFF），不得消费；P19c 必须以本包
  v16 脚本重新捕获（验收：hv 列随行号变化）。
- **BizHawk gpgx64 回调结论（长期有效）**：MemoryCallbackSystem 白名单
  = `["M68K BUS"]`；Z80 访存无埋点 → Lua 只能对 M68K BUS 域挂回调。
- **GPGX 调度模型（长期有效）**：`m68k_run(deadline)` +
  `z80_run(MCYCLES_PER_LINE=3420)` 逐行绝对 deadline 记账；cz80 周期表
  预乘 15；zstate==1 才跑 Z80。引擎 ADR-0040 后两 CPU 记账与 GPGX
  精确同构。
- **GPGX VDP 地址层模型（本轮钉死，长期有效）**：
  - 控制字两阶段：addr = addr_latch(A15-14) | (w1 & 0x3FFF)；code =
    CD0-CD5（w1 位 15-14 → CD1-CD0，w2 位 7-4 → CD5-CD2）；
  - 每次 VDP 访问 `addr += reg[15]`（**字节单位**，读同写，m5 口径）；
  - 目标 = code&0x0F：写 01=VRAM/03=CRAM/05=VSRAM，读 00/04/08；
  - DMA 源 = (reg23<<17)|((reg22<<8|reg21)<<1)，类型 = reg23>>6：
    0=ROM 外区（128K 窗口回绕）/1=WRAM（64K 回绕）/2=fill/3=copy；
    长度 = reg19|reg20<<8（0→0x10000 预递减）；完成后源 += 长度、
    长度寄存器清零；
  - DMA 计费：VBLANK 速率 102 字/行（≈4.78 周期/字），active 9 字/行；
    fill 203 字节/行（≈2.4 周期/字节）。引擎维持 4 周期/字与 fill
    2 周期/字节（=VBLANK 口径校准，ADR-0029/P16）。
- **引擎轨迹对口径**：debug 构建（dev profile）为权威口径（release 仅
  大帧数对拍提速，两者确定性一致）。
- **探针 pc 口径**：引擎探针 pc = 指令本身；GPGX v15+ 钩子 pc = 指令
  后属性（+2~6 字节）——对齐时注意。
- **GPGX v15 采样口径（长期有效）**：frames.csv 为 VE/VS 双相位行
  （3601 行 = 1800 帧 × 2 + 头），**里程碑/锚点分析必须按 phase=VS
  过滤后取帧号**；VS 采样 ≈ 事件帧 +1。
- **语义备忘（ADR-0027~0041）**：
  - ADR-0041（本轮）：VDP 端口地址层 GPGX 同构（细节见 ADR）；**一切
    VRAM/CRAM/VSRAM 内容类对比必须用 ADR-0041 后构建**；P17/P18/P19a
    的周期级时序数据不受影响（地址层不触碰计费）。
  - ADR-0040 双 CPU 主时钟精确记账（保持）；ADR-0039 busreq 授予期
    不积账（保持）；ADR-0027 H-int 模型（保持）。
  - 链每帧开闭（f50x_writers 钉死）：$2EE4 写 F50E=80（开）→ $2F6E
    清（闭），逐帧循环。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动
  恢复；遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 工作副本根（`rom/` ROM 副本（**打包排除**）、
    `dump/v13+v15/` 用户 dump、`project/md-recomp/` lua 脚本（v2-v16）
    + Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM
    参数相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角），
    或 `MD_RECOMP_ROM=/home/z/my-project/md-recomp/rom/md_yuyusfws.BIN`。
- **本轮新工具**：`crates/md-runtime/examples/p19b_dma_regs.rs`（DMA
  原始寄存器快照 + CPU 数据口写流 + 邮箱写框架）、
  `p19b_ctrl_trace.rs`（控制字两阶段原始轨迹 + 数据口写地址/值）。
  跑法：`cargo run --release -p md-runtime --example <名> -- <rom>
  <参数…>`（各探针头部注释有用法）。
- goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
  相对 `../../../../../rom/md_yuyusfws.BIN`；重固化 =
  `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
  （**第十二次固化 = 当前基线**）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：f700 之前引擎与 GPGX VRAM/CRAM/VSRAM **逐字节一致**；剩余
分歧 = boot -4 + 校验和段 +5（时序，待归因）+ ready 脉冲 -23（P11 口
径）+ f744+ VRAM 内容差（VM 门参数嫌疑）+ 任务 2/3(GPGX 侧)/4/6 待
v16。

0. **GPGX 侧行位未实测（P19c 任务 3，v16 前置）**：v15 事件只有帧内
   序无行号。链首 H-int#1 bootstrap 行位、大编程首末笔行位、闭链 VM
   各任务行位，全部待 v16 hv 列。仓库自带 dump/v16 无效（恒 FFFF）。
1. **f744+ VRAM 内容分歧（P19c 新主攻）**：第二轮 tile 流（f746-751，
   6×512 字，源 WRAM $FFDC00 流式缓冲）第 3-4 笔起内容分叉；无平移
   相关 → 上游状态机内容差。头号嫌疑 = $1FFB/$1FFC VM 门参数（引擎
   $81/$C1 vs GPGX $41/$01，P13 遗留）：v16 到位后先钉 68k 写者 pc，
   反汇编找 game-state 来源，再与 tile 流分叉点对齐。
2. **boot -4 帧归因（原任务 5）**：f0-f10（YM init f3-f5 vs GPGX f8、
   $F504=01 f10 vs 14、音乐开关 f11 vs 15）。已证与 Z80 速率无关；
   ADR-0041 后地址层非嫌疑（纯数据）。候选 = fill 计费差（引擎 2.0
   vs GPGX 2.4 周期/字节）+ DMA 计费口径（active 9 字/行 vs 引擎恒
   4 周期/字）——引擎侧事件枚举已就绪（p19b_ctrl_trace），GPGX 侧
   分解需 v16 行位。
3. **校验和段 +4 帧归因（原任务 6）**：GPGX 每帧 ~3.4k 周期额外开销
   （H-int 频率×成本 / busreq 等待 / fill DMA 计费成分），需 v16 hv
   列定位。链每帧开闭结构已钉死。
4. **ready 脉冲 -23**（116 vs 139）：协议相位或 busreq 窗口细节；P11
   引擎锚定口径维持。
5. **$1FFB/$1FFD 遗留**（P13/P15）：随 1 合并排查。
6. **FD/DD H/L 映射真机差异**（ADR-0034b）：维持 GPGX 观测口径。
7. **周期表延伸**（P8 遗留）：维持不动。
8. **fill 字节通道/长度口径**（ADR-0041 §三.1 有意保留）：本 ROM 唯一
   fill = f3 零值清零（观测等价）；若未来 ROM 使用非零 fill 落非零
   VRAM 需补齐 GPGX 口径（含计费联动，重固化 + ADR）。
9. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策。
10. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。
11. **v11/v12 dump 不在本轮仓库**：历史包可回溯；如需 v12 口径复测
    （P17 基准），从用户侧历史包取回。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **用户侧前置（P19c 必需）**：BizHawk 运行
   `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua`（只挂此一个脚本，
   不暂停/不步进/不拖动，跑满 f=0..1800 自动停止，**约 5-15 分钟**；
   预期 [钩子] 成功=50 失败=0 Z80=POLL，INFO 行 hvpk=Y，**且 events/
   frames 的 hv 列随行号变化（非恒 FFFF）**），先删除旧版本遗留的
   md_diag_v9_*/…/v15_*/v16_* 文件再跑，回传全部 `md_diag_v16_*` 文件
   （frames/events/**hv**/z80 快照）。若 hvpk=N 或 hv 恒 FFFF：把 Lua
   Console 的 [域清单]/INFO 整行发回。
1. **环境恢复**：重装 rustup（本轮最快 = TUNA；装毕 `source
   $HOME/.cargo/env`）→ `pip install capstone lupa` → 工具脚本均已入仓。
2. **VM 门参数分歧定位（P19c 任务 2，新主攻）**：v16 到位前可先做
   引擎侧：$1FFB/$1FFC 写者 pc（p19b_dma_regs 邮箱框架已备，需补 Z80
   空间写钩）→ 反汇编 → game-state 来源；v16 到位后与 GPGX 侧对齐。
3. **GPGX 行位实测（任务 3）**：v16 hv 列 → 链首/大编程/闭链 VM 行位
   → 修正 P18 §2.1 表。
4. **大编程节奏差审计（任务 4）**：p17_chain_probe 用当前构建重采 +
   v16 GPGX 笔间距对照。
5. **闭链 VM 对齐（任务 5）**、**校验和段 +4 归因（任务 6）**。
6. **boot -4 归因（任务 7）**：两侧逐事件对齐（引擎侧数据已就绪）。
7. **每步验证**：cargo test --workspace（golden 第十二次 = 基线；哈希
   变 → MD_RECOMP_REGEN=1 重固化 + ADR）。
8. **收尾**：更新 docs/next-steps-P19.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v15/md_diag_v15_*` | v15 dump（P18/P19a 已消费：链结构/时钟/ready 基准；VS 采样口径见 §4）|
| `dump/v13/md_diag_v13_*` | v13 dump（P19b 已消费：五帧 VRAM 对拍基准）|
| `project/md-recomp/bizhawk_p17_z80rhythm_v16.lua` | **v16 dump 脚本（P19c 必需前置，HV 锚定，待用户运行）**|
| `verification/p19b-vdp-port-addressing-20261211/report.md` | **P19b 报告（地址层修复 + 五帧对拍）** |
| `verification/p19b-.../data/` | 探针数据（DMA 快照 ×2/CPU 写流/五帧汇总/VRAM 快照）|
| `verification/p19a-engine-clock-vram-20261211/report.md` | P19a 报告（时钟记账修复 + 否证；§2.4 已由 P19b 修正） |
| `verification/p18-clock-tail-20261211/report.md` | P18 报告（链结构同构 + 时钟 -10 + v16 发布） |
| `docs/adr/adr-0041-vdp-port-addressing.md` | **本轮决策（accepted，golden 第十二次）** |
| `docs/adr/adr-0040-clock-exact-master-accounting.md` | P19a 决策（accepted） |
| `docs/next-steps-P19.md` | **P19c 工作序（已更新）** |
| `crates/md-runtime/src/vdp.rs` | **ADR-0041 修复本体（本轮改动）** |
| `crates/md-runtime/src/system.rs` | 诊断增强 + DMA WRAM 访问（本轮改动） |
| `crates/md-runtime/examples/p19b_*.rs` | 本轮新探针 ×2 |
| `tools/dis68k.py`、`tools/z80dis.py` | 68k/Z80 反汇编 |

## 8. 交付物现状

- 本轮交付包（第二十五轮·P19b）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v16）+ verification 数据含 p11-p19b
  + dump/v13+v15 + 第十二次固化 m1 基线 + ADR-0041 + 新探针 ×2 +
  **v16 dump 脚本（P19c 主前置）**；**不含 ROM**（约定）、不含
  `target/`、不含 `.git/`）。
- 上一包：第二十四轮（P19a 分析轮）；更早各轮均留在 download/ 供回溯。
