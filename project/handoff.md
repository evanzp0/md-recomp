# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第三十轮·P19g：门 bit7 全时间线对拍收口
> （引擎 199/200 busy = in-flight 碰撞，GPGX 0/1055）+ "连续段"
> 口径精化（f846-1196 = 严格隔帧交替，无连续 busy）+ 认领→释放
> 时延弧线定谳（era C 中位 323 行 > 262 行周期 = 周期性碰撞稳态）
> + 释放值 40 污染化石标记（碰撞段 100% / GPGX 0）+ 门字节
> $A01FFB 全时间线（引擎 $81 保持窗 f801-f1457 零完成 vs GPGX
> 完成帧 ×8，D/E 三锚 +194）+ $79 重派发 68 帧簇节律**）：本轮
> 无需用户 dump（p19f 重采 + p19c 留证 + v18 三次消费，分析自足）。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作
> 序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台
   安装；此步无需在任务完成报告中说明）。**本轮（第三十轮）
   实测**：TUNA 最快（connect 13ms / 5.6 MB/s，channel-rust-stable
   797KB 实测），USTC 次之，SJTU 无响应；`rustup-init` 静态二进制
   路径 TUNA 本轮可用（直装成功）。镜像名次与路径可用性按会话
   波动，**每次重测即可**。环境变量口径：
   `RUSTUP_DIST_SERVER=<base>` + `RUSTUP_UPDATE_ROOT=<base>/rustup`
   （UPDATE_ROOT 不要再加一层 /rustup，双层拼接曾 404）。stable
   1.100.1 前台装毕；**本轮装在 `/home/z/.cargo` + `/home/z/.rustup`
   （沙箱 HOME 默认位置，会话回收后需重装，装到持久化目录亦可：
   `--cargo-home`/环境三件套见 §4）**。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，
   阅读 `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮 github
   **直连超时**，经 **ghfast.top 前缀**克隆成功（171MB，提交
   5febe7f v18）；gh-proxy.com/ghproxy.net/gitclone.com/moeyy 本轮
   全部无响应。名次按会话波动，每次重测即可。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好
   Lua 脚本一并打包在产物中**。**本轮无待用户 dump 项**（v18 已
   被 P19e/P19f/P19g 三轮消费；本轮全部分析消费已有留证数据；
   无新 lua 脚本，v18 脚本保持入包状态）。
4. **不要并发执行，不要后台执行**——所有构建、对拍、打包一律
   串行、前台。
5. 如果不得不产生待办和遗留问题，必须在 CHAT 中详细描述（每次
   收尾照做）。
6. 完成后：更新 handoff.md，清理临时文件，把 `md-recomp/` 目录
   打成 `tar.gz` 包（**不含 rom/、不含 target/、不含 .git/**），
   发送给用户下载。

## 2. 项目是什么

把目标游戏（ROM：`rom/md_yuyusfws.BIN`）静态重编译为 Rust/x86：
构建阶段 ROM → 重编译器 → Rust 源码（每基本块一函数）；运行时
重编译代码主路径 + 68000 解释器兜底 + VDP/音频后端。图形/音频
数据不翻译，由运行时后端消费原始字节。仓库结构与里程碑地图见
README.md。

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
| P19d v17 否证 + 回调语义钉死 + 状态机写点全图 | 已完成（无新 ADR） | `verification/p19d-hv-census-20261211/` |
| P19e v18 消费：行位实测 + 任务 2 定谳 + 因果链成立 | 已完成（无新 ADR） | `verification/p19e-v18-rowbits-20261211/` |
| P19f F501 收口 + H-int#3 分支定谳 + era 实装 | 已完成（无新 ADR） | `verification/p19f-f501-wramwatch-20261211/` |
| **P19g 门 bit7 + 门字节全时间线对拍 + 隔帧碰撞定谳** | **已完成（无新 ADR；纯分析轮，库/探针零改动）** | `verification/p19g-bit7-timeline-20261211/` |

**本轮（第三十轮）核心成果**：

1. **写点全普查**：$F50E 两侧 9+10 族（含引擎 2EE4/2F6E 链前
   V-int 门时代 + GPGX 25E/3C6 boot 族）+ $A01FFB 4+3 族全枚举；
   pc 映射 **+6（F50E 族/03770A 族）+8（037F88 族）** 全表复证。
2. **busy 帧成因定谳（handoff §5.0 任务①收口）**：引擎 200 busy
   帧 = **199 in-flight 碰撞**（蹦床时刻上一帧 idle 认领未释放）
   + **1 bootstrap**（f738，当帧 V-int 开门写 80 与链启动的碰撞，
   与 GPGX f744 同机理）；GPGX 1055 idle **0 碰撞**。
3. **"连续段"口径精化（修正 P19f §2.4 表述）**：全时间线**无 ≥3
   帧连续 busy 段**；f846-1196 = **严格隔帧交替**（176 busy 全偶数
   帧，50.1%）；连续的是 C1 值（busy 帧 C1@32DC + 次帧 idle 认领
   41→C1@3314）。P19f "C1(busy) 47.6%（189/397）" 逐帧复算精确
   成立。
4. **碰撞机制定谳**：认领→释放时延弧线 **37→185→254→323→170 行**
   （era A/B/C/D 中位，行粒度）；era B 贴线释放（余量 4-9 行）→
   f845→f846 时延 254→316 越限触发持续碰撞；era C 中位 323 行
   **> 262 行周期** → 每认领必跨帧 → 周期性碰撞稳态（隔帧交替），
   非门死锁。
5. **释放值 40 污染 = 碰撞化石标记（新观测）**：碰撞段 **175/175
   = 100%**（era B 44%、era D 1.5%、GPGX 0/1054）；污染笔数 199
   与碰撞帧 199 **1:1**（每碰撞 bset#6 恰污染一次随后的释放）。
6. **门字节（$A01FFB）全时间线对拍（handoff §5.0 任务②收口）**：
   引擎 $81 保持窗 **f801-f1457（657 帧）** 零完成清零 vs GPGX
   **完成帧 ×8**（f829/f865/f985/f1068/f1496/f1544/f1656/f1693，
   后 3 帧本轮新增）；相位 D/E **三锚 +194 恒定**（C1 1458↔1264、
   01 1536↔1342、41 1646↔1452）全对齐；GPGX f996 转闲
   （037710 00 起）。
7. **$79 重派发节律（新数据）**：32 笔全帧列表提取，簇起点周期
   **68 帧**（801/853/921/989/1057/1125/1193，簇内 +2/+8/+8/+6/+1）；
   $79 派发触发碰撞（f801-803 → 振荡 f800-838），**维持由链工作量
   决定**（碰撞止 f1196 ≠ 占位终 f1457 → 启动/维持条件解耦，
   占位非维持充分条件）。
8. **两扇门角色分开钉死（handoff §5.0 措辞澄清）**：$A01FFB bit7
   （+Z80 镜像 $1FFC）= **仲裁占位门**（上游）；$F50E bit7 =
   **H-int#3 路径选择门**（下游症状载体）。"$79→81 门写" 写的是
   $A01FFB（P19c §2 门字节机制），非 $F50E。
9. **基线**：cargo test --workspace 全绿（oracle 4+1 + 单元 91 +
   golden_frames_600），**golden 第十二次基线不变**（本轮库零改动，
   纯分析轮 + 入仓分析工具）。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经
  **TUNA**（`https://mirrors.tuna.tsinghua.edu.cn/rustup`）前台安装
  （本轮 TUNA 最快且静态二进制路径可用；USTC 次之；SJTU 无响应；
  rsproxy 上一轮最快——**名次与路径按会话波动，每次重测**）。
  静态二进制 = `<base>/rustup/dist/x86_64-unknown-linux-gnu/
  rustup-init`；环境变量：`RUSTUP_DIST_SERVER=<base>` +
  `RUSTUP_UPDATE_ROOT=<base>/rustup`（UPDATE_ROOT 不要双层拼接）。
  **本轮安装位置 = `/home/z/.cargo` + `/home/z/.rustup`（HOME
  默认，随会话回收）**；若新会话 `/home/z/my-project/.cargo` 仍在
  （历史轮次位置）：`export PATH=/home/z/my-project/.cargo/bin:
  $PATH RUSTUP_HOME=/home/z/my-project/.rustup
  CARGO_HOME=/home/z/my-project/.cargo` 即免重装；两处都没有则
  重测镜像后按上口径重装（<2 分钟）。
