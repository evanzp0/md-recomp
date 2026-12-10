//! M68000 解释器（plan-v2 §1.2 / task M1-CORE）。
//!
//! 设计要点（tech-pitfalls §1 逐项落实）：
//! - 确定性周期表（ADR-0002）：不逐周期精确，但必须确定性一致；
//!   解释器与（未来的）重编译路径共用同一周期函数。
//! - DIVU/DIVS 溢出：V=1，操作数不变（ADR-0009）。
//! - ABCD/SBCD/NBCD：X 标志参与运算，半进位十进制调整。
//! - MOVEP：交错字节传输。
//! - CHK/TRAPV：条件不满足即异常（向量 6/7）。
//! - 特权指令：用户模式触发特权违规（向量 8）。
//! - 中断采样：指令边界，IPL 掩码语义，自动向量（ADR-0003）。
//! - STOP：SR 加载后停机，等级 > 当前 IPL（或 7 级）的中断唤醒。
//! - 非法/Line-A/Line-F：非法异常（向量 4，ADR-0011）。
//! - 地址错误：M1 记录诊断走向量 3（ADR-0010）。

use crate::bus::{Bus, BusAccess};

/// 条件码寄存器。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Ccr {
    pub carry: bool,
    pub overflow: bool,
    pub zero: bool,
    pub negative: bool,
    pub extend: bool,
}

impl Ccr {
    #[inline]
    pub fn to_u8(&self) -> u8 {
        (self.carry as u8)
            | ((self.overflow as u8) << 1)
            | ((self.zero as u8) << 2)
            | ((self.negative as u8) << 3)
            | ((self.extend as u8) << 4)
    }

    #[inline]
    pub fn from_u8(v: u8) -> Self {
        Ccr {
            carry: v & 1 != 0,
            overflow: v & 2 != 0,
            zero: v & 4 != 0,
            negative: v & 8 != 0,
            extend: v & 0x10 != 0,
        }
    }
}

#[inline]
fn mask_for(size: u8) -> u32 {
    match size {
        1 => 0xFF,
        2 => 0xFFFF,
        _ => 0xFFFF_FFFF,
    }
}

#[inline]
fn msb_for(size: u8) -> u32 {
    match size {
        1 => 0x80,
        2 => 0x8000,
        _ => 0x8000_0000,
    }
}

#[inline]
fn embed(size: u8, old: u32, new: u32) -> u32 {
    match size {
        1 => (old & 0xFFFF_FF00) | (new & 0xFF),
        2 => (old & 0xFFFF_0000) | (new & 0xFFFF),
        _ => new,
    }
}

/// RMW（读-改-写）目标句柄：EA 地址只解析一次。
/// 修复：read_ea+write_ea 组合会对 (An)+/-(An)/abs 等存储器 EA 求值两次，
/// 导致扩展字重复消费、(An)+ 递增两次、写入地址错误。
enum EaLoc {
    Dn(usize),
    An(usize),
    Mem(u32),
}

/// 68000 CPU 状态。
pub struct M68000 {
    pub d: [u32; 8],
    pub a: [u32; 8], // a[7] = 当前 SP（ssp 或 usp 视图）
    pub pc: u32,
    pub ccr: Ccr,
    pub supervisor: bool,
    pub ipl: u8,
    pub usp: u32,
    pub ssp: u32,
    pub int_pending: Option<u8>,
    pub stopped: bool,
    pub halted: bool,

    // 诊断/统计
    pub cycles: u64,
    pub instr_count: u64,
    pub exc_count: u32,
    pub last_vector: u16,
    pub last_fault_addr: u32,
    /// 逐指令 trace 钩子（诊断用）：参数 (opcode pc, opcode, CPU 状态引用)。
    /// P4 根因十分析：寄存器级调度流重建需要 d0-d7/a0-a7 可见。
    pub trace_instr: Option<Box<dyn FnMut(u32, u16, &M68000)>>,
    /// 异常钩子（诊断用）：参数 (vector, 异常时 PC, fault_addr)。P4 异常追踪用。
    pub on_exception: Option<Box<dyn FnMut(u8, u32, u32)>>,
}

impl Default for M68000 {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for M68000 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("M68000")
            .field("pc", &self.pc)
            .field("ipl", &self.ipl)
            .field("supervisor", &self.supervisor)
            .field("instr_count", &self.instr_count)
            .field("exc_count", &self.exc_count)
            .field("last_vector", &self.last_vector)
            .field("last_fault_addr", &self.last_fault_addr)
            .finish()
    }
}

impl M68000 {
    pub fn new() -> Self {
        M68000 {
            d: [0; 8],
            a: [0; 8],
            pc: 0,
            ccr: Ccr::default(),
            supervisor: false,
            ipl: 7,
            usp: 0,
            ssp: 0,
            int_pending: None,
            stopped: false,
            halted: false,
            cycles: 0,
            instr_count: 0,
            exc_count: 0,
            last_vector: 0,
            last_fault_addr: 0,
            trace_instr: None,
            on_exception: None,
        }
    }

    /// 复位：从向量表取 SP/PC（向量 0/1）。
    pub fn reset<B: Bus + ?Sized>(&mut self, bus: &mut B) {
        self.ssp = BusAccess::read32(bus, 0);
        self.pc = BusAccess::read32(bus, 4);
        self.a[7] = self.ssp;
        self.supervisor = true;
        self.ipl = 7;
        self.ccr = Ccr::default();
        self.usp = 0;
        self.stopped = false;
        self.halted = false;
        self.int_pending = None;
        self.last_vector = 0;
        self.last_fault_addr = 0;
    }

    #[inline]
    pub fn sr_word(&self) -> u16 {
        let mut w = self.ccr.to_u8() as u16;
        w |= (self.ipl as u16) << 8;
        if self.supervisor {
            w |= 0x2000;
        }
        w
    }

    #[inline]
    fn set_sr_word(&mut self, w: u16) {
        let old_s = self.supervisor;
        self.ccr = Ccr::from_u8(w as u8);
        self.ipl = ((w >> 8) & 7) as u8;
        self.supervisor = w & 0x2000 != 0;
        if old_s != self.supervisor {
            if self.supervisor {
                self.usp = self.a[7];
                self.a[7] = self.ssp;
            } else {
                self.ssp = self.a[7];
                self.a[7] = self.usp;
            }
        }
    }

    #[inline]
    fn set_ccr_u8(&mut self, v: u8) {
        self.ccr = Ccr::from_u8(v);
    }

    // ---------- 栈 ----------

    #[inline]
    fn push16<B: Bus + ?Sized>(&mut self, bus: &mut B, v: u16) {
        self.a[7] = self.a[7].wrapping_sub(2);
        BusAccess::write16(bus, self.a[7], v);
    }

    #[inline]
    fn push32<B: Bus + ?Sized>(&mut self, bus: &mut B, v: u32) {
        self.a[7] = self.a[7].wrapping_sub(4);
        BusAccess::write32(bus, self.a[7], v);
    }

    #[inline]
    fn pop16<B: Bus + ?Sized>(&mut self, bus: &mut B) -> u16 {
        let v = BusAccess::read16(bus, self.a[7]);
        self.a[7] = self.a[7].wrapping_add(2);
        v
    }

    #[inline]
    fn pop32<B: Bus + ?Sized>(&mut self, bus: &mut B) -> u32 {
        let v = BusAccess::read32(bus, self.a[7]);
        self.a[7] = self.a[7].wrapping_add(4);
        v
    }

    /// 异常处理。组 0/1/2 均按 6 字节简化栈帧（ADR-0010）。
    fn exception<B: Bus + ?Sized>(&mut self, bus: &mut B, vector: u8) {
        let saved_sr = self.sr_word();
        let saved_pc = self.pc;
        if !self.supervisor {
            self.usp = self.a[7];
            self.a[7] = self.ssp;
            self.supervisor = true;
        }
        // 帧布局：[SSP] = SR(字)，[SSP+2] = PC(长字) —— 先推 PC 再推 SR
        self.push32(bus, saved_pc);
        self.push16(bus, saved_sr);
        self.ipl = if (25..=31).contains(&vector) {
            vector - 24
        } else {
            0
        };
        self.stopped = false;
        self.exc_count = self.exc_count.wrapping_add(1);
        self.last_vector = vector as u16;
        self.pc = BusAccess::read32(bus, (vector as u32) * 4);
        if self.pc == 0 || self.pc == 0xFFFF_FFFF {
            self.halted = true;
        }
        if let Some(cb) = self.on_exception.as_mut() {
            cb(vector, saved_pc, self.last_fault_addr);
        }
    }

    fn address_error<B: Bus + ?Sized>(&mut self, bus: &mut B, addr: u32) {
        self.last_fault_addr = addr;
        self.exception(bus, 3);
    }

    fn privilege_violation<B: Bus + ?Sized>(&mut self, bus: &mut B) {
        self.exception(bus, 8);
    }

    fn illegal<B: Bus + ?Sized>(&mut self, bus: &mut B) {
        // 诊断：记录非法指令 opcode 的地址（含已消费扩展字之后的 pc）
        self.last_fault_addr = self.pc;
        self.exception(bus, 4);
    }

    #[inline]
    fn ill<B: Bus + ?Sized>(&mut self, bus: &mut B) -> u32 {
        self.illegal(bus);
        4
    }

    /// 主步进：STOP/停机处理 + 中断采样 + 取指执行。返回消耗周期。
    pub fn step<B: Bus + ?Sized>(&mut self, bus: &mut B) -> u32 {
        if self.halted {
            self.cycles += 4;
            return 4;
        }
        if self.stopped {
            if let Some(level) = self.int_pending {
                if level == 7 || level > self.ipl {
                    self.stopped = false;
                    self.take_interrupt(bus);
                    self.cycles += 16;
                    return 16;
                }
            }
            self.cycles += 4;
            return 4;
        }
        if let Some(level) = self.int_pending {
            if level == 7 || level > self.ipl {
                self.take_interrupt(bus);
                self.cycles += 24;
                return 24;
            }
        }
        let op = BusAccess::read16(bus, self.pc);
        let op_pc = self.pc;
        self.pc = self.pc.wrapping_add(2);
        let cyc = self.execute(bus, op);
        if self.trace_instr.is_some() {
            let mut t = self.trace_instr.take().unwrap();
            t(op_pc, op, self);
            self.trace_instr = Some(t);
        }
        self.cycles += cyc as u64;
        self.instr_count += 1;
        cyc
    }

    fn take_interrupt<B: Bus + ?Sized>(&mut self, bus: &mut B) {
        let level = self.int_pending.take().unwrap_or(7);
        self.exception(bus, 24 + level); // 自动向量（ADR-0003）
    }

    // ---------- EA ----------

    fn ea_addr<B: Bus + ?Sized>(
        &mut self,
        bus: &mut B,
        mode: u8,
        reg: u8,
        size: u8,
    ) -> Option<u32> {
        match mode {
            0 | 1 => None,
            2 => Some(self.a[reg as usize]),
            3 => {
                let a = self.a[reg as usize];
                self.a[reg as usize] = a.wrapping_add(size as u32);
                Some(a)
            }
            4 => {
                let na = self.a[reg as usize].wrapping_sub(size as u32);
                self.a[reg as usize] = na;
                Some(na)
            }
            5 => {
                let d = BusAccess::read16(bus, self.pc) as i16 as i32;
                self.pc = self.pc.wrapping_add(2);
                Some(self.a[reg as usize].wrapping_add(d as u32))
            }
            6 => {
                let ext = BusAccess::read16(bus, self.pc);
                self.pc = self.pc.wrapping_add(2);
                let idx = self.index_from_ext(ext);
                let d = ext as i8 as i32;
                Some(
                    self.a[reg as usize]
                        .wrapping_add(d as u32)
                        .wrapping_add(idx),
                )
            }
            7 => match reg {
                0 => {
                    // abs.W：标准 68000 语义为符号扩展（ADR-0014：M1 曾误用零扩展，
                    // 导致声音命令层落点被误诊为 ROM 区；见 docs/adr/adr-0014）。
                    let a = BusAccess::read16(bus, self.pc) as u16 as i16 as i32 as u32;
                    self.pc = self.pc.wrapping_add(2);
                    Some(a)
                }
                1 => {
                    let a = BusAccess::read32(bus, self.pc);
                    self.pc = self.pc.wrapping_add(4);
                    Some(a)
                }
                2 => {
                    // (d16,PC)：基址 = 扩展字地址（ADR-0012：本 ROM 自制工具链约定，
                    // 与 68000 标准的"扩展字地址+2"偏差 -2；证据见 docs/adr/adr-0012）
                    let base = self.pc;
                    let d = BusAccess::read16(bus, self.pc) as i16 as i32;
                    self.pc = self.pc.wrapping_add(2);
                    Some(base.wrapping_add(d as u32))
                }
                3 => {
                    // (d8,PC,Xn)：基址 = 扩展字地址（ADR-0012，同上）
                    let base = self.pc;
                    let ext = BusAccess::read16(bus, self.pc);
                    self.pc = self.pc.wrapping_add(2);
                    let idx = self.index_from_ext(ext);
                    let d = ext as i8 as i32;
                    Some(base.wrapping_add(d as u32).wrapping_add(idx))
                }
                _ => None,
            },
            _ => None,
        }
    }

    #[inline]
    fn index_from_ext(&self, ext: u16) -> u32 {
        let idx_reg = ((ext >> 12) & 7) as usize;
        let idx_is_a = ext & 0x8000 != 0;
        let idx_long = ext & 0x0800 != 0;
        let v = if idx_is_a {
            self.a[idx_reg]
        } else {
            self.d[idx_reg]
        };
        if idx_long {
            v
        } else {
            // 字索引按 68000 语义符号扩展
            (v as u16 as i16 as i32) as u32
        }
    }

    /// 读 EA。返回 (值, 周期)。
    fn read_ea<B: Bus + ?Sized>(&mut self, bus: &mut B, mode: u8, reg: u8, size: u8) -> (u32, u32) {
        match mode {
            0 => (self.d[reg as usize], 0),
            1 => (
                if size == 4 {
                    self.a[reg as usize]
                } else {
                    self.a[reg as usize] & 0xFFFF
                },
                0,
            ),
            7 if reg == 4 => {
                if size == 4 {
                    let v = BusAccess::read32(bus, self.pc);
                    self.pc = self.pc.wrapping_add(4);
                    (v, 8)
                } else {
                    let v = BusAccess::read16(bus, self.pc) as u32;
                    self.pc = self.pc.wrapping_add(2);
                    (v, 4)
                }
            }
            _ => {
                let addr = match self.ea_addr(bus, mode, reg, size) {
                    Some(a) => a,
                    None => {
                        self.address_error(bus, self.pc);
                        0
                    }
                };
                let v = match size {
                    1 => BusAccess::read8(bus, addr) as u32,
                    2 => BusAccess::read16(bus, addr) as u32,
                    _ => BusAccess::read32(bus, addr),
                };
                (v, ea_cycles(mode, reg, size))
            }
        }
    }

