# P14 报告：v10 对拍钉死 bit6 产生窗口 + YM2612 busy 模型落地

> 日期：2026-12-11（第十八轮 / P14）｜ 输入：`dump/v10/`（用户已随仓库回传，
> 无需重跑）+ GPGX `core/sound/sound.c`（ekeeke master）+ ROM 反汇编
> （`tools/dis68k.py`）+ 引擎探针 `p14_chain_profile`（新）/`p12_f50e_trace`/
> `p13_vm_writer_trace`/`p10_ready_rhythm`。全程串行前台。数据留存：本目录 `data/`。

## 1. 结论（四句话）

1. **bit6 在 GPGX 侧的唯一产生事件被逐帧钉死**：v10 `W_F50E` 在 f744 先
   `81`@`FFFFF0B0`（09 态 bset#0）、再 **`C1`@`0032E2`（bset#6，bit6 首次
   置位）**、后 `C0`@`00330E`（bclr#0）；f745 VS/VE 采样 `F50E=C0`。
2. **该帧 V-int 链长 ≥242 行**（V-int 写 0x80@f744 l≈224，09 态 H-int 在
   242 行后的 l≈204 仍见 bit7=1），链内发生了 **158 次 68k YM 写**
   （`YM0W` 100 + `YM1W` 58）与邮箱命令写（`W_A01FFD=01/FFE=03/FFB=00`
   @`$376CA-$37710`）——即**命令泵把"大编程命令"放在链内处理**。
3. **引擎对应帧（f732）链内只处理 2 次 YM 写**：大编程命令晚 1-2 帧
   （f733 写 99 次、f734 写 65 次，均在 V-int 链外的常规帧内），链短
   （V-int l=224 → `$2F6E` clr @f733 l=39，92 行）→ 09 态 H-int 进入时
   bit7=0 → 无 bit6。这与 P13 的"链路时长差"结论一致，但根因从
   "光栅/busreq"改判为 **"命令泵处理命令的时序（落在链内 vs 链外）"**。
4. **YM2612 busy 模型已按 GPGX 逐行实现（ADR-0037）**：数据口写后
   192 个 68k 周期 busy（32 采样 × 42 主时钟 / 7）。实测对 600 帧黄金
   哈希与 ready 节奏（129 帧 / 21.7% @ lag=-19）均无影响——busy 是
   "每条写慢 192 周期"，弥补不了"命令是否落在链内"的时序差。
   **bit6 仍缺席**，剩余根因 = Z80 驱动命令处理时序（P10 ready 节奏 21.7%）。

## 2. 证据链

### 2.1 v10 f744：bit6 产生窗口（事件流逐条，data/v10_events_f740_746.csv）

| 序 | 事件 | 值 | 68k PC（写后） | 解释 |
|---|---|---|---|---|
| 1 | W_A01FFF | 01 | 002E74 | V-int 入口（`$2E6C` 写 1） |
| 2 | **W_F50E** | **80** | **002EEA** | V-int `$2EE4` 置 bit7（引擎 PC 002EE4，GPGX 记写后 +6） |
| 3 | W_F514W/F510W/F6D1 | 02/04/14 | 003062/0030DA/0030E0 | VM 使能链（`$30BA` 起始） |
| 4 | W_F50F | 01 | 00307A | `$F50F = $F6D1 bit4` |
| 5 | W_A01FFF | 00 | 002F18 | 链尾 busreq 释放 |
| 6 | R_A01FFD/R_A01FFC | 00 | 0376CA/0376D2 | **命令泵读邮箱** |
| 7 | W_A01FFD/W_A01FFE/W_A01FFB | 01/03/00 | 0376EC/03770A/037710 | **68k 向驱动投递命令** |
| 8 | YM0W/YM1W ×158 | — | 038B90/038C00 | **链内 YM 编程写**（每帧稳态仅 8 次） |
| 9 | W_F50E | 81 | FFFFFFFFFFFFF0B0 | 09 态 H-int bset#0（bit7 仍为 1！） |
| 10 | **W_F50E** | **C1** | **0032E2** | **`$32DC` bset#6 = bit6 置位时刻** |
| 11 | W_F50E | C0 | 00330E | `$3308` bclr#0 → 0xC0 |
| 12 | W_F516W | 04 | FFFFFFFFFFFFF0A8 | H-int 间隔状态机步进 |

要点：第 9-11 步发生在第 2 步（V-int 写 0x80）**之后 242 行以上**
（09 态 H-int 固定 l≈204），证明链未到 `$2F6E` clr。第 8 步的 158 次写
是链长的直接原因（每次写含 `$38B7E/$38B88` 两处 `tst.b (a0); bmi` 忙等，
ADR-0037 之前引擎 busy=0 时这些忙等是空的）。

### 2.2 引擎 f732：同窗口链短（data/p14_chain_profile_f725_750.csv）

| 行 | PC | 事件 |
|---|---|---|
| l=224 | 003038 | V-int（`$2EE4` 写 0x80） |
| l=225 | 00304C | `$3030`：`$F500` bit0=0 → `$F500=00`（音乐链分支被跳过） |
| l=230-232 | 00310E/003166/000640 | VM 使能链（同 GPGX） |
| l=255-260 | 0038B3A/0037CCC/0038B9A | **命令泵仅写 2 次 YM**（`l=258,260`） |
| f733 l=39 | 002F72 | `$2F6E` clr（92 行） |
| f733 l=204 | 00331A | 09 态 H-int：bit7=0 → bset#7（81）→ bclr#0（80），**无 bit6** |

