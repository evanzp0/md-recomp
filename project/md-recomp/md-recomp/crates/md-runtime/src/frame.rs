//! 帧哈希（plan-v2 §1.4 / docs/formats/frame-hash.md）。
//! 帧界 = V-int（扫描线 224 入口，ADR-0003）。哈希字段（冻结）：
//!   68000 寄存器 + WRAM、Z80 寄存器+RAM（M1：RAM+bank）、
//!   VDP 寄存器+VRAM+CRAM+VSRAM、YM2612/PSG（M1：全零占位）。
//! 哈希算法：FNV-1a 64（稳定、无依赖）。

use crate::cpu::M68000;
use crate::psg::Psg;
use crate::vdp::Vdp;
use crate::ym2612::Ym2612;
use crate::z80::Z80;

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

pub struct Fnv64(u64);

impl Fnv64 {
    pub fn new() -> Self {
        Fnv64(FNV_OFFSET)
    }

    pub fn update(&mut self, bytes: &[u8]) {
        let mut h = self.0;
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(FNV_PRIME);
        }
        self.0 = h;
    }

    pub fn update_u32(&mut self, v: u32) {
        self.update(&v.to_be_bytes());
    }

    pub fn finish(&self) -> u64 {
        self.0
    }
}

/// 单帧状态哈希记录（v2：新增 hash_z80_regs/hash_ym/hash_psg，
/// hash_z80 升级为含 Z80 全寄存器；见 docs/formats/frame-hash.md）。
#[derive(Debug, Clone)]
pub struct FrameHash {
    pub frame: u64,
    /// 帧界处 68000 PC（诊断）
    pub pc: u32,
    pub hash_cpu: String,
    pub hash_wram: String,
    pub hash_vdp: String,
    pub hash_z80: String,
    pub hash_z80_regs: String,
    pub hash_ym: String,
    pub hash_psg: String,
    pub hash_full: String,
    /// 帧内 68000 执行指令数（诊断）
    pub instr_count: u64,
}

impl FrameHash {
    /// JSONL 行输出（纯 std 手写，无 serde 依赖）。
    pub fn to_json_line(&self) -> String {
        format!(
            "{{\"frame\":{},\"pc\":{},\"hash_cpu\":\"{}\",\"hash_wram\":\"{}\",\"hash_vdp\":\"{}\",\"hash_z80\":\"{}\",\"hash_z80_regs\":\"{}\",\"hash_ym\":\"{}\",\"hash_psg\":\"{}\",\"hash_full\":\"{}\",\"instr_count\":{}}}",
            self.frame,
            self.pc,
            self.hash_cpu,
            self.hash_wram,
            self.hash_vdp,
            self.hash_z80,
            self.hash_z80_regs,
            self.hash_ym,
            self.hash_psg,
            self.hash_full,
            self.instr_count
        )
    }
}

fn hex16(v: u64) -> String {
    format!("{:016x}", v)
}

/// 采集当前帧界状态哈希。
pub fn capture(
    frame: u64,
    cpu: &M68000,
    vdp: &Vdp,
    z80: &Z80,
    ym: &Ym2612,
    psg: &Psg,
    wram: &[u8],
) -> FrameHash {
    let mut hc = Fnv64::new();
    for v in cpu.d.iter().chain(cpu.a.iter()) {
        hc.update_u32(*v);
    }
    hc.update_u32(cpu.pc);
    hc.update_u32(cpu.sr_word() as u32);
    hc.update_u32(cpu.usp);
    hc.update_u32(cpu.ssp);
    let hash_cpu = hc.finish();

    let mut hw = Fnv64::new();
    hw.update(wram);
    let hash_wram = hw.finish();

    let mut hv = Fnv64::new();
    hv.update(&vdp.regs);
    hv.update(&vdp.vram);
    hv.update(&vdp.cram);
    hv.update(&vdp.vsram);
    let hash_vdp = hv.finish();

    let mut hz = Fnv64::new();
    hz.update(&z80.ram);
    hz.update(&z80.bank.to_be_bytes()); // ADR-0034：bank 扩为 9-bit u16
    // v2：全寄存器（主/影 + F + 指针/栈/中断态）
    let mut hzr = Fnv64::new();
    for v in z80.r_main.iter().chain(z80.r_alt.iter()) {
        hzr.update(&[*v]);
    }
    hzr.update(&[z80.f, z80.f_alt]);
    hzr.update(&z80.ix.to_be_bytes());
    hzr.update(&z80.iy.to_be_bytes());
    hzr.update(&z80.sp.to_be_bytes());
    hzr.update(&z80.pc.to_be_bytes());
    hzr.update(&[z80.i, z80.r]);
    hzr.update(&[
        z80.iff1 as u8,
        z80.iff2 as u8,
        z80.im,
        z80.halted as u8,
    ]);
    let hash_z80 = hz.finish();
    let hash_z80_regs = hzr.finish();

    let mut hy = Fnv64::new();
    hy.update(&ym.regs[0]);
    hy.update(&ym.regs[1]);
    let hash_ym = hy.finish();

    let mut hp = Fnv64::new();
    for v in psg.tone.iter() {
        hp.update(&v.to_be_bytes());
    }
    hp.update(&psg.vol);
    hp.update(&[psg.noise_ctrl, psg.noise_vol]);
    let hash_psg = hp.finish();

    let mut h = Fnv64::new();
    h.update(&hash_cpu.to_be_bytes());
    h.update(&hash_wram.to_be_bytes());
    h.update(&hash_vdp.to_be_bytes());
    h.update(&hash_z80.to_be_bytes());
    h.update(&hash_z80_regs.to_be_bytes());
    h.update(&hash_ym.to_be_bytes());
    h.update(&hash_psg.to_be_bytes());

    FrameHash {
        frame,
        pc: cpu.pc,
        hash_cpu: hex16(hash_cpu),
        hash_wram: hex16(hash_wram),
        hash_vdp: hex16(hash_vdp),
        hash_z80: hex16(hash_z80),
        hash_z80_regs: hex16(hash_z80_regs),
        hash_ym: hex16(hash_ym),
        hash_psg: hex16(hash_psg),
        hash_full: hex16(h.finish()),
        instr_count: cpu.instr_count,
    }
}
