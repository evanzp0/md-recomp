# handoff.md — md-recomp 任务交接文档

> 生成日期：2026-12-10（**第十五轮·修正轮**：用户实测 v8 dump 脚本加载
> 即崩（line 69 `registerread` nil）→ 根因 = v8 误用 BizHawk 2.11.1 已
> 删除的旧 API，另修复写回调签名、262×帧语义两处潜伏缺陷与 v7 遗留
> pick_outdir 探针缺陷 → 产出 **v9.0**，lupa 模拟 BizHawk API 端到端
> 冒烟 27 项断言全绿。P11 技术状态不变（第十四轮：$1FFD 解除链钉死 +
> ADR-0034 双修复（bank 串行协议 + FD 寻址映射）；音乐命令流恢复、
> e0722↔f0733 逐字节 0 差异；验收 21.7% < 90%，P12 继续））｜
> 用途：下一次会话/执行直接从本文档接续，无需重新梳理上下文。
> 阅读顺序：先读 §1 确认原始约束 → §4 确认环境状态 → §6 按操作序列执行。

---

## 1. 任务来源：用户原始指令（必须遵守）

1. 找到速度最快的镜像，并通过该镜像**前台**安装 rustup（别后台安装；
   此步无需在任务完成报告中说明）。**镜像复测结论（第十四轮复测）：
   aliyun 最快可用**（9.2 MB/s，tuna 8.4、ustc 3.3、sjtu 重定向残页）；
   装法：`curl -sSf https://sh.rustup.rs -o /tmp/rustup-init.sh`（不要
   管道进 shell），再以
   `RUSTUP_DIST_SERVER=https://mirrors.aliyun.com/rustup
   RUSTUP_UPDATE_ROOT=https://mirrors.aliyun.com/rustup/rustup`
   执行 `sh /tmp/rustup-init.sh -y --default-toolchain stable --profile
   minimal`。装完 `. "$HOME/.cargo/env"`。
2. `git clone --depth 1 https://github.com/evanzp0/md-recomp.git`，阅读
   其中的 `README.md`（五阶段计划 + 里程碑 M0-M5）。用户已回传 v7.3
   dump（`dump/v7/md_diag_v7_*` ✓，INFO 行 `script=v7.3` 已核验有效）。
3. 查看 handoff.md 进行后续处理；**如果需要用户 dump 数据，写好 Lua
   脚本一并打包在产物中**（P11 根因修复观测全部由引擎侧探针完成；
   **P12 步骤 2 需要 v9 dump**：v8 用户实测加载即崩，第十五轮修复为
   v9.0 并冒烟验证，见 §4 与 §6 第 3 步）。
4. **不要并发执行，不要后台执行**——所有构建、对拍、打包一律串行、前台。
5. 如果不得不产生待办和遗留问题，必须在 CHAT 中详细描述（每次收尾时照做）。
6. 完成后：更新 handoff.md，清理临时文件，把 `md-recomp/` 目录打成
   `tar.gz` 包，发送给用户下载。

## 2. 项目是什么

把目标游戏（ROM：`rom/md_yuyusfws.BIN`）静态重编译为 Rust/x86：构建
阶段 ROM → 重编译器 → Rust 源码（每基本块一函数）；运行时重编译代码
主路径 + 68000 解释器兜底 + VDP/音频后端。图形/音频数据不翻译，由运行
时后端消费原始字节。仓库结构与里程碑地图见 README.md。

## 3. 当前进度：已完成项（含证据指针）

| 阶段 | 状态 | 关键证据/文件 |
|---|---|---|
| 第〇阶段 侦察 | 已完成 | `docs/recon-report.md`；`tools/recon_scan.py` |
| 第一阶段（M1）解释器+总线+比对框架 | 已完成 | `verification/m1/frames-600.jsonl`（**第七次重固化**）+ golden_frames.rs 自动护栏 |
| 第二阶段 P2（Z80 子任务）+ ADR-0019 | 已完成 | `verification/p2-oracle-20261208/` |
| P3-GATE-001 / P4 栈窗验证 | 已完成 | `verification/p3-gate-20261208/`、`verification/p4-stack-20261209/` |
| P5 根因十闭环 | 已完成 | `verification/p5-recomp-fix-20261209/` + ADR-0023/0024/0025 |
| P6 Z80 驱动真路径 | 已完成 | `verification/p6-hint-z80-20261209/report.md` + ADR-0026/0027/0028 |
| P7 首分歧事件定位 + DMA 计费 | 已完成 | `verification/p7-dma-stall-20261210/report.md` + ADR-0029 |
| P8 v5 对拍 + 双校准 | 已完成 | `verification/p8-cycle-cal-20261210/report.md` + ADR-0030/0031 |
| P9 ADDQ-on-An 根因修复 | 已完成 | `verification/p9-addq-an-20261210/report.md` + ADR-0032 |
| P10 ready 节奏对拍 + 声音架构逆向 | 已完成 | `verification/p10-ready-rhythm-20261210/report.md` + ADR-0033 |
| **P11 $1FFD 解除链钉死 + ADR-0034 双修复** | **根因修复落地（音乐流恢复）；验收 21.7% < 90%，P12 继续** | `verification/p11-mailbox-release-20261210/report.md` + ADR-0034 + `docs/next-steps-P11.md` |

