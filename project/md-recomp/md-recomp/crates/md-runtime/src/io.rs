//! I/O 与 TMSS：手柄（BizHawk/GPGX 默认 6 键垫空闲态，带 TH 回显）、硬件版本寄存器。
//! 依据 docs/recon-report.md：
//!   $A10008 = 硬件版本字节（TMSS 版本，返回 0x00 → 头部 TST.L 走
//!   $A1000C 分支 → $A1000C = 0xFF → 直达 0x28C 真实初始化）。
//! 手柄协议（P3-GATE-001 对拍 GPGX 定标）：
//!   端口数据寄存器（$A10001/$A10003/$A10005）与控制寄存器
//!   （$A10007/$A10009/$A1000B）均以 bit6 携带 TH。6 键垫空闲态：
//!   TH=1 读 $7F（TH 回显 + C/B/R/L/D/U 全高）；TH=0 读 $37
//!   （TH 回显 0 + S/A 高 + bit2=1 —— 6 键垫在 TH=0 时的判别位，
//!   3 键垫该位为 0；本 ROM 的 $2514 手柄状态机依赖 bit2 区分
//!   6 键垫（d2=$D 分支）与无垫/3 键（清零分支），见 oracle 报告
//!   §10 根因九：$F700-$F7FF 垫结构初始化全部来自该分支）。
//!   按键状态由宿主注入时再扩展（M2.6）。

pub struct Io {
    /// TH 当前状态（由 ctrl 寄存器写入 bit6 决定）
    th: [bool; 3],
    /// 方向寄存器（$A10007/09/0B）
    pub ctrl: [u8; 3],
    /// 串行 tx/rx/sctrl（$A10009/$A1000B/$A1000D 区域存储）
    pub serial: [u8; 4],
}

impl Io {
    pub fn new() -> Self {
        Io {
            th: [true; 3],
            ctrl: [0xFF; 3],
            serial: [0xFF; 4],
        }
    }

    pub fn read8(&mut self, addr: u32) -> u8 {
        let a = addr & 0x1F;

        match a {
            // $A10000：版本字节（0x00 = 非 TMSS 行为路径，见侦察报告 §3）
            0x00 => 0x00,
            0x01 => self.pad_read(0),
            0x03 => self.pad_read(1),
            0x05 => self.pad_read(2),
            0x07 => self.ctrl[0],
            0x09 => self.ctrl[1],
            0x0B => self.ctrl[2],
            0x0C => 0xFF, // $A1000C：串行 sctrl 空闲读值（驱动入口分支判定）
            0x0D => self.serial[0],
            0x0E => self.serial[1],
            0x0F => self.serial[2],
            0x10 => self.serial[3],
            _ => 0xFF,
        }
    }

    pub fn write8(&mut self, addr: u32, val: u8) {
        let a = addr & 0x1F;

        match a {
            0x07 => {
                self.ctrl[0] = val;
                self.th[0] = val & 0x40 != 0;
            }
            0x09 => {
                self.ctrl[1] = val;
                self.th[1] = val & 0x40 != 0;
            }
            0x0B => {
                self.ctrl[2] = val;
                self.th[2] = val & 0x40 != 0;
            }
            // 数据寄存器直写（游戏惯例：$A10003/$A10005 直写 TH 切相，
            // 本 ROM $2514 即以此轮询 —— bit6 = TH）。
            0x01 => self.th[0] = val & 0x40 != 0,
            0x03 => self.th[1] = val & 0x40 != 0,
            0x05 => self.th[2] = val & 0x40 != 0,
            0x0D => self.serial[0] = val,
            0x0E => self.serial[1] = val,
            0x0F => self.serial[2] = val,
            0x10 => self.serial[3] = val,
            _ => {}
        }
    }

    /// 手柄读（3 键垫空闲态，GPGX 对拍定标，P3-GATE-001）：
    ///   TH=1 → $7F：bit6=TH 回显，C/B/R/L/D/U 全 1（未按）。
    ///   TH=0 → $33：bit6=0（TH 回显），S/A=1，bit3/bit2=0（TH=0 相
    ///           固定 0 线），D/U=1。$2C1E 分类器判据（实测反推）：
    ///           d2.1 仅当 d1.b3=0 且 d1.b2=0 时为 0，d2=$D 要求
    ///           TH=0 读值 bit3/bit2 双 0 —— 3 键垫 $33 满足，
    ///           6 键垫 $37（bit2=1）与无垫 $3F（bit3=1）均判为
    ///           $25BE 清零分支（与 GPGX f8 行为矛盾，已排除）。
    fn pad_read(&self, p: usize) -> u8 {
        if self.th[p] {
            0x7F
        } else {
            0x33
        }
    }
}

/// TMSS：$A14000 写 'SEGA' 解锁 VDP。版本字节 0 时 TMSS 不激活。
#[derive(Default)]
pub struct Tmss {
    pub unlocked: bool,
    pub version: u8,
}

impl Tmss {
    pub fn new() -> Self {
        Tmss {
            unlocked: false,
            version: 0,
        }
    }
}