- **cargo 源未配置镜像**（crates.io 直连可用，本轮 dev 测试构建
  成功，含 golden 回归 1.2s）。
- **github 直连**：本轮**超时**，经 **ghfast.top 前缀**成功；
  gh-proxy.com/ghproxy.net/gitclone.com/moeyy 本轮无响应。名次按
  会话波动，重测即可。
- **Python 依赖**：`capstone 5.0.x`、`lupa 2.x`（本轮重装，随会话
  回收需重装）。
- **GPGX 源码获取**：jsdelivr CDN
  （`https://cdn.jsdelivr.net/gh/ekeeke/Genesis-Plus-GX@master/core/<file>`）。
- **dump 现状**：`dump/v18/` **验收 15/15（P19e §1），已被 P19e/
  P19f/P19g 三轮消费**（events/frames/hv/z80 全部有效）。v17 留档
  （hv 列无效）。**当前无待用户 dump 项**；下一轮可选项见 §5.1
  （引擎侧分析自足；如需 GRANT 逐笔行位可链探针加列重采——纯
  诊断，非必须）。
- **BizHawk gpgx64 回调结论（长期有效，P19d-1）**：M68K BUS 域读
  回调每次总线访问派发一次、addr=基地址、value=基地址首字节；
  本 ROM HV 区只读 $C00008 偶槽 = V 行号字节，H 计数不可经回调
  获取。
