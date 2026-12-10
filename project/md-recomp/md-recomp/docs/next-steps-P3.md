# P3 下一步处理方案（next-steps-P3）

> 日期：2026-12-08（v3 dump 分析轮更新）｜ 任务：P3-GATE-001 ｜ 状态：
> **根因九（手柄协议）已修复闭环（ADR-0020）**；剩余唯一分歧链 =
> **根因十（分支状态机提前运行）**，需 v4 dump（脚本已备好）回填。

## 一、本轮做了什么（一句话版）

v3 dump 回传后完成装配触发链回填（f743 写 $FFF512=2、f744 $3054→$3084→$30BA
→$30D4 全链确认），并循 $F7xx 结构区零值反推出其初始化者 = **$2514 垫轮询例程**
——引擎 pad_read 恒返 $7F 使 $2C1E 分类器恒得 d2=$F → $25BE 清零分支（根因九）。
ADR-0020 修复（3 键垫 $7F/$33 + 数据寄存器直写 TH）后，$F700/$F728/$F7D0 结构区
与 GPGX 逐字节对齐，原 f294 卡死（根因八）消除；同时定位到新的最上游分歧
**根因十**（分支状态机 $080C 提前运行，$0846 拷贝步把命令数据写进 $FFFFF512
→ $F512=$80D6 → $3054/$3084 野跳转 → f~10 STOP），需 v4 dump 回填。

## 二、当前引擎状态（headless 1800，ADR-0020 后）

| 观测 | 值 | 与 oracle 关系 |
|---|---|---|
| $F700/$F728 word | $0004（f3 起，写者 $2644） | **与 GPGX 一致** |
| $F702/$F703、$F72A/$F72B | $0F/$0F（f3 起，写者 $2612/$2616） | **一致** |
| $F7D0/$F7D1 | $80/$80（f3 起，写者 $2D20） | **一致** |
| $FF0000-$FF006F / $FF0800 向量副本 | f7 写入（写者 $09FE/$0A00） | GPGX f100 后同区一致（时序前移，非分歧） |
| 六列对拍 | 行 0-7 一致；行 8 起 ready 瞬态分歧；行 30 起 $F512=$80D6 残留 | 根因十崩溃残留 |
| z80ram_sum | 293895（GPGX 293894） | 残差 ±1 回归（垫轮询加长 ISR → release 窗口偏移，ADR-0015/0019 口径复核项） |
| 68k 终态 | STOP $3FA（非法异常 ×9，f~10-11） | 唯一分歧链（根因十） |

## 三、需要用户做的事（v4 dump，约 3-5 分钟）

1. 与前两轮相同环境：BizHawk 2.11.1 + Genesis Plus GX 核心、Mega Drive /
   **强制 NTSC** / YM2612（MAME_YM2612），加载 `rom/md_yuyusfws.BIN`。
2. Lua Console → Open Script → **`project/md-recomp/bizhawk_p4_branch_trace_v4.lua`**
   → Run（自动 reboot 对齐 frame 0；全程不要暂停/拖进度条）。
3. 等脚本自动跑满 1801 行（f=0..1800）并停止，输出目录自动探测
   （Windows `%USERPROFILE%\Documents`；可用脚本顶部 `OUT_DIR_OVERRIDE` 指定）。
4. 把目录里**全部 `md_diag_*` 文件打包发回**（本轮新增任务区逐帧快照
   md_diag_task_f*.bin 共 ~55 个，包体约 +1MB，属正常）。

### v4 采的是什么（对应三个问题）

| 采样 | 文件 | 回答 |
|---|---|---|
| 任务区快照 $F500-$FA50（f0-f30 逐帧 + 关键窗） | md_diag_task_f*.bin | **Q1**：脚本任务块 a5 基址与脚本 PC（$6(a5)）逐帧演化；h04（$43AE，$F566=$80）是否执行 |
| 分支状态机 EXEC + 扩区写事件 | events 的 EXEC/W_STRUCT | **Q2**：$0800/$080C/$0846/$3522/$3510/$415E 的执行次序；$F530/$F540/$F54E/$F582/$F566 逐帧值 |
| 模板/队列区写事件 | events 的 W_STRUCT（$E000-$E2FF/$D400-$D5FF/$F300-$F3FF） | **Q3**：步列表与 DMA 模板内容演化 |
| 通道 VM EXEC（$375A6/$37658/$377EC） | events 的 EXEC | **Q4**：$F840-$FA50 任务块的每帧步进对拍 |

## 四、收到 v4 dump 后引擎侧做什么（根因十修复预告）

1. 用任务区快照反推脚本任务块（a5）与脚本 PC 演化，确认 h02 门（$F54E）、
   h04（$F566=$80 + $F504=$200）、h06（128 帧等待）在 GPGX 侧的实际次序。
2. 对拍引擎侧同名状态（$F530/$F540/$F54E/$F566/$F582），定位首个分歧帧与
   分歧指令（首分歧帧法，skill §2.3）。
3. 修复引擎侧脚本/分支机器等待逻辑 → 复跑 1800 帧对拍 → 预期 f744 起
   FFF512=2、FFF510=4、ready_1f2a=0x4000、VRAM 写入全对齐 → **display-on
   达成、boot 链走通到标题画面**。
4. 达成后关闭 ADR-0018 遗留与根因十，处理 z80ram_sum 残差 ±1（ADR-0015/0019
   release 窗口口径复核），进入 2.3 音频后端的 Z80 驱动真路径验证。

## 五、风险与止损

- 根因十涉及脚本任务块归属（$F840-$FA50 候选），若 v4 快照仍不能唯一确定
  a5 基址，将在引擎侧加 --trace-pc 高频采样交叉定位（不再增加用户负担）。
- z80ram_sum 残差 ±1 若随根因十修复仍未消除，按 ADR-0015 流程单独出决策
  （release 窗口预算折算），不顺手改。
- 解释器路径可玩（M3 决策点）的底线成果不受影响。

## 六、本轮产物清单

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0020-pad-protocol.md` | 手柄协议修复决策记录（根因九） |
| `docs/contracts/P3-GATE-001.md` | 任务契约（本轮部分闭环） |
| `verification/p3-gate-20261208/oracle-verification-report-p3.md` | v3 dump 分析报告（根因八闭环→根因九修复→根因十定位） |
| `verification/p3-gate-20261208/data/*` | 修复后快照/对拍/写监视证据 |
| `project/md-recomp/bizhawk_p4_branch_trace_v4.lua` | **用户下一轮 dump 用脚本** |
| `crates/md-runtime/src/io.rs` | 根因九修复（pad_read + 数据寄存器直写 TH） |
| `crates/md-runtime/src/system.rs` | WramWrite trace 事件 + wram_watch 监视区间（诊断设施） |
| `crates/md-runtime/examples/p3_probe.rs` | 引擎侧快照+写监视诊断工具 |
| `crates/md-runtime/examples/a1_probe.rs` | 寄存器逐帧 dump 诊断工具 |
