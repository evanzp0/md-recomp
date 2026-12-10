# ADR-0033：中断挂起双级化（V-int 不再覆盖挂起的 H-int）

| 字段 | 内容 |
|---|---|
| 状态 | 已接受（P10 轮实现；本 ROM 装配窗口内无行为差异，语义修正保留） |
| 日期 | 2026-12-10 |
| 关联 | ADR-0027（H-int 模型）、ADR-0017（V-int 门控） |

## 一、决策

`System` 增加独立挂起标志 `hint_pending_deferred`：当 V-int（级别 6）断言时
若 `int_pending == Some(4)`（H-int 已挂起），不再覆盖，而是转入 deferred
标志；68k 在指令边界按真机中断控制器语义补取（promote）：`int_pending 为空
且 ipl < 4` 时将 deferred 还原为 `int_pending = Some(4)` 被取。VBLANK 入口
（行 224）H-int 与 V-int 同行断言时同样改走 deferred，不再互相覆盖。

真机依据：VDP 的 HINT pending 是独立标志（中断应答才清）；68000 在
`rte` 恢复 IPL 后重新采样中断线，仍挂起的级别 4 随即被取。GPGX
`system_frame_gen` 的 `hint_pending`/`vint_pending` 亦为两个独立变量。

## 二、动机（P10 排查过程）

P10 逐线追踪（`p10_pending_flow`/`p10_pc_count`）表明本 ROM 在装配期
（e740+）每帧 3 次 H-int（fire 计数 +3/帧），状态机 $F516 实际推进到
数百（`addq.w #2,$F516` 每次累积），稳态分支（$3244，H-int >2 路径）
按 bgt 常规到达；**本 ROM 未触发"V-int 覆盖挂起 H-int"的丢失场景**
（fire 的 pending 均在行 224 前被消费）。旧实现的单槽覆盖语义仍是
潜在缺陷（GPGX 口径下 H-int 不会被 V-int 吞掉），故修正保留。

> 排查笔记：$F516 的字节序观察曾误判为 0-4 小状态机；实际为
> big-endian 字（$F517 为高位），值=512/1024 等（H-int 次数累积）。

## 三、后果

- 语义对齐真机/GPGX；`cargo test --workspace` 全绿（golden 600 帧
  基线不受影响——H-int 机制 e731 后才启动，golden 窗口内无差异）。
- `hard_reset` 清零 deferred 标志；STOP 路径经指令循环 promote 前置
  检查覆盖。
- P10 的 ready 节奏分歧**不由本缺陷引起**（见 next-steps-P10.md §二：
  真因 = e789 后 $1FFD=0x80 门控死锁，属 P11 范围）。
