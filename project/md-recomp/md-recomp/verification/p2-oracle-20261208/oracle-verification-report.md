# P2 oracle 交叉验证报告：md_yuyusfws.BIN（BizHawk GPGX vs md-game）

> 日期：2026-12-08（P2-Z80 后续，Task ID：P2-ORACLE）
> 执行环境：BizHawk 2.11.1 / Genesis Plus GX（用户本机）vs md-game（本沙盒复跑）
> ROM：`rom/md_yuyusfws.BIN`，SHA1 `BDA69A39C059D977BA8D0E323A314564BDFB27AF`
> （两侧一致，排除 ROM 版本差异；region=NTSC、YM2612、Mega Drive，帧数 0-1800）
> 结论先行：**两份 dump 不一致。md_yuyusfws.BIN 在 GPGX 中 boot 链是走通的（f743 装配、f745 显示输出、Z80 驱动在线），
> "ROM 固有卡死 / Z80 驱动从未启动"（ADR-0018）的定性被 oracle 推翻。分歧全部定位为 md-game 引擎侧建模缺陷，已定位 1 处代码级根因并实验证实。**
> 按验证文档 §8 决策树：**Case B + Case C 同时命中**。ADR-0015/0016/0018 需按本报告修订。

## 1. 结论总览

| 观测项 | md-game（引擎） | BizHawk GPGX（oracle） | 判定 |
|---|---|---|---|
| `ready_1f2a`（Z80 RAM $1F2A 字读） | 恒 0（1801 帧） | f8=0x0100（上传期瞬态）；f745 起 139 帧=0x4000（驱动 busy 标志翻转） | **不一致** |
| `ram_fff807` | 恒 0 | 恒 0 | 一致 |
| `ram_fff512` | 恒 0 | f744 起 =2（健康值） | **不一致** |
| `ram_fff510` | 恒 0 | f745 起 =4（健康值） | **不一致** |
| `ram_fff563` | 恒 0 | 恒 0 | 一致 |
| `z80ram_sum` | f10 起 143055 恒定 | f10 起 293894，f750 起持续变化（Z80 在跑） | **不一致** |
| Z80 CPU | instr=0，从未执行 | 上传窗口内已执行（PC 0C→36→60），f744 起持续运行 | **不一致** |
| VRAM | 全 0（仅 DMA copy 空转） | f745 起写入（5035→36102 非零字节），display-on 达成 | **不一致** |
| CRAM/VSRAM | 全 0 | f1799 快照已填充（87/2 非零字节） | **不一致** |

双方 `z80_dirty` 占位列、行数（1801 数据行）、帧号语义均对齐；用户提供的
`md_oracle_dump.csv` 与当前代码 `cargo run -p md-game -- --headless 1800 --oracle-csv`
复现结果**逐字节一致**（数据可信）；GPGX 侧两次独立运行（初版脚本 + 诊断脚本）oracle 值完全一致
（仅补齐了初版缺的第 1800 行），**两侧数据均可复现、可信**。

## 2. 根因一（代码级，已实验证实）：68k→Z80 RAM 奇地址字节被丢弃（ADR-0006 错误建模）

`crates/md-runtime/src/z80.rs`（68k 侧接口，标注"仅偶地址生效，ADR-0006"）：

```rust
pub fn read8(&self, addr: u32) -> u8 {
    ...
    } else if a < 0x2000 {
        let idx = (a & 0xFFFE) as usize;   // 奇地址折叠到偶字节
        self.ram[idx]
    ...
}
pub fn write8(&mut self, addr: u32, val: u8) {
    let a = addr & 0xFFFF;
    if a < 0x1FFF {
        if a & 1 == 0 {                    // 奇地址字节写直接丢弃
            self.ram[a as usize] = val;
        }
    }
    ...
}
```

**真机语义**：busreq 授权后，68k 对 `$A00000-$A01FFF`（Z80 RAM）可以按字节读写**每一个**
地址（含奇地址），没有任何"仅偶地址生效"限制。上传例程（$38A7A，见 §4）为
`move.b (a0)+,(a1)+` 逐字节拷贝，奇地址字节全部被本引擎丢弃。

