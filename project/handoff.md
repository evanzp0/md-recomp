# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十八轮·P19e：v18 验收 15/15 + HV
> bootstrap 新锚 -5 + 任务 2 定谳（$06F5 结束路径联动 + $77 分叉
> 帧行位 + 因果链成立）+ 任务 3 稳态行位实测 + 任务 4 大编程
> 158=158 同构**）：用户已回传 v18 dump（dump/v18/，随仓库带回），
> 本轮验收通过并消费完毕 → 任务 2 定谳成立（分歧单点 = Z80 通道
> 完成条件，上游 = 流内容分叉）→ 任务 3 链首轮行位结构性缺口钉死
> + 稳态链逐段同构 → 任务 4 笔数同构 + 引擎笔间距 → 新发现稳态帧
> H-int#3 路径分歧与 F501 探针缺口 → md-game 编译修复（P19d 遗留）。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第二十八轮）实测**：
   rsproxy 最快且唯一可用（rustup-init 21MB @ 2.0s ≈ 10.5 MB/s；
   TUNA/USTC/SJTU 的 `rustup/dist/<arch>/rustup-init` 路径本轮
   **404**——与第二十七轮名次相反，镜像速度与路径可用性按会话
   波动，每次重测即可）。**注意路径口径两套**：①init 脚本
   `<base>/rustup-init.sh`；②静态二进制
   `<base>/rustup/dist/<arch>/rustup-init`（rsproxy 为
   `https://rsproxy.cn/rustup/dist/...`）。rustup-init.sh 内
   `RUSTUP_DIST_SERVER=<base>` + `RUSTUP_UPDATE_ROOT=<base>/rustup`
   （本轮首次因两层路径拼接 404，改用静态二进制直装成功）。
   stable 1.100.1 前台装毕；**本轮装在 `/home/z/my-project/.cargo`
   + `/home/z/my-project/.rustup`（沙箱持久化目录，新会话若仍在
   则免重装，需 export PATH/RUSTUP_HOME/CARGO_HOME 三件套）**。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮 github **直连成功**
   （与上轮超时相反；若超时仍用 gh-proxy.com 前缀，ghfast.top 无响应）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。**本轮 v18 dump 已由用户随仓库回传**
   （`dump/v18/`：events 44,712 行/frames 3,601 数据行/hv.csv
   9,230 行/z80 快照 ×45），验收 15/15 通过（P19e 报告 §1），
   **P19 行位类任务本轮已全部消费**。v18 脚本
   （`project/md-recomp/bizhawk_p17_z80rhythm_v18.lua`）保持入包
   状态，无需用户再跑（除非未来脚本变更）。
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
| P19d v17 否证 + 回调语义钉死 + 状态机写点全图 | 已完成（无新 ADR） | `verification/p19d-hv-census-20261211/` |
| **P19e v18 消费：行位实测 + 任务 2 定谳 + 因果链成立** | **已完成（无新 ADR；引擎零语义改动）** | `verification/p19e-v18-rowbits-20261211/` |

**本轮（第二十八轮）核心成果**：

1. **v18 验收 15/15（dump 可消费）**：hooks 成功=57（51 OK + 6 POLL）
   失败=0；hvcb_first addr=C00008 val=9；hvcb_final=Y cbseen=Y
   hvlast=V206；mirrors=C00008=142742 且 C00009-F=0（与引擎普查
   "只读偶槽"同构复证）；minmax=C00008=09-CE；events/frames hv 列
   Vxxx 十进制随事件推进（37,984 行非 "-"）；hv.csv 9,230 行。
2. **新锚点（HV 轮询 bootstrap，偏移演化链第 4 锚）**：GPGX 首笔
   HV 读 = f766 V009 pc=…F034（hv.csv 首行）↔ 引擎 f761 line9
   pc=FFFFF032 → 偏移 **-5**。演化链：-3（f11/f14 音乐开）→
   -10（f733/f743 VM 运行态）→ **-5（f761/f766）**→ +193/194
   （相位 D/E）。f733-f766 窗口 GPGX 追回 5 帧游戏进度，方向与
   "引擎每帧链内 VM 工作量更大"一致（任务 6/7 新数据点）。
