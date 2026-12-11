//! VDP 后端（M1：寄存器 + VRAM/CRAM/VSRAM + 控制字/数据口 + DMA fill/copy/from-ROM）。
//!
//! 精度粒度（ADR-0004）：扫描线级。DMA 在触发点原子完成并按 2 周期/字节
//! 向调度器折算 CPU 停摆时长；栅格特效与 mid-frame 寄存器变更留待 M2。
//!
//! DMA 触发语义（ADR-0038，GPGX vdp_68k_ctrl_w 同源修正）：
//!   - 触发点 = 第二地址字写入完成（code CD5 置位）且 reg#1 bit4（DMA 使能，
//!     0x10）置位；旧实现在 reg#23 写入时触发且用 reg#1 bit5（显示位）判定，
//!     触发点/使能位均错。
//!   - 类型 = reg#23>>6：0/1 = 68k 总线源（ROM，4 周期/字）；2 = fill
//!     （延迟到首个数据口写）；3 = copy（4 周期/字，旧实现 2 周期/字）。
//!
//! 控制字解码（两阶段，经 SGDK 常量交叉验证）：
//!   阶段 1（w1，bit15=0）：addr = (w1 & 0x3FFF) << 1；CD = w1 bit14；
//!           模式基码 = (w1 >> 14) & 3（0/1=VRAM，2/3=CRAM）。
//!   阶段 2（w2）：addr |= (w2 & 3) << 14；w2 bit2/bit4 → VSRAM 覆盖。
//!   验证：VRAM 写 $40000000 / CRAM 写 $C0000000 / VSRAM 写 $40000010 /
//!         CRAM 读 $80000000 / VSRAM 读 $00000004 / VRAM 字节 $7C000003
//!         → $F800（HScroll 表）全部一致。
//! 状态位：bit0=1、bit1=FIFO full(0)、bit2=FIFO empty(1)、bit3=VBLANK、
//!         bit5/6 精灵标志、bit7=V-int pending、bit9/10=open bus(1)。

pub const VRAM_SIZE: usize = 0x10000;
pub const CRAM_SIZE: usize = 0x80;
pub const VSRAM_SIZE: usize = 0x50;
pub const VINT_LINE_DEFAULT: u16 = 224;

/// 数据访问目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Vram,
    Cram,
    Vsram,
}

#[derive(Default, Debug, Clone)]
pub struct VdpStat {
    pub dma_fill_count: u64,
    pub dma_copy_count: u64,
    pub dma_from_rom_count: u64,
    pub vram_writes: u64,
    pub reg_writes: [u32; 32],
}

pub struct Vdp {
    pub regs: [u8; 32],
    pub vram: Vec<u8>,
    pub cram: Vec<u8>,
    pub vsram: Vec<u8>,

    /// 16 位地址计数（阶段 1/2 合成后）
    pub addr: u32,
    pub pending: bool,
    pub auto_inc: u16,
    pub read_buf: u16,
    /// 字节写锁存（数据口字写按两字节到达）
    pub write_latch: u8,

    /// 16 位访问快照（M1 近似，ADR-0004 补充）：偶字节捕获，奇字节回放。
    /// 保证字读（两次 read8）看到同一快照，且 vint_pending 只清一次。
    pub data_latch: u16,
    pub status_latch: u16,
    pub hv_latch: u16,

    /// 模式基码（阶段 1 的 (w1>>14)&3）
    mode_base: u8,
    /// GPGX code 寄存器（CD0-CD5）：阶段 1 低 2 位 + 阶段 2 高 4 位。
    /// DMA 检测 = 阶段 2 后 code bit5（CD5）置位（ADR-0038）。
    pub code: u8,
    /// fill 型 DMA 挂起（阶段 2 置位，首个数据口写触发，ADR-0038）。
    pub dmafill_pending: bool,
    /// fill 填充值（触发时的数据字高字节，ADR-0038）。
    pub fill_value: u8,
    pub target: Target,
    pub write_flag: bool,

    pub vint_pending: bool,
    pub hint_pending: bool,
    pub sprite_overflow: bool,
    pub sprite_collision: bool,

    pub line: u16,
    pub vint_line: u16,

    /// 诊断统计
    pub stat: VdpStat,

    /// 待计费的 DMA 停摆周期（ADR-0029）：run_dma 返回的 68k 停摆周期
    /// 在此累积，由 run_line 在指令边界取出计入行预算。DMA 期间 68k
    /// 停摆、VDP/中断照常推进（GPGX 同口径：DMA 占据 VDP 数据带宽）。
    pub dma_stall_pending: u32,
}

impl Default for Vdp {
    fn default() -> Self {
        Self::new()
    }
}

