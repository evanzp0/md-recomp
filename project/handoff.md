# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十九轮·P19f：F501 探针扩范围收口
> （停止任务两侧同构，P19e "引擎 0 笔"证伪为探针范围假象）+
> 稳态帧 H-int#3 分支定谳（反汇编钉死输入 = $F50E bit7 门，bit6
> 为输出）+ 分歧 era 级实装并入因果链（引擎相位 C busy 帧 47.6%
> / C1 连续段 846-1197 与 $77 压制窗 847-1196 重合；GPGX 相位 C
> C1=0）**）：本轮无需用户 dump（v18 已全量消费；引擎侧扩范围
> 重采自足）。用途：下一次会话/执行直接从本文档接续，无需重新
> 梳理上下文。阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态
> → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台
   安装；此步无需在任务完成报告中说明）。**本轮（第二十九轮）
   实测**：rsproxy 最快且唯一可用（256KB 片段实测 10.9 MB/s，
   rustup-init.sh 经 `<base>/rustup-init.sh` 直装成功——init 脚本
   与静态二进制两条路径本轮均通；TUNA/USTC/SJTU 的
   `rustup/dist/<arch>/rustup-init` 与 `/rustup/dist/...` 路径本轮
   **404**。镜像名次与路径可用性按会话波动，每次重测即可）。
   环境变量口径：`RUSTUP_DIST_SERVER=<base>` +
   `RUSTUP_UPDATE_ROOT=<base>/rustup`（init.sh 的 UPDATE_ROOT
   不要再加一层 /rustup，双层拼接曾 404）。stable 1.100.1 前台
   装毕；**本轮装在 `/home/z/.cargo` + `/home/z/.rustup`
   （沙箱 HOME 默认位置，会话回收后需重装，装到持久化目录亦可：
   `--cargo-home`/环境三件套见 §4）**。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，
   阅读 `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮 github
   **直连成功**（若超时用 gh-proxy.com 前缀，ghfast.top 无响应）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好
   Lua 脚本一并打包在产物中**。**本轮无待用户 dump 项**（v18 于
   P19e 验收 15/15，本轮 P19f 二次消费 F501/F50E era 对拍，全部
   结论来自引擎侧探针 + 已回传 dump；无新 lua 脚本，v18 脚本保持
   入包状态）。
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
| **P19f F501 收口 + H-int#3 分支定谳 + era 实装** | **已完成（无新 ADR；库零改动，探针纯诊断）** | `verification/p19f-f501-wramwatch-20261211/` |

**本轮（第二十九轮）核心成果**：

1. **探针扩范围重采**：p17_chain_probe.rs L132 `wram_watch`
   (0xF50E,0xF517)→**(0xF500,0xF5FF)**（纯诊断）→ 重采 1800 帧
   （f700-1799，release）= 455,964 行；与 P19d 样本共同范围
   （$F50E-$F517）**12,270 行逐行一致**（不含 seq；seq 因扩范围
   插入行错位属预期）+ 非 WRAMW kind 计数完全一致 → 重采确定性
   与引擎零语义改动双重复证。
2. **任务 5 收口（F501 停止任务）**：引擎 F501 = **876 笔/871 帧
   （79.2%）**，主写 pc=**002306** val=00 ×868；GPGX 主写
   pc=**00230C** val=00 ×1403/1421。pc 映射 **+6**（P19c §2.4 族）
   全成立（2334↔233A、45F4↔45FA、4694↔469A）；节奏 0.80 vs 0.79
   笔/帧 → **停止任务两侧同构、非分歧点**；P19e §5.2 "引擎 0 笔"
   证伪（范围假象）。
3. **era 级新证据**：引擎相位 C（f801-1197）F501 帧覆盖 **52.1%**
   vs GPGX 相位 C（f800-1000）**100%**；引擎卡死期闭链写
   00@3390 仅 **4.5%**（GPGX 00@3396 ~每帧）、闭链 40@3390 ×43
   （bit6 保持 1，GPGX 无此形态）；其余 era 引擎 F501 85-98%。
4. **任务 ② 定谳（H-int#3 分支）**：反汇编（`tools/dis68k.py`，
   留证 `p19f_disasm_32b0_33a0.txt`）钉死分支 = `0032D6 tst.w
   $F50E → bpl.b $3314` —— **分支输入 = $F50E bit7（通道门）**
   入口值；**bit6 是输出**（busy 路径 bset#6 置 1 / idle 路径
   bclr#6 清 0），修正 P19e §5.1 bit6-输入假说方向。busy 路径
   （C1@32DC→C0@3308）**不含** YM 轮询尾段/任务调度（F501 写）/门
   释放（3390）→ 引擎卡死期 F501 覆盖下降与闭链写消失的代码级
   根因。
5. **era 级分歧实装并入因果链**：引擎相位 C busy(C1) 帧
   **47.6%**（连续段 **846-1197** 与引擎 $77 压制窗 **847-1196**
   重合，±1 帧为 V-int 帧界归属差；另有 800-822/828-839 短段与
   1200-1362 过渡重 VM 短段）；GPGX 相位 C **C1 帧 = 0**（全程仅
   链首轮 f744 一帧）。链首轮两侧同走 busy（引 f738 (81,C1,C0) ↔
   GPGX f744 (80,81,C1,C0)）→ P18 大链帧同构复证；稳态 idle 形态
   引 (01,81,81,80) ×615 ↔ GPGX (00,01,81,81,80) ×674 帧内同构
   （GPGX 帧首 00 = 上帧闭链写跨帧归属）。**判定：H-int#3 分歧 =
   因果链同一单点（通道完成条件）的下游症状，无新增独立分歧源。**
6. **任务 6/7 维护**：偏移演化链 4 锚不变（-3/-10/-5/+193-194）；
   本轮 busy 路径 era 实装为 "-10→-5 回摆"提供机制级支撑（busy
   跳过 idle 尾段 → 链内工作量前移）；**绝对归因维持 GPGX 周期级
   缺口**（候选不变），源码补丁策略需用户决策后立项。
7. **基线**：cargo test --workspace 全绿（oracle 4+1 + 单元 91 +
   golden_frames_600），**golden 第十二次基线不变**。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.3 + stable 1.100.1 经
  **rsproxy**（`https://rsproxy.cn`）前台安装；本轮 TUNA/USTC/
  SJTU 相关静态路径 404（名次与路径可用性按会话波动，**每次
  重测**）。路径口径：init 脚本 = `<base>/rustup-init.sh`（本轮
  直装成功）；静态二进制 =
  `<base>/rustup/dist/x86_64-unknown-linux-gnu/rustup-init`。
  环境变量：`RUSTUP_DIST_SERVER=<base>` +
  `RUSTUP_UPDATE_ROOT=<base>/rustup`（UPDATE_ROOT 不要双层拼接）。
  **本轮安装位置 = `/home/z/.cargo` + `/home/z/.rustup`（HOME
  默认，随会话回收）**；若新会话 `/home/z/my-project/.cargo` 仍在
  （历史轮次位置）：`export PATH=/home/z/my-project/.cargo/bin:
  $PATH RUSTUP_HOME=/home/z/my-project/.rustup
  CARGO_HOME=/home/z/my-project/.cargo` 即免重装；两处都没有则
  重测镜像后按上口径重装（<2 分钟）。