- **v18 hv 列语义（长期有效）**：事件行 hv = 事件时刻最近一次 HV
  读的 V 行号（跨帧保持，nil 时 "-"）；hv.csv = V 行号变化折叠；
  每帧读形状 = l9-l15 + l204-l206 两等待环。
- **GPGX 帧界口径（长期有效）**：BizHawk 帧界 ≈ V-int 后（l225），
  GPGX fN 帧 ≈ 引擎 f(N-10) l225 → f(N-9) l225（-10 相位段）；
  事件行归属按 BizHawk 帧号，链段跨帧属正常（GPGX 帧首 00 =
  上帧闭链写跨帧归属；**本轮量化：GPGX 1054 笔认领→释放全部落在
  次 BizHawk 帧**）。
- **era 偏移锚（长期有效 + 本轮复证）**：-10（f733/f743，VM 运行
  态）→ -6（链首轮 f738/f744）→ -5（HV 轮询 f761/f766）→
  **-4（分叉窗 f801/f805，本轮）** → **+194（相位 D/E 三锚
  1458↔1264、1536↔1342、1646↔1452，本轮门字节级复证）**。
- **H-int#3 分支口径（P19f 钉死）**：分支点 $32D6 `tst.w $F50E`→
  `bpl.b $3314`；输入 = **$F50E bit7（通道门）入口值**，bit6 =
  输出（busy 置 1 / idle 清 0）。busy 路径 = bset#6→busreq→
  $F807 判定→bclr#0（C1/C0 @32DC/3308）；idle 路径 = bset#7+
  bclr#6→YM 轮询→$F500 bit0 判定→任务调度（F501 @2306）→
  释放门 00@3390。写者 pc 映射引擎→GPGX 恒 **+6**（F0AA↔F0B0、
  32DC↔32E2、3308↔330E、3314↔331A、331A↔3320、3354↔335A、
  3390↔3396、2306↔230C）。