impl Vdp {
    pub fn new() -> Self {
        Vdp {
            regs: [0; 32],
            vram: vec![0; VRAM_SIZE],
            cram: vec![0; CRAM_SIZE],
            vsram: vec![0; VSRAM_SIZE],
            addr: 0,
            pending: false,
            auto_inc: 1,
            read_buf: 0,
            write_latch: 0,
            data_latch: 0,
            status_latch: 0,
            hv_latch: 0,
            mode_base: 0,
            code: 0,
            dmafill_pending: false,
            fill_value: 0,
            target: Target::Vram,
            write_flag: false,
            vint_pending: false,
            hint_pending: false,
            sprite_overflow: false,
            sprite_collision: false,
            line: 0,
            vint_line: VINT_LINE_DEFAULT,
            stat: VdpStat::default(),
            dma_stall_pending: 0,
        }
    }

    pub fn reset(&mut self) {
        self.regs = [0; 32];
        self.addr = 0;
        self.pending = false;
        self.auto_inc = 1;
        self.read_buf = 0;
        self.vint_pending = false;
        self.hint_pending = false;
        self.line = 0;
        self.data_latch = 0;
        self.status_latch = 0;
        self.hv_latch = 0;
    }

    /// 阶段 1 控制字（bit15=0）。
    pub fn ctrl_phase1(&mut self, w: u16) {
        self.pending = true;
        self.addr = ((w & 0x3FFF) as u32) << 1;
        // ADR-0038：code 寄存器低 2 位（CD0-CD1）= 字顶 2 位（GPGX 同源）。
        self.code = (self.code & 0x3C) | ((w >> 14) & 3) as u8;
        self.mode_base = ((w >> 14) & 3) as u8;
    }

    /// 阶段 2 控制字。
    pub fn ctrl_phase2(&mut self, w: u16) {
        self.pending = false;
        self.addr = (self.addr & 0x3FFF) | ((w as u32 & 3) << 14);
        // ADR-0038：code 高 4 位（CD2-CD5）= 字 bit5-2（GPGX 同源）。
        self.code = (self.code & 0x03) | (((w >> 2) & 0x3C) as u8);
        let vsram = w & 0x14 != 0;
        self.target = if vsram {
            Target::Vsram
        } else {
            match self.mode_base {
                2 | 3 => Target::Cram,
                _ => Target::Vram,
            }
        };
        self.write_flag = self.mode_base & 1 != 0;
        // fill 型 DMA：阶段 2 检出 CD5 + DMA 使能 + reg#23>>6==2 → 挂起，
        // 等首个数据口写触发（GPGX dmafill 语义）。
        self.dmafill_pending = self.code & 0x20 != 0
            && self.regs[1] & 0x10 != 0
            && self.regs[23] >> 6 == 2;
    }

    /// 阶段 2 后是否应立即触发 DMA（copy / from-ROM 型；fill 已挂起到数据口）。
    /// ADR-0038：GPGX vdp_68k_ctrl_w 同源 —— CD5 置位 + reg#1 bit4（DMA 使能）。
    pub fn phase2_dma_trigger(&self) -> bool {
        self.code & 0x20 != 0 && self.regs[1] & 0x10 != 0 && self.regs[23] >> 6 != 2
    }

    /// 寄存器写。
    pub fn reg_write(&mut self, reg: usize, val: u8) {
        if reg >= 32 {
            return;
        }
        self.stat.reg_writes[reg] += 1;
        self.regs[reg] = val;
        if reg == 15 {
            self.auto_inc = val as u16;
        }
    }

    /// 数据端口写。
    pub fn data_write(&mut self, w: u16) {
        if !self.write_flag {
            return; // 读模式下的写：忽略
        }
        match self.target {
            Target::Vram => {
                let a = (self.addr & 0xFFFF) as usize;
                self.vram[a] = (w >> 8) as u8;
                self.vram[a ^ 1] = w as u8;
                self.stat.vram_writes += 1;
            }
            Target::Cram => {
                let idx = ((self.addr >> 1) as usize) & 0x3F;
                let o = idx * 2;
                if o + 1 < CRAM_SIZE {
                    self.cram[o] = (w & 0xFF) as u8;
                    self.cram[o + 1] = ((w >> 8) & 0x0F) as u8;
                }
            }
            Target::Vsram => {
                let idx = ((self.addr >> 1) as usize) & 0x27;
                let o = idx * 2;
                if o + 1 < VSRAM_SIZE {
                    self.vsram[o] = (w & 0xFF) as u8;
                    self.vsram[o + 1] = ((w >> 8) & 0x07) as u8;
                }
            }
        }
        self.bump_addr();
    }