    /// 写 EA。返回周期。
    fn write_ea<B: Bus + ?Sized>(
        &mut self,
        bus: &mut B,
        mode: u8,
        reg: u8,
        size: u8,
        val: u32,
    ) -> u32 {
        match mode {
            0 => {
                let m = mask_for(size);
                self.d[reg as usize] = (self.d[reg as usize] & !m) | (val & m);
                0
            }
            1 => {
                if size == 4 {
                    self.a[reg as usize] = val;
                } else {
                    // MOVEA.W：符号扩展后写满 32 位（68000 语义）
                    self.a[reg as usize] = (val as u16 as i16 as i32) as u32;
                }
                0
            }
            _ => {
                let addr = match self.ea_addr(bus, mode, reg, size) {
                    Some(a) => a,
                    None => {
                        self.address_error(bus, self.pc);
                        0
                    }
                };
                match size {
                    1 => BusAccess::write8(bus, addr, val as u8),
                    2 => BusAccess::write16(bus, addr, val as u16),
                    _ => BusAccess::write32(bus, addr, val),
                }
                ea_cycles(mode, reg, size)
            }
        }
    }

    /// 解析 RMW 的 EA：地址只求值一次。返回 (位置, EA 读周期)。
    fn ea_loc<B: Bus + ?Sized>(
        &mut self,
        bus: &mut B,
        mode: u8,
        reg: u8,
        size: u8,
    ) -> (Option<EaLoc>, u32) {
        match mode {
            0 => (Some(EaLoc::Dn(reg as usize)), 0),
            1 => (Some(EaLoc::An(reg as usize)), 0),
            _ => match self.ea_addr(bus, mode, reg, size) {
                Some(a) => (Some(EaLoc::Mem(a)), ea_cycles(mode, reg, size)),
                None => {
                    self.address_error(bus, self.pc);
                    (None, ea_cycles(mode, reg, size))
                }
            },
        }
    }

    /// 读取 RMW 当前值（Dn 返回完整 32 位，An 返回低字——与 read_ea 一致）。
    fn loc_read<B: Bus + ?Sized>(&self, bus: &mut B, loc: &EaLoc, size: u8) -> u32 {
        match loc {
            EaLoc::Dn(r) => self.d[*r],
            EaLoc::An(r) => self.a[*r] & 0xFFFF,
            EaLoc::Mem(a) => match size {
                1 => BusAccess::read8(bus, *a) as u32,
                2 => BusAccess::read16(bus, *a) as u32,
                _ => BusAccess::read32(bus, *a),
            },
        }
    }

    /// 写回 RMW 结果。周期与旧 write_ea 保持一致（确定性周期表不变）。
    fn loc_write<B: Bus + ?Sized>(
        &mut self,
        bus: &mut B,
        loc: &EaLoc,
        mode: u8,
        reg: u8,
        size: u8,
        val: u32,
    ) -> u32 {
        match loc {
            EaLoc::Dn(r) => {
                let m = mask_for(size);
                self.d[*r] = (self.d[*r] & !m) | (val & m);
                0
            }
            EaLoc::An(r) => {
                if size == 4 {
                    self.a[*r] = val;
                } else {
                    self.a[*r] = (self.a[*r] & !0xFFFF) | (val & 0xFFFF);
                }
                0
            }
            EaLoc::Mem(a) => {
                match size {
                    1 => BusAccess::write8(bus, *a, val as u8),
                    2 => BusAccess::write16(bus, *a, val as u16),
                    _ => BusAccess::write32(bus, *a, val),
                }
                ea_cycles(mode, reg, size)
            }
        }
    }

    // ---------- 分派 ----------

