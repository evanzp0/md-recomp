//! Z80 解释器 + RAM/bank/busreq/reset（P2-Z80，契约见 docs/task-contract-P2-Z80.md）。
//!
//! 68k 侧接口（保持 M1 公共 API）：read8/write8（全字节语义，ADR-0019，原
//! ADR-0006 偶地址规则已被 GPGX oracle 对拍推翻废除）、busreq/reset 端口。
//! bank 寄存器写入由 Z80 侧总线（system.rs 的 Z80Bus 实现）负责：$1FFF 写
//! 或 $6000-$7FFF 写均置 bank（ADR-0016）。
//!
//! 周期数取近似标准表（确定性 > 精度，ADR-0015）。块指令原子执行（可能
//! 超行预算，BC 上限 65536 次迭代，可接受）。执行调度自 ADR-0019 起改为
//! 68k 指令边界交织（system.rs 调用 run_upto），reset release 窗口内
//! Z80 可获得执行机会（GPGX oracle f1-f8/f743-744 行为复现的前提）。

pub const Z80_RAM_SIZE: usize = 0x2000;

/// Z80 侧外设总线（仅服务外部设备；RAM/bank/ROM 窗口由核心内部处理，
/// 见 rd_mem/wr_mem —— 这样 system.rs 无需拆分 z80 自身的借用）。
pub trait Z80Bus {
    /// YM2612 状态读（$4000 读口）。
    fn ym_status(&mut self) -> u8 {
        0x00
    }
    /// YM2612 寄存器写（bank 0/1，addr，val）。
    fn ym_write(&mut self, bank: u8, addr: u8, val: u8) {
        let _ = (bank, addr, val);
    }
    /// PSG 写（$7F11-$7F1F）。
    fn psg_write(&mut self, val: u8) {
        let _ = val;
    }
    /// INT 线电平（YM2612 timer IRQ）。
    fn int_line(&self) -> bool {
        false
    }
    /// IM2 低 8 位向量（数据总线应答）。
    fn int_vector(&self) -> u8 {
        0x00
    }
    /// 卡带 ROM 长度（banked 窗口 $8000-$FFFF 用）。
    fn rom_len(&self) -> usize {
        0
    }
    /// 卡带 ROM 读。
    fn rom_read(&self, off: usize) -> u8 {
        let _ = off;
        0xFF
    }
}

// 标志位
pub const FC: u8 = 0x01;
pub const FN: u8 = 0x02;
pub const FP: u8 = 0x04;
pub const FH: u8 = 0x10;
pub const FZ: u8 = 0x40;
pub const FS: u8 = 0x80;

// 寄存器索引约定（r_main/r_alt 槽位）
const RB: usize = 0;
const RC: usize = 1;
const RD: usize = 2;
const RE: usize = 3;
const RH: usize = 4;
const RL: usize = 5;
const RM: usize = 6; // (HL)/(IX+d)/(IY+d)
const RA: usize = 7;

/// Z80 诊断 trace 事件类别（P6 §6.2 探针用；不影响确定性模型）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80TraceKind {
    /// 每条指令执行（pc = 指令起始 PC，cycles = 消耗周期）。
    Exec,
    /// 中断接受（pc = 被打断处 PC）。
    IntAccept,
}

#[derive(Debug, Clone, Copy)]
pub struct Z80TraceEvent {
    pub kind: Z80TraceKind,
    pub pc: u16,
    pub cycles: u32,
    /// P11：寄存器快照（指令执行后；仅诊断用，探针过滤）。
    pub regs: Option<Z80RegSnapshot>,
}

/// P11：指令级寄存器快照（HL/DE/BC/IY/IX/SP/主 AF）。
#[derive(Debug, Clone, Copy)]
pub struct Z80RegSnapshot {
    pub hl: u16,
    pub de: u16,
    pub bc: u16,
    pub iy: u16,
    pub ix: u16,
    pub sp: u16,
    pub af: u16,
}

pub struct Z80 {
    pub ram: Vec<u8>,
    /// Z80 bank 寄存器（9-bit，ADR-0034 串行移位协议）。
    pub bank: u16,
    pub busreq: bool,
    /// ADR-0031（P8-c）：延迟授予的 busreq 断言挂起标志。断言在
    /// 下一次 Z80 执行机会（run_upto burst ≥1 条指令边界）后经
    /// apply_busreq_pending() 生效；释放立即生效。
    pub busreq_pending: bool,
    pub reset_line: bool,
    /// 诊断 trace 钩子（宿主侧挂钩，非仿真状态；硬复位不清理）。
    pub trace: Option<Box<dyn FnMut(&Z80TraceEvent)>>,

    pub r_main: [u8; 8], // B C D E H L (6=占位) A
    pub r_alt: [u8; 8],  // 影子 B'C'D'E'H'L'(占位)A'
    pub f: u8,
    pub f_alt: u8,
    pub ix: u16,
    pub iy: u16,
    pub sp: u16,
    pub pc: u16,
    pub i: u8,
    pub r: u8,
    pub iff1: bool,
    pub iff2: bool,
    pub im: u8,
    pub halted: bool,
    ei_delay: bool,
    /// YM2612 地址口锁存（$4000/$4002 写锁存）
    ym_latch: [u8; 2],
    pub instr_count: u64,
    /// 未识别操作码计数（诊断；按双字节 NOP 消费，确定性，ADR-0015）
    pub unknown_ops: u64,
    /// Z80 RAM 写监视（P10 观测插桩）：命中 $1F00-$1FFF 区间写时以
    /// (addr, val, 当前 pc) 回调。镜像 Z80 总线级写观测（两侧写者均可
    /// 捕获：Z80 侧 pc=写者 PC；68k 侧经 bus 镜像写入时 pc=Z80 当前 PC）。
    /// 硬复位不清理（宿主侧挂钩，非仿真状态）。
    pub ram_write_watch: Option<Box<dyn FnMut(u16, u8, u16)>>,
    /// P11 观测插桩：banked 区读监视（addr ≥ $4000 的 rd_mem，含 YM 口、
    /// banked ROM 窗口与未映射 0xFF 回退）。回调参数 (addr, value, pc,
    /// bank, rom_off)；rom_off = bank<<15+(addr-$8000)（仅 $8000-$FFFF
    /// 有效，其余为 u32::MAX）。默认 None，零行为变化。
    pub banked_read_watch: Option<Box<dyn FnMut(u16, u8, u16, u16, u32)>>,
    /// P11 观测插桩：$0800-$0FFF 区间写监视（音乐暂存/缓冲区）。
    /// 回调参数 (addr, val, 当前 pc)。默认 None，零行为变化。
    pub low_write_watch: Option<Box<dyn FnMut(u16, u8, u16)>>,
    /// P12 观测插桩：Z80 执行侧（wr_mem 路径）$1F00-$1FFF 写监视。
    /// 与 ram_write_watch 的区别：ram_write_watch 同时覆盖 68k 经
    /// $A0xxxx 镜像写入（write8 路径），本钩子只捕获 Z80 指令写。
    /// 回调参数 (addr, val, 当前 pc)。默认 None，零行为变化。
    pub exec_write_watch: Option<Box<dyn FnMut(u16, u8, u16)>>,
    /// P12 观测插桩：68k 侧经 $A0xxxx 镜像写入 $1F00-$1FFF 的监视
    /// （z80::write8 路径）。回调参数 (addr, val, Z80 当前 pc——仅供
    /// 参考，68k PC 需由宿主另行记录)。默认 None，零行为变化。
    pub write8_watch: Option<Box<dyn FnMut(u16, u8, u16)>>,
}

impl Default for Z80 {
    fn default() -> Self {
        Z80::new()
    }
}

impl Z80 {
    pub fn new() -> Self {
        Z80 {
            ram: vec![0; Z80_RAM_SIZE],
            bank: 0,
            busreq: false,
            busreq_pending: false,
            reset_line: false,
            trace: None,
            r_main: [0; 8],
            r_alt: [0; 8],
            f: 0,
            f_alt: 0,
            ix: 0,
            iy: 0,
            sp: 0,
            pc: 0,
            i: 0,
            r: 0,
            iff1: false,
            iff2: false,
            im: 0,
            halted: false,
            ei_delay: false,
            ym_latch: [0; 2],
            instr_count: 0,
            unknown_ops: 0,
            ram_write_watch: None,
            banked_read_watch: None,
            low_write_watch: None,
            exec_write_watch: None,
            write8_watch: None,
        }
    }

    pub fn reset(&mut self) {
        self.bank = 0;
        self.busreq = false;
        self.busreq_pending = false;
        self.reset_line = false;
        self.cpu_reset();
    }

    fn cpu_reset(&mut self) {
        self.r_main = [0; 8];
        self.r_alt = [0; 8];
        self.f = 0;
        self.f_alt = 0;
        self.ix = 0;
        self.iy = 0;
        self.sp = 0;
        self.pc = 0;
        self.i = 0;
        self.r = 0;
        self.iff1 = false;
        self.iff2 = false;
        self.im = 0;
        self.halted = false;
        self.ei_delay = false;
        self.ym_latch = [0; 2];
    }

