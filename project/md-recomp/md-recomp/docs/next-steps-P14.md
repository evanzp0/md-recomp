# next-steps-P14（P15 工作序）

> 日期：2026-12-11（P14 轮产出）｜ 输入：v10 dump（仓库 `dump/v10/`，用户
> 已随仓库回传）+ GPGX `sound.c` + ROM 反汇编 + 引擎 `p14_chain_profile`。
> 全程串行前台。取代 next-steps-P13.md。

## 一、本轮做了什么

1. **v10 bit6 产生窗口钉死**：GPGX f744 的 `W_F50E` 事件序列
   `80@002EEA`（V-int）→ `81@FFFFF0B0`（09 态 bset#0，bit7 仍为 1）
   → **`C1@0032E2`（bset#6，bit6 首次置位）** → `C0@00330E`（bclr#0）。
   f745 VS/VE 采样 `F50E=C0`。09 态 H-int 固定 l≈204，距 V-int 写 0x80
   ≥242 行 → 该帧链长 ≥242 行（`$2F6E` clr 未到）。
2. **链长成因**：f744 链内 **158 次 68k YM 写**（稳态每帧仅 8 次）+
   邮箱命令投递（`W_A01FFD/FFE/FFB` @`$376CA-$37710`）。即命令泵把
   "大编程命令"放在 V-int 链内处理。
3. **引擎对应帧（f732）链短根因**：链内只处理 2 次 YM 写，大编程命令
   拆到 f733（99 次）/f734（65 次）链外处理；链 92 行 → 09 态 H-int
   进入时 bit7 已被 clr。P13 的"链路时长差"结论**改判为"命令处理时序
   落在链内 vs 链外"**。
4. **YM2612 busy 模型落地（ADR-0037）**：GPGX MAME OPN2 逐行口径——
   数据口写后 32 采样 × 42 主时钟 / 7 = **192 个 68k 周期** busy；
   地址口写不置位；68k 侧 `$A04001/$A04003` 写置位、`$A04000` 读呈现。
   Z80 侧写暂不置位（驱动不读状态口）。
5. **回归**：`cargo test --workspace` 全绿（4+1+91+1）；
   `golden_frames_600` 哈希不变；ready 重合率 129 帧 / 21.7% @ lag=-19
   不变；`p12_f50e_trace` 仍无 0x40/0xC0（bit6 未达）。

## 二、当前量化状态

| 观测 | P13 | **P14** | GPGX v10 |
|---|---|---|---|
| bit6 产生事件 | 未定帧 | **f744 C1@0032E2 / C0@00330E** | 同（已证）|
| 链内 YM 写 | 未测 | **引擎 f732 链内 2 次** | f744 链内 158 次 |
| V-int 链长 | 76-92 行 | **92 行（f732）** | ≥242 行（f744）|
| YM busy | 恒 0 | **ADR-0037 192 周期** | 192 周期（MAME OPN2）|
| ready 重合率 | 21.7% @ lag=-19 | **21.7% @ lag=-19（不变）** | ≥90% 未达 |
| cargo test --workspace | 全绿 | **全绿** | — |
| 黄金哈希 | 通过 | **不变** | — |

## 三、P15 工作序（串行前台，前置 = 用户回传 v11 dump）

1. **用户侧**：BizHawk 运行
   `project/md-recomp/bizhawk_p14_cmdstream_v11.lua`（v10 超集 +
   音乐态写钩 + Z80 命令块游标列 + 720-760 每帧 Z80 快照），回传
   `md_diag_v11_*`。
2. **音乐态对拍**：v11 `W_F500/W_F501/W_F502/W_F504/W_F506` 写者序列
   ↔ 引擎同窗口。判读要点：
   a) `$F504` 倒计数（`$43FC` 写 0x0200）到 0 的帧 = `$2312` 停乐帧；
   b) `$45FA` bset#0 重启帧；
   c) 停乐/重启/VM 起始三者的**相对顺序**（GPGX：VM 起始在停乐前；
   引擎：停乐在 VM 起始前）——这是 bit6 的真正开关。
3. **命令队列定位**：v11 Z80 命令块游标 `$1FE2/$1FE4/$1FE6/$1FE8/$1FEA`
   + 720-760 逐帧快照 ↔ 引擎 `p11_mailbox_trace`，定位"大编程命令"为何
   在引擎晚 1-2 帧进入泵。候选：Z80 命令块读游标推进、`$1FFD` 解除
   时序、bank 切换串行、`$A01F2A` ready 门控。
4. **每次只改一处**，每步 `p12_f50e_trace` 验证 0x40/0xC0，再
   `p10_ready_rhythm` 验证重合率。
5. **回归纪律**：`cargo test --workspace` + golden；哈希变 →
   `MD_RECOMP_REGEN=1` 重固化 + ADR。
6. **验收**：ready 重合率 ≥90%（P11 §6 口径）→ 装配相位重评 →
   VRAM 重对拍 → 2.2 人工关卡前置。
7. **收尾**：更新 next-steps-P14/handoff.md → 清理临时文件 → 打包
   `md-recomp/`（**不含 rom/、target/、.git/**）→ 发送下载 → CHAT 详述
   待办与遗留（原始指令第 4 条）。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0037-ym2612-busy-model.md` | 决策记录（accepted）|
| `verification/p14-v10-bit6-20261211/report.md` | 本轮报告 |
| `verification/p14-v10-bit6-20261211/data/` | v10 关键窗口 + 引擎剖析数据 |
| `crates/md-runtime/examples/p14_chain_profile.rs` | 链路时长/YM 写节奏探针 |
| `project/md-recomp/bizhawk_p14_cmdstream_v11.lua` | **v11 dump 脚本（P15 前置输入）** |