**本轮（第十四轮：P11）核心成果**：

1. **$1FFD 解除链钉死**：全 8KB 扫描 $1FFD 写点仅 2 处（引导 $003F +
   停止路径 $06F8）；停止路径 $06CE 三入口（DAC 流 `CP E` 终结 $01E3 /
   通道 1 完成查 $1FA6 $042C / 通道 2 对称查 $1F86 $0667）全部反汇编
   钉死；$06CE = $1F2A=$80 → 关 DAC（YM $2B=0）→ $1FFC=0 → **$1FFD=0**
   → $1F2A=0 → JP $005D。修复后引擎 e741 停止路径真实触发。
2. **ADR-0034a：bank 串行协议**：$6000 写序列 [$01,$04,$02,$01,$80,
   $40,$20,$10,$08]（9-bit 右移、bit0 移入最高位）→ bank=9（旧解码 8）。
   交叉验证：GPGX f0745 首拷贝块 = ROM[0x4803C]（128/128）。
3. **ADR-0034b：FD/DD 页 0x66/0x6E → 主寄存器 H/L**（GPGX 观测行为；
   旧 IYL/IYH 使 FD 6E 00/FD 66 01 变 IY 自间接 → 拷贝源 $4001 → 音乐
   缓冲死）。修复后 HL=[$8000]=$803C ✓。驱动扫描仅此两条 FD 指令，
   零附带影响。
4. **音乐命令流恢复**：$0C00 块序列与 GPGX 一致（32 93→22 19→91 AB…），
   差异仅块相位滞后（lag 13→15 缓慢漂移）；e0722↔f0733 全快照
   **逐字节 0 差异**；ready 重合率 15.1% → **21.7%**（≥90% 未达）。
5. **通道状态机对拍**（P11 任务 2）：e0789 起通道指针推进速率结构分歧
   （引擎 $1FC6 +121 vs GPGX +9；引擎 $1FB2 停滞 vs GPGX +0x48；
   $1FFB $81 vs $41 上游差）——P12 最高优先。
6. **观测插桩**（纯 additions）：banked_read_watch / low_write_watch /
   Z80TraceEvent.regs + p11_mailbox_trace 探针；bank 字段 u8→u16；
   frame.rs bank 哈希 to_be_bytes()（hash 公式 v3，golden 第七次固化）。

## 4. 环境状态（下次执行必读）

- **内存域实测+源码结论（BizHawk 2.11.1 GPGX, Genesis, 用户机器）**：
  - "M68K BUS"：存在（0x1000000）；"Z80 RAM"：存在（0x2000）；
    "Z80 BUS"：Genesis 下不存在；回调 scope 仅 "M68K BUS" 可用；
    `emu.getregister("M68K PC")` 可用；Z80 PC 键不可用。
  - **本 ROM 的 v7.3 实测：`mbus_peek_ram=N`**——M68K BUS 总线 peek 不
    真实分发 RAM 镜像读 → 任何依赖 M68K BUS peek 读 RAM/IO 的列不可信；
    未来写探针只用事件钩子（bus_read/write 回调）与 Z80 RAM 域直读。
