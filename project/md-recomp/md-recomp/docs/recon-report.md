# 游戏侦察报告（第〇阶段）—— md_yuyusfws.BIN

> 项目：Mega Drive → Rust/x86 静态重编译（skill: md-recomp）
> ROM：`/home/z/my-project/upload/md_yuyusfws.BIN`（不进入仓库，仅存哈希与元数据）
> 日期：2026-12-07（侦察工具：`tools/recon_scan.py`、`tools/recon_followup.py`）

## 0. 合规声明

本 ROM 由用户自备（自备正版 dump 责任在用户）。ROM 文件不入仓库，仓库只记录哈希与元数据。

## 1. ROM 基本信息

| 字段 | 值 |
|---|---|
| 文件大小 | 3,145,728 字节 = 3072 KiB = **24 Mbit（3MB，非 2 的幂）** |
| md5 | `f91c777ef15041af595ddb649b91754a` |
| sha256 | `d10c408eba4e0a1d5f1106e38f7e65944571d5b3aab58d2c88180f40fa9c51a5` |
| 系统标记 | `SEGA MEGA DRIVE ` |
| 版权串 | `(C)SEGA 2002.JUL` |
| 国内名 | `YUYU HAKUSYO`（幽遊白書） |
| 海外名 | `YUYU HAKUSYO` |
| 型号串 | `GM G-004122-00` |
| 设备支持 | `J64`（六键手柄） |
| 区域 | J（日本制式推断，NTSC 60Hz） |
| 初始 SP | **0xFFFFFF00**（非标准！标准为 0x00FFFFFE；68000 按模 16MB 折算后有效值 0x00FFFF00，仍在 WRAM 内——总线必须按 24 位掩码访问） |
| 入口点 | 0x00000200 |
| 头部校验和 | 0xD13B（与所有常规求和变体均不符：whole=0x521B / $100..end=0x4773 / 0..0x18D=0x3F64 / 前512K=0x8550 / 前256K=0xB4FA——盗版/改编 ROM 常态，假定游戏不自校验，运行时验证） |
| ROM 起止字段 | 头部 $1A4-$1BF 相对标准布局**左移了 4 字节**（ROM end=0x2FFFFF 出现在 $1A4，RAM start=0x00FF0000 在 $1A8）——头字段布局不标准，勿按标准偏移读取 |
| SRAM | $1B0 无 `RA` 标记（值为空格）→ 无声明 SRAM。SRAM 地址范围如需支持按侦察结果硬编码并出 ADR |
| 特殊硬件 | 无 SEGA SSF / SVP 签名；`A130` 字节对出现 18 次 < 随机基线（3MB 约 48 次）→ **判定无 bank 切换卡带硬件**。3MB 直接线性映射 |

## 2. 向量表分析

| 向量 | 值 | 备注 |
|---|---|---|
| level1/2/3/5/7 | 0x000003EA | `STOP #$2700` 死等循环（定义行为） |
| spurious, 48-63 | 0x000003E6 | `STOP #$2700` |
| buserr | 0x000003F2 | `STOP #$2700` |
| addrerr | 0x000003F6 | `STOP #$2700` |
| illegal / zerodiv / chk / trapv / privilege / trace | 0x3FA-0x40E | 均为 `STOP #$2700` |
| trap0-47 | 0x000003EE | `STOP #$2700` |
| **level4（H-int）** | **0xFFFFF000** | **异常值**（模 16MB → 0xFFFF00 在 WRAM 尾部，作为取指地址会读到 RAM 数据）。结合 reg#0 默认禁 H-int，判定游戏**不使用 H 中断**（或运行时重设向量） |
| **level6（V-int）** | **0x00002E5E** | 真实 V-int handler（见 §4） |

结论：中断模型简单——**只有 V-int（IPL6）一条中断线**，H-int 未启用。这对解释器/调度器是好消息（时序压力小）。

## 3. 入口代码与 TMSS stub（0x200-0x2FA）

确认存在标准 TMSS 检测序列开头：