    fn execute<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        match op >> 12 {
            0x0 => self.exec_group0(bus, op),
            0x1 | 0x2 | 0x3 => self.exec_move(bus, op),
            0x4 => self.exec_group4(bus, op),
            0x5 => self.exec_group5(bus, op),
            0x6 => self.exec_bcc(bus, op),
            0x7 => self.exec_moveq(bus, op),
            0x8 | 0x9 | 0xB | 0xC | 0xD => self.exec_dataop(bus, op),
            0xE => self.exec_group_e(bus, op),
            _ => {
                // Line-A (0xA) / Line-F (0xF)：非法异常（ADR-0011）
                self.illegal(bus);
                4
            }
        }
    }

    // ---------- Group 0 ----------

    fn exec_group0<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        let om = (op >> 8) & 0xF;
        let s = ((op >> 6) & 3) as u8;
        let ea_m = ((op >> 3) & 7) as u8;
        let ea_r = (op & 7) as u8;
        let low6 = op & 0x3F;

        match om {
            0x0 => {
                // ORI #imm,<ea> / ORI to CCR(s=0,低6位=0x3C) / ORI to SR(s=1,特权)
                if low6 == 0x3C {
                    if s == 1 {
                        // ORI #imm,SR：字立即数（ADR-0017）
                        return self.op_imm_sr(bus, ImmSrMode::Ori);
                    }
                    let i = read_imm_b8(bus, self);
                    let v = self.ccr.to_u8() | i;
                    self.set_ccr_u8(v);
                    return 20;
                }
                if low6 == 0x7C {
                    return self.op_imm_sr(bus, ImmSrMode::Ori);
                }
                if s == 3 || !valid_data_ea(ea_m, ea_r) {
                    self.illegal(bus);
                    return 4;
                }
                let size = 1 << s;
                let (imm, ic) = read_imm(bus, self, size);
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let r = v | (imm & mask_for(size));
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                // 68000 语义：ORI to EA 置 N/Z 按结果，清 C/V，X 不变。
                // 此前缺失 → $0860 ANDI.W #3,D1 后 BEQ 误判（根因十）。
                self.ccr.carry = false;
                self.ccr.overflow = false;
                self.set_nz(r, size);
                8 + ic + ec + wc
            }
            0x2 => {
                // ANDI #imm,<ea> / to CCR(s=0) / to SR(s=1,特权，字立即数)
                if low6 == 0x3C {
                    if s == 1 {
                        return self.op_imm_sr(bus, ImmSrMode::Andi);
                    }
                    let i = read_imm_b8(bus, self);
                    let v = self.ccr.to_u8() & i;
                    self.set_ccr_u8(v);
                    return 20;
                }
                if low6 == 0x7C {
                    return self.op_imm_sr(bus, ImmSrMode::Andi);
                }
                if s == 3 || !valid_data_ea(ea_m, ea_r) {
                    self.illegal(bus);
                    return 4;
                }
                let size = 1 << s;
                let (imm, ic) = read_imm(bus, self, size);
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let r = v & (imm & mask_for(size));
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                // 68000 语义：ANDI to EA 置 N/Z 按结果，清 C/V，X 不变。
                // 此前缺失 → boot 拷贝步 count&3=0 后 BEQ 未跳 → 尾循环
                // dbra 回绕 65535 字节洪水（ADR-0021 根因十）。
                self.ccr.carry = false;
                self.ccr.overflow = false;
                self.set_nz(r, size);
                8 + ic + ec + wc
            }
            0x4 => {
                // SUBI
                if s == 3 || (ea_m == 7 && ea_r == 4) {
                    self.illegal(bus);
                    return 4;
                }
                let size = 1 << s;
                let (imm, ic) = read_imm(bus, self, size);
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let (r, c, vflag) = sub_flags(v, imm, size);
                let _ = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                self.ccr.carry = c;
                self.ccr.overflow = vflag;
                self.ccr.extend = c;
                self.set_nz(r, size);
                8 + ic + ec
            }
            0x6 => {
                // ADDI
                if s == 3 || (ea_m == 7 && ea_r == 4) {
                    self.illegal(bus);
                    return 4;
                }
                let size = 1 << s;
                let (imm, ic) = read_imm(bus, self, size);
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let (r, c, vflag) = add_flags(v, imm, size);
                let _ = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                self.ccr.carry = c;
                self.ccr.overflow = vflag;
                self.ccr.extend = c;
                self.set_nz(r, size);
                8 + ic + ec
            }
            0x8 => {
                // 立即数位操作：s: 0 BTST / 1 BCHG / 2 BCLR / 3 BSET
                if !valid_data_ea(ea_m, ea_r) {
                    self.illegal(bus);
                    return 4;
                }
                let bitw = BusAccess::read16(bus, self.pc) as u32;
                self.pc = self.pc.wrapping_add(2);
                let size = if ea_m == 0 { 4 } else { 1 };
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let bit = if ea_m == 0 { bitw & 31 } else { bitw & 7 };
                let mask = 1u32 << bit;
                let mut cycles = 12 + ec;
                match s {
                    0 => self.ccr.zero = v & mask == 0,
                    1 => {
                        self.ccr.zero = v & mask == 0;
                        cycles += match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, v ^ mask), None => 0 };
                    }
                    2 => {
                        self.ccr.zero = v & mask == 0;
                        cycles += match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, v & !mask), None => 0 };
                    }
                    _ => {
                        self.ccr.zero = v & mask == 0;
                        cycles += match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, v | mask), None => 0 };
                    }
                }
                cycles
            }
            0xA => {
                // EORI #imm,<ea> / to CCR(s=0) / to SR(s=1,特权，字立即数)
                if low6 == 0x3C {
                    if s == 1 {
                        return self.op_imm_sr(bus, ImmSrMode::Eor);
                    }
                    let i = read_imm_b8(bus, self);
                    let v = self.ccr.to_u8() ^ i;
                    self.set_ccr_u8(v);
                    return 20;
                }
                if s == 3 || !valid_data_ea(ea_m, ea_r) {
                    self.illegal(bus);
                    return 4;
                }
                let size = 1 << s;
                let (imm, ic) = read_imm(bus, self, size);
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let r = v ^ (imm & mask_for(size));
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                // 68000 语义：EORI to EA 置 N/Z 按结果，清 C/V，X 不变（同上缺失）。
                self.ccr.carry = false;
                self.ccr.overflow = false;
                self.set_nz(r, size);
                8 + ic + ec + wc
            }
            0xC => {
                // CMPI #imm,<ea>
                if s == 3 || (ea_m == 7 && ea_r == 4) || ea_m == 1 {
                    self.illegal(bus);
                    return 4;
                }
                let size = 1 << s;
                let (imm, ic) = read_imm(bus, self, size);
                let (v, ec) = self.read_ea(bus, ea_m, ea_r, size);
                let (r, c, vflag) = sub_flags(v, imm, size);
                self.ccr.carry = c;
                self.ccr.overflow = vflag;
                self.ccr.extend = c;
                self.set_nz(r, size);
                8 + ic + ec
            }
            0x1 => {
                // MOVEP（bit8=1）/ 动态位操作（bit8=0）
                if op & 0x0100 != 0 {
                    // MOVEP: dir = bit7, size = bit6, An = [11:9], Dn = [2:0]
                    let dir = op & 0x80 != 0;
                    let is_long = op & 0x40 != 0;
                    let dreg = (op & 7) as usize;
                    let areg = ((op >> 9) & 7) as usize;
                    let mut addr = self.a[areg];
                    let mut cycles = 16;
                    if dir {
                        let v = self.d[dreg];
                        if is_long {
                            BusAccess::write8(bus, addr, (v >> 24) as u8);
                            addr += 2;
                            BusAccess::write8(bus, addr, (v >> 16) as u8);
                            addr += 2;
                            BusAccess::write8(bus, addr, (v >> 8) as u8);
                            addr += 2;
                            BusAccess::write8(bus, addr, v as u8);
                            cycles = 24;
                        } else {
                            BusAccess::write8(bus, addr, (v >> 8) as u8);
                            addr += 2;
                            BusAccess::write8(bus, addr, v as u8);
                        }
                    } else {
                        let b0 = BusAccess::read8(bus, addr) as u32;
                        addr += 2;
                        let b1 = BusAccess::read8(bus, addr) as u32;
                        addr += 2;
                        if is_long {
                            let b2 = BusAccess::read8(bus, addr) as u32;
                            addr += 2;
                            let b3 = BusAccess::read8(bus, addr) as u32;
                            self.d[dreg] = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
                            cycles = 24;
                        } else {
                            self.d[dreg] = (self.d[dreg] & 0xFFFF_0000) | ((b0 << 8) | b1);
                        }
                    }
                    cycles
                } else {
                    // 动态位操作（寄存器形式）：om=0001, bit8=0
                    // bits 7-6: 0 BTST / 1 BCHG / 2 BCLR / 3 BSET
                    if (ea_m == 7 && ea_r == 4) || ea_m == 1 {
                        self.illegal(bus);
                        return 4;
                    }
                    let dreg = ((op >> 9) & 7) as usize;
                    let bit = self.d[dreg];
                    let size = if ea_m == 0 { 4 } else { 1 };
                    let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                    let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                    let bit = if ea_m == 0 { bit & 31 } else { bit & 7 };
                    let mask = 1u32 << bit;
                    let mut cycles = 8 + ec;
                    match s {
                        0 => self.ccr.zero = v & mask == 0,
                        1 => {
                            self.ccr.zero = v & mask == 0;
                            cycles += match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, v ^ mask), None => 0 };
                        }
                        2 => {
                            self.ccr.zero = v & mask == 0;
                            cycles += match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, v & !mask), None => 0 };
                        }
                        _ => {
                            self.ccr.zero = v & mask == 0;
                            cycles += match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, v | mask), None => 0 };
                        }
                    }
                    cycles
                }
            }
            _ => {
                self.illegal(bus);
                4
            }
        }
    }

    /// ORI/ANDI/EORI to SR（特权）。SR 形式的立即数是 **16 位**（CCR 形式才是 8 位）。
    /// P2 修复：此前误读 8 位导致 IPL 位永远无法被清除（V-int 被屏蔽死锁，ADR-0017）；
    /// 同时修复 EORI-to-SR 误用 OR 逻辑。
    fn op_imm_sr<B: Bus + ?Sized>(&mut self, bus: &mut B, mode: ImmSrMode) -> u32 {
        let i = BusAccess::read16(bus, self.pc) as u16;
        self.pc = self.pc.wrapping_add(2);
        if !self.supervisor {
            self.privilege_violation(bus);
            return 4;
        }
        let sr = self.sr_word();
        let nv = match mode {
            ImmSrMode::Andi => sr & i,
            ImmSrMode::Ori => sr | i,
            ImmSrMode::Eor => sr ^ i,
        };
        self.set_sr_word(nv);
        20
    }

    // ---------- MOVE ----------

    fn exec_move<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        let sm = ((op >> 3) & 7) as u8;
        let sr = (op & 7) as u8;
        let dm = ((op >> 6) & 7) as u8;
        let dr = ((op >> 9) & 7) as u8;
        let (size, is_movea) = match op >> 12 {
            1 => (1u8, false),
            3 => (2u8, dm == 1),
            _ => (4u8, dm == 1),
        };
        if sm == 1 && size == 1 {
            // An 只能作为 W/L 的 MOVE/MOVEA 源（MOVE.B 不允许 An 源）
            self.illegal(bus);
            return 4;
        }
        if !is_movea && dm == 1 {
            self.illegal(bus);
            return 4;
        }
        if dm == 7 && dr >= 4 {
            self.illegal(bus);
            return 4;
        }
        let (v, sc) = self.read_ea(bus, sm, sr, size);
        // MOVEA.W 符号扩展到 32 位
        let v = if is_movea && size == 2 {
            v as u16 as i16 as i32 as u32
        } else {
            v
        };
        if !is_movea {
            // MOVE（非 MOVEA）设置 N/Z（按源操作数），清 C/V —— 68000 MPR
            // 语义，且 MOVE 是唯一设置 N/Z 的通用指令。原实现漏设（write_ea
            // 只写寄存器），N/Z 残留上一条指令的值：ISR $2EA0 MOVE.W
            // ($FFF510),D0（=0）后 Z 残留 ANDI 的 0 → $2EA4 BNE 误跳 $2F74
            // → 主任务/声音任务/intro 序列器/校验和全链停摆（P2 报告根因三
            // 的代码级根因链，P2-ORACLE-FIX-001 根因七，ADR-0019）。
            self.set_nz(v, size);
            self.ccr.carry = false;
            self.ccr.overflow = false;
        }
        let mut cycles = 4 + sc + if size == 4 { 4 } else { 0 };
        cycles += self.write_ea(bus, dm, dr, size, v);
        cycles
    }

    // ---------- Group 4 ----------

    fn exec_group4<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        // 解码：om = [11:9]，sub = [8:6]，EA = [5:0]
        // （s6 = om*8+sub 与单元测试和 68000 opcode map 对齐）
        let om = ((op >> 9) & 7) as u8;
        let sub = ((op >> 6) & 7) as u8;
        let ea_m = ((op >> 3) & 7) as u8;
        let ea_r = (op & 7) as u8;
        let s3r = om as usize; // LEA 目标 An / CHK 目标 Dn

        match (om, sub) {
            (0, 0..=2) => {
                // NEGX.B/W/L
                let size = 1 << sub;
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let x = if self.ccr.extend { 1 } else { 0 };
                let (r, c, vflag) = sub_flags(v, x, size);
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                self.ccr.carry = c;
                self.ccr.overflow = vflag;
                self.ccr.extend = c;
                self.set_nz_x(r, size);
                4 + ec + wc
            }
            (0, 3) => {
                // MOVE SR→<ea>（非特权，68000）
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let v = self.sr_word() as u32;
                let wc = self.write_ea(bus, ea_m, ea_r, 2, v);
                8 + wc
            }
            (0, 6) => self.exec_chk(bus, ea_m, ea_r, 0),
            (0, 7) | (1, 7) | (2, 7) | (3, 7) | (4, 7) | (5, 7) | (6, 7) | (7, 7) => {
                // LEA <ea>,An（An = [11:9]；A1-A7 目标此前缺失，落到非法异常）
                self.exec_lea(bus, ea_m, ea_r, s3r)
            }
            (1, 0..=2) => {
                // CLR.B/W/L
                let size = 1 << sub;
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let _ = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, 0), None => 0 };
                self.ccr.negative = false;
                self.ccr.zero = true;
                self.ccr.overflow = false;
                self.ccr.carry = false;
                4 + ec + wc
            }
            (1, 3) => {
                // MOVE CCR→<ea>
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let v = self.ccr.to_u8() as u32;
                let wc = self.write_ea(bus, ea_m, ea_r, 2, v);
                8 + wc
            }
            (1, 6) => self.exec_chk(bus, ea_m, ea_r, 1),
            (2, 0..=2) => {
                // NEG.B/W/L
                let size = 1 << sub;
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let (r, c, vflag) = neg_flags(v, size);
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                self.ccr.carry = c;
                self.ccr.overflow = vflag;
                self.ccr.extend = c;
                self.set_nz(r, size);
                4 + ec + wc
            }
            (2, 3) => {
                // MOVE <ea>→CCR
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (v, ec) = self.read_ea(bus, ea_m, ea_r, 2);
                self.set_ccr_u8(v as u8);
                12 + ec
            }
            (2, 6) => self.exec_chk(bus, ea_m, ea_r, 2),
            (3, 0..=2) => {
                // NOT.B/W/L
                let size = 1 << sub;
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let r = !v & mask_for(size);
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                self.ccr.negative = r & msb_for(size) != 0;
                self.ccr.zero = r == 0;
                self.ccr.overflow = false;
                self.ccr.carry = false;
                4 + ec + wc
            }
            (3, 3) => {
                // MOVE <ea>→SR（特权）
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (v, ec) = self.read_ea(bus, ea_m, ea_r, 2);
                if !self.supervisor {
                    self.privilege_violation(bus);
                    return 4;
                }
                self.set_sr_word(v as u16);
                16 + ec
            }
            (3, 6) => self.exec_chk(bus, ea_m, ea_r, 3),
            (4, 0) => {
                // NBCD.B
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, 1);
                let v = match &loc { Some(l) => self.loc_read(bus, l, 1), None => 0 };
                let x = if self.ccr.extend { 1 } else { 0 };
                let (r, c) = bcd_sub(0, v as u8, x);
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, 1, r as u32), None => 0 };
                self.ccr.carry = c;
                self.ccr.extend = c;
                self.set_nz(r as u32, 1);
                4 + ec + wc
            }
            (4, 1) if ea_m == 0 => {
                // SWAP Dn
                let v = self.d[ea_r as usize];
                let r = (v >> 16) | (v << 16);
                self.d[ea_r as usize] = r;
                self.ccr.negative = r & 0x8000_0000 != 0;
                self.ccr.zero = r == 0;
                self.ccr.overflow = false;
                self.ccr.carry = false;
                4
            }
            (4, 1) => {
                // PEA <ea>（控制类 EA）：有效地址压栈（此前缺失）
                if !valid_ctl_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let addr = self.ea_addr(bus, ea_m, ea_r, 4).unwrap_or(0);
                self.push32(bus, addr);
                12 + ea_cycles_lea(ea_m, ea_r)
            }
            (4, 2) | (4, 3) => {
                // EXT.W/L（ea 模式 0）/ MOVEM regs→mem（ea 模式 2-7）
                let size = if sub == 2 { 2 } else { 4 };
                if ea_m == 0 {
                    if ea_m != 0 {
                        return self.ill(bus);
                    }
                    let v = self.d[ea_r as usize];
                    let (r, sz) = if size == 2 {
                        ((v & 0xFFFF_FF00) | (v as u8 as i8 as i16 as u16 as u32), 2u8)
                    } else {
                        ((v as u16 as i16 as i32) as u32, 4u8)
                    };
                    self.d[ea_r as usize] = r;
                    self.ccr.negative = r & msb_for(sz) != 0;
                    self.ccr.zero = r & mask_for(sz) == 0;
                    self.ccr.overflow = false;
                    self.ccr.carry = false;
                    4
                } else if (2..=6).contains(&ea_m) && !(ea_m == 7 && ea_r >= 2) {
                    let predec = ea_m == 4;
                    self.movem_to_mem(bus, ea_m, ea_r, size, predec)
                } else {
                    self.ill(bus)
                }
            }
            (4, 6) => self.exec_chk(bus, ea_m, ea_r, 4),
            (5, 0..=2) => {
                // TST.B/W/L
                let size = 1 << sub;
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (v, ec) = self.read_ea(bus, ea_m, ea_r, size);
                self.ccr.negative = v & msb_for(size) != 0;
                self.ccr.zero = v & mask_for(size) == 0;
                self.ccr.overflow = false;
                self.ccr.carry = false;
                4 + ec
            }
            (5, 3) => {
                // TAS（有效 EA）/ ILLEGAL（0x4AFC 等 ea=7.x）
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, 1);
                let v = match &loc { Some(l) => self.loc_read(bus, l, 1), None => 0 };
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, 1, v | 0x80), None => 0 };
                self.ccr.negative = v & 0x80 != 0;
                self.ccr.zero = v & 0xFF == 0;
                self.ccr.overflow = false;
                self.ccr.carry = false;
                4 + ec + wc
            }
            (5, 6) => self.exec_chk(bus, ea_m, ea_r, 5),
            (6, 2) | (6, 3) => {
                // MOVEM mem→regs（0x34: W, 0x35: L）
                let size = if sub == 2 { 2 } else { 4 };
                self.movem_from_mem(bus, ea_m, ea_r, size)
            }
            (6, 6) => self.exec_chk(bus, ea_m, ea_r, 6),
            (7, 1) => {
                // TRAP / LINK / UNLK / USP / RESET / RTE / RTS / RTR / NOP
                if op & 0x20 == 0 {
                    if op & 0x10 == 0 {
                        // TRAP #n（向量 = bits 3-0）
                        let vec = 32 + (op & 0xF);
                        self.exception(bus, vec as u8);
                        34
                    } else if op & 8 == 0 {
                        // LINK An,#disp（特权级无关）
                        let an = (op & 7) as usize;
                        let disp = BusAccess::read16(bus, self.pc) as i16 as i32;
                        self.pc = self.pc.wrapping_add(2);
                        self.a[7] = self.a[7].wrapping_sub(4);
                        BusAccess::write32(bus, self.a[7], self.a[an]);
                        self.a[an] = self.a[7];
                        self.a[7] = self.a[an].wrapping_add(disp as u32);
                        16
                    } else {
                        // UNLK An
                        let an = (op & 7) as usize;
                        self.a[7] = self.a[an];
                        self.a[an] = self.pop32(bus);
                        12
                    }
                } else if op & 0x10 == 0 {
                    // USP 移动（特权）
                    if !self.supervisor {
                        self.privilege_violation(bus);
                        return 4;
                    }
                    let an = (op & 7) as usize;
                    if op & 8 == 0 {
                        self.usp = self.a[an];
                    } else {
                        self.a[an] = self.usp;
                    }
                    4
                } else {
                    match op & 0x1F {
                        0x10 => {
                            // RESET（特权）
                            if !self.supervisor {
                                self.privilege_violation(bus);
                                return 4;
                            }
                            64
                        }
                        0x11 => 4, // NOP
                        0x12 => {
                            // STOP #imm（特权）
                            if !self.supervisor {
                                self.privilege_violation(bus);
                                return 4;
                            }
                            let sr = BusAccess::read16(bus, self.pc);
                            self.pc = self.pc.wrapping_add(2);
                            self.set_sr_word(sr);
                            self.stopped = true;
                            4
                        }
                        0x13 => {
                            if !self.supervisor {
                                self.privilege_violation(bus);
                                return 4;
                            }
                            let sr = self.pop16(bus);
                            let pc = self.pop32(bus);
                            self.set_sr_word(sr);
                            self.pc = pc;
                            20
                        }
                        0x15 => {
                            self.pc = self.pop32(bus);
                            16
                        }
                        0x17 => {
                            let ccr = self.pop16(bus);
                            self.pc = self.pop32(bus);
                            self.set_ccr_u8(ccr as u8);
                            20
                        }
                        _ => self.ill(bus),
                    }
                }
            }
            (7, 2) => {
                // JSR <ea>
                if !valid_ctl_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let addr = self.ea_addr(bus, ea_m, ea_r, 2).unwrap_or(0);
                self.push32(bus, self.pc);
                self.pc = addr;
                12 + ea_cycles_lea(ea_m, ea_r)
            }
            (7, 3) => {
                // JMP <ea>
                if !valid_ctl_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let addr = self.ea_addr(bus, ea_m, ea_r, 2).unwrap_or(0);
                self.pc = addr;
                8 + ea_cycles_lea(ea_m, ea_r)
            }
            (7, 6) => self.exec_chk(bus, ea_m, ea_r, 7),
            _ => self.ill(bus),
        }
    }

    /// CHK <ea>,Dn（0x4180|Dn<<9|ea，W 尺寸）。条件不满足 → 向量 6。
    fn exec_chk<B: Bus + ?Sized>(&mut self, bus: &mut B, ea_m: u8, ea_r: u8, dn: usize) -> u32 {
        let (v, ec) = self.read_ea(bus, ea_m, ea_r, 2);
        // CHK <ea>,Dn：Dn < 0 或 Dn > <ea> → 异常（边界是 <ea>，检查的是 Dn）
        let bound = (v as u16) as i16;
        let idx = (self.d[dn] & 0xFFFF) as i16;
        if idx < 0 || idx > bound {
            self.exception(bus, 6);
            return 10 + ec;
        }
        10 + ec
    }

    /// LEA <ea>,An（ea 模式 2-7，7 仅 0-3，含 PC 相对）。
    fn exec_lea<B: Bus + ?Sized>(&mut self, bus: &mut B, ea_m: u8, ea_r: u8, an: usize) -> u32 {
        if !valid_ctl_ea(ea_m, ea_r) {
            return self.ill(bus);
        }
        let addr = self.ea_addr(bus, ea_m, ea_r, 4).unwrap_or(0);
        self.a[an] = addr;
        ea_cycles_lea(ea_m, ea_r)
    }

    fn movem_to_mem<B: Bus + ?Sized>(
        &mut self,
        bus: &mut B,
        ea_m: u8,
        ea_r: u8,
        size: u8,
        predec: bool,
    ) -> u32 {
        let list = BusAccess::read16(bus, self.pc);
        self.pc = self.pc.wrapping_add(2);
        if !valid_ctl_ea(ea_m, ea_r) {
            return self.ill(bus);
        }
        // -(An)：ea_addr 的单次减量不适用（MOVEM 先减是逐寄存器的），走专用分支
        let addr = if predec {
            0
        } else {
            match self.ea_addr(bus, ea_m, ea_r, size) {
                Some(a) => a,
                None => return self.ill(bus),
            }
        };
        let step = size as u32;
        let mut cycles = 8;
        // 寄存器遍历顺序（68000 PRM canonical 布局：存储块内 D0 恒落最低地址）：
        //   -(An)（predec）：自掩码 bit0 向 bit15 迭代 —— A7/A6...先传落【高】地址，
        //     D0 最后传落【最】低地址（ADR-0023：旧实现反序导致 ISR 现场 d0↔a5 全反转）；
        //   其余存储方向：自 bit15 向 bit0 —— D0 先传落最低地址。
        // 存储方向掩码为常规编码（bit0=A7、bit15=D0，seq 元素 i ↔ 掩码位 15-i）；
        // 加载方向（mem→regs）掩码按规范反转（bit0=D0），由 movem_from_mem 处理。
        let seq: Vec<usize> = if predec {
            (0..16).rev().filter(|i| list & (1 << (15 - i)) != 0).collect()
        } else {
            (0..16).filter(|i| list & (1 << (15 - i)) != 0).collect()
        };
        if predec {
            for r in seq {
                let na = self.a[ea_r as usize].wrapping_sub(step);
                self.a[ea_r as usize] = na;
                let v = if r < 8 { self.d[r] } else { self.a[r - 8] };
                if size == 2 {
                    BusAccess::write16(bus, na, v as u16);
                } else {
                    BusAccess::write32(bus, na, v);
                }
                cycles += 4;
            }
        } else {
            let mut a = addr;
            for r in seq {
                let v = if r < 8 { self.d[r] } else { self.a[r - 8] };
                if size == 2 {
                    BusAccess::write16(bus, a, v as u16);
                } else {
                    BusAccess::write32(bus, a, v);
                }
                a = a.wrapping_add(step);
                cycles += 4;
            }
            if ea_m == 3 {
                // (An)+：An 推进总传输量
                self.a[ea_r as usize] = a;
            }
        }
        cycles
    }

    fn movem_from_mem<B: Bus + ?Sized>(&mut self, bus: &mut B, ea_m: u8, ea_r: u8, size: u8) -> u32 {
        let list = BusAccess::read16(bus, self.pc);
        self.pc = self.pc.wrapping_add(2);
        if !valid_ctl_ea(ea_m, ea_r) {
            return self.ill(bus);
        }
        let addr = match self.ea_addr(bus, ea_m, ea_r, size) {
            Some(a) => a,
            None => return self.ill(bus),
        };
        let mut a = addr;
        let mut cycles = 8;
        for i in 0..16usize {
            if list & (1 << i) != 0 {
                if size == 2 {
                    let v = BusAccess::read16(bus, a) as i16 as i32 as u32;
                    a = a.wrapping_add(2);
                    if i < 8 {
                        self.d[i] = v;
                    } else {
                        self.a[i - 8] = v;
                    }
                } else {
                    let v = BusAccess::read32(bus, a);
                    a = a.wrapping_add(4);
                    if i < 8 {
                        self.d[i] = v;
                    } else {
                        self.a[i - 8] = v;
                    }
                }
                cycles += 4;
            }
        }
        if ea_m == 3 {
            // (An)+：An 推进总传输量
            self.a[ea_r as usize] = a;
        }
        cycles
    }

    // ---------- Group 5 ----------

    fn exec_group5<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        let data = ((op >> 9) & 7) as u32;
        let data = if data == 0 { 8 } else { data };
        let s = ((op >> 6) & 3) as u8;
        let ea_m = ((op >> 3) & 7) as u8;
        let ea_r = (op & 7) as u8;

        if s == 3 {
            if (op & 0x38) == 0x08 {
                // DBcc：cond = [11:8]（4 位），Dn = [2:0]
                let cond = ((op >> 8) & 0xF) as u8;
                let dn = (op & 7) as usize;
                // 字位移基址 = 扩展字地址（ADR-0012）
                let base = self.pc;
                let disp = BusAccess::read16(bus, self.pc) as i16 as i32;
                self.pc = self.pc.wrapping_add(2);
                let cnt = (self.d[dn] & 0xFFFF) as u16;
                let newcnt = cnt.wrapping_sub(1);
                self.d[dn] = (self.d[dn] & 0xFFFF_0000) | newcnt as u32;
                if newcnt != 0xFFFF && !self.cond(cond) {
                    self.pc = base.wrapping_add(disp as u32);
                    10
                } else {
                    12
                }
            } else {
                // Scc
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let cond = ((op >> 8) & 0xF) as u8;
                let val = if self.cond(cond) { 0xFF } else { 0x00 };
                let wc = self.write_ea(bus, ea_m, ea_r, 1, val);
                8 + wc
            }
        } else {
            let size = 1 << s;
            let is_sub = op & 0x100 != 0;
            if ea_m == 1 {
                // ADDQ/SUBQ on An（ADR-0032）：quick data 直接 ± 到全 32 位
                // 寄存器。An 目标时操作数视为长字、尺寸字段不改变数值
                // （PRM：ADDA/ADDQ/SUBQ on An 全寄存器受影响）。旧实现
                // `size*data` 使 $5048（ADDQ.W #8,A0）错加 16、$5249
                // （ADDQ.W #1,A1）错加 2 —— 游戏输入分派循环 $2CA2-$2D0A
                // 槽步进翻倍（$F708/$F718/$F728… 奇数槽被跳过），pad2
                // 命令槽 $F728 永不分派 → 通道 1 标志 $F7D1 永不置位。
                // ss=00 + An 组合 ISA 无定义（capstone invalid），保持 ill。
                if size == 1 {
                    return self.ill(bus);
                }
                let a = self.a[ea_r as usize];
                self.a[ea_r as usize] = if is_sub {
                    a.wrapping_sub(data)
                } else {
                    a.wrapping_add(data)
                };
                return 8;
            }
            if ea_m == 7 && ea_r >= 4 {
                return self.ill(bus);
            }
            let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
            let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
            let (r, c, vflag) = if is_sub {
                sub_flags(v, data, size)
            } else {
                add_flags(v, data, size)
            };
            let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
            // 存储器目标同样置位（An 目标已在前面单独处理）
            self.ccr.carry = c;
            self.ccr.overflow = vflag;
            self.ccr.extend = c;
            self.set_nz(r, size);
            4 + ec + wc
        }
    }

    // ---------- Bcc/BSR ----------

    fn exec_bcc<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        let cond = ((op >> 8) & 0xF) as u8;
        let disp8 = (op & 0xFF) as i8;
        let mut disp = disp8 as i32;
        let mut cycles = if cond == 1 { 12 } else { 8 };
        // 分支基址：disp8 无扩展字 = opcode 之后；disp16 = 扩展字地址（ADR-0012）
        let base = self.pc;
        if disp8 == 0 {
            disp = BusAccess::read16(bus, self.pc) as i16 as i32;
            self.pc = self.pc.wrapping_add(2);
            cycles += 4;
        }
        if cond == 1 {
            let ret = self.pc;
            self.pc = base.wrapping_add(disp as u32);
            self.push32(bus, ret);
            return 18;
        }
        if self.cond(cond) {
            self.pc = base.wrapping_add(disp as u32);
            10
        } else {
            cycles
        }
    }

    fn exec_moveq<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        if op & 0x0100 != 0 {
            return self.ill(bus);
        }
        let dn = ((op >> 9) & 7) as usize;
        let data = (op & 0xFF) as i8 as i32 as u32;
        self.d[dn] = data;
        self.ccr.negative = data & 0x8000_0000 != 0;
        self.ccr.zero = data == 0;
        self.ccr.overflow = false;
        self.ccr.carry = false;
        4
    }

    // ---------- 数据运算 op 8/9/B/C/D ----------

    fn exec_dataop<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        // 解码（op 8=OR 9=SUB B=CMP C=AND D=ADD）：
        //   rn = [11:9]（寄存器：Dn/An，视形式而定）
        //   b8 = bit8；size = [7:6]（00 B / 01 W / 10 L / 11 特殊槽位）
        //   bits5-3 = EA 模式（特殊槽位另有含义）
        // 特殊槽位（size=11）：DIVU/DIVS/MULU/MULS（op8/C，Dn=[11:9]）；
        //   SUBA/ADDA/CMPA（op9/D/B，An=[11:9]，b8 选 W/L）；CMPM（opB b8=1 bits5-3=1）
        // b8=0：ea→Dn（op B: CMP）
        // b8=1（op8/9/C/D）：bits5-3=0 → ADDX/SUBX 寄存器（op9/D，src=[11:9] dst=[2:0]）；
        //   bits5-3=1 → SBCD/SUBX/ABCD/ADDX 内存形式；bits5-3>=2 → Dn→ea 内存写回
        // b8=1（opB）：bits5-3=1 → CMPM；否则 EOR Dn→ea
        let o = op >> 12;
        let rn = ((op >> 9) & 7) as usize;
        let b8 = op & 0x100 != 0;
        let sz = ((op >> 6) & 3) as u8;
        let bits53 = ((op >> 3) & 7) as u8;
        let ea_m = bits53;
        let ea_r = (op & 7) as u8;
        let size = 1 << sz;

        if sz == 3 {
            return match (o, b8) {
                (8, false) => {
                    let (v, ec) = self.read_ea(bus, ea_m, ea_r, 2);
                    self.divu(bus, rn, v) + ec
                }
                (8, true) => {
                    let (v, ec) = self.read_ea(bus, ea_m, ea_r, 2);
                    self.divs(bus, rn, v) + ec
                }
                (0xC, false) => {
                    let (v, ec) = self.read_ea(bus, ea_m, ea_r, 2);
                    self.mulu(rn, v) + ec
                }
                (0xC, true) => {
                    let (v, ec) = self.read_ea(bus, ea_m, ea_r, 2);
                    self.muls(rn, v) + ec
                }
                (9, false) | (9, true) | (0xD, false) | (0xD, true) | (0xB, false) | (0xB, true) => {
                    // SUBA/ADDA/CMPA：<ea>,An（An = rn；b8 选 W/L）
                    let lsize = if b8 { 4 } else { 2 };
                    let (v, ec) = self.read_ea(bus, ea_m, ea_r, lsize);
                    let v = if lsize == 2 {
                        v as u16 as i16 as i32 as u32
                    } else {
                        v
                    };
                    if o == 0xB {
                        let (r, c, vflag) = sub_flags(self.a[rn], v, 4);
                        self.ccr.carry = c;
                        self.ccr.overflow = vflag;
                        self.ccr.extend = c;
                        self.set_nz(r, 4);
                        return 6 + ec;
                    }
                    self.a[rn] = if o == 9 {
                        self.a[rn].wrapping_sub(v)
                    } else {
                        self.a[rn].wrapping_add(v)
                    };
                    8 + ec
                }
                _ => self.ill(bus),
            };
        }

        match (o, b8) {
            (_, false) => {
                // <ea>,Dn（op B: CMP）
                if o == 0xB {
                    // ea_m==1 = An 直接寻址（CMP.L A0,D0 = 0xB088），完全
                    // 合法。原误判非法导致本 ROM boot 校验和循环
                    // （$4312 ADD.W (A0)+,D1 / $4314 CMP.L A0,D0 /
                    // $4316 BCC，D0=$002FFFFF=ROM 末地址）第一迭代即触发
                    // illegal 异常（vec4 → $3FA STOP）→ 校验和累加缺失 →
                    // intro/装配序列缺失 → 装配门控永不解锁。GPGX oracle
                    // 实测循环 344 帧 ≈ 1,572,608 迭代（A0 递增至
                    // $300000 退出），p2-oracle-20261208 报告 §4 +
                    // bizhawk_frames.csv 帧界 PC 4312/4314/4316。
                    // （P2-ORACLE-FIX-001 根因四，ADR-0019）
                    let (v, ec) = self.read_ea(bus, ea_m, ea_r, size);
                    let (r, c, vflag) = sub_flags(self.d[rn], v, size);
                    self.ccr.carry = c;
                    self.ccr.overflow = vflag;
                    self.ccr.extend = c;
                    self.set_nz(r, size);
                    // 周期表校准（ADR-0030，P8-b）：寄存器直接寻址（Dn/An，
                    // mode 0/1）的 LONG 比较按 Motorola PRM 表 8 计 6 周期
                    // （4 基 + 2）。标定基准 = boot 校验和循环 $4312
                    // （ADD.W (A0)+,D1 = 8 / CMP.L A0,D0 = 6 / BCC.B taken
                    // = 10 → 24 cy/迭代），GPGX oracle 实测 24cy/迭代，
                    // 引擎修复前实测 22.00（P4 记录 21.9 同源）。修复后
                    // 引擎 24.00 = GPGX 口径。1,572,608 迭代 × 2cy =
                    // 3,145,216 周期 ≈ 24.6 帧的 boot 期欠账回收。
                    let reg_direct_long = size == 4 && (ea_m == 0 || ea_m == 1);
                    return 4 + ec + if reg_direct_long { 2 } else { 0 };
                }
                // 源 EA 全接受（ADR-0028）：GPGX/Musashi 口径。证据双向：
                // ① 7.4 立即数（ADD.W #$20,D0 = $D07C，声音 VM $1BE38 在用）
                //    —— PRM 合法形式，旧实现误用 ADR-0025 目的 EA 规则拒绝；
                // ② mode=1（ADD.L A4,D0 = $D08C，通道 VM $38500 在用）
                //    —— ADR-0025 以 GPGX 1800 帧对拍验证 Musashi 接受该形式。
                // 故 <ea>,Dn 源分支不做任何 EA 拒绝（PRM 严格口径与 Musashi
                // 宽松口径在此冲突，按项目约定采信 GPGX oracle）。
                let (v, ec) = self.read_ea(bus, ea_m, ea_r, size);
                let (r, c, vflag) = match o {
                    8 => (self.d[rn] | v, false, false),
                    0xC => (self.d[rn] & v, false, false),
                    9 => sub_flags(self.d[rn], v, size),
                    _ => add_flags(self.d[rn], v, size),
                };
                self.d[rn] = r;
                if o == 9 || o == 0xD {
                    self.ccr.carry = c;
                    self.ccr.overflow = vflag;
                    self.ccr.extend = c;
                } else {
                    self.ccr.overflow = false;
                    self.ccr.carry = false;
                }
                self.set_nz(r, size);
                4 + ec
            }
            (0x9, true) | (0xD, true) => {
                // SUBX/ADDX：寄存器（bits5-3=0）/ 内存形式（bits5-3=1）
                match bits53 {
                    0 => {
                        if o == 9 {
                            self.subx(bus, rn, ea_r as usize, false, size)
                        } else {
                            self.addx(bus, rn, ea_r as usize, false, size)
                        }
                    }
                    1 => {
                        let msize = if sz == 0 { 2 } else { 4 };
                        if o == 9 {
                            self.subx(bus, rn, ea_r as usize, true, msize)
                        } else {
                            self.addx(bus, rn, ea_r as usize, true, msize)
                        }
                    }
                    _ => {
                        if !valid_data_ea(ea_m, ea_r) {
                            return self.ill(bus);
                        }
                        let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                        let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                        let (r, c, vflag) = if o == 9 {
                            sub_flags(v, self.d[rn], size)
                        } else {
                            add_flags(v, self.d[rn], size)
                        };
                        let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                        self.ccr.carry = c;
                        self.ccr.overflow = vflag;
                        self.ccr.extend = c;
                        self.set_nz(r, size);
                        8 + ec + wc
                    }
                }
            }
            (0xC, true) if sz == 1 && (bits53 == 0 || bits53 == 1 || bits53 == 5) => {
                // EXG Dx,Dy / Dx,Ay / Ax,Ay（此前缺失，0xC14x 等被误判非法）
                let rx = rn;
                let ry = ea_r as usize;
                if bits53 == 5 {
                    let t = self.a[rx];
                    self.a[rx] = self.a[ry];
                    self.a[ry] = t;
                } else if bits53 == 1 {
                    let t = self.d[rx];
                    self.d[rx] = self.a[ry];
                    self.a[ry] = t;
                } else {
                    let t = self.d[rx];
                    self.d[rx] = self.d[ry];
                    self.d[ry] = t;
                }
                6
            }
            (8, true) | (0xC, true) => {
                // SBCD/ABCD：寄存器（bits5-3=0, sz=0）/ 内存形式（bits5-3=1, sz=0）；其余 OR/AND Dn→ea
                let x = if self.ccr.extend { 1 } else { 0 };
                if bits53 == 0 {
                    // 寄存器形式：Dx = Dx ± Dy ± X（此前缺失）
                    if sz != 0 {
                        return self.ill(bus);
                    }
                    let dv = self.d[rn] as u8;
                    let sv = self.d[ea_r as usize] as u8;
                    let (r, c) = if o == 8 { bcd_sub(dv, sv, x) } else { bcd_add(dv, sv, x) };
                    self.d[rn] = embed(1, self.d[rn], r as u32);
                    self.ccr.carry = c;
                    self.ccr.extend = c;
                    self.set_nz_x(r as u32, 1);
                    return 8;
                }
                if bits53 == 1 {
                    if sz != 0 {
                        return self.ill(bus);
                    }
                    let sa = self.a[rn].wrapping_sub(1);
                    let da = self.a[ea_r as usize].wrapping_sub(1);
                    self.a[rn] = sa;
                    self.a[ea_r as usize] = da;
                    let sv = BusAccess::read8(bus, sa);
                    let dv = BusAccess::read8(bus, da);
                    let (r, c) = if o == 8 {
                        bcd_sub(dv, sv, x)
                    } else {
                        bcd_add(dv, sv, x)
                    };
                    BusAccess::write8(bus, da, r);
                    self.ccr.carry = c;
                    self.ccr.extend = c;
                    self.set_nz(r as u32, 1);
                    return 18;
                }
                if bits53 < 2 || !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let r = if o == 8 {
                    self.d[rn] | v
                } else {
                    self.d[rn] & v
                };
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                self.ccr.overflow = false;
                self.ccr.carry = false;
                self.set_nz(r, size);
                8 + ec + wc
            }
            (0xB, true) => {
                // CMPM (Ay)+,(Ax)+（bits5-3=1，W/L）；否则 EOR Dn→ea
                if bits53 == 1 {
                    if sz == 0 {
                        return self.ill(bus);
                    }
                    let msize: u8 = 1 << sz;
                    let src_a = ea_r as usize;
                    let dst_a = rn;
                    let sa = self.a[src_a];
                    let da = self.a[dst_a];
                    self.a[src_a] = self.a[src_a].wrapping_add(msize as u32);
                    self.a[dst_a] = self.a[dst_a].wrapping_add(msize as u32);
                    let (sv, dv) = if msize == 4 {
                        (
                            BusAccess::read32(bus, sa),
                            BusAccess::read32(bus, da),
                        )
                    } else {
                        (
                            BusAccess::read16(bus, sa) as u32,
                            BusAccess::read16(bus, da) as u32,
                        )
                    };
                    let (r, c, vflag) = sub_flags(dv, sv, msize);
                    self.ccr.carry = c;
                    self.ccr.overflow = vflag;
                    self.ccr.extend = c;
                    self.set_nz(r, msize);
                    return 12;
                }
                if !valid_data_ea(ea_m, ea_r) {
                    return self.ill(bus);
                }
                let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, size);
                let v = match &loc { Some(l) => self.loc_read(bus, l, size), None => 0 };
                let r = v ^ self.d[rn];
                let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, size, r), None => 0 };
                self.ccr.overflow = false;
                self.ccr.carry = false;
                self.set_nz(r, size);
                8 + ec + wc
            }
            _ => self.ill(bus),
        }
    }

    /// SUBX：寄存器形式（size B/W/L）或内存形式 -(Rx),-(Ry)（W/L）。
    fn subx<B: Bus + ?Sized>(&mut self, bus: &mut B, rx: usize, ry: usize, mem: bool, size: u8) -> u32 {
        let x = if self.ccr.extend { 1 } else { 0 };
        if mem {
            let step = size as u32;
            let sa = self.a[rx].wrapping_sub(step);
            let da = self.a[ry].wrapping_sub(step);
            self.a[rx] = sa;
            self.a[ry] = da;
            let (sv, dv) = if size == 4 {
                (BusAccess::read32(bus, sa), BusAccess::read32(bus, da))
            } else {
                (
                    BusAccess::read16(bus, sa) as u32,
                    BusAccess::read16(bus, da) as u32,
                )
            };
            let (r, c, vflag) = sub_flags(dv, sv + x, size);
            if size == 4 {
                BusAccess::write32(bus, da, r);
            } else {
                BusAccess::write16(bus, da, r as u16);
            }
            self.ccr.carry = c;
            self.ccr.overflow = vflag;
            self.ccr.extend = c;
            self.set_nz_x(r, size);
            18
        } else {
            let (r, c, vflag) = sub_flags(self.d[ry], self.d[rx] + x, size);
            self.d[ry] = r;
            self.ccr.carry = c;
            self.ccr.overflow = vflag;
            self.ccr.extend = c;
            self.set_nz_x(r, size);
            8
        }
    }

    /// ADDX：寄存器形式（size B/W/L）或内存形式 -(Rx),-(Ry)（W/L）。
    fn addx<B: Bus + ?Sized>(&mut self, bus: &mut B, rx: usize, ry: usize, mem: bool, size: u8) -> u32 {
        let x = if self.ccr.extend { 1 } else { 0 };
        if mem {
            let step = size as u32;
            let sa = self.a[rx].wrapping_sub(step);
            let da = self.a[ry].wrapping_sub(step);
            self.a[rx] = sa;
            self.a[ry] = da;
            let (sv, dv) = if size == 4 {
                (BusAccess::read32(bus, sa), BusAccess::read32(bus, da))
            } else {
                (
                    BusAccess::read16(bus, sa) as u32,
                    BusAccess::read16(bus, da) as u32,
                )
            };
            let (r, c, vflag) = add_flags(dv, sv + x, size);
            if size == 4 {
                BusAccess::write32(bus, da, r);
            } else {
                BusAccess::write16(bus, da, r as u16);
            }
            self.ccr.carry = c;
            self.ccr.overflow = vflag;
            self.ccr.extend = c;
            self.set_nz_x(r, size);
            18
        } else {
            let (r, c, vflag) = add_flags(self.d[ry], self.d[rx] + x, size);
            self.d[ry] = r;
            self.ccr.carry = c;
            self.ccr.overflow = vflag;
            self.ccr.extend = c;
            self.set_nz_x(r, size);
            8
        }
    }

    fn mulu(&mut self, dn: usize, v: u32) -> u32 {
        let b = v as u16 as u32;
        let r = (self.d[dn] as u16 as u32) * b;
        self.d[dn] = r;
        self.ccr.negative = r & 0x8000_0000 != 0;
        self.ccr.zero = r == 0;
        self.ccr.overflow = false;
        self.ccr.carry = false;
        38 + 2 * b.count_ones()
    }

    fn muls(&mut self, dn: usize, v: u32) -> u32 {
        let b = v as u16 as i16 as i32;
        let r = ((self.d[dn] as u16 as i16 as i32).wrapping_mul(b)) as u32;
        self.d[dn] = r;
        self.ccr.negative = r & 0x8000_0000 != 0;
        self.ccr.zero = r == 0;
        self.ccr.overflow = false;
        self.ccr.carry = false;
        38 + 2 * ((b as u32).count_ones())
    }

    /// DIVU（bus 版本以支持除零异常）。
    fn divu<B: Bus + ?Sized>(&mut self, bus: &mut B, dn: usize, v: u32) -> u32 {
        let divisor = v as u16 as u32;
        if divisor == 0 {
            self.exception(bus, 5);
            return 42;
        }
        let dividend = self.d[dn];
        let q = dividend / divisor;
        if q > 0xFFFF {
            self.ccr.overflow = true;
            self.ccr.carry = false;
            return 126;
        }
        let rem = dividend % divisor;
        self.d[dn] = (rem << 16) | (q as u16 as u32);
        self.ccr.overflow = false;
        self.ccr.carry = false;
        self.ccr.negative = q & 0x8000 != 0;
        self.ccr.zero = q == 0;
        126
    }

    fn divs<B: Bus + ?Sized>(&mut self, bus: &mut B, dn: usize, v: u32) -> u32 {
        let divisor = v as u16 as i16 as i32;
        if divisor == 0 {
            self.exception(bus, 5);
            return 42;
        }
        let dividend = self.d[dn] as i32;
        let q = dividend / divisor;
        if !(q <= 0x7FFF && q >= -0x8000) {
            self.ccr.overflow = true;
            self.ccr.carry = false;
            return 158;
        }
        let rem = dividend % divisor;
        self.d[dn] = (((rem as i16) as u16 as u32) << 16) | ((q as i16) as u16 as u32);
        self.ccr.overflow = false;
        self.ccr.carry = false;
        self.ccr.negative = (q as u32) & 0x8000 != 0;
        self.ccr.zero = q == 0;
        158
    }

    // ---------- Group E：移位/循环 ----------

    fn exec_group_e<B: Bus + ?Sized>(&mut self, bus: &mut B, op: u16) -> u32 {
        let s67 = (op >> 6) & 3;
        if s67 == 3 {
            // 内存移位/循环：[11:9] = op（000 AS / 001 LS / 010 ROX / 011 RO），d = bit8，仅 W
            let om = (op >> 9) & 7;
            let left = op & 0x100 != 0;
            let ea_m = ((op >> 3) & 7) as u8;
            let ea_r = (op & 7) as u8;
            if om > 3 || !valid_data_ea(ea_m, ea_r) {
                return self.ill(bus);
            }
            let (loc, ec) = self.ea_loc(bus, ea_m, ea_r, 2);
            let v = match &loc { Some(l) => self.loc_read(bus, l, 2), None => 0 };
            let r = match om {
                0 | 1 => self.shift_wide(v, left, om == 0, false, 1, 2),
                2 => self.rox_wide(v, left, 1, 2),
                _ => self.ro_wide(v, left, 1, 2),
            };
            let wc = match &loc { Some(l) => self.loc_write(bus, l, ea_m, ea_r, 2, r), None => 0 };
            8 + ec + wc
        } else {
            // 寄存器移位：count = [11:9]（0→8），d = bit8，size = [7:6]，
            // i/r = bit5，op = bits 4-3（00 AS / 01 LS / 10 ROX / 11 RO），reg = [2:0]
            let size = 1 << s67;
            let left = op & 0x100 != 0;
            let use_reg_count = op & 0x20 != 0;
            let opsel = (op >> 3) & 3;
            let dn = (op & 7) as usize;
            let cnt_src = if use_reg_count {
                ((op >> 9) & 7) as usize
            } else {
                0
            };
            let count = if use_reg_count {
                // 寄存器计数按 68000 语义取 mod 64，0 表示 64 次
                let c = self.d[cnt_src] & 63;
                if c == 0 {
                    64
                } else {
                    c
                }
            } else {
                let c = ((op >> 9) & 7) as u32;
                if c == 0 {
                    8
                } else {
                    c
                }
            };
            let cycles = if use_reg_count {
                6 + 2 * count
            } else {
                8 + 2 * count
            };
            let v = self.d[dn];
            match opsel {
                0 => {
                    // AS
                    let r = self.shift_wide(v, left, true, false, count, size);
                    self.d[dn] = embed(size, v, r);
                    let m = r & mask_for(size);
                    self.ccr.negative = m & msb_for(size) != 0;
                    self.ccr.zero = m == 0;
                }
                1 => {
                    // LS
                    let r = self.shift_wide(v, left, false, false, count, size);
                    self.d[dn] = embed(size, v, r);
                    let m = r & mask_for(size);
                    self.ccr.negative = m & msb_for(size) != 0;
                    self.ccr.zero = m == 0;
                }
                2 => {
                    // ROX
                    let r = self.rox_wide(v, left, count, size);
                    self.d[dn] = embed(size, v, r);
                    let m = r & mask_for(size);
                    self.ccr.negative = m & msb_for(size) != 0;
                    self.ccr.zero = m == 0;
                }
                3 => {
                    // RO
                    let r = self.ro_wide(v, left, count, size);
                    self.d[dn] = embed(size, v, r);
                    let m = r & mask_for(size);
                    self.ccr.negative = m & msb_for(size) != 0;
                    self.ccr.zero = m == 0;
                }
                _ => unreachable!(),
            }
            cycles
        }
    }

    /// 通用移位（支持 B/W/L 尺寸，按 32 位通道处理）。
    fn shift_wide(&mut self, v: u32, left: bool, arith: bool, _rot: bool, count: u32, size: u8) -> u32 {
        let m = mask_for(size);
        let msb = msb_for(size);
        let width = match size {
            1 => 8,
            2 => 16,
            _ => 32,
        };
        let val = v & m;
        if count == 0 {
            self.ccr.carry = false;
            self.ccr.overflow = false;
            return val;
        }
        let mut c_flag = false;
        let mut v_flag = false;
        let mut r = val;
        if left {
            for _ in 0..count {
                let out = (r >> (width - 1)) & 1;
                r = (r << 1) & m;
                c_flag = out != 0;
            }
            // ASL 的 V：移位过程中任一步符号位改变
            if arith {
                let mut t = val;
                for _ in 0..count {
                    let out = (t >> (width - 1)) & 1;
                    t = (t << 1) & m;
                    if out != ((t >> (width - 1)) & 1) {
                        v_flag = true;
                        break;
                    }
                }
            }
            self.ccr.carry = c_flag;
            self.ccr.extend = c_flag;
            self.ccr.overflow = v_flag;
        } else {
            let sign = if arith && (val & msb) != 0 {
                msb
            } else {
                0
            };
            for _ in 0..count {
                let out = r & 1;
                r = (r >> 1) | sign;
                c_flag = out != 0;
            }
            self.ccr.carry = c_flag;
            self.ccr.extend = c_flag;
            self.ccr.overflow = false;
        }
        r
    }

    fn rox_wide(&mut self, v: u32, left: bool, count: u32, size: u8) -> u32 {
        let m = mask_for(size);
        let width = match size {
            1 => 8,
            2 => 16,
            _ => 32,
        };
        let mut val = v & m;
        let mut x = if self.ccr.extend { 1u32 } else { 0 };
        if count == 0 {
            return val;
        }
        for _ in 0..count {
            if left {
                let msb = (val >> (width - 1)) & 1;
                val = ((val << 1) & m) | x;
                x = msb;
            } else {
                let lsb = val & 1;
                val = (val >> 1) | (x << (width - 1));
                x = lsb;
            }
        }
        self.ccr.extend = x != 0;
        self.ccr.carry = x != 0;
        self.ccr.overflow = false;
        val
    }

    fn ro_wide(&mut self, v: u32, left: bool, count: u32, size: u8) -> u32 {
        let m = mask_for(size);
        let width = match size {
            1 => 8,
            2 => 16,
            _ => 32,
        };
        let val = v & m;
        if count == 0 {
            self.ccr.carry = false;
            self.ccr.overflow = false;
            return val;
        }
        // 在 size 窗口内旋转（原实现对 W/B 用 32 位 rotate 后截断，丢失环绕位）
        let eff = count % width;
        let (r, c) = if eff == 0 {
            // 旋转量为宽度整数倍：值不变；C = 最后移出位（左=结果 bit0 / 右=结果 MSB）
            if left {
                (val, val & 1 != 0)
            } else {
                (val, (val >> (width - 1)) & 1 != 0)
            }
        } else if left {
            let c = (val >> (width - eff)) & 1 != 0;
            let r = ((val << eff) | (val >> (width - eff))) & m;
            (r, c)
        } else {
            let c = (val >> (eff - 1)) & 1 != 0;
            let r = ((val >> eff) | (val << (width - eff))) & m;
            (r, c)
        };
        self.ccr.carry = c;
        self.ccr.overflow = false;
        r
    }

    // ---------- 条件 ----------

    #[inline]
    fn cond(&self, c: u8) -> bool {
        let cc = &self.ccr;
        match c {
            0 => true,
            1 => false,
            2 => !cc.carry && !cc.zero,
            3 => cc.carry || cc.zero,
            4 => !cc.carry,
            5 => cc.carry,
            6 => !cc.zero,
            7 => cc.zero,
            8 => !cc.overflow,
            9 => cc.overflow,
            10 => !cc.negative,
            11 => cc.negative,
            12 => cc.negative == cc.overflow,
            13 => cc.negative != cc.overflow,
            14 => !cc.zero && cc.negative == cc.overflow,
            _ => cc.zero || cc.negative != cc.overflow,
        }
    }

    #[inline]
    fn set_nz(&mut self, r: u32, size: u8) {
        self.ccr.negative = r & msb_for(size) != 0;
        self.ccr.zero = r & mask_for(size) == 0;
    }

    #[inline]
    fn set_nz_x(&mut self, r: u32, size: u8) {
        let is_zero = r & mask_for(size) == 0;
        self.ccr.negative = r & msb_for(size) != 0;
        self.ccr.zero = self.ccr.zero && is_zero;
    }
}

