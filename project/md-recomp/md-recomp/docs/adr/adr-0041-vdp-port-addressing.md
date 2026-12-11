# ADR-0041: VDP 端口地址层 GPGX 同构（DMA 源/目的地址解码/推进/目标路由）

日期：2026-12-11（第二十五轮 / P19b 引擎侧）｜ 状态：**accepted**
（golden 第十二次重固化，4+1+91+1 全绿）

## 一、背景

P19a 的 VRAM 分歧定位（任务 6）把 f760 分歧归因为"游戏状态分歧
（处理 tile 流缺失）"，上游嫌疑 = P15 $1FFB/$1FFD。本轮按 P19b 工作序
第 7 项做 $C00004/$C00000 写钩探针时，从 DMA 触发时的原始寄存器快照
（r19-r23）发现疑点，逐层对照 GPGX `core/vdp_ctrl.c`（Charles MacDonald
原版代码，ekeeke/Genesis-Plus-GX master）逐行核实后，确认引擎 VDP 端口
地址层存在**三处系统性语义错误**——它们叠加在一起伪造了 P19a 观察到的
"状态机分叉"表象。

## 二、三处错误与修复（GPGX 同构）

### 2.1 DMA 源地址模型（reg#21/22 左右颠倒 + reg#23 高位丢失 + 类型 1 误判 ROM）

GPGX 真实语义（vdp_ctrl.c）：

```
dma_src = (reg[22] << 8) | reg[21];        // reg#21 = 源 A7-A1 低位字节
source  = (reg[23] << 17) | (dma_src << 1); // reg#23 低 7 位 = A17-A23，位 7-6 = 类型
dma_func[reg[23] >> 4]:  0-3 = ROM 外区（128K 窗口回绕）
                         4-7 = WRAM 内区（vdp_dma_68k_ram）
                         8-B = fill, C-F = copy
```

旧引擎：`src = (r21<<8)|r22`（左右颠倒）、`s = src*2`（丢 r23 全部位）、
类型 0/1 都按 ROM 读。实测：游戏全部 8811 笔类型 1 DMA（r23=0x7F，
r22=0xEE，r21=0x00）真实源 = WRAM $FFDC00（解压 tile 缓冲），旧引擎读
ROM $1DC（头部 ASCII）→ 热块 #8-#10 写入头部空格，构成 P19a"引擎 =
原始 ROM tile"假象。

修复后：类型 0 = ROM 外区（base = r23<<17，128K 窗口回绕，bus_read8
同款镜像语义）；类型 1 = WRAM[(dma_src<<1) & 0xFFFF]（64K 回绕）。

### 2.2 目的地址解码与推进

GPGX：`addr = addr_latch | (data & 0x3FFF)`（阶段 1，无移位，保留
A15-14 锁存）；每次访问（vdp_bus_w 尾部 / DMA 每字）`addr += reg[15]`
（**字节单位**）。旧引擎：阶段 1 `(w & 0x3FFF) << 1`（×2）、每字推进
`inc << 1`（×2）。实测同一命令对 P1=$4800/P2=$0080：GPGX 落 $0800、
旧引擎落 $1000（GPGX $0806 特征串 `0111 0001 6667...` 在引擎 $1006
找到 = 恒 +$800 平移）。

### 2.3 目标路由（DMA 无视 CRAM/VSRAM）

GPGX vdp_bus_w 按 `code & 0x0F` 分路：写 0x01=VRAM / 0x03=CRAM /
0x05=VSRAM；读 0x00=VRAM / 0x04=VSRAM / 0x08=CRAM。旧引擎 run_dma
一律写 VRAM——游戏的逐帧整幅调色板 DMA（pc=$003026，64 字，
r23=0x7F、源 WRAM $FFE000，×861 帧）被写进 VRAM $0000-$007F
（HScroll 表区）而非 CRAM，构成 f240 低 2KB 差异（0x0EEE 0x0EC0
0x0EA0... = 调色板梯度字）与"处理数据"假象的一部分。

修复后：ctrl_phase2 按 `code & 0x0F` 设 target；run_dma 经 dma_bus_w
按 target 路由，语义与 CPU 数据口字写（data_write）完全一致。

### 2.4 附带修正（同属地址层）

