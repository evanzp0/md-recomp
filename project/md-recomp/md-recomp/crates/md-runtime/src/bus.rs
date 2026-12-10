//! 总线抽象：68000 地址空间映射与读写接口。
//!
//! 地址映射（ADR-0001：ROM 区写操作为忽略写 + 地址推进；
//! 24 位地址掩码 — 入口 SP=0xFFFFFF00 依赖模 16MB 行为）：
//!
//! | 区间                 | 设备                     |
//! |----------------------|--------------------------|
//! | $000000-$2FFFFF      | Cartridge ROM (3MB)      |
//! | $A00000-$A0FFFF      | Z80 RAM/控制（镜像至 $BFFFFF） |
//! | $A10000-$A1FFFF      | I/O（手柄、版本、TMSS）  |
//! | $C00000-$DFFFFF      | VDP（镜像）              |
//! | $E00000-$FFFFFF      | Work RAM 64KB（镜像）    |
//! | 其余                 | 未映射（读 $FF，写忽略） |

/// 总线读写接口。CPU 通过它访问所有设备。
pub trait Bus {
    /// 读一个字节（24 位地址已由调用方掩码，实现方仍可自行掩码）。
    fn read8(&mut self, addr: u32) -> u8;
    /// 写一个字节。
    fn write8(&mut self, addr: u32, val: u8);
}

/// 总线访问辅助：按字/长字读写（68000 大端）。
pub struct BusAccess;

impl BusAccess {
    /// 地址掩码到 24 位。
    #[inline(always)]
    pub fn mask(addr: u32) -> u32 {
        addr & 0x00FF_FFFF
    }

    #[inline]
    pub fn read8<B: Bus + ?Sized>(bus: &mut B, addr: u32) -> u8 {
        bus.read8(Self::mask(addr))
    }

    #[inline]
    pub fn write8<B: Bus + ?Sized>(bus: &mut B, addr: u32, val: u8) {
        bus.write8(Self::mask(addr), val);
    }

    #[inline]
    pub fn read16<B: Bus + ?Sized>(bus: &mut B, addr: u32) -> u16 {
        let a = Self::mask(addr);
        let hi = bus.read8(a) as u16;
        let lo = bus.read8(a ^ 1) as u16;
        (hi << 8) | lo
    }

    #[inline]
    pub fn read32<B: Bus + ?Sized>(bus: &mut B, addr: u32) -> u32 {
        let a = Self::mask(addr);
        let b0 = bus.read8(a) as u32;
        let b1 = bus.read8(a.wrapping_add(1)) as u32;
        let b2 = bus.read8(a.wrapping_add(2)) as u32;
        let b3 = bus.read8(a.wrapping_add(3)) as u32;
        (b0 << 24) | (b1 << 16) | (b2 << 8) | b3
    }

    #[inline]
    pub fn write16<B: Bus + ?Sized>(bus: &mut B, addr: u32, val: u16) {
        let a = Self::mask(addr);
        bus.write8(a, (val >> 8) as u8);
        bus.write8(a ^ 1, val as u8);
    }

    #[inline]
    pub fn write32<B: Bus + ?Sized>(bus: &mut B, addr: u32, val: u32) {
        let a = Self::mask(addr);
        bus.write8(a, (val >> 24) as u8);
        bus.write8(a.wrapping_add(1), (val >> 16) as u8);
        bus.write8(a.wrapping_add(2), (val >> 8) as u8);
        bus.write8(a.wrapping_add(3), val as u8);
    }
}
