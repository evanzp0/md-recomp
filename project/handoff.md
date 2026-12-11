# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-11（**第二十六轮·P19c 引擎侧：VM 门参数写者定位 +
> $F809 命令流对拍 + Z80 RAM 对拍（ADR-0042）**：本轮以 handoff §6.2
> "v16 到位前先做引擎侧"为入口完成 P19c 任务 2 引擎侧全部内容，并
> 超额完成命令流两侧对拍与 Z80 RAM 逐帧对拍：①VM 门字节 = ROM 静态
> 描述符表 $380A8[cmd-6].+5，命令号由 5 槽优先级扫描器写 $F809，GPGX
> 门字节 100% = 命令流 + 查表（$7C×5→41×5 等全吻合）；②分歧定性升级
> = **$F809 命令流差**（引擎 $79×32+$77×176 vs GPGX $79×0+$77×3，
> 上游 = 5 槽队列生产/消费节律，非 68k 语义错）；③Z80 RAM 44 帧对拍
> f720-f736 逐字节一致，f737+ 差异 = 相位伪象 + 缓冲区内容差（最优
> shift 7-8 残差 9-61 字节，f755+ 实质分叉）；④ADR-0042：Z80 $1FFF
> 普通 RAM 化 + bank 口收紧 $6000-$60FF（GPGX 源码证据，零行为影响，
> golden 第十二次哈希不变）；⑤**v16 的 hv 列检验无效（恒 FFFF，根因
> = M68K BUS 域对 VDP 区 open-bus 0xFF）——修复脚本 v17 已入包，
> 行位类分析（任务 3/4/5/6）必须以 v17 重捕获为准**。
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**本轮（第二十六轮）实测**：有效
   路径口径下 **Aliyun 最快（rustup-init 前 5MB 采样 17.89 MB/s）**，
   ustc 6.81、tuna 5.05、sjtu 4.74、nju 3.68 MB/s，bfsu 404 无效。
   注意：各镜像 rustup-init 路径带两层 `rustup/`（
   `<base>/rustup/dist/<arch>/rustup-init`），`<base>/dist/...` 404
   ——测镜像必须用有效路径（沿用第二十五轮结论）。rustup 1.29.0 +
   stable 1.96.0 前台装毕（`RUSTUP_DIST_SERVER=<base>` +
   `RUSTUP_UPDATE_ROOT=<base>/rustup`；默认 ~/.cargo，非持久化，
   新会话按 §6 第 1 步重装）。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   `README.md`（五阶段计划 + 里程碑 M0-M5）。本轮全新克隆成功。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**。**P19c 必需用户 dump**：v16 已被检验无效
   （恒 FFFF），本轮修复版 **v17**（`project/md-recomp/
   bizhawk_p17_z80rhythm_v17.lua`）随包，待用户运行重捕获。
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
| **P19c 引擎侧：VM 门写者定位 + 命令流/Z80 对拍** | **已完成（ADR-0042，零行为影响）** | `verification/p19c-vm-gate-20261211/` |

**本轮（第二十六轮）核心成果**：

1. **VM 门机制全解**：门字节 [A0+5] = ROM 静态描述符表
   `$380A8[cmd-6].+5`（8 字节/项：+0/+1 参数表指针、+2/+3 索引
   andi $7FFF、+5 门标志 bit0/5/6/7、+6 辅助标志）；命令号 = 通道号，
   由 5 槽优先级扫描器（037C50，andi $7F 比较、胜者写 $F809）从待
   处理队列取；bit0=1 路径做优先级仲裁（[A0+5]&C0 vs Z80 三通道
   $A01FFC/F87/FA7 的 &C0，输者不写）。门写者三处两侧 pc 对齐
   （03770A↔037710、037F88↔037F90、038038↔038040）。
2. **GPGX 门字节 100% 解释闭环**：$7C×5→41×5、$76×7+$77×3+$74×2→
   01×12、$23/$24/$0E/$0F/$16→01×5、$4C/$30/$11→C1×3，全部 = 命令 +
   ROM 表，零语义歧义。
3. **分歧定性升级（任务 2 引擎侧结论）**："引擎 $81/$C1 vs GPGX
   $41/$01"实为 **$F809 命令流差**：相位 C（f794-f1196）引擎派发
   $79×32（→$81）+ $77×176（被仲裁压制），GPGX $79×0 + $77×3 且
   f996 起转 00 停止轮询（至 f1668）；上游 = 5 槽队列生产/消费节律
   差，与 P18"闭链 V-int VM 工作量引擎 37 行 vs GPGX ~0"同源。
   引擎 68k 语义无错（门字节 = ROM 常量忠实搬运）。