- **两扇门口径（本轮新钉）**：$A01FFB bit7（+Z80 镜像 $1FFC，
  写者 038038/03770A/037F88 ↔ 038040/037710/037F90）= 仲裁占位门
  （上游：通道受理/完成状态）；$F50E bit7（写者 F0AA/3314/3390
  ↔ F0B0/331A/3396）= H-int#3 路径选择门（下游症状载体）。
  "$79→81 门写 ×32" 目标 = $A01FFB，非 $F50E。
- **隔帧碰撞口径（本轮新钉）**：引擎 f846-1196 = in-flight 碰撞
  隔帧交替（busy 全偶帧）；判定判据 = 蹦床时刻是否有未释放认领
  （`p19g_engine_bit7_frames.csv` pending_at_tramp 列）；化石标记 =
  释放值 40@3390（busy bset#6 污染 bit6）。GPGX 无此形态。
- **Z80 通道状态机（P19d 钉死 + P19e 结束路径实测）**：写点五处
  （$0079 主循环回显 / $01F7 冷启动 / $06A3 受理 / $046B 第二通道
  / $06F5 结束清零）+ 完成路径 $069D。GPGX $06F5 触发 **8 帧**
  （$1FFC/$1FFD 双清零联动；本轮扩至 f1544/f1656/f1693）；引擎侧
  0 笔（1800 帧）。
- **引擎轨迹对口径**：debug 构建（dev profile）为权威口径；探针
  pc = 指令起始，GPGX 钩子 pc = 指令后属性（映射 +4/+6/+8）。
- **链探针 WRAM 监控范围**：p17_chain_probe.rs L132
  `sys.wram_watch = Some((0xF500, 0xF5FF))`（P19f 扩）；重采命令 =
  `cargo run --release -p md-runtime --example p17_chain_probe --
  <rom> 1800 700 <out.csv>`（frames=1800，fmin=700）。