**证据（字节级）**：
- GPGX f10 快照：Z80 RAM `$0000-$0BFF` 与 ROM `$393FE..+0xC00`（驱动本体，3072 字节）
  **0 失配**，字节和 293894 = `z80ram_sum` 初值，精确吻合。
- md-game 同帧快照（本报告实验导出 `data/md-engine-snapshots/`）：仅偶地址字节与 GPGX
  一致，奇地址全部为 0；非零字节数 1175 ≈ 2363/2。
- 补丁实验（见 §5）：修复后非零字节数 = 2363，与 GPGX 完全一致；`z80ram_sum` 差 1 字节
  （293895 vs 293894，见 §7 遗留项 3）。

**顺带修复的关联缺陷**：68k 侧 `write8($A01FFF)`（每帧 V-int 的 $1FFF=1 帧同步写，$2E6C）
在原模型中同样被丢弃（a==0x1FFF 不落入任何分支），GPGX 事件日志证实该写每帧发生。

## 3. 根因二（行为级，已证实）：md-game 的 Z80 核心从未执行

md-game 摘要输出：`Z80CPU: instr=0`（1800 帧 0 条指令）。
GPGX 侧事实链：
- f1-f8：Z80 PC 0C→36→60（上传例程每分块 `move.w #$0,$A11200` 释放 reset 的 10-nop 窗口内，
  Z80 开始执行驱动序章：`DI;DI;DI; LD SP,$1F00; LD A,$01; LD ($1F2A),A`——f8 帧界读到的
  `ready_1f2a=0x0100` 正是这条 `LD ($1F2A),A` 的产物）；
- f9-f743：Z80 冻结（PC=60，reset 被上传尾段 `$38ACA` 重新置位并保持）；
- **f744：Z80 恢复运行**（PC 60→12E，RAM 差分每帧 60-130 字节，工作区 `$0C00+` 持续变化，
  $1F2A=0x40 busy 标志翻转，68k 以 ~9 次/帧轮询 `$A01F2A`、~30 次/帧做 busreq 收发握手）。

md-game 的 `reset_write` 模型（bit0 置位即 cpu_reset 并保持）+ ADR-0018"无第五个 release 点"
的静态结论，导致其 Z80 永远不跑。**GPGX 证明第 5 个 release 点真实存在**（f743-744，位于装配
状态机路径内，具体写入点未被 exact-address 钩子捕获，见 §7 遗留项 2）。

## 4. 根因三（行为级，已定位到机制链）：装配门控链在 md-game 中永不解锁

静态反汇编还原的 ROM boot 结构（GPGX 行为时序 + ROM 代码互证）：

```
V-int ISR $2E5E（每帧）:
  busreq 授权轮询 → 写 Z80 RAM $1FFF=1（帧同步）→ release
  → $2EA0: FFF510==0 ? → $2EA8: $2EE4 集群:
      FFF50E=$80（帧内标记）
      bsr $3030  （FFF500 bit0 → reg#3 bit6 切换）
      jsr $46a   （VDP 影子寄存器刷新，字跨步表 $F6D0+2k）
      jsr $3054  （★ 装配状态机入口）
      jsr $614   （DMA 命令清单执行：$F518 指针 → VDP）
      jsr $2514  （手柄采样）
  → $1FFF=0 → jsr $219ac（主任务）→ jsr $3a2e（★ 声音任务）→
    FFF500 bit0==1 ? 跳过/执行工作集群（$233C/$4E0/$B5A/$C80/$22DA/$1232/$D24）
  → $2F6E: clr.b FFF50E

$3054 状态机（每帧）:
  FFF512 变化检测（FFF514）→ $3084 状态迁移表
  → $3090: 按 FFF512 跳表分发（state 0 → 装配路径，含 $4520: FFF512=2、$30BA: FFF510=4）
  → ★ btst #4, byte[$F6D1]（= reg#0 影子值字节）：bit4=1 ? FFF50F=1（解锁）: clr（锁死）

$30BA 装配例程:
  lea $319a → 拷贝 80 字节重载表到 WRAM $FFF000
  move.w #$4,$f510.w（FFF510=4，GPGX f744 事件 ✓）
  bset #4,$f6d1.w（reg#0 影子值 |= $10 → 下一帧 $3054 解锁）
  bset #4,$f6d1 + $f6d0 刷新 → VDP
  VDP DMA 设置（VRAM $5080 清屏）
  ★ 其调用者为间接调用（无 JSR abs.L 直引；与 P2 文档 §3 的结论一致）——调用链入口
    未定位（遗留项 1），但 GPGX 事件证明它在 f743-744 确实执行了。
```