3. **任务 2 定谳（成立）**：①GPGX $1FFC→00 的帧 **$1FFD 同帧→00**
   （f829/f865/f985/f1068/f1496 = $06F5 结束路径双清零特征；f997/
   f1071 = 回显/混写）——**GPGX 通道反复完成**；引擎 $06F5/$069D
   写点 0 笔 + $1FFD 写仅 boot 1 笔（f3）——**引擎通道从不结束**。
   ②$77 分叉帧行位：GPGX ×3（f805/f841/f1748，037C82，锚 V015）vs
   引擎 ×176（f847-f1196，037C7E）；$79 引擎 ×32 vs GPGX ×0；分叉窗
   = 引擎 f801 $79 首笔 ↔ GPGX f805 $77 首笔。③P19d §4.2 因果链
   全环节有数据支撑 → **判定成立**。
4. **任务 3（GPGX 行位实测）**：稳态链逐段同构表（P19e §2.2）——
   H-int#1 蹦床 GPGX **实测 l9**（锚 V206 → l9 读前；P18 §2.1
   "行位待 v16" 关闭）；等待环 l9-l15 两侧一致；VM 调用/H-int#2/
   H-int#3/闭链 pc 全部 ±4-6 对齐。**链首轮（f744/f745）行位结构性
   不可测**（首笔 HV 读 f766 > 链首轮；大编程首末笔 GPGX 行位永久
   缺口，如需周期级证据须 GPGX 源码补丁）。
5. **任务 4（大编程对照）**：链首轮 YM 写笔数 **158=158 逐笔同构**
   （首笔 YM0W 0027=00 / 末笔 YM0W 0028=F5 两侧一致）→ 分歧不在
   大编程本身。引擎笔间距：f738 YM0W_DATA 100 笔 l18-l192，正向
   间距中位 1 行 / 均值 2.07 行/笔（drain 段稀疏最大 28 行），密集段
   ≈1-1.5 行/笔 ≈488-732 周期（与 P18 ~560 周期/笔一致）。
6. **新发现**：①**稳态帧 H-int#3 路径分歧**——引擎
   `01@FFFFF0AA→C1@32DC→C0@3308`（f738）vs GPGX
   `01@FFFFF0B0→1FFF=01@FFFFF0C2→81@331A→81@3320`（f800），两侧
   走不同分支（通道完成状态驱动，与因果链一致；大链帧两侧仍同构）；
   ②**F501 探针缺口**——GPGX F501=00@230C（停止任务）1421 笔
   （≈每帧 1 笔），引擎链探针 WRAM 监控范围仅 $F50E-$F517
   （p17_chain_probe.rs L132）**不含 $F501** → 引擎侧行为未知
   （遗留：扩范围重采）。
7. **md-game 编译修复（P19d 遗留）**：TraceKind::HvRead 未在
   md-game/src/main.rs 的 trace match 覆盖 → E0004 编译失败
   （上轮 "cargo test --workspace 全绿" 口径实际不含 md-game）。
   本轮补 `TraceKind::HvRead => {}` 臂（纯平台壳，零语义），
   **cargo test --workspace 真全绿**：oracle 4+1 + 单元 91 +
   golden_frames_600 全过，**golden 第十二次基线不变**。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.x + stable 1.100.1 经
  **rsproxy**（`https://rsproxy.cn`）前台安装；本轮 TUNA/USTC/SJTU
  静态路径 404（名次与路径可用性按会话波动，**每次重测**）。
  路径口径：init 脚本 = `<base>/rustup-init.sh`；静态二进制 =
  `<base>/rustup/dist/x86_64-unknown-linux-gnu/rustup-init`；
  工具链清单 = `<base>/dist/channel-rust-stable.toml`。环境变量：
  `RUSTUP_DIST_SERVER=<base>` + `RUSTUP_UPDATE_ROOT=<base>/rustup`
  （**注意 init.sh 的 UPDATE_ROOT 不要再加一层 /rustup**，本轮曾因
  双层拼接 404）。**本轮安装位置 = `/home/z/my-project/.cargo` +
  `/home/z/my-project/.rustup`（持久化目录）**；若新会话目录仍在：
  `export PATH=/home/z/my-project/.cargo/bin:$PATH
  RUSTUP_HOME=/home/z/my-project/.rustup CARGO_HOME=/home/z/my-project/.cargo`
  即免重装；若被回收：按上口径重装（<2 分钟）。
