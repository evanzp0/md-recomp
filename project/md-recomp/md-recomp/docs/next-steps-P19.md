# next-steps-P19（P19c 工作序）

> 日期：2026-12-11（P19b 轮产出）｜ 输入：v13 dump + GPGX
> `core/vdp_ctrl.c` 逐行核实 + 引擎探针 `p19b_dma_regs`/
> `p19b_ctrl_trace`/`p19_vram_dump`。全程串行前台。
> 取代本文件 P19a 版执行序（P19a/P19b 报告保持有效）。
> **注意：git 仓库自带 dump/v16 捕获经检验无效**（hvpk 名义 Y 但 hv
> 列恒 FFFF）——不得消费，P19c 必须用户重新捕获（验收：hv 列随行号
> 变化）。

## 一、P19b 轮做了什么（ADR-0041）

1. **VDP 端口地址层三处系统性语义错误发现并修复（ADR-0041，golden
   第十二次）**：①DMA 源地址 reg#21/22 颠倒 + reg#23 高位丢失 +
   类型 1 误判 ROM（真实源 = WRAM $FFDC00 解压缓冲）；②目的地址
   解码 `<<1` ×2 + 每字推进 `inc<<1` ×2（GPGX = `addr += reg[15]`
   字节单位）；③run_dma 无视 code 目标路由（逐帧调色板 DMA ×861 帧
   被写进 VRAM 而非 CRAM）。长度口径修正（0→0x10000 预递减）+
   完成后 reg#21/22/19/20 更新（GPGX 同构）。
2. **修复效果（v13 五帧对拍）**：f240 VRAM 11.1%→**0.00%（逐字节）**、
   f700 22.3%→**0.00%**、f760 44.5%→**14.4%**；VSRAM 五帧恒 0；
   时序回归零（a1/a3/a4/a9 逐项不变）。
3. **P19a §2.4"处理 tile 流缺失"作废**：GPGX 处理数据经
   DMA-from-WRAM（8811 笔）到达；CPU 数据口写仅 72 笔两侧同量级。
4. **残余 f744+ 分歧定性为内容差**（无平移相关性），分歧窗与 VM
   起始（f743/f746）+ P13/P15 $1FFB/$1FFC VM 门参数分歧吻合。

## 二、当前量化状态

| 观测 | P19a | **P19b** | GPGX |
|---|---|---|---|
| VRAM f240 / f700 | 11.1% / 22.3% | **0.00% / 0.00%** | 基准 |
| VRAM f760 | 44.5% | **14.4%** | 基准 |
| 游戏时钟（a1/a3/a9） | -4/-8 | **不变** | 基准 |
| golden | 第十次 | **第十二次（ADR-0041）** | — |

## 三、P19c 工作序（串行前台）

1. **v16 dump（用户侧，主前置）**：跑 `bizhawk_p17_z80rhythm_v16.lua`
   f=0..1800（预期 成功=50 失败=0 Z80=POLL hvpk=Y 且 hv 列随行号
   变化），回传全部 md_diag_v16_*。
2. **VM 门参数分歧定位（新主攻）**：$1FFB/$1FFC 写者（引擎 $81/$C1
   vs GPGX $41/$01）pc 反汇编 → game-state 来源 → 与 f746+ tile 流
   内容分叉点对齐。
3. **GPGX 行位实测（原任务 2）**：hv 列钉死链首/大编程/闭链 VM 行位。
4. **大编程节奏差审计（原任务 3）**：引擎侧 p17_chain_probe 数据
   ADR-0041 后重采有效（p19b_dma_regs 同轮构建）；v16 笔间距对照。
5. **闭链 VM 任务表对齐（原任务 4）**、**校验和段 +4 归因（原任务
   6）**：均待 v16。
6. **boot -4 归因（原任务 5）**：引擎侧事件枚举已就绪（p19b_ctrl_
   trace + p19_intro_probe）；GPGX 侧候选 = fill 计费差（2.0 vs 2.4
   周期/字节，ADR-0041 §三.1）+ DMA 计费口径（active 9 字/行 vs
   VBLANK 102 字/行）。
7. **回归纪律**：cargo test --workspace（golden 第十二次 = 基线）；
   接受的改动重固化 + ADR。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `verification/p19b-vdp-port-addressing-20261211/report.md` | P19b 报告 |
| `data/p19b_dma_regs_1800_{prefix,fixed}.csv` | DMA 寄存器快照（修复前/后） |
| `data/p19b_cpuw_1800_fixed.csv` | CPU 数据口写流全量 |
| `data/p19b_vram_cram_vsram_5frames_fixed.csv` | 五帧对拍汇总 |
| `crates/md-runtime/examples/p19b_{dma_regs,ctrl_trace}.rs` | 新探针 ×2 |
| `crates/md-runtime/src/vdp.rs` | ADR-0041 修复本体 |
| `docs/adr/adr-0041-vdp-port-addressing.md` | ADR-0041（accepted） |
| `verification/m1/frames-600.jsonl` | golden 第十二次重固化 |
