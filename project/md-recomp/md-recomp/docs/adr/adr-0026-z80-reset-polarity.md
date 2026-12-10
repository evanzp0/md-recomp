# ADR-0026：Z80 reset 线极性反置修正（$A11200 写 0x01 = 释放）

| 字段 | 内容 |
|---|---|
| 状态 | 已接受（P6 运行时验证） |
| 日期 | 2026-12-09 |
| 关联 | ADR-0006（Z80 端口）、ADR-0019（交织执行）、P6 报告 §2.1 |

## 背景

boot 上传例程（P6 反汇编实证）：

```
038A92: lea.l $393fe(pc), a0      ; Z80 驱动源（ADR-0012 扩展字地址基址）
038A96: lea.l $a00000.l, a1
038A9C: move.w #$bff, d0          ; 3072 字节
038AA0: move.b (a0)+, (a1)+       ; 直接写 $A00000（reset 断言期间可访问）
038AA6: move.w #$0, $a11200.l     ; 写 0x00 → 断言 reset（Z80 冻结）
038AAE: 14 × nop                  ; 等待复位生效
038ACA: move.w #$100, $a11200.l   ; 写 0x01 → 释放 reset（Z80 从 $0000 引导驱动）
038AD2: move.w #$0, $a11100.l     ; 释放 busreq
```

真机极性（Sega 手册 / SGDK `z80_ctrl` / GPGX `gen_zreset_w(data & 1, …)`）：
**$A11200 bit0=0 → reset 断言；bit0=1 → reset 释放**。旧引擎 `reset_write`
把 bit0=1 当断言 → 上传完成后驱动被永久冻结（Z80 instr 恒 15、pc=$0000、
ready_1f2a 脉冲与 z80ram_sum 运行态全部缺失）——P6 根因十一（第一层）。

## 决策

`Z80::reset_write(bit0)` 改为：bit0=1 → 释放（reset_line=false，Z80 可运行）；
bit0=0 → 断言（reset_line=true 且 `cpu_reset()`，保持期间 CPU 恒为复位态）。

## 后果

- 驱动主循环开始执行（1800 帧 2400 万条指令）；ready_1f2a 与 z80ram_sum
  进入活跃状态（详见 P6 报告 §3）。
- busreq 极性经同一证据链复核**无需修改**（SGDK `Z80_requestBus` 写 1=请求、
  读 0=授予，引擎现状一致）。
- 回归：`test_busreq_ports_not_swallowed_by_io` 段 3 与
  `test_z80_interleaved_exec_in_release_window` 已按新极性改写并通过。