#[inline]
fn valid_data_ea(mode: u8, reg: u8) -> bool {
    // ADR-0025：数据类操作（ORI/ANDI/EORI/BTST 族/TST/TAS/NEGX/OR-AND-EOR-SUB-ADD
    // <ea>,Dn 等）的有效 EA = 除 7.4（立即数）外全部模式，**含 mode=1（(An) 直接
    // 寻址）与 7.0-7.3（绝对/PC 相对，游戏 $50A OR.W (pc,d1.w),D0 在用）**。
    // 旧实现误拒 mode=1：ADD.L (A4),D0（$D08C，通道 VM $38500 命令分发表后
    // 第一条）触发 illegal → vec4 → STOP $3FE（装配后首个野点，f708 实测）。
    !(mode == 7 && reg >= 4)
}

/// 控制类 EA（LEA/JSR/JMP/PEA/MOVEM）：模式 2-6 及 7.0-7.3（含 PC 相对寻址）。
#[inline]
fn valid_ctl_ea(mode: u8, reg: u8) -> bool {
    (2..=6).contains(&mode) || (mode == 7 && reg <= 3)
}

/// ORI/ANDI/EORI to SR 的立即数操作模式。
enum ImmSrMode {
    Ori,
    Andi,
    Eor,
}

fn read_imm_b8<B: Bus + ?Sized>(bus: &mut B, cpu: &mut M68000) -> u8 {
    let v = BusAccess::read16(bus, cpu.pc) as u8;
    cpu.pc = cpu.pc.wrapping_add(2);
    v
}