- **cargo 源未配置镜像**（crates.io 直连可用，本轮全量编译成功）。
- **github 直连**：本轮成功（与上轮超时相反）；超时则用
  gh-proxy.com 前缀。
- **Python 依赖**：`capstone 5.0.7`、`lupa 2.7`（本轮重装，随会话
  回收需重装）。
- **GPGX 源码获取**：jsdelivr CDN
  （`https://cdn.jsdelivr.net/gh/ekeeke/Genesis-Plus-GX@master/core/<file>`）。
- **dump 现状**：`dump/v18/` **验收通过、本轮已消费**（events/
  frames/hv/z80 全部有效）。v17 留档（hv 列无效）。**当前无待用户
  dump 项**；下一轮若需 F501/周期级数据属引擎侧探针工作，非用户侧。
- **BizHawk gpgx64 回调结论（长期有效，P19d-1）**：M68K BUS 域读
  回调每次总线访问派发一次、addr=基地址、value=基地址首字节；本 ROM
  HV 区只读 $C00008 偶槽 = V 行号字节，H 计数不可经回调获取。
- **v18 hv 列语义（长期有效）**：事件行 hv = 事件时刻最近一次 HV
  读的 V 行号（跨帧保持，nil 时 "-"）；hv.csv = V 行号变化折叠
  （每帧 ~5.1 次）；每帧读形状 = l9-l15（pc …F034/F060，H-int#1
  等待环）+ l204-l206（pc …F0EC，尾等待环）。
- **GPGX 帧界口径（本轮新钉）**：BizHawk 帧界 ≈ V-int 后（l225），
  GPGX fN 帧 ≈ 引擎 f(N-10) l225 → f(N-9) l225（-10 相位段）；
  事件行归属按 BizHawk 帧号，链段跨帧属正常（对照时先按事件序
  对齐再锚行位）。
- **GPGX 调度/地址层/Z80 空间模型**：ADR-0040/41/42 口径不变
  （详见 P19d/P19c 报告与 handoff 第二十七轮 §4 存档）。
- **Z80 通道状态机（P19d 钉死 + 本轮结束路径实测）**：写点五处
  （$0079 主循环回显 / $01F7 冷启动 / $06A3 受理 / $046B 第二通道
  / $06F5 结束清零）+ 完成路径 $069D。**本轮 GPGX 侧实测 $06F5
  触发 ≥5 帧（$1FFC/$1FFD 双清零联动）；引擎侧 0 笔**。
- **引擎轨迹对口径**：debug 构建（dev profile）为权威口径；探针
  pc = 指令起始，GPGX 钩子 pc = 指令后属性（映射表 +4/+6/+8 见
  P19c §2.4）。
- **链探针 WRAM 监控范围（本轮新钉）**：p17_chain_probe.rs L132
  `sys.wram_watch = Some((0xF50E, 0xF517))` —— **$F500-$F50D 与
  $F518+ 不在内**（F501 缺口根因）；扩范围属引擎侧改动（探针纯
  诊断，golden 不变，改后跑全量回归验证）。
- **goldens**：ROM 查找 = `MD_RECOMP_ROM` 环境变量或 CARGO_MANIFEST_DIR
  相对 `../../../../../rom/md_yuyusfws.BIN`；重固化 =
  `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
  （**第十二次固化 = 当前基线；本轮全绿复验**）。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动
  恢复；遇 "No such file" 先 `ls`/`md5sum` 复核再重试。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 工作副本根（`rom/` ROM 副本（**打包排除**），
    `dump/v17/`（留档）+ **`dump/v18/`（本轮已消费）**，
    `project/md-recomp/` lua 脚本（v2-v18）+ Cargo 工作区，
    `skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；
    ROM 参数 `MD_RECOMP_ROM=/home/z/my-project/md-recomp/rom/md_yuyusfws.BIN`。