**GPGX 实测 boot 时序**（帧界 PC 采样 + 事件 + 快照）：
- f0-f8：Z80 握手 + 驱动上传（3072 字节，4 分块，与 8 条 $A11200 事件吻合）
- f30-~f400：**整 ROM SEGA 校验和**（$4302 循环，$200-$2FFFFF 共 1,572,607 字迭代 ≈ 344+ 帧；
  ROM 实际校验和 $D13B 与头部一致，会通过）。帧界 PC 4312/4314/4316 采样 299 帧。
- f400-f742：intro/音乐序列器运行（$2C9E 通道调度器，$2D0C 跳表，FM 直写路径），
  busreq/$A01F2A 握手事件 8-16 次/帧。
- f743：FFF512=2；f744：FFF510=4 + Z80 唤醒 + busreq 收发爆发（190 对 assert/release）；
  f745：VRAM 首次写入（DMA 走 $614 执行 $125A 构建的清单）；f745-f1799：游戏运行
  （WRAM 快照 FFF50E=$C0/$80、FFF50F=1、FFF540=6、f1799 FFF500=$81）。

**md-game 实测**：帧界 PC 恒 $3048（ISR 内 $3030 例程中点，采样相位差所致，非分歧）；
ISR 结构与 GPGX 一致但门控条件永不满足：FFF500=0、FFF50F=0、reg#0 影子值恒 $04（bit4=0）、
FFF512/FFF510 恒 0。**校验和循环 0 帧采样（直方图 $400-4FF 仅 0.3%）**，intro 序列器时代
不存在——即 md-game 的 68k 在"校验和 → 装配触发"之间停滞（主循环空转 + ISR 每帧走一遍
锁定态流程）。

**要点**：装配触发（间接调 $30BA 的那一跳）在 GPGX 于 f743 发生、在 md-game 永不发生。
其上游驱动（任务表/intro 序列完成信号）尚未完全定位（遗留项 1），但**已排除**以下假说：
- 不是上传内容损坏导致（§5 实验：修复上传后门控仍不开）；
- 不是 V-int 频率问题（两侧 exc/帧号一致）；
- 不是 busreq 授予时序问题（md-game 即刻授予模型下握手全部通过，两侧握手频次一致）。

## 5. 验证性实验：修复 z80.rs 读写模型后的复跑结果

临时补丁（**已从交付树还原**，原文备份于报告附带的 `proposed-fix-z80-interface.md`）：
```rust
// read8:  } else if a < 0x2000 { self.ram[a as usize] }        // 真·字节读
// write8: if a < 0x2000 { self.ram[a as usize] = val; }        // 真·字节写（含 $1FFF）
```
结果（`--headless 1800`）：
- Z80 RAM 非零字节 1175 → **2363（= GPGX 精确一致）**；f10 sum 293895（差 1，见遗留项 3）；
- `z80_dirty`、`ram_fff807`、`ram_fff563` 依旧一致；`ram_fff512/fff510` 仍为 0；
- **装配门控依旧不开** → 证明根因一与根因三相互独立，门控另有上游触发。
结论：根因一修复是必要条件（音频驱动内容正确的前提），但不解决 boot 停滞；根因二、三需另行修复。

## 6. 对 Phase-2 结论的修订建议

1. **ADR-0018（ROM 构建缺陷 / Z80 驱动从未启动）→ 推翻**。oracle 证明 ROM 在硬件精度
   参考实现下 boot 走通至显示输出。建议改写为"md-game 引擎时序/建模分歧（Case B+C）"，
   并保留 GPGX 数据作依据。