- **goldens**：ROM 查找 = `MD_RECOMP_ROM` 环境变量或
  CARGO_MANIFEST_DIR 相对 `../../../../../rom/md_yuyusfws.BIN`；
  重固化 = `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test
  golden_frames`（**第十二次固化 = 当前基线；本轮改动前后两轮
  全绿复验**）。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后
  自动恢复；遇 "No such file" 先 `ls`/`md5sum` 复核再重试。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 工作副本根（`rom/` ROM 副本（**打包排除**），
    `dump/v18/`（三轮已消费；**当前 GitHub 树 dump/ 仅含 v18**，
    v17 留档只在历史包中，hv 列无效已被 v18 取代，后续工作不
    依赖），
    `project/md-recomp/` lua 脚本（v2-v18）+ Cargo 工作区，
    `skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；
    ROM 参数 `MD_RECOMP_ROM=/home/z/my-project/md-recomp/rom/
    md_yuyusfws.BIN`。
- **本轮新数据**：`verification/p19g-bit7-timeline-20261211/data/`
  （写点普查 / 引擎+GPGX 逐帧 bit7 时间线 / 认领→释放配对 1915 笔
  / 时延分段统计 / 门字节变化点 / $1FFC 变化点 / 分叉窗对拍表）+
  `tools/p19g_bit7_timeline.py`（分析工具入仓）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：f700 之前引擎与 GPGX VRAM/CRAM/VSRAM 逐字节一致 + Z80
RAM f720-f736 逐字节一致。**因果链（P19e §3.3 成立）+ P19f era
实装 + 本轮机制级定谳**：流内容分叉（f755+）→ 通道完成条件不满足
（引擎 $06F5/$069D 0 笔；GPGX 完成帧 ×8）→ 门字节 $A01FFB=$81
仲裁占位（引擎保持窗 f801-f1457 ×657 帧；GPGX 01→00 循环 + f996
转闲）→ $77 重请求压制（引擎 ×176 尝试 f847-1196；GPGX 3 笔逐笔
受理）→ **链工作量上升（认领→释放时延 254→323 行 > 262 行周期，
本轮）** → H-int#3 隔帧 in-flight 碰撞 f846-1196（busy 全偶帧；
GPGX 0 碰撞，本轮）→ busy 路径跳过 YM 轮询尾段/任务调度/门释放
→ F501 覆盖 52.1%（GPGX 100%）+ 释放值 40 污染 100%（GPGX 0）+
$F809 命令流差 + f996 轮询分歧。剩余分歧 = boot -4 + 校验和段
+4/+194 偏移累积率归因 + ready 脉冲 -23（P11 口径）。

0. **era B→C 越限帧 f845→f846 的工作量突增源（可选，下轮首选）**：
   f845 认领释放时延 254→316（+62 行），无 $79 重派发（最近
   f826/f853）——候选 = Z80 5 槽队列满（$79 ×6 已 f801-826 派发）/
   DMA 负载 / VM 调用内容变化。数据就绪 = p19f 链探针（GRANT/YM
   行级）+ p19g 引擎逐帧表（ffb_val/is_f79 列）+ v18 frames；
   引擎侧分析自足。
1. **任务 6/7（偏移累积率归因）**：演化链 4 锚维持；**绝对归因
   维持 GPGX 周期级缺口**（候选不变：fill 计费差 2.0 vs 2.4 周期/
   字节 + DMA active 计费口径 9 字/行 vs 恒 4 周期/字）；本轮
   时延弧线（37→185→254→323→170 行）为引擎侧工作量演化直接测量。
   如需周期级证据 → GPGX 源码补丁策略（与 H 计数缺口同类，**需
   用户决策后立项**）。
2. **v18 链首轮行位结构性缺口（永久）**：首笔 HV 读 f766 > 链首轮
   f744/f745 → 大编程首末笔 GPGX 行位不可经 dump 获取；替代口径 =
   笔数同构（158=158）+ 事件结构同构（已交付）。若未来需要行位 →
   GPGX 源码补丁（同上）。
3. **f997/f1071 混写帧（可选，低优先）**：POLL 帧末口径内 $1FFB=00
   回显 vs 结束+冷启动混写；主结论不受影响；如需逐笔 → W_Z1FFB
   联动窗（events 已有 W_Z1FFB 数据）。
4. **ready 脉冲 -23**（116 vs 139）：协议相位或 busreq 窗口细节；
   P11 引擎锚定口径维持。
5. **FD/DD H/L 映射真机差异**（ADR-0034b）：维持 GPGX 观测口径。
6. **周期表延伸**（P8 遗留）：维持不动。
7. **fill 字节通道/长度口径**（ADR-0041 §三.1 有意保留）：本 ROM
   唯一 fill = f3 零值清零（观测等价）；未来 ROM 需补齐。
8. **Z80 直写 VDP 路径缺口**（ADR-0042 §四）：本 ROM 未用；未来
   ROM 使用则按 vdp_z80_w 口径补齐（新 ADR）。
9. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策。
10. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。
11. **v11/v12 dump 不在仓库**：历史包可回溯。
12. **H 计数缺口**（P19d-1）：维持；与第 1/2 条的源码补丁策略
    合并评估。
13. **门 bit7 全时间线对拍**：**本轮收口（handoff §5.0 关闭）**；
    后续如需 GPGX 行粒度碰撞证据 → 归入第 1/2 条源码补丁策略。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **环境恢复**：先查 `/home/z/.cargo` 或 `/home/z/my-project/.cargo`
   是否仍在——在则 export 对应三件套即用；不在则重测镜像速度后
   按 §4 口径重装 → `pip install capstone lupa` → 工具脚本均已
   入仓 → github 直连失败再用 ghfast.top/gh-proxy.com 前缀
   （本轮 ghfast.top 可用）。
1. **era B→C 越限帧分析**（§5.0，可选，下轮首选）：f845→f846
   时延突增（+62 行）归因——从 p19f 链探针 GRANT/YM 行级 +
   p19g 引擎逐帧表切分 f839-f846 的工作构成；如需 GRANT 逐笔
   行位可链探针加列重采（纯诊断）。
2. **任务 6/7**：按 §5.1（引擎侧时延弧线已入表；GPGX 周期级缺口
   维持；源码补丁策略需用户决策后再立项）。
3. **每步验证**：cargo test --workspace（golden 第十二次 = 基线；
   哈希变 → MD_RECOMP_REGEN=1 重固化 + ADR）。
4. **收尾**：更新 docs/next-steps-P19.md/handoff.md → 清理临时
   文件 → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、
   .git/**）→ 发送下载 → **CHAT 中详细描述本轮待办与遗留**
   （原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v18/md_diag_v18_*` | **v18 dump（验收 15/15，P19e+P19f+P19g 三轮已消费）**|
