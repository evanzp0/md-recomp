//! P17 诊断：帧界快照（对齐 GPGX v12 frames.csv VE/VS 口径）。
//!
//! 每帧帧界（V-int 行末）输出：$1F2A/$1F2B 字（ ready_1f2a 口径 = word
//! at $1F2A little-endian：ram[1F2A] | ram[1F2B]<<8）、F50E/F516、Z80 PC、
//! bank、halted、 YM 写计数。用于 ready 心跳对拍（P11 §6 口径）与
//! 帧级状态对拍。
//!
//! 用法: p17_frames_probe <rom> <frames> <out_csv>
use md_runtime::system::System;
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p17_frames_probe <rom> <frames> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let out = &args[3];

    let mut sys = System::new(rom);
    let mut w = BufWriter::new(File::create(out).unwrap());
    writeln!(
        w,
        "frame,phase,f1f2a,f1f2b,ready_1f2a,f50e,f516,f510,f512,f500,f513,z80_pc,z80_bank,halted,ym_w68k,ym_wz80"
    )
    .unwrap();

    for f in 0..frames {
        sys.run_frame();
        let a = sys.z80.ram[0x1F2A];
        let b = sys.z80.ram[0x1F2B];
        let word = ((a as u16) << 8) | (b as u16); // 大端组合（对齐 v7/v12 口径: ready_1f2a = ($1F2A<<8)|$1F2B）
        // VE/VS 两行输出（对齐 v12 frames.csv 双相位结构；值相同）
        for phase in ["VE", "VS"] {
            writeln!(
                w,
                "{},{},{:02X},{:02X},{:04X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:04X},{},{},{},{}",
                f,
                phase,
                a,
                b,
                word,
                sys.wram[0xF50E],
                sys.wram[0xF516],
                sys.wram[0xF510],
                sys.wram[0xF512],
                sys.wram[0xF500],
                sys.wram[0xF513],
                sys.z80.pc,
                sys.z80.bank,
                sys.z80.halted as u8,
                sys.ym.stat.w68k_writes,
                sys.ym.stat.z80_writes,
            )
            .unwrap();
        }
    }
    w.flush().unwrap();
    eprintln!("p17_frames_probe 完成 → {out}");
}
