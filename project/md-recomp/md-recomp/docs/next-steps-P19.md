# next-steps-P19（P19d 工作序 · 第二十七轮更新）

> 日期：2026-12-11（P19d 轮产出）｜ 输入：v17 dump（用户已回传，**验收
> 否证**）+ 引擎探针 `p19_hvread_census`（新）+ `p19c_vm_gate` 数据 +
> `tools/z80dis.py` 反汇编。全程串行前台。P19c 报告与 ADR-0042 保持
> 有效。
>
> **v17 的 hv 列经本轮验收否证（恒 "-"，hv.csv 零行；根因 = v17
> 等待奇槽回调配对，而本 ROM 只读 $C00008 偶槽 —— 详见 P19d 报告
> §1）。修复脚本 v18（`bizhawk_p17_z80rhythm_v18.lua`）已入包，
> P19 行位类分析必须以 v18 重捕获的 dump 为准（验收 = P19d 报告
> §2.3：hv 列 Vxxx 随事件变化 + hv.csv 行数 >0 + hvcb_final
> cbseen=Y）。**

## 一、本轮（P19d）做了什么

1. **v17 验收否证 + 根因定位**：hooks/回调全 OK（mirrors C00008=
   142742、hvcb_first val=9、hvcb_final=Y）但 hv 列恒 "-"。根因：
   hv_assemble 的 v<0x100 分支等待奇槽（$C00009）回调拼 H 字节，
   而本 ROM 对 HV 区只做 `move.b $C00008`。
2. **P19d-1（长期有效）**：BizHawk gpgx64 M68K BUS 域**读回调
   value = 基地址首字节**（每次总线访问派发一次回调）。引擎普查
   156,903 笔 HV 读全部在 $C00008 偶槽、首笔 f761/line9/V字节=09
   与 GPGX val=9 吻合。**H 计数在本 ROM 不可经回调获取**。
3. **v18 修复脚本入包**：偶槽值直接 = V 行号字节；hv 列格式 Vxxx
   （十进制）；hvfirst8/minmax 诊断；验收口径更新。lupa 校验通过。
4. **任务 2 引擎侧先行完成**：Z80 通道状态机写点全图（007C/01FA/
   06A6/046B 四处受理回显 + $06F5 结束清零 + $069D ready=1，全部
   机器码级钉死）；**$1FFC 全时间线对拍（新证据）**：引擎相位 C
   $1FFC 持续 $81（f801-f1193，06A6 受理 ×32）、通道结束路径全程
   未触发；GPGX 反复回 00（f829/f865/f985/f1496）；相位 D/E 在
   +193/194 偏移下逐点对应。**因果链候选（统一 P19c §4 流分叉与
   命令流差）**：流内容分叉 → 通道完成条件不满足 → $1FFC 持续 $81
   → 仲裁占位 → $77 重请求 ×176。待 v18 行位定谳。
5. **任务 4 引擎半完成**：p17_chain_probe 当前构建重采
   （`p19d_chain_1800_post42.csv`，388,933 行 f700-1799）。
6. **引擎新设施**：TraceKind::HvRead（纯诊断）+ 探针
   `p19_hvread_census`；golden 第十二次基线全绿。

## 二、P19d 剩余工作序（串行前台，逐条做）

1. **v18 dump（用户侧，主前置）**：BizHawk (gpgx64) 只挂
   `project/md-recomp/bizhawk_p17_z80rhythm_v18.lua` 跑满 f=0..1800
   （约 5-15 分钟，勿暂停/步进/拖动），**先删旧 md_diag_v9_*…v17_*
   文件**。验收（替代 v16/v17 口径）：钩子 成功=57 失败=0；INFO 行
   hvpk=Y + hvcb_first= + hvfirst8= + 结束 hvcb_final=Y cbseen=Y；
   **events/frames hv 列 = Vxxx 且随事件推进变化（非恒 "-"）**；
   **hv.csv 行数 >0**；minmax= 行 C00008 值域合理（覆盖行 9-15 与
   204-206 等待环，参考引擎分布 CD/0A/0B/0C/0E/09 为主）。
2. **任务 3（GPGX 行位实测）**：v18 hv 列钉死链首 H-int#1 bootstrap
   行位（引擎基准：f761 line 9-15 等待环 + 204-206）、大编程首末笔
   行位、闭链 VM 各任务行位 → 修正 P18 §2.1 表。
3. **任务 2 定谳（$F809 队列差归因收口）**：v18 行位验证 P19d §4.2
   因果链——①GPGX 侧 $1FFC→00 的写者归属（$06F5 结束路径会在
   YM $2B=00 停声笔同帧同行留下 W_ 事件，与 $1FFB=00 回显判别）；
   ②$77 重请求分叉帧行位；③通道 $77 完成状态 vs 68k 入队条件。
4. **任务 4 GPGX 半（大编程节奏差审计）**：v18 笔间距对照
   `p19d_chain_1800_post42.csv`（当前构建基准已就绪）。
5. **任务 5（闭链 VM 对齐）+ 任务 6（校验和段 +4/+194 归因）**：
   v18 行位 + 引擎 p19b_ctrl_trace 逐事件对齐；相位 D/E 已收敛
   （+193/194 恒定偏移），归因只需解释"偏移累积率"。
6. **任务 7（boot -4 归因）**：候选不变 = fill 计费差（2.0 vs 2.4
   周期/字节）+ DMA active 计费口径（9 字/行 vs 恒 4 周期/字）；
   引擎侧数据已就绪（p19b_ctrl_trace），GPGX 侧需 v18 行位。
7. **每步验证**：cargo test --workspace（golden 第十二次 = 基线，
   HvRead 加入后全绿已验证；哈希变 → MD_RECOMP_REGEN=1 重固化 +
   ADR）。
8. **收尾**：更新本文件/handoff.md → 清理临时文件 → 打包
   `md-recomp/` tar.gz（**不含 rom/、target/、.git/**）→ 发送下载 →
   CHAT 详细描述待办与遗留。

## 三、本轮产物

| 文件 | 说明 |
|---|---|
| `verification/p19d-hv-census-20261211/report.md` | **P19d 报告（本文件 §一 的完整版）** |
| `data/p19d_census_1800_hvread.csv` | HV 读普查（156,903 行） |
| `data/p19d_chain_1800_post42.csv` | 链探针当前构建重采（388,933 行） |
| `crates/md-runtime/examples/p19_hvread_census.rs` | 新探针 |
| `crates/md-runtime/src/system.rs` | TraceKind::HvRead（纯诊断） |
| `../../bizhawk_p17_z80rhythm_v18.lua` | **v18 dump 脚本（P19d 主前置，修复 v17 奇槽死锁）** |
| `../../bizhawk_p17_z80rhythm_v17.lua` | v17 脚本（留档：奇槽死锁缺陷样本） |