```
0x200: TST.L $A10008      ; TMSS 版本寄存器
0x206: BNE.S  → 0x20E
0x208: TST.W $A1000C
0x20E: BNE.S  → 0x28C     ; $A1000C≠0 → 0x28C: MOVE.W #$2700,SR ; BRA.S → 0x2FA(真实初始化)
0x210: LEA  $7C(PC),A5    ; A5 = 0x28E（寄存器初值表）
0x214: MOVEM.L D5-D7,(A5)+     ; 注意编码 4C9D = regs→(An)+ 形式（对 ROM 写无效但推进 A5 12 字节）
0x218: MOVEM.L (A5)+,A0-A4     ; 4CDD = (An)+→regs
0x21C: MOVE.B (A5)+,D0
0x21E: (0xEF01,LSL 系)
0x220: ANDI.B #$0F,D0
0x224: BEQ.S → 0x22E
0x226: [数据 "SEGA"（5345 4741）+ 2F00 3014——内联数据，非 Sonic 式 23FC…A14000 写法]
0x22E: MOVE.W (A2),D0
0x230: MOVEQ #0,D0
0x288: MOVE.W #$2700,SR ; BRA.S → 0x2FA
```

寄存器初值表（字节错位布局，0x294 起 4 对齐）：`$00A00000, $00A11100, $00A11200, $00C00000, $00C00004`（Z80 数据口、busreq、Z80 reset、VDP 数据口、VDP 控制口）——经典 SEGA stub 表。

**风险项**：stub 中 0x214 的 `MOVEM.L D5-D7,(A5)+` 编码为"寄存器→内存"方向（写 ROM 区），与 Sonic 式 stub 的 `(A5)+→regs` 方向相反；且 0x226 处的 SEGA 写法非标准。此 stub 为 2002 年中文开发者自制变体，**精确控制流以解释器运行时 trace 为准**（侦察阶段的静态推断不作为实现依据）。解释器必须把"写 ROM 区"处理为总线忽略写（地址仍需推进），这是本 ROM 依赖行为的候选点（写进 ADR-0001）。

## 4. V-int handler（0x2E5E）——Z80 协议证据

```
0x2E5E: ORI.W  #$0700,SR        ; 升 IPL 至 7（防嵌套）
0x2E62: BTST   #0,$A11100       ; 读 busreq 状态位
0x2E6A: BNE.S  -10              ; 未放总线则自旋（busreq 握手等待环）
0x2E6C: MOVE.B #$01,$A01FFF     ; 写 Z80 bank 寄存器
0x2E74: CMPI.B #$FF,$00F807     ; 轮询 Z80 RAM 邮箱 $F807
0x2E7A: BEQ.W  → 0x2E88
0x2E7E: BTST #0,$A11100 / BNE.S ; 再次等总线
0x2E88: MOVEM.L D0-D6/A0-A6,-(A7)
0x2E8A: MOVE.W $C00004,D0
0x2E90: ANDI.W #$0008,D0        ; FIFO empty 位
0x2E92: BEQ.S  -12              ; 等 FIFO 空
0x2E94: BSR.S → 0x29C?? (后续)
0x2E96: MOVEM.L (A7)+,...
```

结论：
- **Z80 驱动存在且使用标准 busreq 协议**（$A11100 bit0 轮询、$A11200 reset）
- **命令邮箱：Z80 RAM $F807**（SMPS 系协议特征，驱动为 SMPS 变体或自制；静态未找到 `DO NOT MODIFY` 横幅 → 非原版 SMPS，运行时识别）
- **Z80 bank 寄存器 $A01FFF 被 68k 写入**（值 1）
- V-int 内轮询 VDP FIFO empty 位 → 解释器 VDP 状态寄存器必须正确返回 bit5（FIFO empty=1）

## 5. 68000 静态扫描

### 5.1 代码区分布（32KiB 块 ≥90% 可解码启发式）

- 0x010000-0x020000（64 KiB）
- 0x1B0000-0x1B8000（32 KiB）
- 0x240000-0x260000（128 KiB）
- 0x270000-0x280000（64 KiB）
- 0x2A0000-0x2A8000（32 KiB）

