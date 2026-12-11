# next-steps-P19（P19c 工作序 · 第二十六轮更新）

> 日期：2026-12-11（P19c 引擎侧轮产出）｜ 输入：v16 dump（events/frames
> 有效列 + z80 快照）+ 引擎探针 `p19c_vm_gate` + GPGX 源码（memz80.c/
> mem68k.c/genesis.c，jsdelivr CDN 取 ekeeke/Genesis-Plus-GX@master）。
> 全程串行前台。P19b 报告与 ADR-0041 保持有效。
>
> **v16 的 hv 列经本轮检验无效（恒 FFFF，根因 = M68K BUS 域对 VDP 寄存
> 器区 open-bus 0xFF；详见 P19c 报告 §6）——不得消费。修复脚本 v17
> （`bizhawk_p17_z80rhythm_v17.lua`）已入包，P19c 行位类分析必须以
> v17 重捕获的 dump 为准（验收：hv 列随行号变化非恒 FFFF，且
> hvcb_first INFO 行出现）。**

## 一、本轮（P19c 引擎侧）做了什么

1. **VM 门机制全解（任务 2 引擎侧完成）**：门字节 [A0+5] = ROM 静态
   描述符表 $380A8[cmd-6].+5；命令号 = 通道号，由 5 槽优先级扫描器
   （037C50）写 $F809；门写者三处（03770A/037E20/037F88/038038）两侧
   pc 对齐（GPGX = 后缀 +2~8）。**GPGX 门字节 100% = $F809 命令 +
   ROM 表查表**（$7C×5→41×5 等，全吻合，见 P19c 报告 §3）。
2. **分歧定性升级**：任务 2 的"引擎 $81/$C1 vs GPGX $41/$01"由"值
   差"细化为"**$F809 命令流差**"——相位 C（f794-f1196）引擎派发
   $79×32 + $77×176，GPGX $79×0 + $77×3 且 f996 起转 00 停止轮询；
   上游 = 5 槽待处理队列的生产/消费节律差（与 P18"闭链 V-int VM 工作
   引擎 37 行 vs GPGX ~0"同源）。相位 D/E（f1458+/f1264+）两侧值
   完全一致、恒定 +194 帧偏移 → 内容已收敛，纯时序漂移。
3. **Z80 RAM 逐帧对拍（44 帧）**：f720-f736 **逐字节一致**（两条 Z80
   解释器同态可信）；f737 分歧 = 相位伪象（$1FFF，见 ADR-0042 §一）；
   f738-f754 缓冲区 $0C00-$0DFF 最优 shift=7-8 残差 9-61 字节；f755+
   偏移模型失效（流内容实质分叉）。
4. **ADR-0042（accepted，零行为影响）**：Z80 $1FFF 普通化（废除
   ADR-0016 的 bank 副作用，GPGX memz80.c 证据）+ bank 写入范围收紧
   $6000-$60FF（GPGX 口径）；golden 第十二次哈希不变；探针 md5 一致。
5. **v17 dump 脚本**（v16 缺陷修复版）入包（见头部说明）。
6. **探针/引擎新增**：TraceKind::MailboxWrite、System::wram_watch_b、
   探针 p19c_vm_gate（含 44 帧 Z80 RAM 快照导出）。

## 二、P19c 剩余工作序（串行前台，逐条做）

1. **v17 dump（用户侧，主前置）**：BizHawk (gpgx64) 只挂
   `project/md-recomp/bizhawk_p17_z80rhythm_v17.lua` 跑满 f=0..1800
   （约 5-15 分钟，勿暂停/步进/拖动），先删旧 md_diag_v9_*…v16_*
   文件。预期：钩子 成功=57 失败=0（v16 50 + 8 个 HV 镜像钩 -1 个旧
   R_C00008 = 57）；INFO 行 hvpk=Y + **hvcb_first= 行出现** + 结束
   INFO 行 hvcb_final=Y mirrors= 各镜像触发计数非全 0；**events/frames
   hv 列随行号变化（非恒 FFFF）**；hv.csv 行数 > 100。
   若 hvcb_first= 显示 val=nil：把 Lua Console 的 [HV] 首次回调行 +
   [域清单] 行发回（BizHawk 回调签名需换钩子策略，脚本无需改）。
2. **GPGX 行位实测（任务 3，v17 后置）**：hv 列钉死链首 H-int#1
   bootstrap 行位、大编程首末笔行位、闭链 VM 各任务行位 → 修正
   P18 §2.1 表。
3. **$F809 队列差归因（任务 2 下半场，v17 后置）**：v17 的 hv 列 +
   W_F809 事件行位对齐引擎 p17_chain_probe 重采数据，定位引擎 5 槽
   队列 $77×176 重请求与 GPGX $77×3 的分叉点（通道 $77 完成状态 vs
   入队条件），收敛"闭链 VM 工作量差"（P18 结论②）。
4. **大编程节奏差审计（任务 4，v17 后置）**：p17_chain_probe 用当前
   构建（ADR-0041/0042 后）重采 + v17 笔间距对照。
5. **闭链 VM 对齐（任务 5）+ 校验和段 +4 归因（任务 6）**：v17 行位
   + 引擎 p19b_ctrl_trace 逐事件对齐。注意：相位 D/E 两侧已收敛
   （+194 恒定偏移），+4/+194 归因只需解释"偏移的累积率"。
6. **boot -4 归因（任务 7）**：候选不变 = fill 计费差（2.0 vs 2.4
   周期/字节）+ DMA active 计费口径（9 字/行 vs 恒 4 周期/字）；
   引擎侧数据已就绪（p19b_ctrl_trace），GPGX 侧需 v17。
7. **每步验证**：cargo test --workspace（golden 第十二次 = 基线，
   ADR-0042 后哈希不变已验证；哈希变 → MD_RECOMP_REGEN=1 重固化 +
   ADR）。
8. **收尾**：更新本文件/handoff.md → 清理临时文件 → 打包
   `md-recomp/` tar.gz（**不含 rom/、target/、.git/**）→ 发送下载 →
   CHAT 详细描述待办与遗留。

## 三、本轮产物

| 文件 | 说明 |
|---|---|
| `verification/p19c-vm-gate-20261211/report.md` | **P19c 引擎侧报告** |
| `data/p19c_vm_gate_1800_mailbox68.csv` | 68k 邮箱写全量（5867 笔） |
| `data/p19c_vm_gate_1800_mailboxz80.csv` | Z80 自写全量（549,300 笔） |
| `data/p19c_vm_gate_1800_f809.csv` | $F809 命令流（引擎） |
| `data/p19c_vm_gate_1800_wramalias.csv` | WRAM 别名验证（256 笔） |
| `data/p19c_vm_gate_1800_z80_f*.bin` | Z80 RAM 快照 ×44（对拍用） |
| `crates/md-runtime/examples/p19c_vm_gate.rs` | 新探针 |
| `crates/md-runtime/src/system.rs` | MailboxWrite + wram_watch_b |
| `crates/md-runtime/src/z80.rs` | ADR-0042 本体 |
| `docs/adr/adr-0042-z80-1fff-ram-and-bank-port.md` | ADR-0042（accepted） |
| `../../bizhawk_p17_z80rhythm_v17.lua` | **v17 dump 脚本（P19c 主前置）** |