    /// 数据端口读。
    pub fn data_read(&mut self) -> u16 {
        let v = match self.target {
            Target::Vram => {
                let a = (self.addr & 0xFFFF) as usize;
                let new = ((self.vram[a] as u16) << 8) | self.vram[a ^ 1] as u16;
                let out = self.read_buf;
                self.read_buf = new;
                out
            }
            Target::Cram => {
                let idx = ((self.addr >> 1) as usize) & 0x3F;
                let o = idx * 2;
                if o + 1 < CRAM_SIZE {
                    ((self.cram[o + 1] as u16 & 0x07) << 8) | self.cram[o] as u16
                } else {
                    0
                }
            }
            Target::Vsram => {
                let idx = ((self.addr >> 1) as usize) & 0x27;
                let o = idx * 2;
                if o + 1 < VSRAM_SIZE {
                    ((self.vsram[o + 1] as u16 & 0x07) << 8) | self.vsram[o] as u16
                } else {
                    0
                }
            }
        };
        self.bump_addr();
        v
    }

    fn bump_addr(&mut self) {
        self.addr = (self.addr & 0xFFFF) + ((self.auto_inc as u32) << 1);
    }

    /// 状态寄存器读（$C00004 读）。V-int pending 位读后清除。
    /// 位图（字读）：bit0=1、bit1=FIFO full(恒 0，M1 无 FIFO 模型)、
    /// bit2=FIFO empty(1)、bit3=VBLANK、bit5/6 精灵标志、bit7=V-int pending、
    /// bit9/10=open bus(1)。boot 轮询 bit1==0 依赖 FIFO full=0。
    pub fn status_read(&mut self) -> u16 {
        let mut s: u16 = 0x0001 | 0x0200 | 0x0400;
        if self.line >= self.vint_line {
            s |= 0x0008; // VBLANK
        }
        if self.vint_pending {
            s |= 0x0080;
        }
        if self.sprite_overflow {
            s |= 0x0020;
        }
        if self.sprite_collision {
            s |= 0x0040;
        }
        self.vint_pending = false;
        s
    }

    /// HV 计数器读（行粒度，ADR-0005）。
    pub fn hv_counter_read(&self, line_cycle: u32) -> u16 {
        let h = ((line_cycle / 4) & 0xFF) as u16;
        ((self.line & 0xFF) as u16) << 8 | h
    }

    /// 扫描线事件。
    pub fn tick_line(&mut self, line: u16) {
        self.line = line;
        if line == self.vint_line {
            self.vint_pending = true;
        }
        if line == 0 {
            self.sprite_overflow = false;
            self.sprite_collision = false;
        }
    }

    /// DMA 执行（from-ROM / fill / copy）。类型 = reg#23>>6（ADR-0038）：
    /// 0/1 = 68k 总线源（4 周期/字）；2 = fill（2 周期/字节）；
    /// 3 = copy（4 周期/字，旧实现 2 周期/字 —— 与 GPGX 空槽速率不符）。
    /// 返回 CPU 停摆折算周期。
    pub fn run_dma(&mut self, rom: &[u8]) -> u32 {
        let len_words = (((self.regs[19] as u16) | ((self.regs[20] as u16) << 8)) as u32) + 1;
        let src = (self.regs[21] as u32) << 8 | (self.regs[22] as u32);
        let ty = self.regs[23] >> 6;
        let mut cycles: u32 = 0;

        if ty <= 1 {
            // DMA from 68k 总线（ROM 源，字节源地址 = regs21/22 × 2）
            self.stat.dma_from_rom_count += 1;
            let dst = (self.addr & 0xFFFF) as usize;
            let mut s = ((src & 0xFFFF) as usize) * 2;
            for i in 0..len_words {
                let o = (dst + (i as usize) * 2) & 0xFFFF;
                let b0 = if s < rom.len() { rom[s] } else { 0 };
                let b1 = if s + 1 < rom.len() { rom[s + 1] } else { 0 };
                self.vram[o] = b0;
                self.vram[o ^ 1] = b1;
                s = s.wrapping_add(2);
                cycles += 4;
            }
        } else if ty == 3 {
            // VRAM copy（长度单位：字节；ADR-0038：成本 2 周期/字节）
            self.stat.dma_copy_count += 1;
            let src_v = (src & 0xFFFF) as usize;
            let dst = (self.addr & 0xFFFF) as usize;
            for i in 0..len_words {
                let sv = self.vram[(src_v + i as usize) & 0xFFFF];
                self.vram[(dst + i as usize) & 0xFFFF] = sv;
                cycles += 4;
            }
        } else {
            // VRAM fill（填充值 = 首个数据口字的高字节，ADR-0038；2 周期/字节）
            self.stat.dma_fill_count += 1;
            let fill = self.fill_value;
            let dst = (self.addr & 0xFFFF) as usize;
            for i in 0..len_words * 2 {
                let o = (dst + i as usize) & 0xFFFF;
                self.vram[o] = fill;
                cycles += 2;
            }
        }
        self.addr = (self.addr & 0xFFFF) + ((self.auto_inc as u32) << 1) * len_words;
        cycles
    }
}