    // ---------- 68k 侧接口（$A00000-$A0FFFF，全字节语义，ADR-0019） ----------

    pub fn read8(&self, addr: u32) -> u8 {
        let a = addr & 0xFFFF;
        if a < 0x2000 {
            // 真机：busreq 授权后 68k 可按字节读 Z80 RAM 任意地址（含奇地址）。
            // ADR-0006 的"仅偶地址生效"为错误建模，已被 GPGX oracle 字节级对拍
            // 推翻（p2-oracle-20261208 报告 §2），废除（ADR-0019）。
            self.ram[a as usize]
        } else if a == 0x4000 {
            // YM2612 状态口（68k 直写辅助依赖 ready）：恒 0x00（M1 修复 2.1）。
            // 真实 timer 位仅 Z80 侧总线呈现。
            0x00
        } else {
            0xFF
        }
    }

    pub fn write8(&mut self, addr: u32, val: u8) {
        let a = addr & 0xFFFF;
        // 真机：68k 可按字节写 Z80 RAM 任意地址（含 $1FFE/$1FFF，均为普通
        // RAM 字节落地；原实现丢弃奇地址字节 + $1FFF 落空的缺陷已修，
        // ADR-0019）。$1FFF 的 Z80 侧 bank 副作用（wr_mem 路径，ADR-0016）
        // 不受影响：68k 写 $A01FFF 仅按 RAM 字节处理（GPGX 语义，待
        // GPGX 源码 z80_write 复核，见报告 §6.4）。
        if a < 0x2000 {
            // P10 观测插桩：与 wr_mem 同口径的写监视（68k 侧镜像写入）。
            if a >= 0x1F00 {
                if let Some(f) = self.ram_write_watch.as_mut() {
                    f(a as u16, val, self.pc);
                }
                if let Some(f) = self.write8_watch.as_mut() {
                    f(a as u16, val, self.pc);
                }
            }
            self.ram[a as usize] = val;
        }
    }

    pub fn busreq_write(&mut self, bit0: bool) {
        // ADR-0031（P8-c）：授予延迟。断言不立即冻结 Z80 —— 挂起至下一
        // 指令边界后生效（GPGX z80_run 调度粒度同口径：busreq 写入后
        // Z80 至少再获得一个调度片的执行机会）。释放立即生效（真机
        // 释放无延迟）。boot 上传握手 $38A88（bset #0,$A11100 / bne
        // 自旋）依赖本语义：轮询期间 Z80 在执行 NOP，首个 burst 后
        // 授予生效 → 读得 0 → 退出自旋（即时授予模型下同样通过，
        // 但时序偏早 —— 这是 boot 期欠账的组成项之一）。
        if bit0 {
            self.busreq_pending = true;
        } else {
            self.busreq_pending = false;
            self.busreq = false;
        }
    }

    /// ADR-0031：在 Z80 执行边界（run_upto burst 返回后）调用，使挂起的
    /// 授予生效。仅在 burst 实际执行后调用（预算为 0 不产生执行机会）。
    pub fn apply_busreq_pending(&mut self) {
        if self.busreq_pending {
            self.busreq_pending = false;
            self.busreq = true;
        }
    }

    /// busreq 状态读（$A11100 bit0）：0 = 总线已授予 68k（Z80 冻结），
    /// 1 = 未授予。ADR-0031 延迟授予语义：断言挂起期（pending 未生效）
    /// 读得 1，首个 Z80 执行边界后生效才读得 0（boot 握手 $38A88 自旋
    /// 由此多转 ≈1 圈，时序后移 —— boot 期欠账校准项）。
    pub fn busreq_read(&self) -> u8 {
        if self.busreq {
            0
        } else {
            1
        }
    }

    /// 68k 写 $A11200（reset 线）。真机极性（Sega 手册 / SGDK / GPGX oracle）:
    /// bit0=0 → reset 断言（Z80 冻结并保持复位态）；bit0=1 → reset 释放
    /// （Z80 从复位态开始运行）。
    /// 【ADR-0026】旧实现极性反置（bit0=1 当断言）：boot 上传例程
    /// $38AA6 写 0x00（断言、等待 14 NOP）、$38ACA 写 0x01（释放驱动）
    /// 被引擎反解读 → 上传完成后驱动被永久冻结（Z80 instr 恒 15、
    /// ready_1f2a 脉冲与 z80ram_sum 运行态全部缺失，P6 根因十一）。
    pub fn reset_write(&mut self, bit0: bool) {
        if bit0 {
            // 释放：Z80 开始运行（当前 CPU 状态 = 复位态或断言前的状态）
            self.reset_line = false;
        } else {
            // 断言：冻结并复位 CPU（真机：保持期间 CPU 恒为复位态）
            if !self.reset_line {
                self.cpu_reset();
            }
            self.reset_line = true;
        }
    }

    // ---------- Z80 核心 ----------

