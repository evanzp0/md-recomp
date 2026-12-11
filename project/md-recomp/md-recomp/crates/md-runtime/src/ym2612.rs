//! YM2612 寄存器模型（P2：寄存器级，不含波形合成；ADR-0006）。
//!
//! 证据（Z80 驱动 ROM 0x393FE 起静态解码，见 docs/task-contract-P2-Z80.md）：
//! YM2612 内存映射于 Z80 $4000-$4003（$4000 addr0 / $4001 data0 /
//! $4002 addr1 / $4003 data1）。
//!
//! busy 位（bit7）：按 GPGX MAME OPN2 模型（ADR-0037）——**数据口写**
//! （$4001/$4003 / $A04001/$A04003）后 busy 保持 32 个 YM 采样周期。
//! GPGX sound.c：`fm_cycles_busy = (((cycles + 41) / 42) + 32) * 42`
//! （主时钟周期，YM2612_CLOCK_RATIO = 7*6 = 42）；1 68k 周期 = 7 主时钟
//! → busy 窗口 = 32*42/7 = **192 个 68k 周期**，向上取整到 6 周期边界。
//! 地址口写不置 busy（GPGX 同：`if (a & 1)` 才设 busy）。busy 只影响状态读，
//! 不影响寄存器/timer 语义。Timer A/B 计数率取近似常数（ADR-0015）。

pub const YM_STATUS_BUSY: u8 = 0x80;
pub const YM_STATUS_TIMA_OVF: u8 = 0x01;
pub const YM_STATUS_TIMB_OVF: u8 = 0x02;

/// busy 窗口长度（68k 周期）：32 个 YM 采样周期 × 42 主时钟 / 7。
pub const YM_BUSY_68K_CYCLES: u64 = 192;
/// GPGX YM2612 采样周期 = 42 主时钟 = 6 个 68k 周期。
const YM_CLOCK_RATIO_68K: u64 = 6;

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
    /// busy 窗口结束时刻（68k 周期计数；0 = 不忙）。数据口写时更新。
    busy_until: u64,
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
            busy_until: 0,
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
        self.busy_until = 0;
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

    /// 状态读（$4000 读口）：溢出位真实呈现；读不清除溢出标志
    /// （真机语义：标志 latch，由 $27 写 load 位清除）。
    /// 注意：此方法不含 busy 位（供 Z80 侧无时戳调用）；68k 侧读用
    /// [`status_read_at`] 带 68k 周期时戳。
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

    /// 数据口写后置 busy（ADR-0037，GPGX MAME OPN2 模型）。
    ///
    /// `now` = 写入时刻的 68k 周期计数（system 总周期 + 行内周期）。
    /// GPGX: `fm_cycles_busy = (((cycles + 41) / 42) + 32) * 42`（主时钟），
    /// 换算为 68k 周期 = 向上取整到 6 周期边界 + 32*6 = 192。
    pub fn note_data_write(&mut self, now: u64) {
        self.busy_until = ((now + YM_CLOCK_RATIO_68K - 1) / YM_CLOCK_RATIO_68K + 32)
            * YM_CLOCK_RATIO_68K;
    }

    /// 带时戳状态读（68k 侧 $A04000/$A04002 读）：busy 位按
    /// `now < busy_until` 呈现（ADR-0037）。
    pub fn status_read_at(&self, now: u64) -> u8 {
        let mut s = 0u8;
        if self.ovf_a {
            s |= YM_STATUS_TIMA_OVF;
        }
        if self.ovf_b {
            s |= YM_STATUS_TIMB_OVF;
        }
        if now < self.busy_until {
            s |= YM_STATUS_BUSY;
        }
        s
    }

    /// busy 窗口结束时刻（诊断/测试用）。
    pub fn busy_until(&self) -> u64 {
        self.busy_until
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

    /// 回归（ADR-0037）：数据口写后 busy 置位 192 个 68k 周期，
    /// 地址口写不置 busy；窗口结束后 busy 清除。
    #[test]
    fn test_ym_status_busy_window() {
        let mut y = Ym2612::new();
        // 初始不忙
        assert_eq!(y.status_read_at(0) & YM_STATUS_BUSY, 0);
        // 数据口写 @100 → busy 至少到 100+192
        y.note_data_write(100);
        assert!(y.status_read_at(100) & YM_STATUS_BUSY != 0);
        assert!(y.status_read_at(291) & YM_STATUS_BUSY != 0);
        // 边界：GPGX 公式 ((100+5)/6+32)*6 = (17+32)*6 = 294
        assert_eq!(y.busy_until(), 294);
        assert!(y.status_read_at(293) & YM_STATUS_BUSY != 0);
        assert_eq!(y.status_read_at(294) & YM_STATUS_BUSY, 0);
        // Z80 侧无时戳读不含 busy（供驱动侧使用）
        assert_eq!(y.status_read() & YM_STATUS_BUSY, 0);
        // 数据口写刷新窗口（取整边界）
        y.note_data_write(295);
        assert_eq!(y.busy_until(), ((295 + 5) / 6 + 32) * 6);
        // reset 清除
        y.reset();
        assert_eq!(y.busy_until(), 0);
        assert_eq!(y.status_read_at(0) & YM_STATUS_BUSY, 0);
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
