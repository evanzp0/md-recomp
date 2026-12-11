# ADR-0037：YM2612 busy 位按 GPGX MAME OPN2 模型实现（P14）

| 字段 | 内容 |
|---|---|
| 状态 | **accepted**（P14，运行时语义改动） |
| 日期 | 2026-12-11（P14） |
| 影响子系统 | YM2612 / 68000 直写回退路径 / 调度器 |
| 关联 | ADR-0036（bit6 机制）、ADR-0006（原 busy=0 政策，本 ADR 取代其 busy 部分）、ADR-0013 |
| 证据 | `verification/p14-v10-bit6-20261211/report.md`、GPGX `core/sound/sound.c`（ekeeke master，`YM2612_Write`/`YM2612_Read` 与 `YM2612_CLOCK_RATIO`）、`crates/md-runtime/src/ym2612.rs` |

## 一、背景

M1 起 YM2612 的 busy 位（status bit7）恒 0（ADR-0006 延伸："确定性优先，
不模拟写后短暂 busy"）。P14 对拍 GPGX v10 dump 时确认：本 ROM 的 68k 声音
回退路径（`$38B4A` 直写例程）每次 YM 写要跑两遍 `tst.b (a0); bmi`
（`$38B7E`/`$38B88`）忙等；GPGX 的 MAME OPN2 核心按采样节拍真实置 busy，
引擎 busy=0 使这条忙等形同虚设，直写例程比 GPGX 快一个量级。

GPGX `sound.c` 的模型（逐行核对）：

```c
static void YM2612_Write(unsigned int cycles, unsigned int a, unsigned int v)
{
  if (a & 1) {                       /* 仅数据口写 */
    fm_update(cycles);
    if (config.ym2612 < YM2612_ENHANCED) {
      fm_cycles_busy = (((cycles + YM2612_CLOCK_RATIO - 1) / YM2612_CLOCK_RATIO) + 32)
                       * YM2612_CLOCK_RATIO;
    }
  }
  YM2612Write(a, v);
}
static unsigned int YM2612_Read(unsigned int cycles, unsigned int a)
{
  ...
  if (cycles >= fm_cycles_busy) return YM2612Read();
  else                            return YM2612Read() | 0x80;
}
```

`YM2612_CLOCK_RATIO = 7*6 = 42` 主时钟/采样（MAME OPN2 核心按
`fm_cycles_ratio = 42*24` 主时钟出样本，即 53.26kHz）。`m68k.cycles` 是
**主时钟周期**（m68k.h: "current master cycle count"；每字节访问 +7）。
故 busy 窗口 = 32 个采样 × 42 主时钟 = 1344 主时钟 = **192 个 68k 周期**，
写入时向上取整到 6 个 68k 周期边界（42/7=6）。

## 二、决策

1. **数据口写置 busy**：68k 侧 `$A04001/$A04003` 写（即 Z80 `$4001/$4003`）
   后，`busy_until = ((now + 5) / 6 + 32) * 6`（68k 周期）。
2. **地址口写不置 busy**（GPGX `if (a & 1)` 同口径）。
3. **状态读呈现 busy**：68k 读 `$A04000` 时 `now < busy_until` → 返回
   `status | 0x80`；溢出位语义不变（latch，$27 写 load 位清除）。
4. **Z80 侧写暂不置 busy**：Z80 驱动不读状态口；68k 直写环由 `$A01F2A`
   ready 门控与驱动互斥，交叉影响可忽略。留作 v11+ 数据复核项。

## 三、备选方案

1. **维持 busy=0**（否决）：与 GPGX 语义背离，68k 直写例程的忙等被跳过，
   声音链路时长系统性偏短，正是 P14 要校准的量。
2. **周期级 busy 计数器**（否决）：GPGX 本身就是采样粒度（42 主时钟），
   无需更细；确定性优先（ADR-0015）。
3. **数据口+地址口都置 busy**（否决）：GPGX 只对 `a & 1` 置位，多置会让
   每次写多等一窗，偏离 oracle。

## 四、影响

- 精度：68k 直写路径每条 YM 写多占 192-198 个 68k 周期（约 0.4 扫描行）；
  与 GPGX MAME OPN2 的采样粒度一致。
- 实测（P14）：`cargo test --workspace` 全绿，`golden_frames_600` 哈希
  不变（600 帧内直写路径未触及帧界采样状态）；ready 重合率
  129 帧 / 21.7% @ lag=-19 不变（P13 基线复现）。
- 回归关注：声音回退路径（ADR-0018）的 `$38B4A/$38BC6` 忙等、
  `p10_ready_rhythm` 的 ready 脉冲节奏；若 v11 dump 显示泵时序被 busy
  拉偏，按本 ADR 回滚条件复核。
- 回滚条件：v11+ 逐帧对拍显示 busy 窗口引入新的帧级分歧（而非收敛）。

## 五、与 bit6 的关系（P14 结论，重要）

busy 模型**不是** bit6 缺失的充分修复。P14 对拍确认：GPGX f744 的
09 态 H-int 之所以看到 bit7=1，是因为该帧 V-int 链内的命令泵处理了
158 次 YM 编程写（大命令在链内）；引擎对应帧（f732）链内只处理 2 次
YM 写，大命令晚 1-2 帧 → 链短（92 行）→ bit7 已被 `$2F6E` 清。
busy 只把每条写拉长 192 周期，无法弥补"命令是否落在链内"的时序差。
剩余根因 = **Z80 驱动命令处理时序（P10 ready 节奏 21.7%）**，P15 处理。