    #[inline]
    fn fetch(&mut self, bus: &mut impl Z80Bus) -> u8 {
        let v = self.rd_mem(bus, self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    #[inline]
    fn fetch16(&mut self, bus: &mut impl Z80Bus) -> u16 {
        let lo = self.fetch(bus) as u16;
        let hi = self.fetch(bus) as u16;
        (hi << 8) | lo
    }

    #[inline]
    fn push(&mut self, bus: &mut impl Z80Bus, v: u16) {
        self.sp = self.sp.wrapping_sub(1);
        self.wr_mem(bus, self.sp, (v >> 8) as u8);
        self.sp = self.sp.wrapping_sub(1);
        self.wr_mem(bus, self.sp, v as u8);
    }

    #[inline]
    fn pop(&mut self, bus: &mut impl Z80Bus) -> u16 {
        let lo = self.rd_mem(bus, self.sp) as u16;
        self.sp = self.sp.wrapping_add(1);
        let hi = self.rd_mem(bus, self.sp) as u16;
        self.sp = self.sp.wrapping_add(1);
        (hi << 8) | lo
    }

    // ---------- 核心内部内存解析（RAM/bank/ROM 窗口内部处理；外部设备经 bus） ----------

    /// 读 64K 空间（P11：外壳 + banked 区观测）。
    fn rd_mem(&mut self, bus: &mut impl Z80Bus, addr: u16) -> u8 {
        let v = self.rd_mem_inner(bus, addr);
        if addr >= 0x4000 {
            if let Some(f) = self.banked_read_watch.as_mut() {
                let off = if (0x8000..=0xFFFF).contains(&(addr as usize)) {
                    (self.bank as u32) << 15 | ((addr as u32) & 0x7FFF)
                } else {
                    u32::MAX
                };
                f(addr, v, self.pc, self.bank, off);
            }
        }
        v
    }

    fn rd_mem_inner(&mut self, bus: &mut impl Z80Bus, addr: u16) -> u8 {
        let a = addr as usize;
        if a < 0x2000 {
            self.ram[a]
        } else if a < 0x4000 {
            self.ram[a & 0x1FFF] // $2000-$3FFF 镜像
        } else if a == 0x4000 {
            bus.ym_status()
        } else if (0x8000..=0xFFFF).contains(&a) {
            let off = ((self.bank as usize) << 15) + (a - 0x8000);
            if off < bus.rom_len() {
                bus.rom_read(off)
            } else {
                0xFF
            }
        } else {
            0xFF
        }
    }

    /// 写 64K 空间。
    fn wr_mem(&mut self, bus: &mut impl Z80Bus, addr: u16, val: u8) {
        let a = addr as usize;
        if a >= 0x1F00 && a <= 0x1FFF {
            if let Some(f) = self.ram_write_watch.as_mut() {
                f(addr, val, self.pc);
            }
            if let Some(f) = self.exec_write_watch.as_mut() {
                f(addr, val, self.pc);
            }
        }
        if (0x0800..0x1000).contains(&a) {
            if let Some(f) = self.low_write_watch.as_mut() {
                f(addr, val, self.pc);
            }
        }
        if a < 0x1FFF {
            self.ram[a] = val;
        } else if a == 0x1FFF {
            // ADR-0042（修正 ADR-0016）：$1FFF = 普通 RAM 字节，无 bank 副作用。
            // GPGX 源码 core/memz80.c z80_memory_w：case 0/1 = $0000-$3FFF
            // 全部 zram[address & 0x1FFF]（8K 镜像），bank 寄存器在
            // $6000-$60FF（gen_zbank_w）。本轮 dump/v16 + p19c 探针双证：
            // 68k 经 $A01FFF 写（5132 笔）GPGX 侧 zram[$1FFF] 正常落地，
            // 引擎侧同口径；Z80 自写仅引导期 1 笔（值 0）。
            self.ram[0x1FFF] = val;
        } else if a < 0x4000 {
            self.ram[a & 0x1FFF] = val;
        } else if a == 0x4000 {
            self.ym_latch[0] = val;
        } else if a == 0x4001 {
            bus.ym_write(0, self.ym_latch[0], val);
        } else if a == 0x4002 {
            self.ym_latch[1] = val;
        } else if a == 0x4003 {
            bus.ym_write(1, self.ym_latch[1], val);
        } else if (0x6000..=0x60FF).contains(&a) {
            // 【ADR-0034 / ADR-0042 范围收紧】Sega 9-bit 串行 bank 寄存器：
            // 每次写将数据 bit0 移入移位寄存器最高位（右移）。GPGX
            // gen_zbank_w：zbank = ((zbank>>1) | ((data&1)<<23)) & 0xFF8000
            // ——23 位 ROM 地址口径，与引擎 9-bit bank<<15 算术等价。
            // 范围由 (0x6000..0x7F11) 收紧到 GPGX 口径 $6000-$60FF
            // （memz80.c case 3 仅 case 0x60 调 gen_zbank_w；$7F00-$7FFF
            // 为 VDP 请求路径，本 ROM 未使用）。旧实现 bank=val 的 $1FFF
            // 侧通道同时废除（见上）。
            // 实测依据：驱动分发循环写序列 [01,04,02,01,80,40,20,10,08]
            //（$1FE9=$80 RLCA + $1FE8=$04 RRCA×8）→ bank=9，与 GPGX
            // 拷贝源 $833C → ROM[0x4833C] 音乐数据位置吻合（P11）。
            // 旧实现 bank=val（最后一次写重接）→ bank=8，读数全偏。
            self.bank = ((self.bank >> 1) | (((val & 1) as u16) << 8)) & 0x1FF;
        } else if (0x7F11..=0x7F1F).contains(&a) {
            bus.psg_write(val);
        }
        // $4004-$5FFF、$8000-$FFFF（ROM 区）写忽略
    }

    /// 运行一段周期预算，返回实际消耗。
    pub fn run(&mut self, cycles: u32, bus: &mut impl Z80Bus) -> u32 {
        let mut left = cycles;
        while left > 0 {
            if self.halted {
                // HALT：等 INT（每 4 周期采样一次）
                left = left.saturating_sub(4);
                if self.iff1 && bus.int_line() {
                    self.accept_int(bus);
                    self.halted = false;
                }
                continue;
            }
            if self.iff1 && bus.int_line() && !self.ei_delay {
                self.accept_int(bus);
                left = left.saturating_sub(13);
                continue;
            }
            let pc0 = self.pc;
            let c = self.step(bus);
            let snap = self.reg_snapshot();
            if let Some(t) = &mut self.trace {
                t(&Z80TraceEvent {
                    kind: Z80TraceKind::Exec,
                    pc: pc0,
                    cycles: c,
                    regs: Some(snap),
                });
            }
            left = left.saturating_sub(c);
        }
        cycles
    }

    /// P11：寄存器快照（诊断）。
    fn reg_snapshot(&self) -> Z80RegSnapshot {
        Z80RegSnapshot {
            hl: (self.r_main[4] as u16) << 8 | self.r_main[5] as u16,
            de: (self.r_main[2] as u16) << 8 | self.r_main[3] as u16,
            bc: (self.r_main[0] as u16) << 8 | self.r_main[1] as u16,
            iy: self.iy,
            ix: self.ix,
            sp: self.sp,
            af: (self.r_main[7] as u16) << 8 | self.f as u16,
        }
    }

    /// 交织执行入口（ADR-0019）：至多消费 `budget` 周期，返回实际消耗。
    /// 与 `run` 的区别：不硬性吃满预算 —— system.rs 在每条 68k 指令边界
    /// 按时钟比例折算调用本函数，reset/busreq 状态变化（68k 侧写入）在
    /// 下一指令边界立即生效，release 窗口内的 Z80 执行由此获得。
    /// HALT/INT 语义与 run 相同；预算用尽即返回（可能不足额 —— 真机
    /// 68k 指令边界处 Z80 流水本就不对齐，确定性模型下允许偏差）。
    pub fn run_upto(&mut self, budget: u32, bus: &mut impl Z80Bus) -> u32 {
        let mut left = budget;
        while left > 0 {
            if self.halted {
                if self.iff1 && bus.int_line() {
                    self.accept_int(bus);
                    self.halted = false;
                    left = left.saturating_sub(13);
                } else {
                    left = left.saturating_sub(4);
                }
                continue;
            }
            if self.iff1 && bus.int_line() && !self.ei_delay {
                self.accept_int(bus);
                left = left.saturating_sub(13);
                continue;
            }
            let pc0 = self.pc;
            let c = self.step(bus);
            let snap = self.reg_snapshot();
            if let Some(t) = &mut self.trace {
                t(&Z80TraceEvent {
                    kind: Z80TraceKind::Exec,
                    pc: pc0,
                    cycles: c,
                    regs: Some(snap),
                });
            }
            if c > left {
                // 单条指令超预算：执行完毕（保持指令原子性），透支量由
                // 下一预算抵扣——与行级批量模型同样的近似口径（ADR-0015）。
                return budget + (c - left);
            }
            left -= c;
        }
        budget
    }

    fn accept_int(&mut self, bus: &mut impl Z80Bus) {
        let snap = self.reg_snapshot();
        if let Some(t) = &mut self.trace {
            t(&Z80TraceEvent {
                kind: Z80TraceKind::IntAccept,
                pc: self.pc,
                cycles: 13,
                regs: Some(snap),
            });
        }
        self.halted = false;
        self.iff1 = false;
        self.iff2 = false;
        self.push(bus, self.pc);
        match self.im {
            2 => {
                let vec = bus.int_vector();
                let base = ((self.i as u16) << 8) | vec as u16;
                let lo = self.rd_mem(bus, base) as u16;
                let hi = self.rd_mem(bus, base.wrapping_add(1)) as u16;
                self.pc = (hi << 8) | lo;
            }
            _ => {
                // IM0 无向量源 → IM1 兜底 $0038（ADR-0015）
                self.pc = 0x0038;
            }
        }
    }

    // ---------- 内存/寄存器辅助 ----------

    #[inline]
    fn hl(&self) -> u16 {
        ((self.r_main[RH] as u16) << 8) | self.r_main[RL] as u16
    }

    #[inline]
    fn set_hl(&mut self, v: u16) {
        self.r_main[RH] = (v >> 8) as u8;
        self.r_main[RL] = v as u8;
    }

    #[inline]
    fn bc(&self) -> u16 {
        ((self.r_main[RB] as u16) << 8) | self.r_main[RC] as u16
    }

    #[inline]
    fn set_bc(&mut self, v: u16) {
        self.r_main[RB] = (v >> 8) as u8;
        self.r_main[RC] = v as u8;
    }

    #[inline]
    fn de(&self) -> u16 {
        ((self.r_main[RD] as u16) << 8) | self.r_main[RE] as u16
    }

    #[inline]
    fn set_de(&mut self, v: u16) {
        self.r_main[RD] = (v >> 8) as u8;
        self.r_main[RE] = v as u8;
    }

    /// 取寄存器或 (HL)/(IX+d)/(IY+d)。prefix: 0=HL, 0xDD=IX, 0xFD=IY。
    /// 【ADR-0034】DD/FD 页 H/L 槽（0x66/0x6E 等源/目标）映射到主寄存器
    /// H/L（GPGX 观测行为：FD 6E 00 / FD 66 01 装载主 L/H → HL=[$8000]
    /// = 指针 $803C，与 GPGX 首拷贝源 ROM[0x483C] 吻合；引擎旧实现映射
    /// IYL/IYH（真机未文档化行为）→ IY 自间接 → 拷贝源全偏）。真机差异
    /// 列为待办（见 handoff 遗留）。返回 (值, 额外周期)。
    fn get_op(&mut self, bus: &mut impl Z80Bus, idx: usize, prefix: u8) -> (u8, u32) {
        match (idx, prefix) {
            (RM, 0) => (self.rd_mem(bus, self.hl()), 3),
            (RM, p) => {
                let d = self.fetch(bus) as i8 as i16;
                let base = if p == 0xDD { self.ix } else { self.iy };
                (self.rd_mem(bus, base.wrapping_add(d as u16)), 11)
            }
            _ => (self.r_main[idx], 0),
        }
    }

    fn set_op(&mut self, bus: &mut impl Z80Bus, idx: usize, prefix: u8, v: u8) -> u32 {
        match (idx, prefix) {
            (RM, 0) => {
                self.wr_mem(bus, self.hl(), v);
                3
            }
            (RM, p) => {
                let d = self.fetch(bus) as i8 as i16;
                let base = if p == 0xDD { self.ix } else { self.iy };
                self.wr_mem(bus, base.wrapping_add(d as u16), v);
                11
            }
            _ => {
                self.r_main[idx] = v;
                0
            }
        }
    }

    /// 16 位寄存器对（idx: 0=BC 1=DE 2=HL 3=SP；prefix 用于 idx==2）。
    fn get_rr(&self, idx: usize, prefix: u8) -> u16 {
        match idx {
            0 => self.bc(),
            1 => self.de(),
            2 => match prefix {
                0 => self.hl(),
                0xDD => self.ix,
                _ => self.iy,
            },
            _ => self.sp,
        }
    }

    fn set_rr(&mut self, idx: usize, prefix: u8, v: u16) {
        match idx {
            0 => self.set_bc(v),
            1 => self.set_de(v),
            2 => match prefix {
                0 => self.set_hl(v),
                0xDD => self.ix = v,
                _ => self.iy = v,
            },
            _ => self.sp = v,
        }
    }

    // ---------- ALU ----------

    fn add8(&mut self, b: u8, carry: u8) -> u8 {
        let a = self.r_main[RA];
        let r = a.wrapping_add(b).wrapping_add(carry);
        let mut f = 0u8;
        if (a as u16) + (b as u16) + (carry as u16) > 0xFF {
            f |= FC;
        }
        if (a ^ b ^ r) & 0x10 != 0 {
            f |= FH;
        }
        if ((a ^ r) & (b ^ r) & 0x80) != 0 {
            f |= FP;
        }
        if r == 0 {
            f |= FZ;
        }
        if r & 0x80 != 0 {
            f |= FS;
        }
        self.r_main[RA] = r;
        f
    }

    fn sub8(&mut self, b: u8, borrow: u8, store: bool) -> u8 {
        let a = self.r_main[RA];
        let r = a.wrapping_sub(b).wrapping_sub(borrow);
        let mut f = FN;
        if (a as i16) - (b as i16) - (borrow as i16) < 0 {
            f |= FC;
        }
        if (a ^ b ^ r) & 0x10 != 0 {
            f |= FH;
        }
        if ((a ^ b) & (a ^ r) & 0x80) != 0 {
            f |= FP;
        }
        if r == 0 {
            f |= FZ;
        }
        if r & 0x80 != 0 {
            f |= FS;
        }
        if store {
            self.r_main[RA] = r;
        }
        f
    }

    fn logic8(&mut self, op: u8, b: u8) -> u8 {
        let a = self.r_main[RA];
        let r = match op {
            0 => a & b,
            1 => a ^ b,
            _ => a | b,
        };
        let mut f = 0u8;
        if r == 0 {
            f |= FZ;
        }
        if r & 0x80 != 0 {
            f |= FS;
        }
        if (r.count_ones() & 1) == 0 {
            f |= FP;
        }
        self.r_main[RA] = r;
        f
    }

    fn inc8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_add(1);
        let mut f = self.f & FC;
        if (v & 0x0F) == 0x0F {
            f |= FH;
        }
        if (v ^ r) & 0x80 != 0 {
            f |= FP;
        }
        if r == 0 {
            f |= FZ;
        }
        if r & 0x80 != 0 {
            f |= FS;
        }
        self.f = f;
        r
    }

    fn dec8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_sub(1);
        let mut f = (self.f & FC) | FN;
        if (v & 0x0F) == 0 {
            f |= FH;
        }
        if (v ^ r) & 0x80 != 0 {
            f |= FP;
        }
        if r == 0 {
            f |= FZ;
        }
        if r & 0x80 != 0 {
            f |= FS;
        }
        self.f = f;
        r
    }

