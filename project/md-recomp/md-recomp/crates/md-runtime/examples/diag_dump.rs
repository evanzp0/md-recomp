//! 临时诊断 example：跑 N 帧后导出 md-game 引擎的 Z80 RAM / WRAM 快照，
//! 与 BizHawk GPGX 侧 md_diag_*_fXXXX.bin 快照做逐字节对拍。
//!
//! 用法：cargo run -p md-runtime --example diag_dump -- <rom> <frames> <out_prefix>
use md_runtime::system::System;
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: diag_dump <rom> <frames> <out_prefix>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().expect("frames 需为数字");
    let prefix = &args[3];

    let mut sys = System::new(rom);
    sys.run_frames(frames);

    fs::write(format!("{prefix}_z80_f{frames:04}.bin"), &sys.z80.ram).expect("写 z80 失败");
    fs::write(format!("{prefix}_wram_f{frames:04}.bin"), &sys.wram).expect("写 wram 失败");

    let nonzero = sys.z80.ram.iter().filter(|&&b| b != 0).count();
    let sum: u64 = sys.z80.ram.iter().map(|&b| b as u64).sum();
    println!(
        "md-game 引擎 f{frames}: Z80RAM nonzero={nonzero} bytesum={sum} pc={:04X} instr={} busreq={}",
        sys.z80.pc, sys.z80.instr_count, sys.z80.busreq
    );
    let r16be = |m: &[u8], o: usize| ((m[o] as u16) << 8) | m[o + 1] as u16;
    println!(
        "  oracle 值: 1F2A={:04X} FFF807={:04X} FFF512={:04X} FFF510={:04X} FFF563={:04X}",
        r16be(&sys.z80.ram, 0x1F2A),
        r16be(&sys.wram, 0xF807),
        r16be(&sys.wram, 0xF512),
        r16be(&sys.wram, 0xF510),
        r16be(&sys.wram, 0xF563)
    );
    // 装配状态机关键标志（GPGX 快照同列）
    println!(
        "  状态机: F50E={:02X} F50F={:02X} F500={:02X} F514={:04X} F530={:04X} F540={:04X} F54E={:02X} F552={:04X} | VDP reg#1={:02X} reg#0={:02X}",
        sys.wram[0xF50E],
        sys.wram[0xF50F],
        sys.wram[0xF500],
        r16be(&sys.wram, 0xF514),
        r16be(&sys.wram, 0xF530),
        r16be(&sys.wram, 0xF540),
        sys.wram[0xF54E],
        r16be(&sys.wram, 0xF552),
        sys.vdp.regs[1],
        sys.vdp.regs[0]
    );
}
