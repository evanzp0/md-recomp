//! P9 诊断：引擎 Z80 RAM 快照导出（与 GPGX P2/v6 时代快照逐字节对拍）。
//!
//! 用法：cargo run -p md-runtime --example p9_z80_dump -- <rom> <f_target> <out.bin>
//! 在第 f_target 帧帧界（run_frame 返回）导出 8KB Z80 RAM。
use md_runtime::system::System;
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p9_z80_dump <rom> <f_target> <out.bin>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let target: u64 = args[2].parse().unwrap();
    let out = &args[3];

    let mut sys = System::new(rom);
    for f in 0..=target {
        sys.run_frame();
    }
    fs::write(out, &sys.z80.ram).expect("写失败");
    println!("完成: Z80 RAM @e{target:04} -> {out}（sum={}）", sys.z80.ram.iter().map(|&b| b as u64).sum::<u64>());
}