- **待用户回传**：本轮无引擎侧新 dump。**P12 步骤 2 需要 v9 dump**：
  脚本 = `project/md-recomp/bizhawk_p11_mailbox_v9.lua`（v8 修复版）。
  **v8 作废原因（三缺陷，用户实测 + 沙盒复现）**：
  ① v8 用了 `memory.registerread/registerwrite` —— BizHawk 2.11.1 已
  删除该组旧 API（v2 轮曾记录 v1 同坑，v8 误回退），加载即崩
  `"attempt to call a nil value (field 'registerread')"` line 69；
  ② 写回调签名误用 `(addr,size,value)`，实际回调是 `(addr,val,prev)`
  （val=写入新值），v8 会把 W_* 事件记成"写前旧值"；
  ③ 主循环 `for line=1,262 do emu.frameadvance()` —— frameadvance 推
  进的是整帧不是扫描行，"逻辑帧"=262 真实帧（1800 逻辑帧≈47 万真帧，
  数小时），快照帧号全错。v8 已改为**拒绝运行的重定向桩**。
  **v9.0 = v7.3 已验证骨架（v3-v7.3 用户实测 7/7 OK 的
  event.on_bus_read/write，M68K BUS scope）+ 观测增强**：
  - 17 钩子全 M68K BUS scope：邮箱五口写侧 W_A01FFB/C/D/E/F 全量带
    M68K PC + 读侧 R_A01FFB/C/D/E/F（每帧每类限 8 条+值翻转不限，事件
    值 = Z80 RAM 域镜像地址当前字节）+ R_A01F2A/W_A01F2A/YM 地址口×2
    数据口×2/BANK68K($A06000)；
  - frames.csv 每帧 **VS+VE 两采样行**，列含 z1ffb/z1ffc/z1ffd/z1ffe、
    fff1_lines（该采样点 $1FFF==1 为 1）、bank_peek=最近 BANK68K 值
    （与引擎 p11_frames.csv 的 bank 列直接对拍）；**BizHawk Lua 无扫描
    行粒度，$1FFF 窗口真值 = W_A01FFF/R_A01FFF 事件**（v8"逐行采样"
    口径作废）；
  - Z80 RAM 快照 733/750/800/900/1200/1800（dump 自含，不需与 v7 交叉
    引用）；输出 `md_diag_v9_*`；
  - 另修 v7 遗留 pick_outdir 探针缺陷（io.open 失败返回 nil 而 pcall
    恒真 → 选中不可写目录；沙盒实测暴露，用户机器目录存在从未触发；
    v9 改直接判 nil + HOME 存在时 mkdir -p 兜底）。
  **验证**：lupa 模拟 BizHawk 2.11.1 API（域/钩子/frameadvance/寄存器）
  + 模拟 68K 邮箱活动 → **27 项断言全绿**（`scripts/v9_mock_test.py`：
  写事件记新值、限流 8/帧、VS/VE 双相位 fff1、快照字节、帧号 0..1800、
  17/17 钩子 OK）。真机 BizHawk 2.11.1 首跑若仍有 FAIL，控制台会逐钩
  打印 `[!] 钩子注册失败`，INFO2 行有逐钩状态——整行回传即可自诊断。
- **沙盒工具链**：本轮重装 rustup 1.29.0（rustc/cargo 1.96.0，
  PATH=$HOME/.cargo/bin，aliyun 镜像）。下次回收后照 §1 第 0 步重装。
  capstone 已装（dis68k.py 依赖；回收后重装）。第十五轮另装
  `luaparser`（Lua 语法检查）与 `lupa`（Lua 5.5 运行时，BizHawk API
  模拟冒烟；回收后 `pip install lupa luaparser`；冒烟脚本
  `scripts/lua_syntax_check.py`、`scripts/v9_mock_test.py` 在沙盒
  scripts/ 下，不入仓）。
- **沙盒工作树恢复窗口**：会话中途可能出现文件短暂不可见，稍后自动恢复；
  遇 "No such file" 先 `ls`/`md5sum` 复核再重试，勿盲目重建。
- **文件布局（本轮现状）**：
  - `md-recomp/` — 当前工作副本根（`rom/` 已放置 ROM 副本（**打包时
    排除**）、`dump/v7` 用户 dump、`project/md-recomp/` lua 脚本 +
    Cargo 工作区、`skill/`）。
  - Cargo 工作区路径：`md-recomp/project/md-recomp/md-recomp/`；ROM 参数
    相对路径 `../../../rom/md_yuyusfws.BIN`（工作区根视角）。
- 引擎轨迹对口径：**debug 构建（dev profile）为权威口径**（release 仅做
  大帧数对拍提速，两者确定性一致）。