头部区 0x00000-0x10000 混合代码+数据（入口 stub、V-int handler、大量常量表）。**注意**：启发式只算"可解码比例"，数据段大量指针表也会计入，重编译阶段（3.2）需要递归下降 + 数据引用扫描复核。

### 5.2 自修改代码（SMC）概率

精确形式（MOVE.W/L Dn,abs.L → 目标落在 ROM 范围）扫描：**0 处**。粗扫描（含误对齐）有数百处但均为噪声。判定：**SMC 风险低**。但按 skill §5.4 纪律，运行时 SMC 检测逻辑仍须实现并有单元测试（防线不可省）。

### 5.3 跳转表/指针表

**1185 个** ≥5 连续代码指针的 run（最大 35 项 @0x9AD8、29 项 @0xE778、26 项 @0xB0A4…）。格斗游戏特征（角色状态机、出招表、AI 表）。重编译阶段 3.2 的跳转表识别是本项目最大工作点。

### 5.4 Z80 驱动指纹

- 无 `DO NOT MODIFY` 横幅 → 非原版 SMPS
- 邮箱协议（$F807）+ busreq 握手与 SMPS 兼容 → 判定 **SMPS 变体/自制驱动**，运行时 dump Z80 RAM 后进一步识别
- $A11100 字节对 171 次、$A11200 27 次 → busreq/reset 使用频繁

## 6. 栅格特效用量评估

- H-int：向量指向 STOP 环 + reg#0 bit4 待运行时确认 → 初判**不使用逐行中断特效**（格斗游戏常规）
- HV 计数器读取：待运行时 trace（$C00008 读）
- DMA：V-int 内 FIFO 等待证实 DMA/FIFO 队列被使用；逐帧比对需要正确的 DMA 时长折算

## 7. 精度粒度决策表（ADR 编号在实现时落盘）

| 子系统 | 粒度决策 | 依据 | ADR |
|---|---|---|---|
| 68000 解释器 | 指令级 + 确定性周期表（不逐周期） | skill §1.10 | ADR-0002 |
| V-int/H-int | 扫描线级（V-int 在 VBlank 起点 224 行触发；H-int 不启用） | 向量表证据 | ADR-0003 |
| DMA/FIFO | 扫描线级折算 + FIFO empty 位正确返回 | V-int 轮询证据 | ADR-0004 |
| HV 计数器 | 行粒度（V 锁存）+ 运行时验证 | 待 trace | ADR-0005 |
| Z80/YM2612/PSG | 命令级（寄存器 dump 比对先行），Z80 busreq 在指令边界握手 | §4 协议证据 | ADR-0006 |
| 写 ROM 行为 | 总线忽略写 + 地址推进 | 入口 stub 依赖 | ADR-0001 |
| SRAM | 不支持（无声明），运行时若发现访问再补 | 头部证据 | ADR-0007 |

## 8. 里程碑建议（对齐 plan-v2 第八章）

1. M1 目标：解释器跑通 0x200 → 0x2FA 初始化 → 主循环 → 标题画面状态（内存级正确）
2. 关键验收点：TMSS stub 执行流 trace、V-int 挂接、Z80 busreq 握手不卡死
3. 本 ROM 无 H-int、无 SMC、无 SRAM → 解释器工作量集中在 **68000 完整指令集语义 + VDP 寄存器/DMA 行为**

## 9. 已知风险

1. 入口 stub 非标准（0x214 MOVEM 方向、0x226 内联 SEGA 数据）→ 首个运行时验证点
2. 头部校验和/字段布局不标准 → 不按头字段构建内存映射，用固定 3MB 线性映射
3. level4 向量 0xFFFFF000：若游戏运行时改写 reg#0 启用 H-int 且不改向量 → 会跳到 WRAM 数据"执行"——运行时监测
4. Z80 驱动为变体：音频阶段（2.3）不能直接套 SMPS 工具链假设，需先 dump 驱动识别
