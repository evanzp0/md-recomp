//! 快速诊断：dump 每帧界的关键寄存器（A0/A1/A5/A7/PC）。
use md_runtime::system::System;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let mut sys = System::new(rom);
    for _ in 0..frames {
        sys.run_frame();
        println!(
            "f={:04} pc={:06X} A0={:08X} A1={:08X} A5={:08X} A7={:08X} D0={:08X}",
            sys.frame, sys.cpu.pc, sys.cpu.a[0], sys.cpu.a[1], sys.cpu.a[5], sys.cpu.a[7], sys.cpu.d[0]
        );
    }
}
