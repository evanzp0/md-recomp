# next-steps-P19（P19g 工作序 · 第三十轮更新）

> 日期：2026-12-11（P19g 轮产出）｜ 输入：p19f 链探针重采
> （f700-1799）+ p19c 门字节/命令流留证 + GPGX v18 events/frames
> （验收 15/15）。全程串行前台。**纯分析轮：库/探针零改动**，
> 新增分析工具 `tools/p19g_bit7_timeline.py`。P19d/P19e/P19f
> 报告与 ADR-0040/41/42 保持有效。
>
> **本轮定谳两条**：①busy 帧成因 = **in-flight 碰撞**（引擎
> 199/200；蹦时刻上一帧 idle 认领未释放；仅 f738 为链首轮
> bootstrap），GPGX 0 碰撞/1055 idle；②"连续段"口径精化——
> f846-1196 无连续 busy（**严格隔帧交替**，176 busy 全偶帧），
> 认领→释放时延中位 323 行 > 262 行周期 = 周期性碰撞的稳态；
> 释放值 40@3390 污染 100%（碰撞段）/0%（GPGX）= 新化石标记。

## 一、本轮（P19g）做了什么

1. **写点全普查**：$F50E 两侧 9+10 族 + $A01FFB 4+3 族全枚举；
   pc 映射 +6（F50E/03770A 族）/+8（037F88 族）复证。
2. **门 bit7 全时间线对拍（handoff §5.0 收口）**：引擎 1062 个
   H-int#3 = 862 idle + 200 busy；busy 分类 199 in-flight + 1
   bootstrap（f738，与 GPGX f744 同机理）。
3. **隔帧碰撞机制定谳**：时延弧线 37→185→254→323→170 行
   （era A/B/C/D 中位）；era B 贴线释放（余量 4-9 行）→
   f845→f846 时延 254→316 越限触发持续碰撞段；era C 每认领必跨帧
   → 隔帧交替稳态。
4. **门字节时间线**：引擎 $81 保持窗 f801-f1457（657 帧）零完成
   vs GPGX 完成帧 ×8（新增 f1544/f1656/f1693）；相位 D/E 三锚
   +194 全对齐（1458↔1264、1536↔1342、1646↔1452）。
5. **$79 节律**：32 笔簇状（簇起点周期 68 帧）；$79 触发碰撞
   （f801-803→振荡 f800-838），维持由链工作量决定（f1196 碰撞止
   ≠ f1457 占位终 → 启动/维持条件解耦）。
6. **口径修正**：P19f "C1 连续段" → 隔帧交替碰撞段 + C1 值段；
   P19f 47.6%（189/397）逐帧复算精确成立；两扇门（$A01FFB 仲裁
   占位 / $F50E 路径选择）角色分开钉死。
7. **基线**：cargo test --workspace 全绿（4+1+91+golden_600），
   golden 第十二次基线不变（库零改动）。

## 二、P19g 剩余工作序（串行前台，逐条做）

1. **era B→C 越限帧 f845→f846 工作量突增源**（可选，下轮首选）：
   f845 认领释放时延 254→316（+62 行）、无 $79 重派发（最近
   f826/f853）——候选 = Z80 5 槽队列满（$79 ×6 已 f801-826 派发）/
   DMA 负载 / VM 调用内容变化。数据就绪 = p19f 链探针（GRANT/YM
   行级）+ `p19g_engine_bit7_frames.csv`（ffb_val/is_f79 列）+
   v18 frames，引擎侧分析可自足（如需 GRANT 逐笔行位可考虑
   链探针加列重采——纯诊断，非必须）。
2. **任务 6/7 绝对归因**：维持 GPGX 周期级缺口；GPGX 源码补丁
   策略需用户决策后立项（与 H 计数缺口、v18 链首轮行位缺口
   合并评估）。
3. **f997/f1071 混写帧**（可选）：W_Z1FFB 联动窗逐笔判别。
4. **每步验证**：cargo test --workspace（golden 第十二次 = 基线）。
5. **收尾**：更新本文件/handoff.md → 清理临时文件 → 打包
   `md-recomp/` tar.gz（**不含 rom/、target/、.git/**）→ 发送下载 →
   CHAT 详细描述待办与遗留。

## 三、本轮产物

| 文件 | 说明 |
|---|---|
| `verification/p19g-bit7-timeline-20261211/report.md` | **P19g 报告（门 bit7 + 门字节全时间线对拍 + 隔帧碰撞定谳）** |
| `data/p19g_writer_census.csv` | 两侧 F50E + FFB 写点全普查 |
| `data/p19g_engine_bit7_frames.csv` | 引擎逐帧 bit7 时间线（含 ffb_val/is_f79 列） |
| `data/p19g_gpgx_bit7_frames.csv` | GPGX 逐帧 bit7 时间线 |
| `data/p19g_claim_release_pairs.csv` | 认领→释放全局配对（1915 笔） |
| `data/p19g_latency_stats.csv` | 时延分段统计（era A-D × 两侧） |
| `data/p19g_ffb_doorbyte_changes.csv` | 门字节状态变化点两侧 + GPGX 完成帧 |
| `data/p19g_gpgx_z1ffc_changes.csv` | GPGX $1FFC/$1FFD 全变化点 |
| `data/p19g_fork_window.csv` | 分叉窗关键事件对拍表 |
| `tools/p19g_bit7_timeline.py` | 分析工具（入仓） |