| `dump/v18/README.md` | v18 目录状态（本轮更新）|
| `project/md-recomp/bizhawk_p17_z80rhythm_v18.lua` | v18 dump 脚本（当前版，无需重跑）|
| `verification/p19g-bit7-timeline-20261211/report.md` | **P19g 报告（门 bit7 + 门字节全时间线 + 隔帧碰撞定谳）** |
| `verification/p19g-.../data/p19g_engine_bit7_frames.csv` | 引擎逐帧 bit7 时间线（pending_at_tramp/ffb_val/is_f79 列） |
| `verification/p19g-.../data/p19g_claim_release_pairs.csv` | 认领→释放配对 1915 笔（时延/污染列） |
| `verification/p19g-.../data/p19g_latency_stats.csv` | 时延分段统计（era A-D × 两侧） |
| `verification/p19g-.../data/p19g_ffb_doorbyte_changes.csv` | 门字节变化点 + GPGX 完成帧 ×8 |
| `verification/p19g-.../data/p19g_fork_window.csv` | 分叉窗关键事件对拍表 |
| `verification/p19f-f501-wramwatch-20261211/report.md` | P19f 报告（F501 收口 + H-int#3 定谳 + era 实装） |
| `verification/p19f-.../data/p19f_chain_1800_f500f5ff.csv` | 扩范围链探针重采（455,964 行，本轮输入） |
| `verification/p19e-v18-rowbits-20261211/report.md` | P19e 报告（行位实测 + 任务 2 定谳 + 因果链成立） |
| `verification/p19d-hv-census-20261211/report.md` | P19d 报告（回调语义 + 状态机写点全图） |
| `verification/p19c-vm-gate-20261211/data/p19c_vm_gate_1800_mailbox68.csv` | 引擎 $A01FFB 门字节写（本轮输入） |
| `verification/p19c-vm-gate-20261211/data/p19c_vm_gate_1800_f809.csv` | 引擎 $F809 命令流（本轮输入） |
| `docs/adr/adr-0042-z80-1fff-ram-and-bank-port.md` | ADR-0042（accepted） |
| `docs/adr/adr-0041-vdp-port-addressing.md` | ADR-0041（accepted） |
| `docs/adr/adr-0040-clock-exact-master-accounting.md` | ADR-0040（accepted） |
| `docs/next-steps-P19.md` | **P19g 剩余工作序（本轮已更新）** |
| `tools/p19g_bit7_timeline.py` | **本轮新分析工具（入仓，可重跑）** |
| `crates/md-runtime/examples/p17_chain_probe.rs` | 链探针（L132 wram_watch = $F500-$F5FF） |
| `crates/md-runtime/examples/p19_hvread_census.rs` | HV 读普查探针 |
| `tools/dis68k.py`、`tools/z80dis.py` | 68k/Z80 反汇编 |

## 8. 交付物现状

- 本轮交付包（第三十轮·P19g）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v18）+ verification 数据
  含 p11-p19g + dump/v18 + 第十二次固化 m1 基线 + **P19g 八份
  分析数据** + 分析工具入仓；**不含 ROM**（约定）、不含
  `target/`、不含 `.git/`）。
- 上一包：第二十九轮（P19f）；更早各轮均留在 download/ 供回溯
  （v17 dump 留档只在历史包中）。
