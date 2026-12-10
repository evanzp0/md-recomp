//! P12 诊断：$F50E/$F510/$F512 逐行变化追踪（声音 VM 门控位）。
//!
//! 目标：GPGX v9 在 f745 的 VS/VE 采样 $F50E=C0（bit6+bit7）、$F510=0004、
//! $F512=0002；引擎同窗口 $F50E=00、$F510/$F512=00。逐行记录引擎侧
//! $F50E 变化点（frame,line,值），确认 bit6 是否曾在帧内被置位/清除。
//!
//! 用法：cargo run -p md-runtime --example p12_f50e_trace --
//!       <rom> <frames> <f0> <f1> <out_csv>
use md_runtime::system::System;
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p12_f50e_trace <rom> <frames> <f0> <f1> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let f1: u64 = args[4].parse().unwrap();
    let out = &args[5];

    let mut sys = System::new(rom);
    let mut w = BufWriter::new(File::create(out).unwrap());
    writeln!(w, "frame,line,f50e,f510,f512,f516h,f516l").unwrap();

    let mut last: Option<(u8, u8, u8, u8, u8)> = None;
    for f in 0..frames {
        for line in 0..262u16 {
            sys.run_line();
            if f < f0 || f > f1 {
                continue;
            }
            let cur = (
                sys.wram[0xF50E],
                sys.wram[0xF510],
                sys.wram[0xF512],
                sys.wram[0xF516],
                sys.wram[0xF517],
            );
            if Some(cur) != last {
                writeln!(
                    w,
                    "{},{},{:02X},{:02X},{:02X},{:02X},{:02X}",
                    f, line, cur.0, cur.1, cur.2, cur.3, cur.4
                )
                .unwrap();
                last = Some(cur);
            }
        }
    }
    w.flush().unwrap();
    println!("p12_f50e_trace 完成 → {out}");
}