- **cargo 源未配置镜像**（crates.io 直连可用，本轮全量编译两次
  成功：release 1m52s + dev 测试构建）。
- **github 直连**：本轮成功；超时则用 gh-proxy.com 前缀。
- **Python 依赖**：`capstone 5.0.7`、`lupa 2.7`（本轮重装，随会话
  回收需重装）。
- **GPGX 源码获取**：jsdelivr CDN
  （`https://cdn.jsdelivr.net/gh/ekeeke/Genesis-Plus-GX@master/core/<file>`）。
- **dump 现状**：`dump/v18/` **验收 15/15（P19e §1），P19e +
  P19f 两轮已消费**（events/frames/hv/z80 全部有效）。v17 留档
  （hv 列无效）。**当前无待用户 dump 项**；下一轮可选项见 §5.1
  （引擎侧探针工作，非用户侧）。
- **BizHawk gpgx64 回调结论（长期有效，P19d-1）**：M68K BUS 域读
  回调每次总线访问派发一次、addr=基地址、value=基地址首字节；
  本 ROM HV 区只读 $C00008 偶槽 = V 行号字节，H 计数不可经回调
  获取。
- **v18 hv 列语义（长期有效）**：事件行 hv = 事件时刻最近一次 HV
  读的 V 行号（跨帧保持，nil 时 "-"）；hv.csv = V 行号变化折叠；
  每帧读形状 = l9-l15 + l204-l206 两等待环。