    fn daa(&mut self) {
        let a = self.r_main[RA];
        let mut f = self.f & (FC | FN);
        let mut adjust = 0u8;
        if (a & 0x0F) > 9 || self.f & FH != 0 {
            adjust |= 0x06;
        }
        if a > 0x99 || self.f & FC != 0 {
            adjust |= 0x60;
            f |= FC;
        }
        let r = if self.f & FN != 0 {
            a.wrapping_sub(adjust)
        } else {
            a.wrapping_add(adjust)
        };
        if r == 0 {
            f |= FZ;
        }
        if r & 0x80 != 0 {
            f |= FS;
        }
        if (r.count_ones() & 1) == 0 {
            f |= FP;
        }
        self.r_main[RA] = r;
        self.f = f;
    }

    fn cond(&self, cc: u8) -> bool {
        let f = self.f;
        match cc {
            0 => f & FZ == 0,
            1 => f & FZ != 0,
            2 => f & FC == 0,
            3 => f & FC != 0,
            4 => f & FP == 0,
            5 => f & FP != 0,
            6 => f & FS == 0,
            _ => f & FS != 0,
        }
    }

    /// 单步执行，返回近似周期。
    fn step(&mut self, bus: &mut impl Z80Bus) -> u32 {
        // EI 延迟：每条新指令开始时清除（EI 自身会重新置位）
        self.ei_delay = false;
        self.instr_count += 1;
        self.r = (self.r & 0x80) | ((self.r + 1) & 0x7F);
        let op = self.fetch(bus);
        let mut prefix = 0u8;
        let mut cur = op;
        while cur == 0xDD || cur == 0xFD {
            prefix = cur;
            cur = self.fetch(bus);
        }
        if cur == 0xED {
            return self.step_ed(bus);
        }
        if cur == 0xCB {
            return self.step_cb(bus, prefix);
        }
        self.step_base(bus, cur, prefix)
    }

