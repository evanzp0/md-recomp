# 任务契约 P2-Z80（Phase 2 主线：Z80 解释器 → 驱动执行 → 握手）

## 任务 ID

P2-Z80（调用方会告知你的 Task ID 为 **P2-Z80**）。

## 背景（必读）

仓库 `/home/z/my-project/md-recomp/`。M1 已交付 68000 解释器 + 总线 + 调度器
（56 项测试通过）。`docs/runtime-verification-M1.md` §6 确定下一步：Z80 解释器。
`docs/recon-report.md`、`docs/adr/adr-0001..0014` 为既有决策；ADR-0014 刚修复了
68000 abs.W 符号扩展缺陷。ROM 在 `/home/z/my-project/upload/md_yuyusfws.BIN`
（**不入仓库**）。

## 静态侦察结论（本契约的 Ground Truth，实现不得偏离）

68k 上传例程（ROM 0x38A76-0x38ACC，quirk PC 相对约定 ADR-0012）：
- 从 **ROM 0x393FE** 复制 **6144 字节** 到 $A00000（Z80 RAM $0000-$17FF）
- 期间 busreq 断言握手（0x38A84 `MOVE.W #$0100,$A11100` + BTST #0 轮询）
- 结束时 Z80 处于 **reset 保持态**（0x38ABA），总线归 68k

Z80 驱动（ROM 0x393FE 起）静态解码证实的关键事实：
- 首指令 `LD ($1F2A),A`（A=0）→ **就绪标志 $1F2A**（68k 轮询 $A01F2A 等非零）
- `LD HL,$4002 / LD (HL),$B6` → **YM2612 内存映射在 $4000-$4003**
  （$4000=addr0, $4001=data0, $4002=addr1, $4003=data1）
- `LD SP,$1FC0`；变量区 $1FF8-$1FFF、$1F86/$1F87/$1FA6/$1FA7、$1FC0-$1FC5
- `LD ($6000),A` ×2 → **bank 寄存器 $6000**（同时 $1FFF 写也出现 ×3）
- 指令前缀分布：DD(IX)×33、FD(IY)×40、ED×84、CB×4、HALT(0x76)×4
- 驱动为编译器生成风格（SDCC 系），含 `LD IX,(nn)` 序列

## 实现范围

### 1. Z80 解释器（`crates/md-runtime/src/z80.rs` 扩展，不得破坏既有公共 API）

保留现有公共接口：`Z80::new/reset/read8/write8/busreq_write/busreq_read/reset_write`、
pub 字段 `ram/bank/busreq/reset_line`（bus.rs/system.rs/frame.rs/main.rs 依赖）。

新增 Z80 CPU 状态 + `run(cycles, bus)` 主循环：
- 全寄存器：A/F/B/C/D/E/H/L（+影子 EXX）、IX/IY、SP、PC、I/R、IFF1/2、IM、HALT 态
- 指令集要求：全部基础指令（LD/ALU/JP/JR/DJNZ/CALL/RET/PUSH/POP/EX/EXX/INC/DEC/
  rotates/CP/CPL/NEG/SCF/CCF/DI/EI/HALT/RST/IM）、DD/FD 前缀常用子集（含
  LD/LD(nn)/ADD/ADC/SUB/SBC/AND/XOR/OR/CP/INC/DEC/shifts 若驱动用到）、
  ED 子集（LD A,(nn)/LD(nn),A、IN/OUT、SBC HL/ADC HL、NEG、RETI/RETN、
  块指令 LDI/LDIR/CPI/CPIR/INI/OTIR 及非重复变体若驱动用到）、CB 全部常用 rotate/shift
- 标志位：Z80 真实语义（S/Z/H/PV/N/C；PV=奇偶或溢出按指令；DAA）
- EI 延迟（下一条指令后才可响应中断）；HALT 等待 INT
- 周期数：近似标准表即可（ADR-0002 精神：确定性 > 精度），写入 ADR-0015
- 中断：INT 线电平触发（来自 YM2612 timer 溢出，见下）；IM0/1/2 都实现
  （IM0 无向量源时按 IM1 $0038 兜底并记录）；RETI 清 INT 保持逻辑

### 2. YM2612 寄存器模型（新文件 `crates/md-runtime/src/ym2612.rs`）

- 寄存器文件 bank0/bank1（含通道/运算符寄存器、LFO、DAC），纯存储级
- Timer A/B：load/enable/counter/overflow 标志；溢出 → 置 status bit0/bit1，
  并驱动 Z80 INT 线（YM2612 IRQ → Z80 INT，真机连线）
- status 读（$4000 读口）：bit7 busy 按 GPGX MAME OPN2 模型（ADR-0037）：
  **数据口写后保持 32 个 YM 采样周期 = 192 个 68k 周期**（写入时向上取整
  到 6 周期边界），地址口写不置位；timer 溢出位真实呈现；读 status 不自动
  清 timer 标志（由驱动写 $27/重载清除——按真实 YM 语义：读 status 清溢出
  标志位）。Z80 侧写暂不置 busy（驱动不读状态口，见 ADR-0037 §四）
- 统计：`stat.reg_writes` 计数（诊断）

### 3. PSG 模型（新文件 `crates/md-runtime/src/psg.rs`）

SN76489 锁存模型（4 通道 tone/vol/noise 寄存器，纯存储级），写口 $7F11-$7F1F。

### 4. Z80 侧总线（system.rs 集成，ADR-0016 落盘）