- **本轮新数据**：`verification/p19e-v18-rowbits-20261211/data/`
  （链首轮+稳态帧事件全序 / $F809 两侧对照 / $1FFC/$1FFD 联动时间线）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：f700 之前引擎与 GPGX VRAM/CRAM/VSRAM 逐字节一致 + Z80
RAM f720-f736 逐字节一致。**P19d §4.2 因果链本轮判定成立**：
流内容分叉（f755+）→ 通道完成条件不满足（引擎 $06F5/$069D 0 笔）
→ $1FFC 持续 $81 → 仲裁占位 → $77×176 压制/$79×32 派发 → $F809
命令流差 + f996 轮询分歧。GPGX 反向（通道完成 → 仲裁空闲 → $77×3
受理推进）复证。剩余分歧 = boot -4 + 校验和段 +4/+194 偏移累积率
归因（新增 -5 锚缩小窗口）+ ready 脉冲 -23（P11 口径）+ 稳态帧
H-int#3 路径分歧（本轮新钉，与因果链一致）。

0. **引擎 F501 探针扩范围（任务 5 收口，引擎侧，下轮首选）**：
   p17_chain_probe.rs `wram_watch` 扩至 (0xF500,0xF517) 或全
   $F500-$F5FF → 重采 1800 帧 → F501 写点行位 → 与 GPGX 1421 笔
   （≈每帧 1 笔 @230C 停止任务）对照。探针纯诊断，golden 应不变，
   改后跑 cargo test --workspace 验证。
1. **稳态帧 H-int#3 路径分歧（P19e §5.1）**：两侧分支条件与传导链
   核对（引擎 C1/C0@32DC/3308 vs GPGX 81/81@331A/3320）；引擎
   p19b_ctrl_trace 事件枚举可复用；确认分支输入 = $F50E bit6（VM
   运行态）的两侧差异（引擎 VM 门 bit6=1 vs GPGX =0？）→ 若确认
   则并入因果链（同一单点）。
2. **任务 6/7（偏移累积率归因）**：演化链已含 4 锚（-3/-10/-5/
   +193-194）；f733-f766 窗口 -10→-5 回摆 5 帧为最新窗口级解释
   候选（链首轮+稳态链启动段 VM 工作量差）；**绝对归因维持 GPGX
   周期级缺口**（候选不变：fill 计费差 2.0 vs 2.4 周期/字节 +
   DMA active 计费口径 9 字/行 vs 恒 4 周期/字）；如需周期级证据 →
   GPGX 源码补丁策略（与 H 计数缺口同类，评估工作量后再立项）。
3. **v18 链首轮行位结构性缺口（永久）**：首笔 HV 读 f766 > 链首轮
   f744/f745 → 大编程首末笔 GPGX 行位不可经 dump 获取；替代口径 =
   笔数同构（158=158）+ 事件结构同构（已交付）。若未来需要行位 →
   GPGX 源码补丁（同上）。
4. **f997/f1071 混写帧（可选，低优先）**：POLL 帧末口径内 $1FFB=00
   回显 vs 结束+冷启动混写；主结论不受影响；如需逐笔 → W_Z1FFB
   联动窗（events 已有 W_Z1FFB 数据）。
5. **ready 脉冲 -23**（116 vs 139）：协议相位或 busreq 窗口细节；
   P11 引擎锚定口径维持。
6. **FD/DD H/L 映射真机差异**（ADR-0034b）：维持 GPGX 观测口径。
7. **周期表延伸**（P8 遗留）：维持不动。
8. **fill 字节通道/长度口径**（ADR-0041 §三.1 有意保留）：本 ROM
   唯一 fill = f3 零值清零（观测等价）；未来 ROM 需补齐。
9. **Z80 直写 VDP 路径缺口**（ADR-0042 §四）：本 ROM 未用；未来
   ROM 使用则按 vdp_z80_w 口径补齐（新 ADR）。
10. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策。
11. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。
12. **v11/v12 dump 不在仓库**：历史包可回溯。
13. **H 计数缺口**（P19d-1）：维持；与第 2/3 条的源码补丁策略合并评估。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **环境恢复**：先查 `/home/z/my-project/.cargo` 是否仍在（本轮已
   装在持久化目录）——在则 export 三件套即用；不在则重测镜像速度
   后按 §4 口径重装 → `pip install capstone lupa` → 工具脚本均已
   入仓 → github 直连失败再用 gh-proxy.com 前缀。
1. **引擎 F501 探针扩范围**（§5.0）：改 wram_watch 范围 → 重采
   1800 帧（release 口径，`cargo run --release -p md-runtime
   --example p17_chain_probe -- <rom> 1800 <out_prefix>`）→
   F501 对照 GPGX 1421 笔 → cargo test --workspace 验证 golden
   不变。
2. **稳态帧 H-int#3 路径分歧核对**（§5.1）：p19b_ctrl_trace 重放
   f800 窗 + GPGX f800 D 组对照 → 确认分支输入 → 并入因果链文档。
3. **任务 6/7**：按 §5.2（引擎侧事件枚举就绪，GPGX 周期级缺口
   维持；源码补丁策略需用户决策后再立项）。
4. **每步验证**：cargo test --workspace（golden 第十二次 = 基线；
   哈希变 → MD_RECOMP_REGEN=1 重固化 + ADR）。
5. **收尾**：更新 docs/next-steps-P19.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v18/md_diag_v18_*` | **v18 dump（验收 15/15，本轮已消费）**|
| `dump/v18/README.md` | v18 目录状态（本轮更新）|
| `project/md-recomp/bizhawk_p17_z80rhythm_v18.lua` | v18 dump 脚本（当前版，无需重跑）|
| `verification/p19e-v18-rowbits-20261211/report.md` | **P19e 报告（行位实测 + 任务 2 定谳 + 因果链成立）** |
| `verification/p19e-.../data/v18_chain_f744_f745_f800_events.txt` | 链首轮 + 稳态帧事件全序（含 hv 行位） |
| `verification/p19e-.../data/v18_f809_vs_engine.csv` | $F809 命令流两侧对照（30 + 227 笔） |
| `verification/p19e-.../data/v18_z1ffc_z1ffd_timeline.csv` | $1FFC/$1FFD 联动时间线（26 变化点） |
| `verification/p19d-hv-census-20261211/report.md` | P19d 报告（回调语义 + 状态机写点全图 + $1FFC 对拍） |
| `verification/p19d-.../data/p19d_census_1800_hvread.csv` | 引擎 HV 读普查（156,903 行） |
| `verification/p19d-.../data/p19d_chain_1800_post42.csv` | 链探针当前构建重采（388,933 行） |
| `verification/p19c-vm-gate-20261211/report.md` | P19c 报告（VM 门机制 + 命令流/Z80 对拍） |
| `docs/adr/adr-0042-z80-1fff-ram-and-bank-port.md` | ADR-0042（accepted） |
| `docs/adr/adr-0041-vdp-port-addressing.md` | ADR-0041（accepted） |
| `docs/adr/adr-0040-clock-exact-master-accounting.md` | ADR-0040（accepted） |
| `docs/next-steps-P19.md` | **P19e 剩余工作序（本轮已更新）** |
| `crates/md-game/src/main.rs` | **本轮修复（HvRead match 臂补全）** |
| `crates/md-runtime/examples/p17_chain_probe.rs` | 链探针（**L132 wram_watch 范围 = 下轮改动点**） |
| `crates/md-runtime/examples/p19_hvread_census.rs` | HV 读普查探针 |
| `tools/dis68k.py`、`tools/z80dis.py` | 68k/Z80 反汇编 |

## 8. 交付物现状

- 本轮交付包（第二十八轮·P19e）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v18）+ verification 数据
  含 p11-p19e + dump/v17+v18 + 第十二次固化 m1 基线 + **P19e 三份
  对比数据** + md-game 编译修复；**不含 ROM**（约定）、不含
  `target/`、不含 `.git/`）。
- 上一包：第二十七轮（P19d）；更早各轮均留在 download/ 供回溯。