- 长度寄存器 = 预递减计数器：0 → 0x10000（GPGX 同构）；旧实现 +1，
  512 字 DMA 尾部多写一字垃圾。此为唯一计费影响（-4 周期/笔）。
- 完成后 reg#21/22 += 长度原值、reg#19/20 = 0（GPGX
  vdp_dma_update 完成路径同构）。
- VRAM copy：源 = dma_src 字节地址直读；GPGX 内部 ^1 字节通道翻转
  在 dump 字节序（dump[i] = internal[i^1]）下抵消，引擎直读直写；
  目的按 auto_inc 步进。本 ROM 0 笔 copy（纯正确性修复）。

## 三、有意保留的偏差（记录在案，P19c 候选）

1. **fill 长度口径**：GPGX fill = raw 字节（0→0x10000）、逐字节
   `addr += reg[15]`、字节落 `addr^1`（auto_inc=2 时只填半字节道）。
   引擎维持 raw+1 个字 × 2 字节连续写、2 周期/字节（P16 校准口径，
   262144 周期 f3 fill 不变）。本 ROM 唯一 fill = f3 零值清零
   （零值 × 已清零 VRAM → 内容等价），观测无差。若改变计费将整体
   平移游戏时钟 ~1 帧，须与 v16 数据一起校准。
2. **DMA 计费**：维持 4 周期/字（=GPGX VBLANK 速率 102 字/行），
   active 显示期 GPGX 实为 9 字/行（ADR-0029 校准基准），差异计入
   校验和段 +4 任务（P19b 工作序第 6 项，需 v16）。

## 四、验证证据（data/）

1. **五帧 VRAM/CRAM/VSRAM 对拍（ADR-0041 后引擎 vs v13 GPGX）**：
   f240 VRAM 差异 11.1% → **0.00%（0 字节）**；f700 22.3% →
   **0.00%（0 字节）**；f744 28.3% → 10.7%；f750 32.7% → 11.3%；
   f760 44.5% → **14.4%**。VSRAM 五帧 0 差异。CRAM f240 28B /
   f700 102B（上游调色板缓冲内容差）、f744+ = 0。
2. **特征串平移实验**：修复前 GPGX $0806 特征串在引擎 $1006 命中
   （恒 +$800）；修复后全域无平移相关性（±$100/200/400/800 匹配率
   ≈ 零基线）→ 残余分歧为内容差而非地址差。
3. **DMA 寄存器快照**（p19b_dma_regs，1800 帧全量）：类型 1（WRAM
   源）8811 笔、类型 0（ROM 源）1562 笔、fill 1 笔；DMA 总停摆
   5,571,824 周期；无失控长度（最大 len_raw = 1184）。
4. **时序回归 = 零**：里程碑 a1 f11 / a5 f10 / a3 f322 / a4 f564 /
   a6 f581 / a9 f736 与 ADR-0040 后基线逐项相同（地址层改动不触碰
   计费），boot -4 / 校验和段 +5 口径不变。
5. cargo test --workspace：4+1+91+1 全绿（golden 第十二次固化，
   MD_RECOMP_REGEN=1）。

## 五、后果

- f700 之前（boot + 标题校验和段 + 链开）引擎与 GPGX **逐字节一致**
  ——P18/P19a 的"VRAM 分歧随时间增长"主体（地址/源错误）已消除。
- 残余 f744+ VRAM 分歧（f760 14.4%）＝ 真实游戏状态分歧：f746-751
  第二轮 tile 流（WRAM $FFDC00 流式缓冲）内容两侧不同，与 P13/P15
  $1FFB/$1FFC VM 门参数分歧（引擎 $81/$C1 vs GPGX $41/$01）时间窗
  吻合（VM 起始 f743/f746），P19c 主攻方向。
- P19a 报告 §2.4 的"处理 tile 流缺失 / CPU 写数千笔"推断**作废**：
  GPGX 的处理数据经 DMA-from-WRAM 到达（8811 笔），非 CPU 写；
  "0 WRAM 命中"是源地址错误的副产品。
- 诊断增强：TraceKind 新增 VdpDataWrite（pc 归属）；CtrlWord/DmaStart
  事件补 pc（纯诊断，不影响仿真）。