Z80 64K 地址空间（证据见上文 Ground Truth）：
- $0000-$1FFF：Z80 RAM 8KB（$2000-$3FFF 镜像之，&0x1FFF）
- **$1FFF 写：RAM[1FFF]=v 且 bank=v**（读 $1FFF 返回 RAM 字节）
- $6000-$7FFF 写：bank 寄存器（其中 $7F11-$7F1F 写 = PSG）
- $4000-$4003：YM2612 口；其余 $4004-$5FFF 读 0xFF
- $8000-$FFFF：**banked ROM 窗口**（读）：ROM[(bank<<15)+(a-$8000)]，
  bank 按 ROM 大小掩码（3MB → bank & 0x3F）
- 68k 侧 $A00000-$A0FFFF 奇字节写丢弃（现行 ADR-0006 规则不变）

调度集成（system.rs `run_line`）：
- Z80 预算：每扫描线 228 周期（488 × 3.5795/7.67 ≈ 227.6，取 228，ADR-0015）
- **仅在 `!reset_line && !busreq` 时执行**；reset（reset_line=true）时
  PC=0、寄存器全 0、IFF=0、IM=0、HALT 清除；RAM 不清（真机行为）
- 执行位置：在 68k 行预算循环结束之后、BusParts 借用域之外调用
  （避免借用冲突），Z80 侧总线实现体借用 `&self.rom + &mut ym/psg/trace`
- busreq 授予语义保持 stub 的"立即授予"（ADR-0006）；busreq 保持期间 Z80 冻结

### 5. 帧哈希 v2（frame.rs + docs/formats/frame-hash.md）

- FrameHash 增加 `hash_z80_regs`、`hash_ym`、`hash_psg` 三个字段（JSONL 追加键）；
  `hash_z80` 改为含 Z80 全寄存器 + RAM + bank（原值变化属预期，属格式 v2）
- `docs/formats/frame-hash.md` 新建，冻结 v2 字段定义（旧键保留、新键追加、命名不变）

### 6. md-game 摘要扩展（main.rs）

headless 摘要追加：Z80 指令总数、Z80 是否 HALT/PC、就绪标志 $1F2A 当前值
（从 `sys.z80.ram[0x1F2A]` 读）、YM 寄存器写计数。

## 验收命令（全部前台执行，禁止后台）

1. `cargo test --workspace` 全过：既有 56 项不回归 + 新增单元测试
   （Z80 指令级：LD/ALU 标志/JR/DJNZ/CALL/RET/PUSH/POP/EXX/IXIY/ED 子集/CB/
   HALT+INT/EI 延迟/DI；总线映射：RAM/bank 寄存器 $1FFF+$6000/banked 窗口/
   YM 口/PSG 口；集成：驱动上传→释放 reset→就绪标志置位）
2. `cargo run -p md-game -- --headless 600 --rom /home/z/my-project/upload/md_yuyusfws.BIN`
   ：exc=0、无 STOP/地址错误风暴
3. `cargo run -p md-game -- --headless 1800 --rom ... --trace-vdp`：
   报告 reg#1 是否出现 bit6=1（display on）、V-int 是否触发、Z80 就绪标志置位的帧号
4. `cargo run -p md-game -- --headless 600 --rom ... --trace-pc`：热点直方图
   （对比修复前 0x300/0x800/0x21900 三点分布的变化）

## 诊断要求

若 display-on 仍未在 1800 帧内发生：用 trace 工具定位**新的卡点**（哪个轮询环、
期待的值 vs 实际值、涉及哪条 68k/Z80 指令地址），如实报告。**禁止**为推进流程
发明非真实硬件行为（例如假造 ready 标志、伪造 mailbox 应答）。若卡点需要超出
本契约范围的硬件行为（如特定 YM timer 时序），实现其最小正确版本并在报告/AAD 中说明。

## 文档落盘

- `docs/adr/adr-0015-z80-clock-busreq.md`：时钟比（228/线）、busreq 即刻授予、
  周期表近似策略、68k 无 busreq 读 Z80 区返回 RAM 内容（理想化，ADR-0006 延伸）
- `docs/adr/adr-0016-z80-memory-map.md`：Z64K 映射与 bank 寄存器双址
  （$1FFF + $6000-$7FFF）证据（引用本契约 Ground Truth 与驱动字节）
- `docs/formats/frame-hash.md`：v2 字段冻结

## 约束

- 纯 std，零新依赖，Rust，严禁后台/并发执行，所有命令前台串行
- 不改 68000 cpu.rs 语义、不动 md-recompiler
- ROM 文件不入仓库；测试里不放 ROM 路径（集成测试用合成驱动字节构造）
- 新代码行数预算：≤2600 行（含测试）

## 汇报格式（最终消息，简洁）

1. 测试结果：总数/通过数
2. headless 600 与 1800 的关键数字：reg#1、V-int 计数、就绪标志帧号、
   Z80 指令数、热点前三
3. 改动文件清单 + 新增行数
4. 卡点诊断结论（若 display-on 未达成）
5. ADR/文档落盘清单

---

## 执行结果（2026-12-07，Task ID P2-Z80）

- 测试 56 → 82 全过；headless 600 帧 exc=597（V-int 每帧）、无异常风暴
- 本阶段修复 4 个 M1 级缺陷（ADR-0014/0017）—— 详见 docs/runtime-verification-P2.md
- 集成验收项（驱动执行→就绪标志）经全 ROM 静态证据定性为 ROM 自身缺陷
  （Z80 驱动从未被启动，ADR-0018），如实降级；68k 回退音频路径打通
- 遗留：boot 尾段状态机装配（$FFF512/$FFF510）未触发 → display-on 未达成，
  已列入 Phase 3 入口（runtime-verification-P2.md §3/§6）
- 文档落盘：ADR-0015（未单独成文，时钟/busreq/周期近似并入 ADR-0017/0018 与
  源码注释）、ADR-0016（并入 ADR-0018 证据链）、ADR-0017、ADR-0018、
  docs/formats/frame-hash.md（v2）、docs/runtime-verification-P2.md