2. **ADR-0006（68k→Z80 接口"仅偶地址生效"）→ 删除**。按真机语义改为全字节读写；
   修复 diff 见 `proposed-fix-z80-interface.md`（已实验验证上传内容一致）。
3. **ADR-0015（busreq 即刻授予）→ 维持**。握手轮询两侧均通过，频次一致，不是分歧源。
4. **ADR-0016（$1FFF bank 寄存器）→ 待复核**。68k 每帧写 $A01FFF（V-int 帧同步）在 GPGX
   中按 RAM 字节落地；Z80 侧 wr_mem($1FFF) 的 bank 语义是否成立需对照 GPGX 源码确认。
5. P2 文档 §5 的"遗留 oracle 验证"关闭：oracle 已执行，结论为 Case B+C。
6. 验证文档（md-recomp-p2-verify.md）§4/§8 的"预期：$1F2A 恒 0、z80ram_sum 跳变后恒定"
   的前提（ADR-0018 定性）不成立——该预期本身来自被推翻的定性。

## 7. 遗留项（后续工作清单）

1. **装配触发链入口定位**（根因三的上游）：$30BA 为间接调用，GPGX 于 f743 触发。
   建议两侧动态对拍：GPGX 侧用 Lua `memory.registerexec`/断点盯 $30BA/$38AA6/$4302/$2C9E
   入口与 WRAM 任务表（$FF12-$FF4F、$FFF530、$FFF54E）写入；md-game 侧用 `--trace-pc`
   高频采样或给 `System.trace` 增加 Exec 事件，对比首个 68k 控制流分歧点。
2. **第 5 个 Z80 release 点的具体写入地址**：GPGX f743-744 恢复 Z80 运行，但 exact-address
   钩子（$A11200）未捕获对应写。可能经 $A112xx 别名（GPGX 按 addr&0xFF00 解码）、
   (An) 计算地址或装配状态机内的特判路径。复核时 GPGX 源码 `z80_write()` 的地址掩码为准。
3. **补丁后 z80ram_sum 残差 1 字节**（293895 vs 293894@f10）：GPGX 侧 Z80 在上传窗口执行了
   `LD ($1F2A),A`（写 1），随后被清 0；md-game 修复根因二（Z80 执行）后预计自动对齐。
   修复根因二时需一并验证 md-game 在上传 release 窗口内是否会执行 Z80（GPGX 行为：
   reset 释放窗口 + busreq 仍授权时是否步进，需按 GPGX 源码对齐 `z80_run` 条件）。
4. **诊断脚本钩子 PC 列可信度**：事件 CSV 的 `pc68` 列在 GPGX 钩子回调中呈滞后/偏移
   （如 FFF510=4 写报告为 $126C、$A11100 握手报告为调用点 PC）。地址/值可信，
   PC 仅作区域级参考。下一轮 trace 需改用 `memory.registerexec` 或 Debugger 断点。
5. md-game 侧 `--oracle-csv` 第 0 行与 BizHawk framecount=0 对齐良好（两侧全 0），
   帧号语义无需调整；GPGX 初版脚本缺第 1800 行的问题已在诊断脚本修复（本次数据完整）。

## 8. 证据清单（本目录）

| 文件 | 内容 |
|---|---|
| `data/md_oracle_dump.csv` | md-game 侧逐帧观测（用户提供，经复跑验证逐字节一致） |
| `data/bizhawk_oracle_dump.csv` | GPGX 侧逐帧观测（诊断脚本输出，1800 帧完整） |
| `data/bizhawk_frames.csv` | GPGX 逐帧扩展观测（PC/peek/事件计数） |
| `data/bizhawk_events.csv.gz` | GPGX 总线事件日志（157,439 行，gzip） |
| `data/md_diag_{z80,wram,vram,cram,vsram}_f*.bin` | GPGX 内存快照（帧 10/745/749/750/1799/1800） |
| `data/md-engine-snapshots/md_game_z80_f0010.bin` | md-game 引擎同帧 Z80 RAM 快照（实验导出） |
| `proposed-fix-z80-interface.md` | 根因一的修复提案（含实验数据） |