#[inline]
fn read_imm<B: Bus + ?Sized>(bus: &mut B, cpu: &mut M68000, size: u8) -> (u32, u32) {
    if size == 4 {
        let v = BusAccess::read32(bus, cpu.pc);
        cpu.pc = cpu.pc.wrapping_add(4);
        (v, 8)
    } else {
        let v = BusAccess::read16(bus, cpu.pc) as u32;
        cpu.pc = cpu.pc.wrapping_add(2);
        (v, 4)
    }
}

#[inline]
fn add_flags(a: u32, b: u32, size: u8) -> (u32, bool, bool) {
    let m = mask_for(size);
    let msb = msb_for(size);
    let a = a & m;
    let b = b & m;
    let r = a.wrapping_add(b) & m;
    let c = (a as u64 + b as u64) > m as u64;
    let v = ((a & msb) == (b & msb)) && ((r & msb) != (a & msb));
    (r, c, v)
}

#[inline]
fn sub_flags(a: u32, b: u32, size: u8) -> (u32, bool, bool) {
    let m = mask_for(size);
    let msb = msb_for(size);
    let a = a & m;
    let b = b & m;
    let r = a.wrapping_sub(b) & m;
    let c = b > a;
    let v = ((a & msb) != (b & msb)) && ((r & msb) != (a & msb));
    (r, c, v)
}

