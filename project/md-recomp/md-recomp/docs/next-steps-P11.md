# next-steps-P11（取代 next-steps-P10.md）

> 日期：2026-12-10（P11 轮产出）｜ 输入：v7.3 dump + 引擎侧探针（本轮
> 无需用户 dump）。全程串行前台。

## 一、本轮做了什么

1. **$1FFD 解除链钉死**（P11 任务 1）：全 8KB 扫描 $1FFD 写点仅 2 处
   （引导 $003F + 停止路径 $06F8）；停止路径 $06CE 三个入口条件全部
   反汇编钉死（DAC 流 `CP E` 终结 / 通道 1 全完成查 $1FA6 / 通道 2
   对称查 $1F86）。详见 verification/p11-mailbox-release-20261210/report.md §3。
2. **根因双修复（ADR-0034）**：
   - a：$6000 bank = Sega 9-bit 串行移位协议（旧"最后写直取"→ bank
     8，实为 9——首拷贝块 ROM[0x4803C] 128/128 交叉验证）。
   - b：DD/FD 页 0x66/0x6E 目标改主寄存器 H/L（GPGX 观测行为；旧
     IYL/IYH 映射使指针装载变 IY 自间接 → 拷贝源 $4001 → 音乐缓冲死）。
3. **通道状态机对拍**（P11 任务 2）：e0739 前全零一致；e0789 起通道
   指针推进速率结构分歧（引擎 $1FC6 快进 +121 vs GPGX +9；引擎 $1FB2
   停滞 vs GPGX +0x48；$1FFB 参数 $81 vs $41 上游分歧）。
4. **观测插桩**（纯 additions）：banked_read_watch / low_write_watch /
   Z80TraceEvent.regs（指令级寄存器快照）+ p11_mailbox_trace 五件套。
5. **回归**：golden 第七次重固化（hash 公式 v3：bank 2 字节），
   cargo test --workspace 全绿（91+1+5）。

## 二、当前量化状态

| 观测 | P10 | **P11** | GPGX |
|---|---|---|---|
| ready 脉冲帧(>f100) | 105 | **129** | 139 |
| 最优 lag 重合率 | 15.1%（lag=12） | **21.7%（lag=-19）** | ≥90% 未达 |
| $0C00 音乐缓冲 | 全 0xFF（死） | **真实音乐块，序列与 GPGX 一致** | 一致 |
| $1FFD | 0x80 挂死 | **e741 停止路径释放 ✓**；e789 后 0x80 重挂 | f0800=0x80→f1200=01（GPGX 亦经历 0x80→清）|
| e0722↔f0733 全快照 | 分歧 | **0 差异** | — |
| z80ram_sum 尾差（lag=11） | — | +78,698 | — |

## 三、P12 工作序（串行前台）

1. **通道处理器推进路径钉死（最高优先）**：反汇编 $02DA/$0346/$0515/
   $0581 四通道处理器的指针选择与推进条件（重点：$1FB2-3 vs $1FC6-7
   两个候选指针的使用场景）；引擎探针逐帧快照 $1FB0-$1FCF 全块。
   假设：引擎通道处理器读错指针/绕过了 $1F2A 字节锁门控。
2. **$1FFF 窗口对拍**：引擎侧 p11_mailbox_trace（$1FFF 逐行采样可
   直接加 FFF 行）vs **GPGX v8 dump**（`bizhawk_p11_mailbox_v8.lua`
   已产出——FFF 行 = $1FFF==1 的行号，直接对齐流自旋窗口）。若
   GPGX 窗口显著更长，修引擎 68k 侧 $1FFF 写-清时序（$2E6C/$3254/
   $2FD6 路径）。
3. **$1FFB 上游分歧**：v8 的 W_A01FFB 事件流对照引擎 68k 提交块
   来源（game-state 命令队列内容差）——若 68k 状态已分歧，回溯首个
   分歧帧（可能远早于 f733，或与 boot 期欠账相关）。
4. **修复 + ADR-0035**：按 1/2/3 结论修；回归纪律 = cargo test
   --workspace + headless 1800 对拍（lag=11 全量快照六帧 + z80ram_sum
   双轨）+ golden 重固化（若哈希变）。
5. **验收**：ready 脉冲序列 lag 对齐重合率 ≥90%（口径见 P11 报告 §6
   —— lag 搜索范围 ±30，重合率 = |E∩(G-L)|/|E|）。
6. 收尾：更新 handoff.md → 清理 /tmp/p11* → 打包（不含 rom/、target/）。

## 四、本轮产物

| 文件 | 说明 |
|---|---|
| `docs/adr/adr-0034-z80-bank-serial-and-fd-hl-mapping.md` | 双修复决策 |
| `verification/p11-mailbox-release-20261210/report.md` | 本轮报告 |
| `crates/md-runtime/examples/p11_mailbox_trace.rs` | 主探针（五件套 CSV）|
| `crates/md-runtime/src/z80.rs` | ADR-0034 双修复 + 三观测插桩 + bank u16 |
| `crates/md-runtime/src/frame.rs` | bank 哈希 v3 |
| `project/md-recomp/bizhawk_p11_mailbox_v8.lua` | **v8 dump 脚本（P12 步骤 2 需用户回传）** |