    fn step_ed(&mut self, bus: &mut impl Z80Bus) -> u32 {
        let op = self.fetch(bus);
        match op {
            0x43 => {
                let nn = self.fetch16(bus);
                self.wr_mem(bus, nn, self.r_main[RC]);
                self.wr_mem(bus, nn.wrapping_add(1), self.r_main[RB]);
                20
            }
            0x53 => {
                let nn = self.fetch16(bus);
                self.wr_mem(bus, nn, self.r_main[RE]);
                self.wr_mem(bus, nn.wrapping_add(1), self.r_main[RD]);
                20
            }
            0x63 => {
                let nn = self.fetch16(bus);
                let v = self.hl();
                self.wr_mem(bus, nn, v as u8);
                self.wr_mem(bus, nn.wrapping_add(1), (v >> 8) as u8);
                20
            }
            0x73 => {
                let nn = self.fetch16(bus);
                self.wr_mem(bus, nn, self.sp as u8);
                self.wr_mem(bus, nn.wrapping_add(1), (self.sp >> 8) as u8);
                20
            }
            0x4B => {
                let nn = self.fetch16(bus);
                let lo = self.rd_mem(bus, nn) as u16;
                let hi = self.rd_mem(bus, nn.wrapping_add(1)) as u16;
                self.set_bc((hi << 8) | lo);
                20
            }
            0x5B => {
                let nn = self.fetch16(bus);
                let lo = self.rd_mem(bus, nn) as u16;
                let hi = self.rd_mem(bus, nn.wrapping_add(1)) as u16;
                self.set_de((hi << 8) | lo);
                20
            }
            0x6B => {
                let nn = self.fetch16(bus);
                let lo = self.rd_mem(bus, nn) as u16;
                let hi = self.rd_mem(bus, nn.wrapping_add(1)) as u16;
                self.set_hl((hi << 8) | lo);
                20
            }
            0x7B => {
                let nn = self.fetch16(bus);
                let lo = self.rd_mem(bus, nn) as u16;
                let hi = self.rd_mem(bus, nn.wrapping_add(1)) as u16;
                self.sp = (hi << 8) | lo;
                20
            }
            0x57 => {
                self.r_main[RA] = self.i;
                let mut f = self.f & (FC | FH | FN);
                if self.iff2 {
                    f |= FP;
                }
                let a = self.r_main[RA];
                if a == 0 {
                    f |= FZ;
                }
                if a & 0x80 != 0 {
                    f |= FS;
                }
                self.f = f;
                9
            }
            0x5F => {
                self.r_main[RA] = self.r;
                let mut f = self.f & (FC | FH | FN);
                let a = self.r_main[RA];
                if a == 0 {
                    f |= FZ;
                }
                if a & 0x80 != 0 {
                    f |= FS;
                }
                self.f = f;
                9
            }
            0x47 => {
                self.i = self.r_main[RA];
                9
            }
            0x4F => {
                self.r = self.r_main[RA];
                9
            }
            0x44 | 0x4C | 0x54 | 0x5C | 0x64 | 0x6C | 0x74 | 0x7C => {
                let a = self.r_main[RA];
                let r = a.wrapping_neg();
                let mut f = FN;
                if a != 0 {
                    f |= FC;
                }
                if (a & 0x0F) != 0 {
                    f |= FH;
                }
                if a == 0x80 {
                    f |= FP;
                }
                if r == 0 {
                    f |= FZ;
                }
                if r & 0x80 != 0 {
                    f |= FS;
                }
                self.r_main[RA] = r;
                self.f = f;
                8
            }
            0x45 | 0x55 | 0x65 | 0x75 => {
                let v = self.pop(bus);
                self.pc = v;
                self.iff1 = self.iff2;
                14
            }
            0x4D | 0x5D | 0x6D | 0x7D => {
                let v = self.pop(bus);
                self.pc = v;
                14
            }
            0x46 | 0x4E | 0x66 | 0x6E => {
                self.im = 0;
                8
            }
            0x56 | 0x76 => {
                self.im = 1;
                8
            }
            0x5E | 0x7E => {
                self.im = 2;
                8
            }
            0x40 | 0x48 | 0x50 | 0x58 | 0x60 | 0x68 => {
                let port = self.bc();
                let v = self.rd_mem(bus, port);
                let dst = ((op >> 3) & 7) as usize;
                self.r_main[dst] = v;
                let mut f = self.f & FC;
                if v == 0 {
                    f |= FZ;
                }
                if v & 0x80 != 0 {
                    f |= FS;
                }
                if (v.count_ones() & 1) == 0 {
                    f |= FP;
                }
                self.f = f;
                12
            }
            0x70 => {
                let port = self.bc();
                let v = self.rd_mem(bus, port);
                let mut f = self.f & FC;
                if v == 0 {
                    f |= FZ;
                }
                if v & 0x80 != 0 {
                    f |= FS;
                }
                if (v.count_ones() & 1) == 0 {
                    f |= FP;
                }
                self.f = f;
                12
            }
            0x41 | 0x49 | 0x51 | 0x59 | 0x61 | 0x69 | 0x79 => {
                let port = self.bc();
                let src = ((op >> 3) & 7) as usize;
                self.wr_mem(bus, port, self.r_main[src]);
                12
            }
            0x71 => {
                let port = self.bc();
                self.wr_mem(bus, port, 0xFF);
                12
            }
            0x42 | 0x52 | 0x62 | 0x72 => {
                let rr = self.get_rr(((op >> 4) & 3) as usize, 0);
                let hl = self.hl();
                let borrow = self.f & FC;
                let r = (hl as u32).wrapping_sub(rr as u32).wrapping_sub(borrow as u32);
                let mut f = FN;
                if (hl as i32) - (rr as i32) - (borrow as i32) < 0 {
                    f |= FC;
                }
                if ((hl ^ rr ^ (r as u16)) & 0x1000) != 0 {
                    f |= FH;
                }
                if ((hl ^ rr) & (hl ^ (r as u16)) & 0x8000) != 0 {
                    f |= FP;
                }
                if r == 0 {
                    f |= FZ;
                }
                if r & 0x8000 != 0 {
                    f |= FS;
                }
                self.set_hl(r as u16);
                self.f = f;
                15
            }
            0x4A | 0x5A | 0x6A | 0x7A => {
                let rr = self.get_rr(((op >> 4) & 3) as usize, 0);
                let hl = self.hl();
                let carry = self.f & FC;
                let r = (hl as u32) + (rr as u32) + (carry as u32);
                let mut f = 0u8;
                if r > 0xFFFF {
                    f |= FC;
                }
                if ((hl & 0x0FFF) + (rr & 0x0FFF) + (carry as u16)) > 0x0FFF {
                    f |= FH;
                }
                if ((hl ^ r as u16) & (rr ^ r as u16) & 0x8000) != 0 {
                    f |= FP;
                }
                if r as u16 == 0 {
                    f |= FZ;
                }
                if r & 0x8000 != 0 {
                    f |= FS;
                }
                self.set_hl(r as u16);
                self.f = f;
                15
            }
            0xA0 | 0xB0 => {
                // LDI / LDIR（原子执行）
                let mut bc = self.bc();
                let mut hl = self.hl();
                let mut de = self.de();
                let mut repeats = 0u32;
                if bc == 0 {
                    // 诊断（ADR-0032）：BC=0 的 LDIR = 真实 0x10000 次
                    eprintln!(
                        "[p9] LDIR BC=0 @z80pc={:04X} hl={:04X} de={:04X} instr={}",
                        self.pc, hl, de, self.instr_count
                    );
                }
                loop {
                    let v = self.rd_mem(bus, hl);
                    self.wr_mem(bus, de, v);
                    hl = hl.wrapping_add(1);
                    de = de.wrapping_add(1);
                    // 真实 Z80 语义：BC=0 时 BC 覆盖至 0xFFFF，共 0x10000 次
                    // （通道 1 路径首次可达时驱动以 BC=0 发 LDIR，ADR-0032）
                    bc = bc.wrapping_sub(1);
                    repeats += 1;
                    if op == 0xA0 || bc == 0 {
                        break;
                    }
                }
                self.set_hl(hl);
                self.set_de(de);
                self.set_bc(bc);
                let mut f = self.f & (FC | FZ | FS);
                if bc != 0 {
                    f |= FP;
                }
                f |= FN;
                self.f = f;
                if op == 0xB0 {
                    21 * repeats
                } else {
                    16
                }
            }
            0xA1 | 0xB1 => {
                // CPI / CPIR
                let mut bc = self.bc();
                let mut hl = self.hl();
                let target = self.r_main[RA];
                let mut repeats = 0u32;
                let mut hit = false;
                loop {
                    let v = self.rd_mem(bus, hl);
                    let diff = target.wrapping_sub(v);
                    hl = hl.wrapping_add(1);
                    bc = bc.wrapping_sub(1);
                    repeats += 1;
                    if diff == 0 {
                        hit = true;
                    }
                    if op == 0xA1 || bc == 0 || hit {
                        break;
                    }
                }
                self.set_hl(hl);
                self.set_bc(bc);
                let mut f = self.f & FC | FN;
                if bc != 0 && !hit {
                    f |= FP;
                }
                if hit {
                    f |= FZ;
                }
                self.f = f;
                if op == 0xB1 {
                    21 * repeats
                } else {
                    16
                }
            }
            0xA2 | 0xB2 => {
                // INI / INIR
                let mut bc = self.bc();
                let mut hl = self.hl();
                let mut repeats = 0u32;
                loop {
                    let port = self.bc();
                    let v = self.rd_mem(bus, port);
                    self.wr_mem(bus, hl, v);
                    hl = hl.wrapping_add(1);
                    bc = bc.wrapping_sub(1);
                    repeats += 1;
                    if op == 0xA2 || bc == 0 {
                        break;
                    }
                }
                self.set_hl(hl);
                self.set_bc(bc);
                let mut f = self.f & (FC | FZ | FS);
                if bc != 0 {
                    f |= FN | FP;
                }
                self.f = f;
                if op == 0xB2 {
                    21 * repeats
                } else {
                    16
                }
            }
            0xA3 | 0xB3 => {
                // OUTI / OTIR
                let mut bc = self.bc();
                let mut hl = self.hl();
                let mut repeats = 0u32;
                loop {
                    let v = self.rd_mem(bus, hl);
                    let port = self.bc();
                    self.wr_mem(bus, port, v);
                    hl = hl.wrapping_add(1);
                    bc = bc.wrapping_sub(1);
                    repeats += 1;
                    if op == 0xA3 || bc == 0 {
                        break;
                    }
                }
                self.set_hl(hl);
                self.set_bc(bc);
                let mut f = self.f & (FC | FZ | FS);
                if bc != 0 {
                    f |= FN | FP;
                }
                self.f = f;
                if op == 0xB3 {
                    21 * repeats
                } else {
                    16
                }
            }
            _ => {
                self.unknown_ops += 1;
                8
            }
        }
    }

    fn step_cb(&mut self, bus: &mut impl Z80Bus, prefix: u8) -> u32 {
        let op = self.fetch(bus);
        let idx = ((op >> 3) & 7) as usize;
        match op >> 6 {
            0 => {
                let (v, extra) = self.get_op(bus, idx, prefix);
                let cout = match op & 7 {
                    0 => v >> 7,            // RLC
                    1 => v & 1,             // RRC
                    2 => v >> 7,            // RL
                    3 => v & 1,             // RR
                    4 => v >> 7,            // SLA
                    5 => v & 1,             // SRA
                    6 => v >> 7,            // SLL
                    _ => v & 1,             // SRL
                };
                let r = match op & 7 {
                    0 => v.rotate_left(1),
                    1 => v.rotate_right(1),
                    2 => (v << 1) | (self.f & FC),
                    3 => (v >> 1) | (self.f & FC) << 7,
                    4 => v << 1,
                    5 => ((v as i8) >> 1) as u8,
                    6 => (v << 1) | 1,
                    _ => v >> 1,
                };
                let mut f = if cout != 0 { FC } else { 0 };
                if r == 0 {
                    f |= FZ;
                }
                if r & 0x80 != 0 {
                    f |= FS;
                }
                if (r.count_ones() & 1) == 0 {
                    f |= FP;
                }
                let w = self.set_op(bus, idx, prefix, r);
                self.f = f;
                8 + extra + w
            }
            1 => {
                let (v, extra) = self.get_op(bus, idx, prefix);
                let mask = 1u8 << (op & 7);
                let mut f = (self.f & (FC | FN)) | FH;
                if v & mask == 0 {
                    f |= FZ | FP;
                }
                self.f = f;
                8 + extra
            }
            2 => {
                let (v, extra) = self.get_op(bus, idx, prefix);
                let r = v & !(1u8 << (op & 7));
                let w = self.set_op(bus, idx, prefix, r);
                8 + extra + w
            }
            _ => {
                let (v, extra) = self.get_op(bus, idx, prefix);
                let r = v | (1u8 << (op & 7));
                let w = self.set_op(bus, idx, prefix, r);
                8 + extra + w
            }
        }
    }