4. **相位 D/E 收敛**：C1/01/41 序列两侧值一致、恒定 +194 帧偏移
   （f1458↔f1264、f1532↔f1338、f1646↔f1452 等）→ 内容已收敛，
   剩余 = 时序漂移累积率解释（任务 5/6 范围）。
5. **Z80 RAM 对拍（44 帧 ×8KB）**：f720-f736 **逐字节一致**（两条
   Z80 解释器同态可信）；f737 分歧 = -6 相位 + 帧末采样伪象（$1FFF，
   写者 0006B6/0006F4 ↔ 0006BE/0006FC 同构）；f738-f754 $0C00-$0DFF
   缓冲区最优 shift=7-8、残差 9-61 字节；f755+（f800/f900/f1200）
   偏移模型失效，差异 195-546 字节 = 流内容实质分叉。
6. **ADR-0042（accepted）**：Z80 $1FFF = 普通 RAM（废除 ADR-0016
   bank 副作用；GPGX memz80.c：$0000-$3FFF 全部 zram，bank 唯一入口
   $6000-$60FF gen_zbank_w；gen_zbank_w 的 23-bit 串行右移与引擎
   ADR-0034 9-bit 模型算术等价 → ADR-0034 保持）；bank 写入范围由
   (0x6000..0x7F11) 收紧至 $6000..=$60FF。**零行为影响**：golden
   第十二次哈希不变 + p19c 探针 1800 帧 4 CSV md5 一致；单元测试
   test_ed_ld_hl_nn_and_bank 按 ADR-0042 更新。
7. **v16 hv 列无效根因定位 + v17 修复脚本**：M68K BUS 内存域对 VDP
   寄存器区 read_u8 返回 open-bus 0xFF → hv 恒 FFFF（mbus_peek_ram=N
   同源佐证）；on_hv_read 丢弃回调真实读值。v17（入包）：8 个 HV
   镜像读钩（$C00008-$C0000F，偶槽=V/奇槽=H）+ 回调真实值组装 +
   hv 列 = 最近真实总线读 + 行折叠 hv.csv + hvcb_first/hvcb_final
   诊断 INFO 行；lupa 语法校验通过。
8. **新探针/引擎设施**：TraceKind::MailboxWrite（68k 写 $A01F00-
   $A01FFF 全量留痕，纯诊断）、System::wram_watch_b（第二 WRAM 监视
   区间）、探针 p19c_vm_gate（邮箱×2/命令流/WRAM 别名/Z80 快照 ×44）。
9. **p19b 注释口径修正**：$A01FFB 写走 Z80 窗口（zram）而非 WRAM
   别名；p19b mailbox.csv 实为 $FF1Fxx 别名写（本轮 wramalias.csv
   256 笔独立事件）。

## 4. 环境状态（下次执行必读）

- **镜像/工具链（本轮实测）**：rustup 1.29.0 + stable 1.96.0 经
  **Aliyun**（`https://mirrors.aliyun.com/rustup`，init 路径
  `/rustup/dist/x86_64-unknown-linux-gnu/rustup-init`，工具链清单
  `/dist/channel-rust-stable.toml`，stable = 1.96.0）前台安装。装在
  默认 `~/.cargo`/`~/.rustup`（**沙盒回收后不持久**，新会话重装，
  全程 <2 分钟）。cargo 源未配置镜像（crates.io 直连可用；如需镜像
  用 `sparse+https://rsproxy.cn/index/`）。
- **Python 依赖**：`capstone 5.0.7`（dis68k.py）、`lupa 2.7` 已装
  （lupa 兼作 Lua 脚本语法校验器）。
- **GPGX 源码获取**：github 直连本轮超时；jsdelivr CDN 可用
  （`https://cdn.jsdelivr.net/gh/ekeeke/Genesis-Plus-GX@master/core/<file>`，
  文件树 = `data.jsdelivr.com/v1/packages/gh/ekeeke/...`）。本轮已核
  memz80.c/mem68k.c/genesis.c。