同一探针显示：引擎把 158 次编程写拆成 **f733（99 次）+ f734（65 次）**，
全部落在 V-int 链外；GPGX 把它们全部放在 f744 链内。引擎
`$F500` 在 f730 已被 `$2312` 清 bit0（淡出 `$43FC` 于 f721 启动，倒计数
`$F504` 到 0 触发停乐），音乐重启 `$45FA` 要到 f755——即 VM 起始窗口
引擎处于"已停乐"态，GPGX 处于"音乐态"（`$2F44` 分支与泵都活着）。

### 2.3 YM2612 busy：GPGX 模型与落地（ADR-0037）

GPGX `sound.c`：数据口写后 `fm_cycles_busy = ((cycles+41)/42 + 32)*42`
（主时钟）；`YM2612_CLOCK_RATIO=42=7*6`，`m68k.cycles` 为主时钟 →
**192 个 68k 周期**；状态读 `cycles < fm_cycles_busy` → `status|0x80`。
地址口写不置位（`if (a & 1)`）。引擎实现：`ym2612.rs`
`note_data_write(now)` / `status_read_at(now)`；68k 侧 `$A04001/$A04003`
写置位、`$A04000` 读呈现；Z80 侧写暂不置位（驱动不读状态口，ADR-0037 §四）。

### 2.4 实测（ADR-0037 后）

| 指标 | P13 基线 | **P14** | 说明 |
|---|---|---|---|
| `cargo test --workspace` | 全绿 | **全绿（4+1+91+1）** | 单测含新 busy 窗口回归 |
| `golden_frames_600` | 通过 | **通过（哈希不变）** | 600 帧内直写路径未触及帧界采样 |
| ready 重合率 | 129 帧 / 21.7% @ lag=-19 | **129 帧 / 21.7% @ lag=-19（不变）** | data/ready_overlap_after_busy.txt |
| 引擎 f732 链长 | 92 行 | **92 行（busy 后仅 +2 次写 ×192 周期，不足 1 行）** | data/p14_chain_profile_f725_750.csv |
| bit6（`p12_f50e_trace`） | 无 | **仍无** | data/p12_f50e_busy_f725_750.csv |

## 3. 验收状态

| 项 | P13 | **P14** | 目标 |
|---|---|---|---|
| v10 bit6 产生事件 | 待用户 dump | **钉死：f744 C1@0032E2 / C0@00330E** | 已证 |
| 链长 ≥242 行的成因 | 推算 | **钉死：链内 158 次 YM 写 + 邮箱命令** | 已证 |
| 引擎链短成因 | "链路时长差" | **改判：大编程命令落在链外（晚 1-2 帧）** | 已证 |
| YM busy 模型 | 恒 0 | **ADR-0037 落地（192 周期）** | 已落地 |
| bit6 在引擎出现 | 无 | **仍无（阻塞于驱动命令时序）** | 未达 |
| ready 重合率 | 21.7% | 21.7% | ≥90% 未达 |
| cargo test --workspace | 全绿 | **全绿** | 全绿 |

## 4. P15 工作序（串行前台）

1. **用户侧（本轮唯一需要的用户操作）**：BizHawk 打开 ROM（gpgx64，
   NTSC，MAME_YM2612）→ Lua Console → 运行
   `project/md-recomp/bizhawk_p14_cmdstream_v11.lua`（v10 超集 + 音乐态
   `$F500/$F501/$F502/$F504/$F506` 写钩 + Z80 命令块游标
   `$1FE2/$1FE4/$1FE6/$1FE8/$1FEA` 逐帧列 + 720-760 每帧 Z80 快照）
   → 跑满 f=0..1800 → 回传 `md_diag_v11_*`。
2. **命令时序对拍**：v11 的 `W_F500/F501/F502/F504/F506` 写者序列
   （带 68k PC）↔ 引擎同窗口；`$F504` 倒计数与停乐帧、`$45FA` 重启帧、
   VM 起始帧三者的相对顺序，是 bit6 的真正开关。
3. **驱动命令队列定位**：v11 的 Z80 命令块游标列（`$1FE2/4/6/8/A`）
   + 720-760 逐帧快照，对拍引擎 `p11_mailbox_trace` 的同窗口，定位
   "大编程命令"为何在引擎晚 1-2 帧进入泵（候选：Z80 命令块读游标推进、
   `$1FFD` 解除时序、bank 切换串行）。
4. **每次只改一处**，每步 `p12_f50e_trace` 验证 `$F50E` 是否出现
   0x40/0xC0，再 `p10_ready_rhythm` 验证重合率。
5. **回归纪律**：`cargo test --workspace` + golden；哈希变则
   `MD_RECOMP_REGEN=1 cargo test -p md-runtime --test golden_frames`
   重固化 + ADR 记录。

## 5. 产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0037-ym2612-busy-model.md` | 本轮决策（accepted） |
| `verification/p14-v10-bit6-20261211/report.md` | 本报告 |
| `verification/p14-v10-bit6-20261211/data/v10_events_f740_746.csv` | v10 关键窗口事件流 |
| `verification/p14-v10-bit6-20261211/data/v10_frames_f740_746.csv` | v10 关键窗口帧快照 |
| `verification/p14-v10-bit6-20261211/data/p14_chain_profile_f725_750.csv` | 引擎链路/YM 写逐行剖析 |
| `verification/p14-v10-bit6-20261211/data/p12_f50e_busy_f725_750.csv` | busy 后 $F50E 逐行 |
| `verification/p14-v10-bit6-20261211/data/ready_overlap_after_busy.txt` | ready 重合率对比 |
| `crates/md-runtime/examples/p14_chain_profile.rs` | **新探针**（链路时长/YM 写节奏） |
| `project/md-recomp/bizhawk_p14_cmdstream_v11.lua` | **v11 dump 脚本（P15 前置输入）** |