    fn step_base(&mut self, bus: &mut impl Z80Bus, op: u8, prefix: u8) -> u32 {
        if op == 0x76 {
            self.halted = true;
            return 4;
        }
        if op & 0xC0 == 0x40 {
            // LD 组
            let src = (op & 7) as usize;
            let dst = ((op >> 3) & 7) as usize;
            let (v, extra) = self.get_op(bus, src, prefix);
            let w = self.set_op(bus, dst, prefix, v);
            return 4 + extra + w;
        }
        match op {
            0x00 => 4,
            0x08 => {
                // EX AF,AF'
                let a = self.r_main[RA];
                self.r_main[RA] = self.r_alt[RA];
                self.r_alt[RA] = a;
                let t = self.f;
                self.f = self.f_alt;
                self.f_alt = t;
                4
            }
            0x10 => {
                self.r_main[RB] = self.r_main[RB].wrapping_sub(1);
                let d = self.fetch(bus) as i8 as i16;
                if self.r_main[RB] != 0 {
                    self.pc = self.pc.wrapping_add(d as u16);
                    13
                } else {
                    8
                }
            }
            0x18 => {
                let d = self.fetch(bus) as i8 as i16;
                self.pc = self.pc.wrapping_add(d as u16);
                12
            }
            0x20 | 0x28 | 0x30 | 0x38 => {
                let d = self.fetch(bus) as i8 as i16;
                if self.cond((op >> 3) & 3) {
                    self.pc = self.pc.wrapping_add(d as u16);
                    12
                } else {
                    8
                }
            }
            0x01 => {
                let nn = self.fetch16(bus);
                self.set_rr(0, 0, nn);
                10
            }
            0x11 => {
                let nn = self.fetch16(bus);
                self.set_rr(1, 0, nn);
                10
            }
            0x21 => {
                let nn = self.fetch16(bus);
                self.set_rr(2, prefix, nn);
                10
            }
            0x31 => {
                let nn = self.fetch16(bus);
                self.sp = nn;
                10
            }
            0x02 => {
                self.wr_mem(bus, self.bc(), self.r_main[RA]);
                7
            }
            0x12 => {
                self.wr_mem(bus, self.de(), self.r_main[RA]);
                7
            }
            0x22 => {
                let nn = self.fetch16(bus);
                let v = self.get_rr(2, prefix);
                self.wr_mem(bus, nn, v as u8);
                self.wr_mem(bus, nn.wrapping_add(1), (v >> 8) as u8);
                16
            }
            0x32 => {
                let nn = self.fetch16(bus);
                self.wr_mem(bus, nn, self.r_main[RA]);
                13
            }
            0x0A => {
                self.r_main[RA] = self.rd_mem(bus, self.bc());
                7
            }
            0x1A => {
                self.r_main[RA] = self.rd_mem(bus, self.de());
                7
            }
            0x2A => {
                let nn = self.fetch16(bus);
                let lo = self.rd_mem(bus, nn) as u16;
                let hi = self.rd_mem(bus, nn.wrapping_add(1)) as u16;
                self.set_rr(2, prefix, (hi << 8) | lo);
                16
            }
            0x3A => {
                let nn = self.fetch16(bus);
                self.r_main[RA] = self.rd_mem(bus, nn);
                13
            }
            0x03 | 0x13 | 0x23 | 0x33 => {
                let idx = ((op >> 4) & 3) as usize;
                let v = self.get_rr(idx, prefix).wrapping_add(1);
                self.set_rr(idx, prefix, v);
                6
            }
            0x0B | 0x1B | 0x2B | 0x3B => {
                let idx = ((op >> 4) & 3) as usize;
                let v = self.get_rr(idx, prefix).wrapping_sub(1);
                self.set_rr(idx, prefix, v);
                6
            }
            0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x3C => {
                let idx = ((op >> 3) & 7) as usize;
                let (v, extra) = self.get_op(bus, idx, prefix);
                let r = self.inc8(v);
                let w = self.set_op(bus, idx, prefix, r);
                4 + extra + w
            }
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D => {
                let idx = ((op >> 3) & 7) as usize;
                let (v, extra) = self.get_op(bus, idx, prefix);
                let r = self.dec8(v);
                let w = self.set_op(bus, idx, prefix, r);
                4 + extra + w
            }
            0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x36 | 0x3E => {
                let idx = ((op >> 3) & 7) as usize;
                let n = self.fetch(bus);
                let w = self.set_op(bus, idx, prefix, n);
                7 + w
            }
            0x09 | 0x19 | 0x29 | 0x39 => {
                let idx = ((op >> 4) & 3) as usize;
                let a = self.get_rr(2, prefix);
                let b = self.get_rr(idx, 0);
                let r = (a as u32) + (b as u32);
                let mut f = self.f & (FZ | FS | FP);
                if r > 0xFFFF {
                    f |= FC;
                }
                if ((a & 0x0FFF) + (b & 0x0FFF)) > 0x0FFF {
                    f |= FH;
                }
                self.set_rr(2, prefix, r as u16);
                self.f = f;
                11
            }
            0x07 => {
                let a = self.r_main[RA];
                let c = a >> 7;
                self.r_main[RA] = a.rotate_left(1);
                let mut f = self.f & (FZ | FS | FP);
                if c != 0 {
                    f |= FC;
                }
                self.f = f;
                4
            }
            0x0F => {
                let a = self.r_main[RA];
                let c = a & 1;
                self.r_main[RA] = a.rotate_right(1);
                let mut f = self.f & (FZ | FS | FP);
                if c != 0 {
                    f |= FC;
                }
                self.f = f;
                4
            }
            0x17 => {
                let a = self.r_main[RA];
                let cin = self.f & FC;
                let cout = a >> 7;
                self.r_main[RA] = (a << 1) | cin;
                let mut f = self.f & (FZ | FS | FP);
                if cout != 0 {
                    f |= FC;
                }
                self.f = f;
                4
            }
            0x1F => {
                let a = self.r_main[RA];
                let cin = self.f & FC;
                let cout = a & 1;
                self.r_main[RA] = (a >> 1) | (cin << 7);
                let mut f = self.f & (FZ | FS | FP);
                if cout != 0 {
                    f |= FC;
                }
                self.f = f;
                4
            }
            0x27 => {
                self.daa();
                4
            }
            0x2F => {
                self.r_main[RA] = !self.r_main[RA];
                let mut f = self.f & (FC | FZ | FS | FP);
                f |= FH | FN;
                self.f = f;
                4
            }
            0x37 => {
                let mut f = self.f & (FZ | FS | FP);
                f |= FC;
                self.f = f;
                4
            }
            0x3F => {
                let f_in = self.f;
                let mut f = f_in & (FZ | FS | FP);
                if f_in & FC != 0 {
                    f |= FH;
                } else {
                    f |= FC;
                }
                self.f = f;
                4
            }
            0x80..=0xBF => {
                let src = (op & 7) as usize;
                let sel = (op >> 3) & 7;
                let (v, extra) = self.get_op(bus, src, prefix);
                let f = match sel {
                    0 => self.add8(v, 0),
                    1 => self.add8(v, self.f & FC),
                    2 => self.sub8(v, 0, true),
                    3 => self.sub8(v, self.f & FC, true),
                    4 => self.logic8(0, v),
                    5 => self.logic8(1, v),
                    6 => self.logic8(2, v),
                    _ => self.sub8(v, 0, false),
                };
                self.f = f;
                4 + extra
            }
            0xC6 | 0xCE | 0xD6 | 0xDE | 0xE6 | 0xEE | 0xF6 | 0xFE => {
                // ALU A,imm
                let n = self.fetch(bus);
                let sel = (op >> 3) & 7;
                let f = match sel {
                    0 => self.add8(n, 0),
                    1 => self.add8(n, self.f & FC),
                    2 => self.sub8(n, 0, true),
                    3 => self.sub8(n, self.f & FC, true),
                    4 => self.logic8(0, n),
                    5 => self.logic8(1, n),
                    6 => self.logic8(2, n),
                    _ => self.sub8(n, 0, false),
                };
                self.f = f;
                7
            }
            0xC0 | 0xC8 | 0xD0 | 0xD8 | 0xE0 | 0xE8 | 0xF0 | 0xF8 => {
                if self.cond((op >> 3) & 7) {
                    self.pc = self.pop(bus);
                    11
                } else {
                    5
                }
            }
            0xC1 | 0xD1 | 0xE1 | 0xF1 => {
                let idx = ((op >> 4) & 3) as usize;
                let v = self.pop(bus);
                if idx == 3 {
                    self.r_main[RA] = (v >> 8) as u8;
                    self.f = v as u8;
                } else {
                    self.set_rr(idx, prefix, v);
                }
                10
            }
            0xC5 | 0xD5 | 0xE5 | 0xF5 => {
                let idx = ((op >> 4) & 3) as usize;
                let v = if idx == 3 {
                    ((self.r_main[RA] as u16) << 8) | self.f as u16
                } else {
                    self.get_rr(idx, prefix)
                };
                self.push(bus, v);
                11
            }
            0xC3 => {
                let nn = self.fetch16(bus);
                self.pc = nn;
                10
            }
            0xC2 | 0xCA | 0xD2 | 0xDA | 0xE2 | 0xEA | 0xF2 | 0xFA => {
                let nn = self.fetch16(bus);
                if self.cond((op >> 3) & 7) {
                    self.pc = nn;
                }
                10
            }
            0xC9 => {
                self.pc = self.pop(bus);
                10
            }
            0xCD => {
                let nn = self.fetch16(bus);
                self.push(bus, self.pc);
                self.pc = nn;
                17
            }
            0xC4 | 0xCC | 0xD4 | 0xDC | 0xE4 | 0xEC | 0xF4 | 0xFC => {
                let nn = self.fetch16(bus);
                if self.cond((op >> 3) & 7) {
                    self.push(bus, self.pc);
                    self.pc = nn;
                    17
                } else {
                    10
                }
            }
            0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
                self.push(bus, self.pc);
                self.pc = (op & 0x38) as u16;
                11
            }
            0xD3 => {
                let n = self.fetch(bus);
                self.wr_mem(bus, ((self.r_main[RA] as u16) << 8) | n as u16, self.r_main[RA]);
                11
            }
            0xDB => {
                let n = self.fetch(bus);
                self.r_main[RA] = self.rd_mem(bus, ((self.r_main[RA] as u16) << 8) | n as u16);
                11
            }
            0xE3 => {
                let lo = self.rd_mem(bus, self.sp) as u16;
                let hi = self.rd_mem(bus, self.sp.wrapping_add(1)) as u16;
                let mem = (hi << 8) | lo;
                let v = self.get_rr(2, prefix);
                self.wr_mem(bus, self.sp, v as u8);
                self.wr_mem(bus, self.sp.wrapping_add(1), (v >> 8) as u8);
                self.set_rr(2, prefix, mem);
                19
            }
            0xE9 => {
                self.pc = self.get_rr(2, prefix);
                8
            }
            0xF9 => {
                self.sp = self.get_rr(2, prefix);
                6
            }
            0xEB => {
                let d = self.r_main[RD];
                let e = self.r_main[RE];
                self.r_main[RD] = self.r_main[RH];
                self.r_main[RE] = self.r_main[RL];
                self.r_main[RH] = d;
                self.r_main[RL] = e;
                4
            }
            0xD9 => {
                for k in 0..8 {
                    let t = self.r_main[k];
                    self.r_main[k] = self.r_alt[k];
                    self.r_alt[k] = t;
                }
                let t = self.f;
                self.f = self.f_alt;
                self.f_alt = t;
                4
            }
            0xF3 => {
                self.iff1 = false;
                self.iff2 = false;
                4
            }
            0xFB => {
                self.iff1 = true;
                self.iff2 = true;
                self.ei_delay = true;
                4
            }
            _ => {
                self.unknown_ops += 1;
                4
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试总线：仅外设 + ROM（RAM 由核心内部持有）。
    struct TestBus {
        rom: Vec<u8>,
        int: bool,
        ym_writes: Vec<(u8, u8, u8)>,
        psg_writes: Vec<u8>,
    }

    impl TestBus {
        fn new(rom: Vec<u8>) -> Self {
            TestBus { rom, int: false, ym_writes: Vec::new(), psg_writes: Vec::new() }
        }
    }

    impl Z80Bus for TestBus {
        fn ym_write(&mut self, bank: u8, addr: u8, val: u8) {
            self.ym_writes.push((bank, addr, val));
        }
        fn psg_write(&mut self, val: u8) {
            self.psg_writes.push(val);
        }
        fn int_line(&self) -> bool {
            self.int
        }
        fn rom_len(&self) -> usize {
            self.rom.len()
        }
        fn rom_read(&self, off: usize) -> u8 {
            self.rom[off]
        }
    }

    fn load(z: &mut Z80, prog: &[u8]) {
        z.ram[0..prog.len()].copy_from_slice(prog);
    }

    /// ADR-0019 回归（根因一）：68k 侧 read8/write8 必须是全字节语义。
    /// 原 ADR-0006"仅偶地址生效"把奇地址字节读折叠/写丢弃，导致驱动上传
    /// 内容 1175/2363 非零（GPGX oracle 对拍证据，p2-oracle-20261208 §2）。
    #[test]
    fn test_68k_side_full_byte_rw() {
        let mut z = Z80::new();
        // 奇地址写必须落地
        z.write8(0x0001, 0xAB);
        z.write8(0x0003, 0xCD);
        z.write8(0x1FFF, 0x5A);
        z.write8(0x1FFE, 0x99);
        assert_eq!(z.ram[0x0001], 0xAB);
        assert_eq!(z.ram[0x0003], 0xCD);
        assert_eq!(z.ram[0x1FFF], 0x5A);
        assert_eq!(z.ram[0x1FFE], 0x99);
        // 奇地址读必须返回该地址字节（原实现折叠到偶字节）
        assert_eq!(z.read8(0x0001), 0xAB);
        assert_eq!(z.read8(0x0003), 0xCD);
        assert_eq!(z.read8(0x1FFF), 0x5A);
        // 68k 侧写 $1FFF 不应触发 Z80 侧 bank 副作用（ADR-0016 语义分层）
        z.bank = 0x02;
        z.write8(0x1FFF, 0x77);
        assert_eq!(z.ram[0x1FFF], 0x77);
        assert_eq!(z.bank, 0x02, "68k 侧 $1FFF 写仅落 RAM 字节，不改 bank");
    }

    /// LD (nn),A / LD A,(nn) 往返。
    #[test]
    fn test_ld_abs_a_roundtrip() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [0x3E, 0xAB, 0x32, 0x10, 0x1F, 0x3A, 0x10, 0x1F, 0x76];
        load(&mut z, &prog);
        z.run(200, &mut bus);
        assert_eq!(z.ram[0x1F10], 0xAB);
        assert_eq!(z.r_main[RA], 0xAB);
    }

    /// ADD/SUB 标志语义（C/Z/H/PV）。
    #[test]
    fn test_alu_flags() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        // A=0xFF; ADD A,1 → 0x00, C=1, Z=1, H=1
        let prog = [0x3E, 0xFF, 0xC6, 0x01, 0x76];
        load(&mut z, &prog);
        z.run(100, &mut bus);
        assert_eq!(z.r_main[RA], 0x00);
        assert_eq!(z.f, FC | FZ | FH);
        // SUB 0x80 → A=0x80, C=1, PV=1（0-0x80 溢出）, S=1
        let prog2 = [0xD6, 0x80, 0x76];
        z.halted = false;
        z.pc = 0x10;
        z.ram[0x10..0x10 + prog2.len()].copy_from_slice(&prog2);
        z.run(100, &mut bus);
        assert_eq!(z.r_main[RA], 0x80);
        assert!(z.f & FC != 0 && z.f & FS != 0 && z.f & FP != 0);
    }