- **GPGX 帧界口径（长期有效）**：BizHawk 帧界 ≈ V-int 后（l225），
  GPGX fN 帧 ≈ 引擎 f(N-10) l225 → f(N-9) l225（-10 相位段）；事件
  行归属按 BizHawk 帧号，链段跨帧属正常（本轮 GPGX 帧首 00 =
  上帧闭链写即此口径）。
- **H-int#3 分支口径（本轮新钉）**：分支点 $32D6 `tst.w $F50E`→
  `bpl.b $3314`；输入 = **$F50E bit7（通道门）入口值**，bit6 =
  输出（busy 置 1 / idle 清 0）。busy 路径 = bset#6→busreq→
  $F807 判定→bclr#0（C1/C0 @32DC/3308）；idle 路径 = bset#7+
  bclr#6→YM 轮询→$F500 bit0 判定→任务调度（F501 @2306）→
  释放门 00@3390。写者 pc 映射引擎→GPGX 恒 **+6**（F0AA↔F0B0、
  32DC↔32E2、3308↔330E、3314↔331A、331A↔3320、3354↔335A、
  3390↔3396、2306↔230C）。
- **Z80 通道状态机（P19d 钉死 + P19e 结束路径实测）**：写点五处
  （$0079 主循环回显 / $01F7 冷启动 / $06A3 受理 / $046B 第二通道
  / $06F5 结束清零）+ 完成路径 $069D。GPGX $06F5 触发 ≥5 帧
  （$1FFC/$1FFD 双清零联动）；引擎侧 0 笔（1800 帧）。
- **引擎轨迹对口径**：debug 构建（dev profile）为权威口径；探针
  pc = 指令起始，GPGX 钩子 pc = 指令后属性（映射 +4/+6/+8，
  本轮 F50E/F501 族实测恒 +6）。
