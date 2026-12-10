//! YM2612 寄存器模型（P2：寄存器级，不含波形合成；ADR-0006）。
//!
//! 证据（Z80 驱动 ROM 0x393FE 起静态解码，见 docs/task-contract-P2-Z80.md）：
//! YM2612 内存映射于 Z80 $4000-$4003（$4000 addr0 / $4001 data0 /
//! $4002 addr1 / $4003 data1）。
//!
//! busy 位（bit7）恒 0（ADR-0006 延伸：确定性优先，不模拟写后短暂 busy）。
//! Timer A/B 计数率取近似常数（ADR-0015：确定性 > 精度，Phase 2.4 波形
//! 比对前如需精确节拍再升级）。

pub const YM_STATUS_BUSY: u8 = 0x80;
pub const YM_STATUS_TIMA_OVF: u8 = 0x01;
pub const YM_STATUS_TIMB_OVF: u8 = 0x02;

/// Timer A 每 tick 的 Z80 周期数（近似）。
const TIMA_CYCLES: u32 = 64;
/// Timer B 每 tick 的 Z80 周期数（近似）。
const TIMB_CYCLES: u32 = 256;

pub struct Ym2612 {
    /// 寄存器文件：bank0 $21-$B7、bank1 $30-$3F（含 DAC $2A）
    pub regs: [[u8; 0x100]; 2],
    /// Timer A/B 计数器（倒数）
    timer_a: u16,
    timer_b: u8,
    /// 溢出标志（latch：仅 $27 写 load 位清除；status 读不清除）
    ovf_a: bool,
    ovf_b: bool,
    /// 每 tick 递减计数（周期分频）
    ta_div: u32,
    tb_div: u32,
    /// INT 线（timer 溢出且 IRQ 使能时保持）
    int_line: bool,
    /// 68k 侧直写地址锁存（$A04000 addr0 / $A04002 addr1）
    pub latch68k: [u8; 2],
    pub stat: YmStat,
}

#[derive(Default)]
pub struct YmStat {
    pub reg_writes: u64,
    /// 68k 侧数据口写（$A04001/$A04003 路由）计数（P10 观测插桩，不影响语义）。
    pub w68k_writes: u64,
    /// Z80 侧数据口写（$4001/$4003 路由）计数（P10 观测插桩，不影响语义）。
    pub z80_writes: u64,
    /// Timer A 溢出锁存置位次数（false→true 转变计一次；P10 观测插桩）。
    pub ovf_a_count: u64,
    /// Timer B 溢出锁存置位次数（false→true 转变计一次；P10 观测插桩）。
    pub ovf_b_count: u64,
}

impl Default for Ym2612 {
    fn default() -> Self {
        Ym2612 {
            regs: [[0; 0x100]; 2],
            timer_a: 0,
            timer_b: 0,
            ovf_a: false,
            ovf_b: false,
            ta_div: 0,
            tb_div: 0,
            int_line: false,
            latch68k: [0; 2],
            stat: YmStat::default(),
        }
    }
}

impl Ym2612 {
    pub fn new() -> Self {
        Ym2612::default()
    }

    pub fn reset(&mut self) {
        self.regs = [[0; 0x100]; 2];
        self.timer_a = 0;
        self.timer_b = 0;
        self.ovf_a = false;
        self.ovf_b = false;
        self.ta_div = 0;
        self.tb_div = 0;
        self.int_line = false;
        self.latch68k = [0; 2];
        self.stat.reg_writes = 0;
        self.stat.w68k_writes = 0;
        self.stat.z80_writes = 0;
        self.stat.ovf_a_count = 0;
        self.stat.ovf_b_count = 0;
    }

    /// 寄存器写（addr 来自 $4000/$4002 地址口，val 来自 $4001/$4003 数据口）。
    pub fn reg_write(&mut self, bank: usize, addr: u8, val: u8) {
        self.regs[bank & 1][addr as usize] = val;
        self.stat.reg_writes += 1;
        // reg#27 bit0/bit1 = timer load（重载并立即计数）
        // reg#27 bit2 = Timer A IRQ 使能，bit3 = Timer B IRQ 使能
        if bank == 0 && addr == 0x27 {
            // bit0/bit1 = load A/B：重载并清除对应溢出标志（真机语义）
            if val & 0x01 != 0 {
                self.reload_a();
                self.ovf_a = false;
            }
            if val & 0x02 != 0 {
                self.reload_b();
                self.ovf_b = false;
            }
            self.update_int();
        }
    }

    /// 地址口写（$4000/$4002）：锁存寄存器地址。
    /// （addr 锁存由外部总线层维护，此处仅留接口）

    fn reload_a(&mut self) {
        // Timer A 重载值 = reg#24 高 8 位 + reg#25 低 2 位（9-bit 倒数）
        let hi = self.regs[0][0x24] as u16;
        let lo = (self.regs[0][0x25] & 0x03) as u16;
        self.timer_a = (hi << 2) | lo;
    }

    fn reload_b(&mut self) {
        // Timer B 重载值 = reg#26（8-bit）
        self.timer_b = self.regs[0][0x26];
    }

