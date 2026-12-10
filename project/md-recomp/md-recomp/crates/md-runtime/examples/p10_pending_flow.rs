//! P10 临时探针：逐线 int_pending 转变流（帧 749-752）。
use md_runtime::system::System;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).unwrap();
    let frames: u64 = args[2].parse().unwrap();
    let mut sys = System::new(rom);
    for f in 0..frames {
        let mut prev = sys.cpu.int_pending;
        let mut prev_d = sys.hint_pending_deferred;
        for line in 0..262u16 {
            sys.run_line();
            let cur = sys.cpu.int_pending;
            let d = sys.hint_pending_deferred;
            if f >= 749 && (cur != prev || d != prev_d) {
                println!(
                    "e{f} line={line:3} pending {prev:?}->{cur:?} deferred={d} ipl={} pc={:06X} reg10={} F516={} fire={}",
                    sys.cpu.ipl, sys.cpu.pc, sys.vdp.regs[10],
                    sys.wram[0xF516] as u16 | ((sys.wram[0xF517] as u16) << 8), sys.hint_fire_count
                );
            }
            prev = cur;
            prev_d = d;
        }
    }
}