- **链探针 WRAM 监控范围（本轮已扩）**：p17_chain_probe.rs L132
  `sys.wram_watch = Some((0xF500, 0xF5FF))` —— $F500-$F5FF 全段
  （P17-P19e 为 $F50E-$F517）。**F501 缺口已收口**；重采命令 =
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
    `dump/v18/`（两轮已消费；**当前 GitHub 树 dump/ 仅含 v18**，
    v17 留档只在第二十七/二十八轮历史包中，hv 列无效已被 v18
    取代，后续工作不依赖），
    `project/md-recomp/` lua 脚本（v2-v18）+ Cargo 工作区，
    `skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；
    ROM 参数 `MD_RECOMP_ROM=/home/z/my-project/md-recomp/rom/
    md_yuyusfws.BIN`。
- **本轮新数据**：`verification/p19f-f501-wramwatch-20261211/data/`
  （扩范围重采 455,964 行 / 逐帧分类表 / F50E 形态 top20 / 写者
  映射全表 / GPGX era 摘要 / 分支反汇编留证）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：f700 之前引擎与 GPGX VRAM/CRAM/VSRAM 逐字节一致 + Z80
RAM f720-f736 逐字节一致。**因果链（P19e §3.3 成立）+ 本轮下游
era 实装**：流内容分叉（f755+）→ 通道完成条件不满足（引擎
$06F5/$069D 0 笔）→ $1FFC 持续 $81 → 仲裁占位 → $77×176 压制/
$79×32 派发 → H-int#3 入口门 bit7=1 → 引擎走 busy 路径 ×352 帧
（GPGX idle ×0）→ F501 覆盖 52.1%（GPGX 100%）+ 闭链写消失
（4.5% vs ~每帧）→ $F809 命令流差 + f996 轮询分歧。剩余分歧 =
boot -4 + 校验和段 +4/+194 偏移累积率归因 + ready 脉冲 -23（P11
口径）。

0. **门 bit7 全时间线对拍（可选，下轮首选）**：枚举 $F50E bit7 的
   全部置位/清零写点（3314 bset#7 / $79→$81 门写 ×32 / 3390 释放）
   做两侧逐帧对拍 → 精化 $79 ×32（f801-f1193）与 GPGX $77 受理
   （f805/f841/f1748）的分叉窗帧界。数据就绪：本轮逐帧分类表
   `p19f_perframe_f501_h3path.csv` + v18 events。
1. **任务 6/7（偏移累积率归因）**：演化链 4 锚维持；**绝对归因
   维持 GPGX 周期级缺口**（候选不变：fill 计费差 2.0 vs 2.4 周期/
   字节 + DMA active 计费口径 9 字/行 vs 恒 4 周期/字）；如需
   周期级证据 → GPGX 源码补丁策略（与 H 计数缺口同类，**需用户
   决策后再立项**）。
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

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **环境恢复**：先查 `/home/z/.cargo` 或 `/home/z/my-project/.cargo`
   是否仍在——在则 export 对应三件套即用；不在则重测镜像速度后
   按 §4 口径重装 → `pip install capstone lupa` → 工具脚本均已
   入仓 → github 直连失败再用 gh-proxy.com 前缀。
1. **门 bit7 全时间线对拍**（§5.0，可选）：从
   `p19f_perframe_f501_h3path.csv` + v18 events 枚举 bit7 写点
   两侧对拍 → 精化分叉窗；如需新引擎数据可用链探针重采
   （命令见 §4）。
2. **任务 6/7**：按 §5.1（引擎侧事件枚举就绪，GPGX 周期级缺口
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
| `dump/v18/md_diag_v18_*` | **v18 dump（验收 15/15，P19e+P19f 两轮已消费）**|
| `dump/v18/README.md` | v18 目录状态（本轮更新）|
| `project/md-recomp/bizhawk_p17_z80rhythm_v18.lua` | v18 dump 脚本（当前版，无需重跑）|
| `verification/p19f-f501-wramwatch-20261211/report.md` | **P19f 报告（F501 收口 + H-int#3 定谳 + era 实装）** |
| `verification/p19f-.../data/p19f_chain_1800_f500f5ff.csv` | 扩范围链探针重采（455,964 行） |
| `verification/p19f-.../data/p19f_perframe_f501_h3path.csv` | 逐帧分类表（路径/F501/闭链/GRANT/YM） |
| `verification/p19f-.../data/p19f_disasm_32b0_33a0.txt` | 分支反汇编留证（bit7 门语义） |
| `verification/p19e-v18-rowbits-20261211/report.md` | P19e 报告（行位实测 + 任务 2 定谳 + 因果链成立） |
| `verification/p19d-hv-census-20261211/report.md` | P19d 报告（回调语义 + 状态机写点全图） |
| `docs/adr/adr-0042-z80-1fff-ram-and-bank-port.md` | ADR-0042（accepted） |
| `docs/adr/adr-0041-vdp-port-addressing.md` | ADR-0041（accepted） |
| `docs/adr/adr-0040-clock-exact-master-accounting.md` | ADR-0040（accepted） |
| `docs/next-steps-P19.md` | **P19f 剩余工作序（本轮已更新）** |
| `crates/md-runtime/examples/p17_chain_probe.rs` | 链探针（**L132 wram_watch 已扩至 $F500-$F5FF**） |
| `crates/md-runtime/examples/p19_hvread_census.rs` | HV 读普查探针 |
| `tools/dis68k.py`、`tools/z80dis.py` | 68k/Z80 反汇编 |

## 8. 交付物现状

- 本轮交付包（第二十九轮·P19f）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v18）+ verification 数据
  含 p11-p19f + dump/v17+v18 + 第十二次固化 m1 基线 + **P19f 五份
  分析数据** + 探针扩范围改动；**不含 ROM**（约定）、不含
  `target/`、不含 `.git/`）。
- 上一包：第二十八轮（P19e）；更早各轮均留在 download/ 供回溯。
