//! P19a 诊断：引导期（f11-f733/f743）里程碑对齐探针。
//!
//! 对齐 v15 frames.csv 的 WRAM 观测列（f500/f501/f502/f504/f506/f50e/
//! f510/f512/f513/f516）+ YM 写计数 + Z80 状态，用于引擎 vs GPGX 引导期
//! 分段漂移定位（P19 任务 5，时钟漂移归因）。
//!
//! 用法: p19_intro_probe <rom> <frames> <out_csv>
use md_runtime::system::System;
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p19_intro_probe <rom> <frames> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let out = &args[3];

    let mut sys = System::new(rom);
    let mut w = BufWriter::new(File::create(out).unwrap());
    writeln!(
        w,
        "frame,f500,f501,f502,f504,f506,f50e,f50f,f510,f512,f513,f514,f516,ym_w68k,ym_wz80,z80_pc,z80_bank"
    )
    .unwrap();

    for f in 0..frames {
        sys.run_frame();
        writeln!(
            w,
            "{},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{},{},{:04X},{}",
            f,
            sys.wram[0xF500],
            sys.wram[0xF501],
            sys.wram[0xF502],
            sys.wram[0xF504],
            sys.wram[0xF506],
            sys.wram[0xF50E],
            sys.wram[0xF50F],
            sys.wram[0xF510],
            sys.wram[0xF512],
            sys.wram[0xF513],
            sys.wram[0xF514],
            sys.wram[0xF516],
            sys.ym.stat.w68k_writes,
            sys.ym.stat.z80_writes,
            sys.z80.pc,
            sys.z80.bank,
        )
        .unwrap();
    }
    w.flush().unwrap();
    eprintln!("p19_intro_probe 完成 → {out}");
}
