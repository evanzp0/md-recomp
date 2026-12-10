# ADR-0027：VDP 控制字寄存器写判定 + H-int 模型对齐 GPGX system_frame_gen

| 字段 | 内容 |
|---|---|
| 状态 | 已接受（P6 运行时验证） |
| 日期 | 2026-12-09 |
| 关联 | ADR-0005（HV 计数）、ADR-0017（V-int 门控）、P6 报告 §2.2/§2.3 |

## 一、控制字寄存器写判定：`(w & 0xC000) == 0x8000`

GPGX `vdp_68k_ctrl_w`（源码核对）：`(data & 0xC000) == 0x8000` 才是寄存器写；
其余为地址设置（code 寄存器 CD0-CD1 更新）。旧引擎仅检 bit15，把 CD1-CD0=11 的
`$C000`（$301A 块：`move.l #$c0000080,$f51c; move.w $f51c,(a0)`）与 CD1-CD0=10 的
`$8000`（$314C `move.l #$c0000000,$c00004`）误读为 **reg#0 := 0**，每帧清掉游戏
经 `$46A`（$470 写 reg#0=0x14）置位的 H-int 使能位。修复后每帧 reg#0/reg#10
写序列收敛为 `$470: r0=0x14 → $48C: r10=0x00 → $315E: r10=0x09`（VdpRegWrite
trace 实证），与 GPGX 一致。

## 二、H-int 模型（GPGX system_frame_gen 同源）

1. **VBLANK 入口**（行 224，V-int 前）：`h_counter==0` 且 reg#0 bit4 → 触发
   level 4；
2. **活动显示行**（0-223）：计数器递减，归零触发并重载 reg#10（reg#10=0 →
   重载 0 → 每行触发；旧实现把 interval==0 当"禁用"）；
3. **VBLANK 末行**（261）前重载 `h_counter = reg#10`；
4. **VBLANK 其余行**（225-260）不触发（GPGX vblank 循环无 H-int 逻辑）；
5. **V-int 覆盖**：行 224 的 level 6 断言覆盖挂起的 level 4（真机优先级）。
6. 旧实现的门 `line < VINT_LINE` 使 VBLANK 入口永不检查——而本 ROM 的
   H-int 使能窗口恰落在 V-int ISR 内（`$46A` 于行 224 使能），为机器可达性关键。

## 三、目标 ROM 的 H-int 光栅状态机（实证）

装配后每帧 reg#10 写序列 `$B8($FFF012) → $DF($FFF09C) → 00($48C) → 09($315E)`
——$FFF000 蹦床（H-int 向量 $70，level 4）即 $319A 镜像：$F516 状态机
（<2 → 写 reg#10=$B8 自调度 184 行；==2 → 写 $DF；>2 → steady：$1FFF=1 发送 +
$F500 测试 + $32D6 的 $F50E bit7/bit6 管理）驱动主循环 $2F74 bit6 门控的
声音任务 VM（$307C → $37xxx 命令块 → Z80 $1FFE 邮箱 → 驱动 echo $1F2A →
ready 脉冲）。

## 后果

- 引擎侧声音链激活：ready $4000 脉冲出现（e771 起）、YM 寄存器写 28.7 万次、
  Z80 驱动主循环 + 命令处理器运行、`ram_fff563` 六列分歧清零（1091→0 帧）。
- **M1 基线随本 ADR 重固化**（frame 0 起哈希变化：boot 期 $C000/$8000 地址字
  不再误写 reg#0）。oracle 六列不覆盖 VDP reg#0，故此前基线未暴露该缺陷
  ——回归纪律注记。
- 已知残留：引擎声音命令链相对 GPGX 滞后约 26 帧（首个 $4000：引擎 e771 vs
  GPGX g745）；$F516 状态机引擎侧停在 3（GPGX 侧推进节奏待逐事件对齐）——
  详见 P6 报告 §4 与 next-steps-P5.md。
