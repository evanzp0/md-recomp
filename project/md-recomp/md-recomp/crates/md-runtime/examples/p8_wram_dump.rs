//! P8 诊断：多帧 WRAM 快照导出（与 GPGX v4 task dump $FFF500-$FFFA50 对拍）。
//!
//! 用法：cargo run -p md-runtime --example p8_wram_dump -- <rom> <f_from> <f_to> <out_prefix>
//! 在每个目标帧的帧界（run_frame 返回 = V-int 行末）导出 WRAM 全量 64KB。
use md_runtime::system::System;
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("用法: p8_wram_dump <rom> <f_from> <f_to> <out_prefix>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let f_from: u64 = args[2].parse().unwrap();
    let f_to: u64 = args[3].parse().unwrap();
    let prefix = &args[4];

    let mut sys = System::new(rom);
    for f in 0..=f_to {
        sys.run_frame();
        if f >= f_from {
            fs::write(format!("{prefix}_wram_e{f:04}.bin"), &sys.wram).expect("写失败");
        }
    }
    println!("完成: 帧 {f_from}..{f_to} -> {prefix}_wram_e*.bin");
}