- **语义备忘（ADR-0032/0033/0034）**：
  - ADDQ/SUBQ on An：quick data 直接 ±（不乘 size 权重）；Z80 块指令
    BC=0 = 0x10000 次（wrapping）。
  - 中断挂起双级化：V-int 断言时挂起 H-int 转 deferred，指令边界
    ipl<4 时补取；本 ROM 装配窗口 deferred 从未置位。
  - **$6000 bank 寄存器 = 9-bit 串行移位**（每写 bit0 移入最高位；
    9 写后首写位落 bit0）——勿再沿"最后写直取"方向排查 bank 问题。
  - **DD/FD 页 0x66/0x6E 目标 = 主寄存器 H/L**（GPGX 观测行为，有意
    偏离真机未文档化 IXH/IYL）——指针装载对 FD 6E 00/FD 66 01 = 
    HL=[$IY..+1]，基准 IY 不变。
  - **$1FFD 运行期唯一清零点 = 停止路径 $06CE**（三入口：DAC 流终结
    / 通道全完成）；$1FFE = 命令 ready 标志（68k 写命令字节，Z80 分发
    后清零）；$1FFF = 信号量（68k 写 1/0，Z80 只读自旋）。
  - **驱动拷贝源指针链**：IY=($1FE6)=$8000（指针表）→ HL=[$8000..1]
    → LDI×128 (HL)→(DE=$0C00)；后续拷贝源 = 流退出时 HL（游标连续
    $80 推进：$803C→$80BC→…）。
  - goldens：ROM 查找 = MD_RECOMP_ROM 环境变量 或 CARGO_MANIFEST_DIR
    相对 `../../../../../rom/md_yuyusfws.BIN`（五级）；重固化 =
    `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`。

## 5. 当前分歧链与待办/遗留问题（详细）

**总状态**：邮箱命令流恢复、$1FFD 解除机制钉死并验证；e0722↔f0733
0 差异；**剩余分歧 = 通道/流播放节奏结构差（块推进速率两侧不同，相位
线性漂移），ready 重合率 21.7% < 验收 90%——P12 入口**。

1. **通道处理器推进路径钉死（P12 最高优先）**：引擎 $1FC6-7 快进
   （+121 字节@e0789）vs GPGX +9；引擎 $1FB2-3 恒 $0C00 vs GPGX
   $0C48（+0x48）——反汇编 $02DA/$0346/$0515/$0581 指针选择与推进
   条件；假设：引擎读错指针或绕过 $1F2A 字节锁门控。
2. **$1FFF 窗口对拍（P12 步骤 2，需 v9 dump）**：流自旋
   `$01D7 JR NZ,$01C3` 受 68k $1FFF=1 窗口门控；引擎窗口 L204-L205/
   L224-L227 共 ~4 行/帧；GPGX 侧观测 = v9 的 W_A01FFF/R_A01FFF 事件
   （写/读两侧，翻转全量）+ frames 每帧 VS/VE 两采样点（BizHawk 无扫
   描行粒度——v8"逐行采样"口径作废）。
3. **$1FFB 参数分歧上游**：引擎 $81/$C1 vs GPGX $41/$01——68k 提交块
   值的 game-state 来源差；需 v9 W_A01FFB/R_A01FFB 事件流；若 68k 状态
   分歧需回溯首分歧帧。
4. **$1FFD 0x80 二次挂起**：引擎 e789 后 $1FFD=0x80 持续；GPGX 亦
   0x80（f0800/f0900/f1800）但 f0900→f1200 间被清——清除点候选 =
   再次 $06CE 或 68k $A01FFD 重写，随 1/2 收敛复核；v9 的
   W_A01FFD/R_A01FFD 事件 + 逐帧 z1ffd 列可直接裁决该候选。
5. **FD/DD H/L 映射真机差异（ADR-0034b）**：以 GPGX 观测为 oracle，
   有意偏离真机未文档化 IXH/IYL 行为；如未来真机测试 ROM 验证不符，
   改回并重固化 golden。
6. **周期表延伸（P8 遗留）**：字/字节 reg-reg 无标定数据——维持现状，
   勿盲改（P4 教训）。
7. **VRAM 相位对拍**：ready 链收敛后重跑 p6_vram_dump（2.2 人工关卡
   前置）。
8. **里程碑决策点 M3 未做**：2.3 音频推进完成后需显式决策"继续第三
   阶段重编译 or 就此交付模拟器"。
9. **第三阶段（重编译器 3.1-3.4）与第四、五阶段**：未开始。

## 6. 下次执行的推荐操作序列（串行，前台，逐条做）

1. **环境恢复**：cargo 若不在 PATH → aliyun 镜像前台装 rustup（§1
   第 0 步）→ `rustup default stable`（如未就绪）→ `pip install
   capstone`（dis68k.py 依赖）→ z80dis.py 已收编在 `tools/`（上轮
   建议，本轮确认在仓库内）。
2. **通道处理器推进路径钉死**（§5.1）：反汇编 $02DA/$0346/$0515/
   $0581（tools/z80dis.py，注意 DD/FD 前缀误析需手工核对原始字节）；
   引擎 p11_mailbox_trace 扩展 $1FB0-$1FCF 逐帧全块快照。
