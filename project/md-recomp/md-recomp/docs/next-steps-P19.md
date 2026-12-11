# next-steps-P19（P19f 工作序 · 第二十九轮更新）

> 日期：2026-12-11（P19f 轮产出）｜ 输入：引擎扩范围重采
> `p19f_chain_1800_f500f5ff.csv`（f700-1799，455,964 行）+ GPGX v18
> events + ROM 反汇编。全程串行前台。P19d/P19e 报告与
> ADR-0040/41/42 保持有效。
>
> **本轮定谳两条**：①F501 停止任务两侧同构（引擎 876 笔 @2306 ↔
> GPGX 1403 笔 @230C，+6 映射，节奏 0.80/0.79 一致）——P19e "引擎
> 0 笔"为探针范围假象，任务 5 收口；②H-int#3 分支输入 =
> **$F50E bit7（通道门）**（反汇编 `tst.w $F50E`→`bpl`），bit6 为
> 输出；分歧为 era 级（引擎相位 C busy 帧 47.6% / C1 连续段
> 846-1197 与 $77 压制窗 847-1196 重合；GPGX 相位 C C1=0）→
> 并入因果链，无新增独立分歧源。

## 一、本轮（P19f）做了什么

1. **探针扩范围重采**：p17_chain_probe.rs wram_watch
   (0xF50E,0xF517)→(0xF500,0xF5FF)（纯诊断，库零改动）→
   455,964 行；与 P19d 样本共同范围 12,270 行逐行一致（不含 seq）
   → 重采确定性 + 零语义改动复证。
2. **任务 5 收口**：F501 两侧主写 pc=2306/230C（+6）、val=00、
   帧节奏一致；次要写者 2334↔233A、45F4↔45FA、4694↔469A 全族
   +6 成立。
3. **era 级新证据**：引擎相位 C F501 覆盖 52.1%（GPGX 100%）；
   闭链写 00@3390 卡死期仅 4.5%（GPGX ~每帧 00@3396）；引擎闭链
   40@3390 ×43（bit6 保持 1，GPGX 无此形态）。
4. **任务 ② 定谳**：反汇编钉死分支（$32D6 tst.w $F50E→bpl $3314）
   → busy 路径（bset#6→C1，跳过 YM 轮询尾/任务调度/门释放）vs
   idle 路径（bset#7+bclr#6→81/81/80 + F501 + 释放门 3390）；
   链首轮两侧同走 busy（f738↔f744）复证 P18；era 级分歧并入
   因果链。
5. **任务 6/7 维护**：演化链 4 锚不变；busy 路径 era 实装为
   "-10→-5 回摆"提供机制级支撑；绝对归因维持 GPGX 周期级缺口。
6. **基线**：cargo test --workspace 全绿（4+1+91+golden_600），
   golden 第十二次基线不变。

## 二、P19f 剩余工作序（串行前台，逐条做）

1. **门 bit7 全时间线对拍**（可选）：枚举 bit7 置位/清零写点
   （3314 bset#7 / $79→$81 门写 / 3390 释放）做两侧对拍 → 精化
   $79 ×32 vs GPGX $77 受理的分叉窗（P19e §3.2）。
2. **任务 6/7 绝对归因**：维持 GPGX 周期级缺口；GPGX 源码补丁
   策略需用户决策后立项（与 H 计数缺口合并评估）。
3. **f997/f1071 混写帧**（可选）：W_Z1FFB 联动窗逐笔判别。
4. **每步验证**：cargo test --workspace（golden 第十二次 = 基线）。
5. **收尾**：更新本文件/handoff.md → 清理临时文件 → 打包
   `md-recomp/` tar.gz（**不含 rom/、target/、.git/**）→ 发送下载 →
   CHAT 详细描述待办与遗留。

## 三、本轮产物

| 文件 | 说明 |
|---|---|
| `verification/p19f-f501-wramwatch-20261211/report.md` | **P19f 报告（F501 收口 + H-int#3 定谳 + era 实装）** |
| `data/p19f_chain_1800_f500f5ff.csv` | 扩范围链探针重采（455,964 行） |
| `data/p19f_perframe_f501_h3path.csv` | 逐帧分类表（路径/F501/闭链/GRANT/YM） |
| `data/p19f_f50e_shape_top.csv` | F50E 值序形态 top20 |
| `data/p19f_f50e_writer_map.csv` | F50E 写者映射（+6 全表） |
| `data/p19f_gpgx_v18_era_summary.csv` | GPGX era 摘要 |
| `data/p19f_gpgx_writer_pcv.csv` | GPGX 写者表（-6 反推） |
| `data/p19f_disasm_32b0_33a0.txt` | 分支反汇编留证 |
| `crates/md-runtime/examples/p17_chain_probe.rs` | wram_watch 扩范围 |