#[inline]
fn neg_flags(v: u32, size: u8) -> (u32, bool, bool) {
    let m = mask_for(size);
    let msb = msb_for(size);
    let v = v & m;
    let r = v.wrapping_neg() & m;
    let c = v != 0;
    let vflag = v == msb;
    (r, c, vflag)
}

/// BCD 加：a + b + x（十进制调整，半进位正确传播）。返回 (结果, C)。
#[inline]
fn bcd_add(a: u8, b: u8, x: u8) -> (u8, bool) {
    let mut lo = ((a & 0x0F) as i32) + ((b & 0x0F) as i32) + x as i32;
    let mut hi = ((a & 0xF0) as i32) + ((b & 0xF0) as i32);
    if lo > 9 {
        lo += 6;
    }
    if lo > 0x0F {
        lo -= 0x10;
        hi += 0x10;
    }
    let raw = hi + lo;
    let c = raw > 0x99;
    let res = if c { raw + 0x60 } else { raw };
    ((res & 0xFF) as u8, c)
}

/// BCD 减：a - b - x（十进制借位）。返回 (结果, C=borrow)。
/// 输入假定合法 BCD（低 nibble ≤ 9），单次借位即足够。
#[inline]
fn bcd_sub(a: u8, b: u8, x: u8) -> (u8, bool) {
    let mut lo = ((a & 0x0F) as i32) - ((b & 0x0F) as i32) - x as i32;
    let mut borrow = 0i32;
    if lo < 0 {
        lo += 10;
        borrow = 0x10;
    }
    let mut hi = ((a & 0xF0) as i32) - ((b & 0xF0) as i32) - borrow;
    let c;
    if hi < 0 {
        hi += 0xA0;
        c = true;
    } else {
        c = false;
    }
    let res = hi | lo;
    ((res & 0xFF) as u8, c)
}

/// EA 读周期（确定性，ADR-0002）。长字内存访问 +4。
#[inline]
fn ea_cycles(mode: u8, reg: u8, size: u8) -> u32 {
    let base = match mode {
        0 | 1 => 0,
        2 | 3 => 4,
        4 => 6,
        5 => 8,
        6 => 10,
        7 => match reg {
            0 => 8,
            1 => 12,
            2 => 8,
            3 => 10,
            _ => 0,
        },
        _ => 0,
    };
    let extra = if size == 4 && base > 0 { 4 } else { 0 };
    base + extra
}

#[inline]
fn ea_cycles_lea(mode: u8, reg: u8) -> u32 {
    match mode {
        2 | 5 => 8,
        6 => 12,
        7 => match reg {
            0 | 2 => 8,
            _ => 12,
        },
        _ => 8,
    }
}