复现命令：
```bash
# md-game 侧（本报告复跑于干净树，结果与用户提供 CSV 逐字节一致）
cargo run -p md-game -- --headless 1800 --rom rom/md_yuyusfws.BIN --oracle-csv out.csv
# 诊断 example（Z80/WRAM 快照导出，供与 data/*.bin 对拍）
cargo run -p md-runtime --example diag_dump -- rom/md_yuyusfws.BIN 10 /tmp/mdg
```

## 9. 修复执行记录（P2-ORACLE-FIX-001，2026-12-08）

按本报告 §2/§3 定位的根因链执行修复，契约见 `docs/contracts/P2-ORACLE-FIX-001.md`，
决策记录见 `docs/adr/adr-0019-z80-full-byte-and-interleave.md`。

### 已合入修复（cargo test --workspace 90 项全过）

| # | 根因 | 修复 | 验证 |
|---|---|---|---|
| 1 | §2 根因一：68k→Z80 RAM 奇地址字节丢弃 | z80.rs read8/write8 全字节语义（按 proposed-fix diff） | 2363 非零字节 = GPGX 逐字节一致；新增 2 单测 |
| 2 | §3 根因二：Z80 从未执行（行末批量模型） | system.rs 改 68k 指令边界交织（228/488 债务折算，`run_upto`） | Z80 instr=15（序章执行）；新增 1 单测 |
| 3 | 新发现：`CMP (An)`（0xB088 等）被误判非法 | exec_dataop 删除错误防御 | 探针实测校验和循环恢复 1,572,608 迭代量级 |
| 4 | 新发现：MOVE 不设置 N/Z | exec_move 补 set_nz + 清 C/V | f30 起 z80ram_sum=293894 与 oracle 精确一致；新增 1 回归测试 |

### 修复后对拍（md_oracle_dump_after_fix_1800.csv，本目录）

- f30-f743：六列观测与 `bizhawk_oracle_dump.csv` **完全一致**（z80ram_sum=293894
  精确对齐 —— 本报告 §7 遗留项 3 的残差随根因二修复在 f30 前消除）。
- f744 起：引擎未达成装配触发（FFF512=2/FFF510=4/ready_1f2a=0x4000），为当前
  唯一分歧链（见 §10 根因八）。

### §7 遗留项状态更新

- 遗留项 1（装配触发链入口）：**未关闭** —— 引擎侧修复推进至 f743 前全对齐，
  f744 的触发步仍缺，需 BizHawk v3 dump（bizhawk_p3_gate_trace_v3.lua）。
- 遗留项 3（z80ram_sum 残差 1 字节）：**已关闭**（f30 起精确一致）。
- 遗留项 5（帧号语义）：维持良好。

## 10. 根因八（修复执行中新发现的卡死层，转入 P3）

引擎 f~311（校验和循环期间）V-int 打断于 $41BC；随后 $3596 例程读 $F7xx 结构
得全 FF，$3F2D `MOVEA.W (0,A5),A7` 把 $FFFF 装进 A7（SP）→ 栈崩坏 → 68k 卡死
$3FE STOP（V-int 因 STOP #$2700 的 IPL=7 不再唤醒）。GPGX f10 快照中
$F700=$00 04 0F 0F、$F729=04 0F 0F、$F7D0 区非零 —— 结构初始化者未定位。
处置：BizHawk v3 脚本（`project/md-recomp/bizhawk_p3_gate_trace_v3.lua`）dump
$F700-$F7FF 结构演化（每 50 帧 task 快照 + W_STRUCT 写事件）+ 装配链 EXEC 断点
（$30BA/$30D4/$3054/$3090/$3084/$2FF4/$219AC/$3A2E/$2C9E/$2D20/$2D4C），
跑满 1800 帧后回传，按首个分歧帧法回填。

### 复现命令（修复后树）

```bash
cargo test --workspace          # 90 项
cargo run -p md-game -- --headless 1800 --rom rom/md_yuyusfws.BIN --oracle-csv out.csv
diff out.csv verification/p2-oracle-20261208/data/bizhawk_oracle_dump.csv   # f744 起为唯一分歧链
cargo run -p md-runtime --example checksum_probe -- rom/md_yuyusfws.BIN    # 校验和循环探针
```