- **dump 现状**：`dump/v13/`（五帧全量）+ `dump/v15/`（events 44710/
  frames 3601/z80 ×45）+ `dump/v16/`（events/frames/z80 快照有效，
  **hv 列全部无效恒 FFFF，不得消费 hv**；本轮已消费其 events/frames
  有效列与 z80 快照）。**P19c 行位分析必须 v17 重捕获**（验收：
  hv 列随行变化 + hvcb_first INFO 行）。
- **BizHawk gpgx64 回调结论（长期有效）**：MemoryCallbackSystem 白名单
  = `["M68K BUS"]`；Z80 访存无埋点 → Lua 只能对 M68K BUS 域挂回调；
  **M68K BUS 域对 VDP 寄存器区 peek = open-bus 0xFF**（本轮新钉死，
  HV 只能从读钩回调值取）。
- **GPGX 调度模型（长期有效）**：`m68k_run(deadline)` +
  `z80_run(MCYCLES_PER_LINE=3420)`；cz80 周期表预乘 15；zstate==1 才跑
  Z80。ADR-0040 后两 CPU 记账与 GPGX 精确同构。
- **GPGX VDP 地址层模型（长期有效，ADR-0041）**：控制字两阶段；
  `addr += reg[15]` 字节；目标 = code&0x0F（写 01=VRAM/03=CRAM/05=
  VSRAM）；DMA 源 = (reg23<<17)|((reg22<<8|reg21)<<1)，类型 = reg23>>6；
  计费 VBLANK 102 字/行 / active 9 字/行 / fill 203 字节/行（引擎维持
  4 周期/字 + fill 2 周期/字节，ADR-0029/P16）。
- **GPGX Z80 空间模型（本轮钉死，长期有效）**：$0000-$3FFF = zram 8K
  镜像（**$1FFF 无 bank 副作用**，ADR-0042）；$6000-$60FF = bank 串行
  口（gen_zbank_w，23-bit 地址右移，与引擎 9-bit 等价）；$7F00-$7FFF =
  Z80 侧 VDP 请求路径（引擎暂以忽略+$7F11-$7F1F PSG 直通近似，本 ROM
  未用 Z80 直写 VDP）；$8000-$FFFF = zbank|addr&0x7FFF（32K 窗口）；
  68k→Z80 窗口 $A00000-$A01FFF → zram[addr&0x1FFF]（$A01FFF 字节写
  正常落地）。
- **引擎轨迹对口径**：debug 构建（dev profile）为权威口径（release 仅
  大帧数对拍提速，两者确定性一致；本轮探针数据 release 生成，内容类
  分析不受影响）。
- **探针 pc 口径**：引擎探针 pc = 指令起始；GPGX 钩子 pc = 指令后属性
  （本轮实测映射：03770A↔037710(+6)、037F88↔037F90(+8)、038038↔
  038040(+8)、002E6C↔002E74(+8)、0006B6↔0006BE(+8)）。
- **GPGX v15 采样口径（长期有效）**：frames.csv 为 VE/VS 双相位行
  （3601 行 = 1800 帧 × 2 + 头），里程碑/锚点分析必须按 phase=VS
  过滤后取帧号；VS 采样 ≈ 事件帧 +1。
- **语义备忘（ADR-0027~0042）**：
  - ADR-0042（本轮）：Z80 $1FFF 普通 RAM + bank 口 $6000-$60FF；
  - ADR-0041：VDP 端口地址层 GPGX 同构（保持）；一切 VRAM/CRAM/VSRAM
    内容类对比必须用 ADR-0041 后构建；
  - ADR-0040 双 CPU 主时钟精确记账（保持）；ADR-0039 busreq 授予期
    不积账（保持）；ADR-0027 H-int 模型（保持）；
  - 链每帧开闭（f50x_writers 钉死）：$2EE4 写 F50E=80（开）→ $2F6E
    清（闭），逐帧循环。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动
  恢复；遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 工作副本根（`rom/` ROM 副本（**打包排除**），
    `dump/v12+v13+v15+v16/`（v16 仅 events/frames/z80 有效，hv 无效），
    `project/md-recomp/` lua 脚本（v2-v16 + **v17**）+ Cargo 工作区，
    `skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM
    参数相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角），
    或 `MD_RECOMP_ROM=/home/z/my-project/md-recomp/rom/md_yuyusfws.BIN`。
- **本轮新工具**：`crates/md-runtime/examples/p19c_vm_gate.rs`（用法
  `cargo run --release -p md-runtime --example p19c_vm_gate -- <rom>
  <frames> <out_prefix>`，输出 mailbox68/mailboxz80/wramalias/f809
  CSV + z80_fNNNN.bin 快照）。
- goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
  相对 `../../../../../rom/md_yuyusfws.BIN`；重固化 =
  `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
  （**第十二次固化 = 当前基线，ADR-0042 后哈希不变已验证**）。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：f700 之前引擎与 GPGX VRAM/CRAM/VSRAM 逐字节一致 + Z80 RAM