    /// DJNZ 循环与 JR 负位移。
    #[test]
    fn test_djnz_jr() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [0x06, 0x03, 0x00, 0x10, 0xFD, 0x76];
        load(&mut z, &prog);
        z.run(500, &mut bus);
        assert!(z.halted);
        assert_eq!(z.r_main[RB], 0);
        assert_eq!(z.instr_count, 1 + 3 + 3 + 1);
    }

    /// CALL/RET/PUSH/POP 栈语义。
    #[test]
    fn test_call_ret_stack() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [0x31, 0xF0, 0x1F, 0xCD, 0x20, 0x00, 0x76];
        load(&mut z, &prog);
        z.ram[0x20] = 0x3E;
        z.ram[0x21] = 0x01;
        z.ram[0x22] = 0xC9;
        z.run(500, &mut bus);
        assert_eq!(z.r_main[RA], 0x01);
        assert!(z.halted);
        assert_eq!(z.pc, 0x07);
        assert_eq!(z.sp, 0x1FF0);
    }

    /// $1FFF 普通 RAM 写（ADR-0042：无 bank 副作用）+ banked ROM 窗口读。
    #[test]
    fn test_ed_ld_hl_nn_and_bank() {
        let mut bus = TestBus::new(vec![0; 0x20000]);
        let mut z = Z80::new();
        let prog = [0x3E, 0x02, 0x32, 0xFF, 0x1F, 0x76];
        load(&mut z, &prog);
        z.run(200, &mut bus);
        // ADR-0042（修正 ADR-0016）：$1FFF = 普通 RAM 字节，bank 不变
        // （GPGX memz80.c z80_memory_w：$0000-$3FFF 全部 zram，无副作用；
        // bank 寄存器在 $6000-$60FF，test_bank_via_6000 覆盖）。
        assert_eq!(z.bank, 0, "$1FFF 写不触碰 bank（ADR-0042）");
        assert_eq!(z.ram[0x1FFF], 0x02, "$1FFF 读返回 RAM 字节");
        // banked 窗口读仍指向 bank0：$8000 = ROM 0x0000
        bus.rom[0x00000] = 0x5A;
        z.r_main[RA] = 0;
        z.halted = false;
        z.pc = 0x20;
        let read_prog = [0x3A, 0x00, 0x80, 0x76];
        z.ram[0x20..0x20 + read_prog.len()].copy_from_slice(&read_prog);
        z.run(100, &mut bus);
        assert_eq!(z.r_main[RA], 0x5A);
    }

    /// $6000 bank 寄存器串行协议（ADR-0034：9-bit 右移，bit0 移入最高位）。
    /// 序列取自驱动分发循环实测：$1FE9=$80 RLCA + $1FE8=$04 RRCA×8。
    #[test]
    fn test_bank_via_6000() {
        let mut bus = TestBus::new(vec![0; 0x20000]);
        let mut z = Z80::new();
        // LD A,n; LD ($6000),A ×9（序列 [01,04,02,01,80,40,20,10,08]）
        let seq = [0x01u8, 0x04, 0x02, 0x01, 0x80, 0x40, 0x20, 0x10, 0x08];
        let mut prog = vec![];
        for v in seq {
            prog.extend_from_slice(&[0x3E, v, 0x32, 0x00, 0x60]);
        }
        prog.push(0x76);
        load(&mut z, &prog);
        z.run(2000, &mut bus);
        // 9 次右移：bit0 序列 1,0,0,1,0,0,0,0,0 → bank = 0b000001001 = 9
        assert_eq!(z.bank, 9, "串行协议：9 次写后 bank=9（GPGX 实测对齐）");
    }

    /// YM2612 内存映射写协议（$4000 锁存 → $4001 数据）。
    #[test]
    fn test_ym_port_protocol() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        // LD HL,$4002; LD (HL),$B6; INC HL; LD (HL),$00（驱动初始化序列）
        let prog = [0x21, 0x02, 0x40, 0x36, 0xB6, 0x23, 0x36, 0x00, 0x76];
        load(&mut z, &prog);
        z.run(100, &mut bus);
        assert_eq!(bus.ym_writes, vec![(1, 0xB6, 0x00)]);
    }

    /// PSG 写口 $7F11。
    #[test]
    fn test_psg_port() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [0x3E, 0xBF, 0x32, 0x11, 0x7F, 0x76]; // LD ($7F11),A
        load(&mut z, &prog);
        z.run(100, &mut bus);
        assert_eq!(bus.psg_writes, vec![0xBF]);
    }

    /// HALT + INT（IM1）唤醒。
    #[test]
    fn test_halt_int_wake() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [0xFB, 0x76];
        load(&mut z, &prog);
        z.ram[0x38] = 0x3E;
        z.ram[0x39] = 0x07;
        z.ram[0x3A] = 0x76;
        z.run(64, &mut bus);
        assert!(z.halted, "无 INT 时应保持 HALT");
        assert_eq!(z.pc, 0x02);
        bus.int = true;
        z.run(64, &mut bus);
        assert_eq!(z.r_main[RA], 0x07, "IM1 向量 $0038 应执行");
        assert!(!z.iff1, "接受中断后 IFF1 清零");
    }

    /// EI 延迟。
    #[test]
    fn test_ei_delay() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [0xFB, 0x3E, 0x01, 0x76];
        load(&mut z, &prog);
        bus.int = true;
        z.run(64, &mut bus);
        assert_eq!(z.r_main[RA], 0x01, "EI 后一条指令先执行");
        assert!(z.pc > 0x38);
    }

    /// IX 间接寻址（DD 21 + DD 77 d）。
    #[test]
    fn test_ix_indexed() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        // LD IX,$1010; LD A,$AB; LD (IX-16),A → RAM[$1000]
        let prog = [0xDD, 0x21, 0x10, 0x10, 0x3E, 0xAB, 0xDD, 0x77, 0xF0, 0x76];
        load(&mut z, &prog);
        z.run(200, &mut bus);
        assert_eq!(z.ram[0x1000], 0xAB);
    }

    /// LDIR 块搬运。
    #[test]
    fn test_ldir() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        z.ram[0x1F00] = 0xAA;
        z.ram[0x1F01] = 0xBB;
        z.ram[0x1F02] = 0xCC;
        let prog = [
            0x21, 0x00, 0x1F, 0x11, 0x10, 0x1F, 0x01, 0x03, 0x00, 0xED, 0xB0, 0x76,
        ];
        load(&mut z, &prog);
        z.run(5000, &mut bus);
        assert_eq!(z.ram[0x1F10], 0xAA);
        assert_eq!(z.ram[0x1F11], 0xBB);
        assert_eq!(z.ram[0x1F12], 0xCC);
        assert_eq!(z.bc(), 0);
    }

    /// 集成：合成"驱动"置就绪标志（镜像游戏协议 $1F2A）。
    #[test]
    fn test_driver_ready_protocol() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [0x3E, 0x01, 0x32, 0x2A, 0x1F, 0x76];
        load(&mut z, &prog);
        z.run(64, &mut bus);
        assert_eq!(z.ram[0x1F2A], 0x01, "就绪标志应置位");
        assert!(z.halted);
    }

    /// IM2 向量表跳转。
    #[test]
    fn test_im2_vector() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        z.im = 2;
        z.i = 0x10;
        let prog = [0xFB, 0x76];
        load(&mut z, &prog);
        z.ram[0x1000] = 0x60; // 向量表低字节（int_vector=0）
        z.ram[0x1001] = 0x10; // 目标 $1060
        z.ram[0x1060] = 0x3E;
        z.ram[0x1061] = 0x42;
        z.ram[0x1062] = 0x76;
        z.run(64, &mut bus);
        bus.int = true;
        z.run(64, &mut bus);
        assert_eq!(z.r_main[RA], 0x42);
        assert_eq!(z.pc, 0x1063);
    }

    /// 68k 侧接口回归：全字节语义（ADR-0019，原"偶字节规则"断言已随
    /// ADR-0006 一并废除）+ YM 状态口。
    #[test]
    fn test_68k_side_interface() {
        let mut z = Z80::new();
        z.write8(0x0000_1000, 0x42);
        assert_eq!(z.read8(0x0000_1000), 0x42);
        z.write8(0x0000_1001, 0x77);
        assert_eq!(z.read8(0x0000_1001), 0x77, "奇地址字节写必须落地（ADR-0019）");
        z.write8(0x0000_1FFF, 0x33);
        assert_eq!(z.read8(0x0000_1FFF), 0x33, "$1FFF 按 RAM 字节读写（ADR-0019）");
        assert_eq!(z.read8(0x0000_4000), 0x00);
    }

    /// busreq 握手回归（M1；ADR-0031 延迟授予语义更新）。
    #[test]
    fn test_busreq_grant() {
        let mut z = Z80::new();
        // 断言：挂起期读得 1（未授予），执行边界（apply）后读得 0。
        z.busreq_write(true);
        assert_eq!(z.busreq_read(), 1, "挂起期必须读得未授予（ADR-0031）");
        assert!(!z.busreq, "挂起期 Z80 不得立即冻结");
        z.apply_busreq_pending();
        assert!(z.busreq);
        assert_eq!(z.busreq_read(), 0);
        // 释放：立即生效（无延迟）。
        z.busreq_write(false);
        assert_eq!(z.busreq_read(), 1);
        assert!(!z.busreq && !z.busreq_pending);
    }

    /// CP 不改 A；SBC HL 带进位链。
    #[test]
    fn test_cp_and_sbc_hl() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [
            0x3E, 0x10, 0xFE, 0x20, 0x21, 0x00, 0x02, 0x01, 0x00, 0x01, 0xED, 0x42, 0x76,
        ];
        load(&mut z, &prog);
        z.run(400, &mut bus);
        assert_eq!(z.r_main[RA], 0x10);
        assert_eq!(z.hl(), 0x00FF);
    }

    /// EXX + 影子寄存器。
    #[test]
    fn test_exx() {
        let mut bus = TestBus::new(vec![0; 0x1000]);
        let mut z = Z80::new();
        let prog = [0x3E, 0x11, 0xD9, 0x3E, 0x22, 0xD9, 0x76]; // A=11; EXX; A=22; EXX → A=11
        load(&mut z, &prog);
        z.run(100, &mut bus);
        assert_eq!(z.r_main[RA], 0x11);
        assert_eq!(z.r_alt[RA], 0x22);
    }
}
