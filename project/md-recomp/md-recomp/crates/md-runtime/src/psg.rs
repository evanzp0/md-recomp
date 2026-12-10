//! PSG（SN76489）锁存模型（P2：寄存器级；合成在 Phase 2.4 波形比对前实现）。
//!
//! 写口：Z80 $7F11-$7F1F（Genesis PSG 内存映射写）。
//! bit7=1：新锁存（通道 = v>>5 & 3，类型 = v>>4 & 1）并写入低 4 位数据；
//! bit7=0：更新当前锁存通道的低 4/6 位数据（tone 低 4 位 / vol 低 4 位）。

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PsgLatch {
    #[default]
    Tone0,
    Tone1,
    Tone2,
    Tone3,
    Vol0,
    Vol1,
    Vol2,
    Vol3,
    Noise,
}

#[derive(Default)]
pub struct Psg {
    /// 3 个音调通道 10-bit 周期（第 4 通道由 noise 占用，tone3 无效）
    pub tone: [u16; 3],
    /// 4 通道音量（4-bit，0xF = 静音）
    pub vol: [u8; 4],
    /// 噪声控制（2-bit 模式 + 1-bit 音源）
    pub noise_ctrl: u8,
    /// 噪声音量
    pub noise_vol: u8,
    latch: PsgLatch,
    pub stat: PsgStat,
}

#[derive(Default)]
pub struct PsgStat {
    pub reg_writes: u64,
}

impl Psg {
    pub fn new() -> Self {
        Psg::default()
    }

    pub fn reset(&mut self) {
        *self = Psg::default();
    }

    pub fn write(&mut self, val: u8) {
        self.stat.reg_writes += 1;
        if val & 0x80 != 0 {
            let ch = ((val >> 5) & 3) as usize;
            let kind = (val >> 4) & 1;
            match (ch, kind) {
                (n, 0) if n < 3 => self.latch = [PsgLatch::Tone0, PsgLatch::Tone1, PsgLatch::Tone2][n],
                (3, 0) => self.latch = PsgLatch::Noise,
                (_, 1) => {
                    self.latch = [PsgLatch::Vol0, PsgLatch::Vol1, PsgLatch::Vol2, PsgLatch::Vol3][ch]
                }
                _ => {}
            }
            // 首数据 = 低 4 位
            self.write_data(val & 0x0F, true);
        } else {
            self.write_data(val & 0x7F, false);
        }
    }

    fn write_data(&mut self, d: u8, first: bool) {
        match self.latch {
            PsgLatch::Tone0 | PsgLatch::Tone1 | PsgLatch::Tone2 => {
                let ch = self.latch as usize;
                if first {
                    self.tone[ch] = (self.tone[ch] & 0x3F0) | d as u16;
                } else {
                    self.tone[ch] = (self.tone[ch] & 0x00F) | ((d as u16 & 0x3F) << 4);
                }
            }
            PsgLatch::Tone3 => {} // 无效锁存（第 4 音调通道不存在）
            PsgLatch::Vol0 | PsgLatch::Vol1 | PsgLatch::Vol2 => {
                let ch = (self.latch as usize) - PsgLatch::Vol0 as usize;
                self.vol[ch] = d & 0x0F;
            }
            PsgLatch::Vol3 => self.noise_vol = d & 0x0F,
            PsgLatch::Noise => {
                if first {
                    self.noise_ctrl = d & 0x07;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 锁存序列：音调通道周期 10-bit 组装。
    #[test]
    fn test_psg_tone_latch() {
        let mut p = Psg::new();
        p.write(0x81); // ch0 tone, latch type=0, 低 4 位=1
        p.write(0x03); // 数据 0x03 → 高 6 位=3 → tone0 = 0x031
        assert_eq!(p.tone[0], 0x031);
    }

    /// 音量写：bit7=1 选通道 + 数据；bit7=0 更新。
    #[test]
    fn test_psg_volume() {
        let mut p = Psg::new();
        p.write(0xFF); // ch3 vol latch (bits6-5=11, bit4=1), data=F
        assert_eq!(p.noise_vol, 0x0F);
        p.write(0x07); // 数据 7 → vol=7
        assert_eq!(p.noise_vol, 0x07);
    }

    /// 噪声锁存。
    #[test]
    fn test_psg_noise() {
        let mut p = Psg::new();
        p.write(0xE4); // noise latch, ctrl=4
        assert_eq!(p.noise_ctrl, 0x04);
        assert_eq!(p.stat.reg_writes, 1);
    }
}