    /// 状态读（$4000 读口）。busy 恒 0；溢出位真实呈现；读不清除溢出标志
    /// （真机语义：标志 latch，由 $27 写 load 位清除）。
    pub fn status_read(&mut self) -> u8 {
        let mut s = 0u8;
        if self.ovf_a {
            s |= YM_STATUS_TIMA_OVF;
        }
        if self.ovf_b {
            s |= YM_STATUS_TIMB_OVF;
        }
        s
    }

    fn update_int(&mut self) {
        let ctl = self.regs[0][0x27];
        // bit2 = Timer A enable/IRQ，bit3 = Timer B enable/IRQ
        let a_irq = ctl & 0x04 != 0;
        let b_irq = ctl & 0x08 != 0;
        self.int_line = (a_irq && self.ovf_a) || (b_irq && self.ovf_b);
    }

    /// 推进计时器（每次 Z80 run 调用，传入消耗的 Z80 周期数）。
    pub fn tick(&mut self, z80_cycles: u32) {
        let ctl = self.regs[0][0x27];
        if ctl & 0x04 != 0 {
            // Timer A enable（bit2）
            self.ta_div += z80_cycles;
            while self.ta_div >= TIMA_CYCLES {
                self.ta_div -= TIMA_CYCLES;
                if self.timer_a > 0 {
                    self.timer_a -= 1;
                    if self.timer_a == 0 {
                        if !self.ovf_a {
                            self.stat.ovf_a_count += 1;
                        }
                        self.ovf_a = true;
                    }
                }
            }
        }
        if ctl & 0x08 != 0 {
            // Timer B enable（bit3）
            self.tb_div += z80_cycles;
            while self.tb_div >= TIMB_CYCLES {
                self.tb_div -= TIMB_CYCLES;
                if self.timer_b > 0 {
                    self.timer_b -= 1;
                    if self.timer_b == 0 {
                        if !self.ovf_b {
                            self.stat.ovf_b_count += 1;
                        }
                        self.ovf_b = true;
                    }
                }
            }
        }
        self.update_int();
    }

    /// Z80 INT 线电平。
    pub fn int_line(&self) -> bool {
        self.int_line
    }

    // ----- P10 观测访问器（只读，不影响语义）-----

    /// Timer A 溢出锁存当前状态。
    pub fn ovf_a_now(&self) -> bool {
        self.ovf_a
    }

    /// Timer B 溢出锁存当前状态。
    pub fn ovf_b_now(&self) -> bool {
        self.ovf_b
    }

    /// Timer A 当前倒数计数值。
    pub fn timer_a_val(&self) -> u16 {
        self.timer_a
    }

    /// Timer B 当前倒数计数值。
    pub fn timer_b_val(&self) -> u8 {
        self.timer_b
    }

    /// Timer A 重载值（reg#24/25 原始写入值，倒数语义）。
    pub fn timer_a_load(&self) -> u16 {
        let hi = self.regs[0][0x24] as u16;
        let lo = (self.regs[0][0x25] & 0x03) as u16;
        (hi << 2) | lo
    }

    /// Timer B 重载值（reg#26 原始写入值）。
    pub fn timer_b_load(&self) -> u8 {
        self.regs[0][0x26]
    }

    /// reg#27 当前值（timer 控制/使能）。
    pub fn timer_ctl(&self) -> u8 {
        self.regs[0][0x27]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 回归：busy 位恒 0（M1 缺陷 2.1 对应，Z80 驱动等待环依赖）。
    #[test]
    fn test_ym_status_busy_clear() {
        let mut y = Ym2612::new();
        y.reg_write(0, 0x27, 0x00);
        assert_eq!(y.status_read() & YM_STATUS_BUSY, 0);
    }

    /// Timer B 溢出 → status bit1 + INT 线（IRQ 使能时）。
    #[test]
    fn test_ym_timer_b_overflow_int() {
        let mut y = Ym2612::new();
        y.reg_write(0, 0x26, 0x01); // Timer B 重载 1
        y.reg_write(0, 0x27, 0x0A); // load B + enable B + IRQ enable B
        // 大量 tick 推进溢出
        for _ in 0..1000 {
            y.tick(256);
        }
        let s = y.status_read();
        assert!(s & YM_STATUS_TIMB_OVF != 0, "timer B 溢出位应置位");
        assert!(y.int_line(), "IRQ 使能下溢出应驱动 INT 线");
        // status 读不清除；$27 写 load 位清除
        let s2 = y.status_read();
        assert!(s2 & YM_STATUS_TIMB_OVF != 0, "读 status 不应清溢出位");
        y.reg_write(0, 0x27, 0x0A); // 重写 load 位 → 清除
        assert_eq!(y.status_read() & YM_STATUS_TIMB_OVF, 0);
        assert!(!y.int_line());
    }

    /// 寄存器写计数（诊断统计）。
    #[test]
    fn test_ym_reg_write_count() {
        let mut y = Ym2612::new();
        y.reg_write(1, 0x30, 0x7F);
        y.reg_write(0, 0x22, 0x08);
        assert_eq!(y.stat.reg_writes, 2);
        assert_eq!(y.regs[1][0x30], 0x7F);
    }
}