f720-f736 逐字节一致；剩余分歧 = boot -4 + 校验和段 +4/+194 偏移
（时序漂移累积率，待归因）+ ready 脉冲 -23（P11 口径）+ f738+
Z80 缓冲区/tile 流内容差（**头号嫌疑已从"$1FFB/$1FFC 门参数值差"升级
为"$F809 命令流差 → 5 槽队列生产/消费节律差"**）+ 任务 3/4/5/6 待
v17。P19c 报告 §3/§4 为当前权威口径。

0. **v17 dump（用户侧，P19c 全部行位任务的主前置）**：跑
   `project/md-recomp/bizhawk_p17_z80rhythm_v17.lua`（只挂此一个脚本，
   不暂停/不步进/不拖动，跑满 f=0..1800 自动停止，约 5-15 分钟）。
   预期：钩子 成功=57 失败=0（v16 50 钩 - R_C00008 + 8 HV 镜像钩）、
   INFO 行 hvpk=Y + **hvcb_first= 参数行** + 结束 hvcb_final=Y 且
   mirrors= 计数非全 0，**events/frames hv 列随行变化非恒 FFFF**。
   先删旧 md_diag_v9_*…v16_* 文件再跑，回传全部 `md_diag_v17_*`。
   若 hvcb_first 显示 val=nil：把 Lua Console 的 [HV] 行 + [域清单]
   行发回（需换钩子策略，无需改脚本）。
1. **$F809 队列差归因（任务 2 下半场，v17 后置）**：引擎 5 槽队列
   $77×176 重请求 vs GPGX $77×3 的分叉点定位（通道 $77 完成状态：
   Z80 侧状态字节 vs 68k 入队条件），收敛 P18 结论②（闭链 VM 工作
   量差）。引擎侧可先行：对 mailboxz80.csv 的 zpc=06A6/01FA 写序列
   做 Z80 反汇编（tools/z80dis.py），钉死通道状态机写点。
2. **GPGX 行位实测（任务 3，v17 后置）**：hv 列钉死链首 H-int#1
   bootstrap 行位、大编程首末笔行位、闭链 VM 各任务行位 → 修正
   P18 §2.1 表。
3. **大编程节奏差审计（任务 4，v17 后置）**：p17_chain_probe 当前
   构建（ADR-0041/0042 后）重采 + v17 笔间距对照。
4. **闭链 VM 对齐（任务 5）+ 校验和段 +4/+194 归因（任务 6）**：
   注意本轮已证相位 D/E 两侧内容收敛（恒定 +194 偏移），归因只需
   解释"偏移累积率"（boot -4 + 校验和段 +5 + 后续漂移的组成）。
5. **boot -4 归因（任务 7）**：候选不变 = fill 计费差（2.0 vs 2.4
   周期/字节）+ DMA active 计费口径（9 字/行 vs 恒 4 周期/字）；
   引擎侧事件枚举已就绪（p19b_ctrl_trace），GPGX 侧需 v17 行位。
6. **ready 脉冲 -23**（116 vs 139）：协议相位或 busreq 窗口细节；
   P11 引擎锚定口径维持。
7. **FD/DD H/L 映射真机差异**（ADR-0034b）：维持 GPGX 观测口径。
8. **周期表延伸**（P8 遗留）：维持不动。
9. **fill 字节通道/长度口径**（ADR-0041 §三.1 有意保留）：本 ROM 唯一
   fill = f3 零值清零（观测等价）；未来 ROM 需补齐 GPGX 口径。
10. **Z80 直写 VDP 路径缺口（本轮新记录，ADR-0042 §四）**：GPGX
    $7F00-$7FFF = Z80 侧 VDP 请求路径，引擎 $7F00-$7F10 写忽略 +
    $7F11-$7F1F PSG 直通。本 ROM 未用（观测零笔）；未来 ROM 使用则需
    按 vdp_z80_w 口径补齐（新 ADR）。