// ============================== 单元测试 ==============================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::Bus;

    struct TestMem {
        mem: Vec<u8>,
    }

    impl TestMem {
        fn new() -> Self {
            TestMem {
                mem: vec![0; 0x10000],
            }
        }
        fn load(&mut self, addr: u32, words: &[u16]) {
            for (i, w) in words.iter().enumerate() {
                let a = (addr + (i as u32) * 2) as usize;
                self.mem[a] = (w >> 8) as u8;
                self.mem[a + 1] = *w as u8;
            }
        }
    }

    impl Bus for TestMem {
        fn read8(&mut self, addr: u32) -> u8 {
            self.mem[(addr & 0xFFFF) as usize]
        }
        fn write8(&mut self, addr: u32, val: u8) {
            self.mem[(addr & 0xFFFF) as usize] = val;
        }
    }

    fn setup(words: &[u16]) -> (M68000, TestMem) {
        let mut bus = TestMem::new();
        bus.load(0, &[0x0000, 0x8000, 0x0000, 0x0400]);
        bus.load(0x400, words);
        let mut cpu = M68000::new();
        cpu.reset(&mut bus);
        cpu.d = [0x1111_2222, 0x3333_4444, 0, 0, 0, 0, 0, 0];
        cpu.a = [0x2000, 0x2002, 0x2004, 0x2006, 0x2008, 0x200A, 0x200C, 0x8000];
        (cpu, bus)
    }

    /// 记录全地址（不掩码）的总线，用于检测地址截断。
    struct RecBus {
        pub writes: Vec<(u32, u8)>,
        pub reads: Vec<u32>,
    }

    impl RecBus {
        fn new() -> Self {
            RecBus { writes: Vec::new(), reads: Vec::new() }
        }
    }

    impl Bus for RecBus {
        fn read8(&mut self, addr: u32) -> u8 {
            self.reads.push(addr & 0x00FF_FFFF);
            0
        }
        fn write8(&mut self, addr: u32, val: u8) {
            self.writes.push((addr & 0x00FF_FFFF, val));
        }
    }

    fn setup_rec(words: &[u16]) -> (M68000, RecBus) {
        let mut bus = RecBus::new();
        let mut cpu = M68000::new();
        // 直接设置 pc 到 0x400 等价位置：手动装载
        cpu.pc = 0x400;
        cpu.ssp = 0x8000;
        cpu.a[7] = 0x8000;
        cpu.supervisor = true;
        // 程序装入内存由 RecBus 不支持读取，改用 TestMem 思路：
        // 为让取指工作，内嵌一个 64KB 程序镜像 + 记录 IO 写。
        let _ = words;
        (cpu, bus)
    }

    #[test]
    fn test_move_w_imm_abs_l_full_addr() {
        // MOVE.W #$0100,$00A11100：写必须以全 24 位地址到达总线（Z80 busreq 端口）。
        // 使用一个同时可取指、可记录写地址的组合总线。
        struct ProgBus {
            mem: Vec<u8>,
            writes: Vec<(u32, u8)>,
        }
        impl Bus for ProgBus {
            fn read8(&mut self, addr: u32) -> u8 {
                let a = (addr & 0x00FF_FFFF) as usize;
                if a < self.mem.len() { self.mem[a] } else { 0 }
            }
            fn write8(&mut self, addr: u32, val: u8) {
                self.writes.push((addr & 0x00FF_FFFF, val));
            }
        }
        let mut bus = ProgBus { mem: vec![0; 0x20000], writes: Vec::new() };
        // 程序 @0x400: 33FC 0100 00A1 1100 = MOVE.W #$0100,$00A11100
        let prog: [u16; 4] = [0x33FC, 0x0100, 0x00A1, 0x1100];
        for (i, w) in prog.iter().enumerate() {
            let a = 0x400 + i * 2;
            bus.mem[a] = (w >> 8) as u8;
            bus.mem[a + 1] = *w as u8;
        }
        let mut cpu = M68000::new();
        cpu.pc = 0x400;
        cpu.ssp = 0x8000;
        cpu.a[7] = 0x8000;
        cpu.supervisor = true;
        cpu.step(&mut bus);
        let hit_hi = bus.writes.iter().any(|&(a, v)| a == 0x00A1_1100 && v == 0x01);
        let hit_lo = bus.writes.iter().any(|&(a, v)| a == 0x00A1_1101 && v == 0x00);
        assert!(
            hit_hi && hit_lo,
            "abs.L 目的地写必须以全地址到达总线: {:?}",
            bus.writes
        );
    }

    #[test]
    fn test_moveq() {
        let (mut cpu, mut bus) = setup(&[0x72FF]); // MOVEQ #-1,D1
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1], 0xFFFF_FFFF);
        assert!(cpu.ccr.negative);
    }

    #[test]
    fn test_move_b_abs() {
        // MOVE.B $2000.W,D1 = 0x1238（src=7.0 abs.W，dst=D1；abs.L 需要两个扩展字）
        let (mut cpu, mut bus) = setup(&[0x1238, 0x2000]);
        bus.mem[0x2000] = 0xAB;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFF, 0xAB);
    }

    #[test]
    fn test_add_l() {
        let (mut cpu, mut bus) = setup(&[0xD081]); // ADD.L D1,D0
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0], 0x4444_6666);
    }

    #[test]
    fn test_add_b_overflow() {
        // 0x7F + 0x01 = 0x80：+127 + 1 = -128 → V=1
        let (mut cpu, mut bus) = setup(&[0x0600, 0x0001]); // ADDI.B #$01,D0
        cpu.d[0] = 0x7F;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0] & 0xFF, 0x80);
        assert!(cpu.ccr.overflow);
        assert!(cpu.ccr.negative);
    }

    #[test]
    fn test_sub_carry() {
        let (mut cpu, mut bus) = setup(&[0x0400, 0x0001]); // SUBI.B #1,D0
        cpu.d[0] = 0;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0] & 0xFF, 0xFF);
        assert!(cpu.ccr.carry);
        assert!(cpu.ccr.extend);
    }

    #[test]
    fn test_cmp_eq() {
        let (mut cpu, mut bus) = setup(&[0x0C41, 0x1234]); // CMPI.W #$1234,D1
        cpu.d[1] = 0x1234;
        cpu.step(&mut bus);
        assert!(cpu.ccr.zero);
    }

    #[test]
    fn test_neg() {
        let (mut cpu, mut bus) = setup(&[0x4400]); // NEG.B D0
        cpu.d[0] = 0x1111_1100;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0] & 0xFF, 0x00);
        assert!(cpu.ccr.zero);
        assert!(!cpu.ccr.carry);
    }

    #[test]
    fn test_neg_overflow() {
        let (mut cpu, mut bus) = setup(&[0x4480]); // NEG.L D0
        cpu.d[0] = 0x8000_0000;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0], 0x8000_0000);
        assert!(cpu.ccr.overflow);
        assert!(cpu.ccr.carry);
    }

    #[test]
    fn test_bne_loop() {
        let (mut cpu, mut bus) = setup(&[0x5300, 0x66FC]); // loop: SUBQ.B #1,D0; BNE.S loop
        cpu.d[0] = 3;
        // 3 次 SUBQ + 3 次 BNE = 6 步完成循环（第 7 步会越界执行 0x404 之后的垃圾）
        for _ in 0..6 {
            cpu.step(&mut bus);
        }
        assert_eq!(cpu.d[0] & 0xFF, 0);
        assert!(cpu.ccr.zero);
        assert_eq!(cpu.pc, 0x404);
    }

    #[test]
    fn test_movea_w_sext() {
        let (mut cpu, mut bus) = setup(&[0x307C, 0xFFFC]); // MOVEA.W #$FFFC,A0
        cpu.step(&mut bus);
        assert_eq!(cpu.a[0], 0xFFFF_FFFC);
    }

    #[test]
    fn test_lea_disp() {
        let (mut cpu, mut bus) = setup(&[0x43E8, 0x0004]); // LEA 4(A0),A1
        cpu.step(&mut bus);
        assert_eq!(cpu.a[1], 0x2004);
    }

    #[test]
    fn test_lea_abs_l() {
        let (mut cpu, mut bus) = setup(&[0x41F9, 0x0020, 0x0000]); // LEA $200000.L,A0
        cpu.step(&mut bus);
        assert_eq!(cpu.a[0], 0x0020_0000);
    }

    #[test]
    fn test_lea_abs_w_sext() {
        // ADR-0014：abs.W 必须符号扩展（标准 68000 语义）。
        // LEA $FBA0.W,A0 → A0 = $FFFFFBA0（WRAM 镜像区），而非 $0000FBA0。
        let (mut cpu, mut bus) = setup(&[0x41F8, 0xFBA0]); // LEA $FBA0.W,A0
        cpu.step(&mut bus);
        assert_eq!(cpu.a[0], 0xFFFF_FBA0);
    }

    #[test]
    fn test_imm_sr_word_immediate() {
        // ADR-0017：ORI/ANDI/EORI to SR 的立即数是 16 位。
        // ANDI.W #$F8FF,SR 必须清除 IPL 位（本 ROM idle 循环依赖）。
        // setup 以 16 位字数组加载
        let (mut cpu, mut bus) = setup(&[0x027C, 0xF8FF]); // ANDI.W #$F8FF,SR
        cpu.supervisor = true;
        cpu.ipl = 7;
        cpu.step(&mut bus);
        assert_eq!(cpu.ipl, 0, "ANDI #$F8FF,SR 必须清 IPL");
        // ORI.W #$0700,SR 置 IPL=7
        bus.load(0x10, &[0x007C, 0x0700]);
        cpu.pc = 0x10;
        cpu.step(&mut bus);
        assert_eq!(cpu.ipl, 7, "ORI #$0700,SR 必须置 IPL=7");
        // EORI.W #$0700,SR 翻转回 0（XOR 语义而非 OR）
        bus.load(0x20, &[0x0A7C, 0x0700]);
        cpu.pc = 0x20;
        cpu.step(&mut bus);
        assert_eq!(cpu.ipl, 0, "EORI #$0700,SR 必须按 XOR 翻转 IPL");
        // 立即数消费必须为 4 字节（字立即数）
        bus.load(0x30, &[0x027C, 0xF8FF]);
        cpu.pc = 0x30;
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x34);
    }

    #[test]
    fn test_pcrel_quirk() {
        // ADR-0012：本 ROM 的 PC 相对寻址基址 = 扩展字地址（自制工具链约定，
        // 相对 68000 标准偏差 -2）。JSR $EC(PC) @0x400：扩展字在 0x402，
        // 目标 = 0x402 + 0x00EC = 0x04EE（标准约定会是 0x4F0）。
        let (mut cpu, mut bus) = setup(&[0x4EBA, 0x00EC]); // JSR $00EC(PC)
        bus.load(0x4EE, &[0x4E71]); // NOP
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x4EE);
        // 返回地址 = 扩展字之后 = 0x404（长字大端 @0x7FFC）
        assert_eq!(bus.mem[0x7FFE], 0x04);
        assert_eq!(bus.mem[0x7FFF], 0x04);
    }

    #[test]
    fn test_jsr_rts() {
        let (mut cpu, mut bus) = setup(&[0x4EB8, 0x0408]); // JSR $0408.W
        bus.load(0x408, &[0x4E75]); // RTS
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x408);
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x404);
        assert_eq!(cpu.a[7], 0x8000);
    }

    #[test]
    fn test_swap() {
        let (mut cpu, mut bus) = setup(&[0x4841]); // SWAP D1
        cpu.d[1] = 0x1234_5678;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1], 0x5678_1234);
    }

    #[test]
    fn test_ext() {
        let (mut cpu, mut bus) = setup(&[0x4881]); // EXT.W D1
        cpu.d[1] = 0x0000_0080;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 0xFF80);
        assert!(cpu.ccr.negative);
    }

    #[test]
    fn test_ext_l() {
        let (mut cpu, mut bus) = setup(&[0x48C1]); // EXT.L D1
        cpu.d[1] = 0x0001_8000;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1], 0xFFFF_8000);
    }

    #[test]
    fn test_mulu() {
        let (mut cpu, mut bus) = setup(&[0xC0C1]); // MULU.W D1,D0
        cpu.d[0] = 0x100;
        cpu.d[1] = 0x200;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0], 0x20000);
    }

    #[test]
    fn test_muls_negative() {
        let (mut cpu, mut bus) = setup(&[0xC1C1]); // MULS.W D1,D0
        cpu.d[0] = 0xFFFF;
        cpu.d[1] = 5;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0], 0xFFFF_FFFB);
    }

    #[test]
    fn test_divu() {
        let (mut cpu, mut bus) = setup(&[0x80C1]); // DIVU.W D1,D0
        cpu.d[0] = 100;
        cpu.d[1] = 7;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0], (2 << 16) | 14);
    }

    #[test]
    fn test_divu_overflow() {
        let (mut cpu, mut bus) = setup(&[0x80C1]);
        cpu.d[0] = 0x0001_0000;
        cpu.d[1] = 1;
        cpu.step(&mut bus);
        assert!(cpu.ccr.overflow);
        assert_eq!(cpu.d[0], 0x0001_0000);
    }

    #[test]
    fn test_divs() {
        let (mut cpu, mut bus) = setup(&[0x81C1]); // DIVS.W D1,D0
        cpu.d[0] = 0xFFFF_FFFC; // -4
        cpu.d[1] = 3;
        cpu.step(&mut bus);
        // -4/3 = -1 rem -1 → 高字 FF(FFFF), 低字 FFFF
        assert_eq!(cpu.d[0], (0xFFFF << 16) | 0xFFFF);
    }

    #[test]
    fn test_lsl_l_imm() {
        let (mut cpu, mut bus) = setup(&[0xEF81]); // LSL.L #7,D1
        cpu.d[1] = 3;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1], 0x180);
    }

    #[test]
    fn test_lsr_w_carry() {
        let (mut cpu, mut bus) = setup(&[0xE249]); // LSR.W #1,D1
        cpu.d[1] = 0x3;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 1);
        assert!(cpu.ccr.carry);
    }

    #[test]
    fn test_asr_w_sign() {
        let (mut cpu, mut bus) = setup(&[0xE241]); // ASR.W #1,D1
        cpu.d[1] = 0x8002;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 0xC001);
    }

    #[test]
    fn test_rol_w() {
        let (mut cpu, mut bus) = setup(&[0xE741]); // ROL.W #1,D1?? — op=111(ROL), d=1, size=01, opsel=11
        // ROL.W #1,D1 = 1110 111 1 01 11 001 = 0xEF59?? — 按本实现编码:
        // [15:12]=E, [11:9]=count(001), [8]=d(1), [7:6]=size(01), [5]=0, [4:3]=op(11), [2:0]=001
        // = 1110 001 1 01 11 001 = 0xE359?? — 计算: E0|1<<9|1<<8|1<<6|3<<3|1 = 0xE25D??
        // 直接构造：0xE000 | (1<<9) | (1<<8) | (1<<6) | (3<<3) | 1 = 0xE000|0x200|0x80|0x40|0x18|1 = 0xE2D9
        let w = 0xE000u16 | (1 << 9) | (1 << 8) | (1 << 6) | (3 << 3) | 1;
        // = 0xE359：count=1, d=1(左), size=W, op=RO(11), reg=D1
        bus.load(0x400, &[w]); // ROL.W #1,D1
        cpu.d[1] = 0x8000;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 1);
        assert!(cpu.ccr.carry);
    }

    #[test]
    fn test_andi_w() {
        let (mut cpu, mut bus) = setup(&[0x0241, 0x00FF]);
        cpu.d[1] = 0x1234;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 0x34);
    }

    #[test]
    fn test_ori_b() {
        let (mut cpu, mut bus) = setup(&[0x0000, 0x00F0]); // ORI.B #$F0,D0
        cpu.d[0] = 0x05;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0] & 0xFF, 0xF5);
    }

    // ---- ADR-0021 回归：ORI/ANDI/EORI to EA 必须置 N/Z、清 C/V ----
    // 根因十（P3-GATE-001）：boot 拷贝步 $0860 `ANDI.W #$3,D1`（结果 0）
    // 未置 Z → $0864 `BEQ.S` 误不跳 → 尾循环 dbra 自 $FFFF 回绕
    // 复制 65535 字节 → 任务区洪水 → $F512=$80D6 → $3054 野跳转 →
    // 非法异常 ×9 → STOP $3FA。此前差分模糊测试为临时脚本、未随包
    // 固化，且未覆盖"标志位驱动的分支"路径（见 ADR-0021 §教训）。

    /// ANDI 结果 0 必须置 Z、清 C/V；紧随的 BEQ 必须跳转（原崩溃序列）。
    #[test]
    fn test_andi_w_sets_z_and_beq_taken() {
        // ANDI.W #$3,D1 ; BEQ.S +8 ; SUBQ.W #1,D1 ; (×5 pad)
        let (mut cpu, mut bus) = setup(&[
            0x0241, 0x0003, // ANDI.W #$3,D1
            0x6708,         // BEQ.S +8
            0x5341,         // SUBQ.W #1,D1（不应执行）
            0x4E75, 0x4E75, 0x4E75, 0x4E75, 0x4E75, 0x4E75,
        ]);
        cpu.d[1] = 0x0020; // 复刻 boot：count=$0020
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 0);
        assert!(cpu.ccr.zero, "ANDI.W 结果 0 必须置 Z（根因十回归）");
        assert!(!cpu.ccr.carry, "ANDI 清 C");
        assert!(!cpu.ccr.overflow, "ANDI 清 V");
        cpu.step(&mut bus);
        // BEQ 目标 = $406 + $08 = $40E（跳过 SUBQ）
        assert_eq!(cpu.pc, 0x40E, "BEQ 必须跳转");
        assert_eq!(cpu.d[1] & 0xFFFF, 0, "SUBQ 不应执行");
    }

    /// ANDI 结果非 0：Z=0、N 按结果最高位、C/V 清零。
    #[test]
    fn test_andi_w_sets_nz_nonzero() {
        let (mut cpu, mut bus) = setup(&[0x0241, 0xF000]); // ANDI.W #$F000,D1
        cpu.d[1] = 0x9234;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 0x9000);
        assert!(!cpu.ccr.zero);
        assert!(cpu.ccr.negative, "结果 $9000 最高位 1 → N=1");
        assert!(!cpu.ccr.carry && !cpu.ccr.overflow);
    }

    /// ORI to EA：N/Z 按结果、清 C/V（OR 结果非 0 → Z=0）。
    #[test]
    fn test_ori_w_sets_nz() {
        let (mut cpu, mut bus) = setup(&[0x0041, 0x00F0]); // ORI.W #$F0,D1
        cpu.d[1] = 0x0F00;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 0x0FF0);
        assert!(!cpu.ccr.zero);
        assert!(!cpu.ccr.negative, "结果 $0FF0 最高位 0 → N=0");
        assert!(!cpu.ccr.carry && !cpu.ccr.overflow);
    }

    /// EORI to EA：N/Z 按结果、清 C/V。
    #[test]
    fn test_eori_w_sets_nz() {
        let (mut cpu, mut bus) = setup(&[0x0A41, 0xFFFF]); // EORI.W #$FFFF,D1
        cpu.d[1] = 0xFFFF;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1] & 0xFFFF, 0);
        assert!(cpu.ccr.zero, "EORI 结果 0 必须置 Z");
        assert!(!cpu.ccr.carry && !cpu.ccr.overflow);
    }

    #[test]
    fn test_eori_l() {
        let (mut cpu, mut bus) = setup(&[0x0A80, 0x0000, 0x00FF]); // EORI.L #$FF,D0
        cpu.d[0] = 0x1234_5600;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0], 0x1234_56FF);
    }

    #[test]
    fn test_eor_dn_ea() {
        // EOR = (op B, b8=1)：src=[11:9]，ea=[5:0]，size=[7:6]
        // EOR.L D0,D1 = 0xB000 | 0<<9 | 1<<8 | 2<<6 | 1 = 0xB181
        let (mut cpu, mut bus) = setup(&[0xB181]); // EOR.L D0,D1
        cpu.d[1] = 0xFFFF_0000;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[1], 0xEEEE_2222);
    }

    #[test]
    fn test_bset_imm_mem() {
        let (mut cpu, mut bus) = setup(&[0x08F8, 0x0003, 0x2000]); // BSET #3,$2000.L
        cpu.step(&mut bus);
        assert_eq!(bus.mem[0x2000], 0x08);
        assert!(cpu.ccr.zero);
    }

    #[test]
    fn test_btst_reg_dn() {
        // BTST.L #4,D1?? — 立即数形式到 Dn
        let (mut cpu, mut bus) = setup(&[0x0801, 0x0004]); // BTST #4,D1
        cpu.d[1] = 0x10;
        cpu.step(&mut bus);
        assert!(!cpu.ccr.zero);
    }

    #[test]
    fn test_movep_to_mem() {
        // MOVEP.L D1,(A0) = 0000 000 1 1 1 000 001?? — dir=1(reg→mem), long=1
        // word = 0x0000 | An<<9 | 0x100 | 0x80 | 0x40 | 0x08 | Dn = 0x0000|0<<9|0x1C0|0x08|1 = 0x01C9
        let (mut cpu, mut bus) = setup(&[0x01C9]); // MOVEP.L D1,(A0)
        cpu.d[1] = 0x1234_5678;
        cpu.step(&mut bus);
        assert_eq!(bus.mem[0x2000], 0x12);
        assert_eq!(bus.mem[0x2002], 0x34);
        assert_eq!(bus.mem[0x2004], 0x56);
        assert_eq!(bus.mem[0x2006], 0x78);
    }

    #[test]
    fn test_illegal_exception() {
        let (mut cpu, mut bus) = setup(&[0xA000]);
        bus.load(0x10, &[0x0000, 0x0800]); // 向量 4 → 0x800
        bus.load(0x800, &[0x4E73]); // RTE
        cpu.ipl = 0; // 固定异常前 IPL=0：异常帧保存的 SR 才能验证 RTE 恢复 IPL
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x800);
        assert_eq!(cpu.last_vector, 4);
        cpu.step(&mut bus); // RTE
        assert_eq!(cpu.pc, 0x402);
        assert_eq!(cpu.ipl, 0);
    }

    #[test]
    fn test_interrupt() {
        let (mut cpu, mut bus) = setup(&[0x4E71, 0x4E71]);
        bus.load(0x78, &[0x0000, 0x0900]); // 向量 30 → 0x900
        bus.load(0x900, &[0x4E73]); // RTE
        cpu.ipl = 0;
        cpu.int_pending = Some(6);
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x900);
        assert_eq!(cpu.ipl, 6);
        cpu.step(&mut bus);
        assert_eq!(cpu.ipl, 0);
    }

    #[test]
    fn test_interrupt_masked() {
        let (mut cpu, mut bus) = setup(&[0x4E71]);
        cpu.ipl = 7;
        cpu.int_pending = Some(6);
        cpu.step(&mut bus); // 不采样，执行 NOP
        assert_eq!(cpu.last_vector, 0);
        assert_eq!(cpu.pc, 0x402);
    }

    #[test]
    fn test_stop_wake() {
        let (mut cpu, mut bus) = setup(&[0x4E72, 0x2300]); // STOP #$2300
        cpu.step(&mut bus);
        assert!(cpu.stopped);
        assert_eq!(cpu.ipl, 3);
        cpu.step(&mut bus);
        assert!(cpu.stopped);
        bus.load(0x78, &[0x0000, 0x0900]);
        bus.load(0x900, &[0x4E73]);
        cpu.int_pending = Some(6);
        cpu.step(&mut bus);
        assert!(!cpu.stopped);
        assert_eq!(cpu.pc, 0x900);
    }

    #[test]
    fn test_privilege() {
        // MOVE to SR (A0) = 0x46D0（用户模式 → 特权违规）
        let (mut cpu, mut bus) = setup(&[0x46D0]);
        bus.load(0x20, &[0x0000, 0x0800]); // 向量 8 → 0x800
        bus.load(0x800, &[0x4E73]);
        cpu.supervisor = false;
        cpu.a[7] = 0x8000; // usp
        cpu.step(&mut bus);
        assert_eq!(cpu.last_vector, 8);
        assert!(cpu.supervisor);
    }

    #[test]
    fn test_addx_reg() {
        // ADDX.L D1,D0?? — op D opmode 100: 1101 100 1 10 0 001 000 = 0xD181?? 
        // [11:9]=src(D1)=001, b8=1, [7:6]=size(10=L), bit5=0, [4:3]=00, dst=[2:0]=000
        // word = 0xD000|1<<9|1<<8|2<<6|0|0 = 0xD000|0x200|0x80|0x80|0 — 冲突位!
        // b8=1 且 [8:6]=100 → sub=100: word = 0xD000|001<<9|100<<6 = 0xD000|0x200|0x100 = 0xD300?? 
        // 按编码规则 [11:6] = om<<3|sub: om=100, sub=100 → 100100 → s6=0x24: word = 0xD000|0x24<<6 = 0xD900
        // 但 src/dst 呢：opmode 4 组：Rx = [11:9]?? — 与 om 冲突！
        // 修正：该组 src = [11:9]，但 om 已占 [11:9]... → 真实编码 src 在 [11:9] 同时 om=100:
        // word = 1101 100 1 ss 0 0 ryy?? — src = [11:9] 与 om 重叠 = 100?? — 
        // 结论：ADDX 寄存器形式 src/dst 都在固定域：1101 xxx1 ss00 yyy y — src=xxx=[11:9], dst=yyy=[2:0]
        // ADDX.L D1,D0 = 1101 001 1 10 00 000 = 0xD180
        let (mut cpu, mut bus) = setup(&[0xD380]); // ADDX.L D1,D0
        cpu.d[0] = 1;
        cpu.d[1] = 2;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0], 3);
    }

    #[test]
    fn test_addx_z_and_semantics() {
        // Z 保持语义：CLR → Z=1；ADDX 结果 0 → Z 保持为 1
        let (mut cpu, mut bus) = setup(&[0x4282, 0xD582]); // CLR.L D2; ADDX.L D2,D2
        cpu.step(&mut bus); // CLR → Z=1
        assert!(cpu.ccr.zero);
        cpu.step(&mut bus); // ADDX D2+D2+X → 0+0+0 → 结果 0，Z 保持
        assert_eq!(cpu.d[2], 0);
        assert!(cpu.ccr.zero);
    }

    #[test]
    fn test_bcd_add_semantics() {
        assert_eq!(bcd_add(0x59, 0x01, 0), (0x60, false));
        assert_eq!(bcd_add(0x99, 0x01, 0), (0x00, true));
        assert_eq!(bcd_add(0x12, 0x34, 0), (0x46, false));
    }

    #[test]
    fn test_ea_postinc() {
        let (mut cpu, mut bus) = setup(&[0x3018]); // MOVE.W (A0)+,D0
        bus.mem[0x2000] = 0x12;
        bus.mem[0x2001] = 0x34;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0] & 0xFFFF, 0x1234);
        assert_eq!(cpu.a[0], 0x2002);
    }

    #[test]
    fn test_predec() {
        let (mut cpu, mut bus) = setup(&[0x3100]); // MOVE.W D0,-(A0)（0x3020 是反向读取形式）
        cpu.d[0] = 0xBEEF;
        cpu.step(&mut bus);
        assert_eq!(cpu.a[0], 0x1FFE);
        assert_eq!(bus.mem[0x1FFE], 0xBE);
    }

    #[test]
    fn test_dbra() {
        let (mut cpu, mut bus) = setup(&[0x51CE, 0xFFFC]); // DBRA D6
        cpu.d[6] = 3;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[6] & 0xFFFF, 2);
        // ADR-0012：字位移基址 = 扩展字地址 0x402 → 0x402 - 4 = 0x3FE
        assert_eq!(cpu.pc, 0x3FE);
    }

    #[test]
    fn test_movem_to_mem() {
        // MOVEM.L D0-D1,(A0) —— 存储方向掩码为常规编码（bit15=D0）：D0-D1 = $C000
        // canonical 布局：D0 落最低地址（ADR-0023）
        let (mut cpu, mut bus) = setup(&[0x48D0, 0xC000]); // MOVEM.L D0-D1,(A0)
        cpu.step(&mut bus);
        assert_eq!(bus.mem[0x2000], 0x11);
        assert_eq!(bus.mem[0x2001], 0x11);
        assert_eq!(bus.mem[0x2002], 0x22);
        assert_eq!(bus.mem[0x2003], 0x22);
        assert_eq!(bus.mem[0x2004], 0x33);
        assert_eq!(bus.mem[0x2005], 0x33);
        assert_eq!(bus.mem[0x2006], 0x44);
        assert_eq!(bus.mem[0x2007], 0x44);
    }

    #[test]
    fn test_movem_from_mem() {
        let (mut cpu, mut bus) = setup(&[0x4CD0, 0x0003]); // MOVEM.L (A0),D0-D1
        bus.mem[0x2000] = 0xDE;
        bus.mem[0x2001] = 0xAD;
        bus.mem[0x2002] = 0xBE;
        bus.mem[0x2003] = 0xEF;
        bus.mem[0x2004] = 0xCA;
        bus.mem[0x2005] = 0xFE;
        bus.mem[0x2006] = 0xBA;
        bus.mem[0x2007] = 0xBE;
        cpu.step(&mut bus);
        assert_eq!(cpu.d[0], 0xDEAD_BEEF);
        assert_eq!(cpu.d[1], 0xCAFE_BABE);
    }

    /// ADR-0023：游戏 ISR 现场 push/pull 对（$2E88/$2E9A 实测掩码）。
    /// push `movem.l D0-D7/A0-A5,-(A7)`（$FFFC）+ pull `movem.l (A7)+,D0-D7/A0-A5`
    /// （$3FFF，加载方向掩码按规范反转编码）必须完整恢复 14 个寄存器。
    /// 旧实现 push 布局镜像化，恢复时 d0↔a5、d1↔a4…… 全反转（f294 野跳根因）。
    #[test]
    fn test_movem_isr_roundtrip() {
        let (mut cpu, mut bus) = setup(&[0x48E7, 0xFFFC, 0x4CDF, 0x3FFF]);
        // ISR 现场：push
        cpu.step(&mut bus);
        assert_eq!(cpu.a[7], 0x8000 - 56);
        // canonical 布局：D0 落最低地址（0x7FC8），A5 落最高地址（0x7FFC）
        assert_eq!(bus.mem[0x7FC8], 0x11); // D0 高字节
        assert_eq!(bus.mem[0x7FC9], 0x11);
        // 模拟 ISR 体打乱全部现场
        cpu.d = [0xDEAD_0000, 0xDEAD_0001, 0xDEAD_0002, 0xDEAD_0003, 0xDEAD_0004, 0xDEAD_0005, 0xDEAD_0006, 0xDEAD_0007];
        cpu.a = [0xBEEF_0000, 0xBEEF_0001, 0xBEEF_0002, 0xBEEF_0003, 0xBEEF_0004, 0xBEEF_0005, 0xBEEF_0006, 0x8000 - 56];
        // pull 恢复
        cpu.step(&mut bus);
        assert_eq!(cpu.a[7], 0x8000);
        assert_eq!(cpu.d[0], 0x1111_2222);
        assert_eq!(cpu.d[1], 0x3333_4444);
        assert_eq!(cpu.a[0], 0x2000);
        assert_eq!(cpu.a[1], 0x2002);
        assert_eq!(cpu.a[2], 0x2004);
        assert_eq!(cpu.a[3], 0x2006);
        assert_eq!(cpu.a[4], 0x2008);
        assert_eq!(cpu.a[5], 0x200A);
    }

    #[test]
    fn test_movem_predec_layout() {
        // ADR-0023：-(A7) 存储块内 D0 必须落最低地址（canonical 布局）。
        // push 掩码 $8080 = bit15=D0 + bit7=A0（常规编码）：A0 先传落高地址（0x7FFC），
        // D0 后传落低地址（0x7FF8）。
        let (mut cpu, mut bus) = setup(&[0x48E7, 0x8080]); // MOVEM.L D0/A0,-(A7)
        cpu.step(&mut bus);
        assert_eq!(cpu.a[7], 0x8000 - 8);
        assert_eq!(bus.mem[0x7FF8], 0x11); // d0=$11112222 高字节（低地址槽）
        assert_eq!(bus.mem[0x7FF9], 0x11);
        assert_eq!(bus.mem[0x7FFE], 0x20); // a0=$00002000 高字节（高地址槽 0x7FFC-7FFF）
        assert_eq!(bus.mem[0x7FFF], 0x00);
    }

    #[test]
    fn test_link_unlk() {
        // LINK A6,#-8 = 0x4E56 FFF8; UNLK A6 = 0x4E5E
        let (mut cpu, mut bus) = setup(&[0x4E56, 0xFFF8]);
        cpu.a[6] = 0x1234;
        cpu.a[7] = 0x8000;
        cpu.step(&mut bus);
        assert_eq!(cpu.a[7], 0x7FF4);
        assert_eq!(bus.mem[0x7FFE], 0x12);
        assert_eq!(bus.mem[0x7FFF], 0x34);
        assert_eq!(cpu.a[6], 0x7FFC);
        // UNLK
        let (mut cpu, mut bus) = setup(&[0x4E5E]);
        cpu.a[6] = 0x7FFC;
        bus.mem[0x7FFC] = 0x00;
        bus.mem[0x7FFD] = 0x00;
        bus.mem[0x7FFE] = 0x12;
        bus.mem[0x7FFF] = 0x34;
        cpu.a[7] = 0x7FF0;
        cpu.step(&mut bus);
        assert_eq!(cpu.a[7], 0x7FFC + 4);
        assert_eq!(cpu.a[6], 0x1234);
    }

    #[test]
    fn test_cmppa() {
        // CMPA.W #$FFFF,A0?? — CMPA.W #imm,A0 = 0xB0FC FFFF?? — 立即数目标 — 
        // CMPA.W #$7FFF,A0 = 0xB07C 7FFF?? — MOVEA 形式 0x3 区 — CMPA = 0xB [om=2] — 0xB0FC
        let (mut cpu, mut bus) = setup(&[0xB0FC, 0x0001]); // CMPA.W #1,A0
        cpu.a[0] = 1;
        cpu.step(&mut bus);
        assert!(cpu.ccr.zero);
    }

    #[test]
    fn test_rtr() {
        let (mut cpu, mut bus) = setup(&[0x4E77]);
        // RTR 帧：[SSP] = CCR(字，大端)，[SSP+2] = PC(长字)
        cpu.a[7] = 0x7FFC;
        bus.mem[0x7FFC] = 0x00;
        bus.mem[0x7FFD] = 0x10; // CCR = 0x10 (X)——CCR 是字的大端低字节
        bus.mem[0x7FFE] = 0x00;
        bus.mem[0x7FFF] = 0x00;
        bus.mem[0x8000] = 0x06;
        bus.mem[0x8001] = 0x00; // PC = 0x600
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0x600);
        assert!(cpu.ccr.extend);
        assert_eq!(cpu.a[7], 0x8002);
    }

    /// ADR-0019 回归（根因七）：MOVE（非 MOVEA）必须设置 N/Z（按源操作数）
    /// 并清 C/V。原实现漏设 → ISR $2EA0 MOVE.W ($FFF510),D0（=0）后 Z 残留
    /// 上一条 ANDI 的 0 → $2EA4 BNE 误跳 $2F74 → 主任务/声音任务/intro
    /// 序列器/校验和全链停摆（GPGX oracle f30 起全对齐后 f744 唯一分歧链）。
    #[test]
    fn test_move_sets_nz_clear_cv() {
        struct RomBus { rom: Vec<u8> }
        impl crate::bus::Bus for RomBus {
            fn read8(&mut self, a: u32) -> u8 {
                let a = (a as usize) & 0xFFFFFF;
                if a < self.rom.len() { self.rom[a] } else { 0 }
            }
            fn write8(&mut self, _a: u32, _v: u8) {}
        }
        let mut rom = vec![0u8; 0x400];
        rom[0..4].copy_from_slice(&[0x00, 0x00, 0x02, 0x00]); // SP
        rom[4..8].copy_from_slice(&[0x00, 0x00, 0x02, 0x00]); // PC → 0x200
        // 0x200: MOVE.W #$00FF,D0（N=0 Z=0，制造非零 Z 残留）
        rom[0x200..0x204].copy_from_slice(&[0x30, 0x3C, 0x00, 0xFF]);
        // 0x204: MOVE.W ($FFFFF510).W,D0 —— 读 WRAM[$F510]=0 → 必须置 Z=1
        rom[0x204..0x208].copy_from_slice(&[0x30, 0x38, 0xF5, 0x10]);
        // 0x208: BNE.B +2 → 0x212（若 Z 残留 0 则误跳）
        rom[0x208..0x20A].copy_from_slice(&[0x66, 0x02]);
        // 0x20A: STOP #$2700（正确路径）
        rom[0x20A..0x20E].copy_from_slice(&[0x4E, 0x76, 0x27, 0x00]);
        let mut cpu = M68000::new();
        cpu.pc = 0x200;
        cpu.a[7] = 0x1000;
        cpu.supervisor = true;
        let mut bus = RomBus { rom };
        cpu.step(&mut bus); // MOVE.W #$00FF,D0
        assert_eq!(cpu.d[0] & 0xFFFF, 0x00FF);
        assert!(!cpu.ccr.zero && !cpu.ccr.negative);
        cpu.step(&mut bus); // MOVE.W ($FFFFF510),D0 → 0
        assert_eq!(cpu.d[0] & 0xFFFF, 0, "读 WRAM[$F510]=0");
        assert!(
            cpu.ccr.zero && !cpu.ccr.negative,
            "MOVE 源=0 → 必须置 Z=1（ADR-0019 根因七）"
        );
        assert!(!cpu.ccr.carry && !cpu.ccr.overflow, "MOVE 清 C/V");
        cpu.step(&mut bus); // BNE.B —— Z=1 → 不跳
        assert_eq!(cpu.pc, 0x20A, "Z=1 → BNE 不跳 → 顺序执行 STOP");
    }

}
