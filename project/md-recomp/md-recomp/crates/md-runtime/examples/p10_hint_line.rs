//! P10 临时探针：逐扫描线 H-int 状态（line, h_counter, reg10, pending, ipl）。
use md_runtime::system::System;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).unwrap();
    let target: u64 = args[2].parse().unwrap();
    let mut sys = System::new(rom);
    for f in 0..=target {
        for line in 0..262u16 {
            sys.run_line();
            let ip = sys.cpu.int_pending;
            if ip.is_some() && f >= target.saturating_sub(2) {
                println!(
                    "e{f} line={line:3} h_counter={} reg10={} pending={:?} ipl={} fire={}",
                    sys.h_counter, sys.vdp.regs[10], ip, sys.cpu.ipl, sys.hint_fire_count
                );
            }
        }
    }
}