11. **$6100-$7F10 写对引擎的影响已消除**（ADR-0042 收紧）：无遗留。
12. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策。
13. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。
14. **v11/v12 dump 不在本轮仓库**：历史包可回溯；如需 v12 口径复测
    （P17 基准），从用户侧历史包取回。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

0. **环境恢复**：重装 rustup（本轮最快 = **Aliyun**，见 §4；init 路径
   `<base>/rustup/dist/<arch>/rustup-init`，装毕 `source
   $HOME/.cargo/env`）→ `pip install capstone lupa` → 工具脚本均已入仓。
1. **用户侧前置（P19c 全部行位任务必需）**：按 §5.0 运行 v17 并回传
   `md_diag_v17_*` 全部文件（先删旧版本遗留文件）。
2. **v17 有效性验收**：hv 列随行变化（非恒 FFFF）+ hvcb_first 行 +
   hvcb_final=Y；不通过 → 按 §5.0 把 Console 行发回。
3. **任务 3（GPGX 行位实测）**：v17 hv 列 → 链首/大编程/闭链 VM 行位
   → 修正 P18 §2.1 表。
4. **任务 2 下半场（$F809 队列差归因）**：v17 行位 + 引擎
   p19c_vm_gate/p17_chain_probe 对齐，钉死 $77 重请求分叉点。
5. **任务 4/5/6/7**：按 §5.3-5.5 逐项（全部 v17 后置）。
6. **每步验证**：cargo test --workspace（golden 第十二次 = 基线；
   哈希变 → MD_RECOMP_REGEN=1 重固化 + ADR）。
7. **收尾**：更新 docs/next-steps-P19.md/handoff.md → 清理临时文件
   → 重新打包 `md-recomp/` 为 tar.gz（**不含 rom/、target/、.git/**）→
   发送下载 → **CHAT 中详细描述本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `dump/v15/md_diag_v15_*` | v15 dump（P18/P19a 已消费）|
| `dump/v16/md_diag_v16_*` | v16 dump（events/frames/z80 有效；**hv 列无效**）|
| `dump/v13/md_diag_v13_*` | v13 dump（P19b 五帧 VRAM 对拍基准）|
| `project/md-recomp/bizhawk_p17_z80rhythm_v17.lua` | **v17 dump 脚本（P19c 主前置，HV 真实捕获，待用户运行）**|
| `verification/p19c-vm-gate-20261211/report.md` | **P19c 引擎侧报告（VM 门机制 + 命令流/Z80 对拍）** |
| `verification/p19c-vm-gate-20261211/data/` | 探针数据（mailbox68/mailboxz80/f809/wramalias CSV + Z80 快照 ×44）|
| `verification/p19b-vdp-port-addressing-20261211/report.md` | P19b 报告（地址层修复 + 五帧对拍） |
| `verification/p18-clock-tail-20261211/report.md` | P18 报告（链结构同构 + 时钟 -10） |
| `docs/adr/adr-0042-z80-1fff-ram-and-bank-port.md` | **本轮决策（accepted，零行为影响）** |
| `docs/adr/adr-0041-vdp-port-addressing.md` | P19b 决策（accepted） |
| `docs/adr/adr-0040-clock-exact-master-accounting.md` | P19a 决策（accepted） |
| `docs/next-steps-P19.md` | **P19c 剩余工作序（本轮已更新）** |
| `crates/md-runtime/src/z80.rs` | **ADR-0042 修复本体（本轮改动）** |
| `crates/md-runtime/src/system.rs` | MailboxWrite + wram_watch_b（本轮改动）|
| `crates/md-runtime/examples/p19c_vm_gate.rs` | 本轮新探针 |
| `crates/md-runtime/examples/p19b_dma_regs.rs`、`p19b_ctrl_trace.rs` | P19b 探针（沿用）|
| `tools/dis68k.py`、`tools/z80dis.py` | 68k/Z80 反汇编 |

## 8. 交付物现状

- 本轮交付包（第二十六轮·P19c 引擎侧）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v16 + **v17**）+ verification 数据
  含 p11-p19c + dump/v12+v13+v15+v16 + 第十二次固化 m1 基线 +
  ADR-0042 + 新探针 + **v17 dump 脚本（P19c 主前置）**；**不含 ROM**
  （约定）、不含 `target/`、不含 `.git/`）。
- 上一包：第二十五轮（P19b）；更早各轮均留在 download/ 供回溯。
