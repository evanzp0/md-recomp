//! P15 诊断：声音通道块（$F840-$FA10）逐行快照 + 驱动调用点。
//!
//! 目标：钉死"大编程命令"为何在引擎的 V-int 链外（第二次驱动调用）才
//! 进入处理。逐行记录 PC 与声音通道块原始字节（倒计数 $0E、命令流
//! 指针 $04-$07 等），离线比对 GPGX v11 的通道行为。
//!
//! 用法：cargo run -p md-runtime --example p15_channel_probe --
//!       <rom> <frames> <f0> <f1> <out_csv>
use md_runtime::system::System;
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p15_channel_probe <rom> <frames> <f0> <f1> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let f1: u64 = args[4].parse().unwrap();
    let out = &args[5];

    let mut sys = System::new(rom);
    let mut w = BufWriter::new(File::create(out).unwrap());
    writeln!(w, "frame,line,pc,block,z80_cursor").unwrap();

    for f in 0..frames {
        for line in 0..262u16 {
            sys.run_line();
            if f < f0 || f > f1 {
                continue;
            }
            let mut hex = String::with_capacity(0x1C0 * 2);
            for b in &sys.wram[0xF840..0xFA00] {
                hex.push_str(&format!("{b:02X}"));
            }
            let z80 = (0x1FE2..=0x1FEA)
                .map(|i| format!("{:02X}", sys.z80.ram[i]))
                .collect::<Vec<_>>()
                .join("");
            writeln!(w, "{},{},{:06X},{},{}", f, line, sys.cpu.pc, hex, z80).unwrap();
        }
    }
    w.flush().unwrap();
    println!("p15_channel_probe 完成 → {out}");
}
