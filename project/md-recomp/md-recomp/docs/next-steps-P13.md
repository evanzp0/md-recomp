# next-steps-P13（P14 工作序）

> 日期：2026-12-10（P13 轮产出）｜ 输入：v9 dump + GPGX system.c 源码 +
> ROM 反汇编 + 引擎 p13_vm_writer_trace。全程串行前台。
> 取代 next-steps-P12.md。

## 一、本轮做了什么

1. **ADR-0027 光栅模型 GPGX 源码级验证**：`system_frame_gen` 四段
   H-int 逻辑与引擎 run_line 逐一一致；ADR-0035 四候选点证伪；
   ADR-0035 → superseded，ADR-0036（accepted）接替。
2. **P12 认知修正**：$F510/$F512 为大端字（低字节 $F511/$F513），
   引擎实测 0004/0002 与 GPGX 同态，仅相位早 1 帧 —— "VM 永不运行"
   表述作废。
3. **声音 VM 使能链全图钉死**（$2EA0 两路 → $3054 → $3084 状态迁移
   分发 → $3090 逐帧分发 → $F50F=$F6D1 bit4；reg#10 09/B8/DF 三写点
   全在 VM/WRAM 代码内；$32D6 全 ROM 唯一调用点 = WRAM 09 态尾 $32CA）。
4. **bit6 缺失机制**：09 态 H-int（每帧唯一 $32D6 调用）进入时
   $F50E bit7=0（引擎）；bit7 存活窗口 = V-int $2EE4 写 0x80 到
   $2F6E clr 的跨度 —— 引擎链 76 行（跨帧 l=224→l=39），GPGX 要求
   ≥242 行或 clr 被跳过。**分歧本质 = 68k 链路时长，非光栅计数**。
5. **回归**：cargo test --workspace 全绿（本轮零运行时改动）；
   ready 重合率基线复现（129 帧 / 21.7% @ lag=-19）。
6. **v10 dump 脚本产出**：`bizhawk_p13_vmchain_v10.lua`（GPGX 侧
   $F50E/$F50F/$F510-517/$F6D1 写钩 + frames 扩展列，lupa 语法冒烟
   通过）。

## 二、当前量化状态

| 观测 | P12 | **P13** | GPGX |
|---|---|---|---|
| ready 重合率 | 未重测 | 21.7% @ lag=-19（复现） | ≥90% 未达 |
| $F50F/$F510/$F512 | "引擎=0000（误读）" | **引擎 01/0004/0002** | 01/0004/0002（f745+）|
| VM 状态迁移帧 | 未识别 | 引擎早 1 帧（f731/732 ↔ span743/744） | — |
| bit6 产生窗口 | 未定位 | **09 态 $32D6 @ l=204，进入 bit7=0** | C0 @ f745 VS |
| V-int $2EE4 链长 | 未测量 | 引擎 76 行（clr @ l=39） | ≥242 行或跳过（推算） |
| cargo test --workspace | 全绿 | **全绿** | — |

## 三、P14 工作序（串行前台，前置 = 用户回传 v10 dump）

1. **v10 dump 回传对拍（最高优先）**：v10 `W_F50E`/`W_F5xx` 写者
   序列（带 68k PC）↔ 引擎 `p13_vm_writer_trace` 逐帧对齐。判读要点：
   a) GPGX 每帧 $2EE4(0x80)/$2F6E(clr) 是否成对出现、跨帧否；
   b) $32DC（bset#6）首次出现帧/后续分布；
   c) $331A（bclr#6）出现帧 = bpl 路径帧（f746 VS=80 的来源验证）。
2. **链路时长标定**：按对拍结果在引擎侧定位短耗点（候选优先级：
   ① busreq 授予延迟（ADR-0031 口径 vs GPGX `busreq` 语义）；
   ② YM 等待环 `cmp.b ($C00008),d0/bhi` 的 $C00008 读缓冲语义；
   ③ $2514/$3A2E 音乐链分支条件（$F500 bit0））。每次只改一处，
   跑 `p12_f50e_trace` 验证 0x40/0xC0 出现，再 `p10_ready_rhythm`
   验证重合率。
3. **$1FFB/$1FFB 参数复核**：bit6 修复后重跑 e789-f805 对拍
   （0x81→0x01/0x41/0xC1 收敛）。
4. **块相位复核**：`$1FE2-3/$1FE4-5` 与 `$0C00` 缓冲首块对齐。
5. **回归纪律**：cargo test --workspace + golden（若哈希变 →
   MD_RECOMP_REGEN=1 重固化 + ADR 记录）。
6. 验收：ready 重合率 ≥90%（lag ±30）→ 装配相位 11 帧重评 →
   VRAM 重对拍 → 2.2 人工关卡前置（p6_vram_dump）。
7. 收尾：更新 next-steps-P13/handoff.md → 清理临时文件 → 打包
   （不含 rom/、target/、.git/）。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0036-vm-enable-chain-and-hint-model-verified.md` | 决策记录（accepted）|
| `docs/adr/adr-0035-f50e-bit6-hint-order.md` | 状态 → superseded |
| `verification/p13-vm-chain-20261210/report.md` | 本轮报告 |
| `verification/p13-vm-chain-20261210/data/` | p13_vm_writer_trace.txt + p13_ready_rhythm.csv.gz |
| `crates/md-runtime/examples/p13_vm_writer_trace.rs` | VM 链写者 PC 探针 |
| `project/md-recomp/bizhawk_p13_vmchain_v10.lua` | **v10 dump 脚本（P14 前置输入）** |