3. **请用户回传 v9 dump**：`project/md-recomp/bizhawk_p11_mailbox_v9.lua`
   （BizHawk 2.11.1 GPGX；用法与 v7.3 相同：Lua Console 加载 → 跑满
   f=0..1800 自动停（约 3-6 分钟）→ 回传 md_diag_v9_* 文件集；勿再用
   v8，已作废为拒绝运行桩）。
4. **$1FFF 窗口对拍**：引擎 FFF 行 vs v9 W_A01FFF/R_A01FFF + VS/VE
   采样 → 修 68k $1FFF 写-清时序（$2E6C/$3254/$2FD6）。
5. **修复 + ADR-0035**：按 2/4 结论修引擎；每步 headless 对拍（lag=11
   六帧全量快照 + z80ram_sum 双轨）。
6. **回归纪律**：cargo test --workspace（golden 自动护栏；若哈希变 →
   MD_RECOMP_REGEN=1 重固化 + ADR 记录）。
7. **验收**：重合率 ≥90%（P11 报告 §6 口径：lag 搜索 ±30，
   |E∩(G-L)|/|E|）→ 装配相位 11 帧重评 → VRAM 重对拍。
8. **收尾**：更新 docs/next-steps-P11.md/handoff.md → 清理临时文件
   （/tmp/p11*、/tmp/render）→ 重新打包 `md-recomp/` 为 tar.gz
   （**不含 rom/、不含 target/**）→ 发送下载 → **CHAT 中详细描述
   本轮待办与遗留**（原始指令第 5 条）。

## 7. 关键文件地图（速查）

| 文件 | 作用 |
|---|---|
| `md-recomp/README.md` | 项目总计划（五阶段/里程碑/协作原则/检查清单）|
| `md-recomp/dump/v7/md_diag_v7_*` | 用户 v7.3 dump（本轮对拍输入，有效）|
| `verification/p11-mailbox-release-20261210/report.md` | **P11 报告（解除链 + ADR-0034 双修复）**|
| `verification/p11-mailbox-release-20261210/data/` | 引擎六帧快照 + 探针 CSV 五件套 |
| `verification/p10-ready-rhythm-20261210/report.md` | P10 报告（声音架构逆向）|
| `docs/adr/adr-0034-z80-bank-serial-and-fd-hl-mapping.md` | **P11 双修复决策** |
| `docs/adr/adr-0033-int-pending-dual-level.md` | P10 决策 |
| `docs/next-steps-P11.md` | **下一步方案（P12 工作序）** |
| `project/md-recomp/bizhawk_p11_mailbox_v9.lua` | **v9 dump 脚本（P12 步骤 2 需回传；v8 已作废为拒绝运行桩）** |
| `project/md-recomp/bizhawk_p9_ready_train_v7.lua` | v7.3 dump 脚本（已消费）|
| `crates/md-runtime/tests/golden_frames.rs` | 黄金对拍自动化（自动护栏，第七次固化）|
| `crates/md-runtime/examples/p11_mailbox_trace.rs` | **P11 主探针（五件套 CSV）** |
| `crates/md-runtime/examples/p10_ready_rhythm.rs` | ready 节奏探针 |
| `crates/md-runtime/src/system.rs` | ADR-0029/0031/0033 + 观测插桩 |
| `crates/md-runtime/src/z80.rs` | **ADR-0034 双修复 + bank u16 + 三观测插桩** |
| `crates/md-runtime/src/ym2612.rs` | Timer/分侧计数插桩 |
| `tools/dis68k.py` | 68k 反汇编（capstone；PC 相对渲染有 -2 偏差）|
| `tools/z80dis.py` | 迷你 Z80 反汇编器（**已收编 tools/**；DD/FD 前缀误析需手工核对原始字节）|

## 8. 交付物现状

- 本轮交付包（第十五轮·修正轮）：`md-recomp-<交付日时分秒>.tar.gz`
  （完整代码 + 文档 + lua 脚本（v2-v9.0，v8 为拒绝运行桩）+
  verification 数据含 p11-mailbox-release-20261210 + dump/v7 用户快照
  + 第七次重固化 m1 基线 + golden 自动护栏；**不含 ROM**（约定）、
  不含 `target/`）。
- 上一包：`md-recomp-20261210-135751.tar.gz`（第十四轮 P11）；再前
  075921（第十三轮 v7.3）、更早 065332/074458 均留在 download/ 供
  回溯。
