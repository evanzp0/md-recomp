//! P10 临时探针：WRAM 写监视 $F500-$F51F 区（H-int 状态机变量）。
use md_runtime::system::{System, SystemTraceEvent, TraceKind};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).unwrap();
    let frames: u64 = args[2].parse().unwrap();
    let mut sys = System::new(rom);
    sys.wram_watch = Some((0xF500, 0xF51F));
    sys.trace = Some(Box::new(|ev: &SystemTraceEvent| {
        if ev.kind == TraceKind::WramWrite {
            println!("W {:04X}={:02X} pc={:06X}", ev.addr, ev.value, ev.pc);
        }
    }));
    for f in 0..frames {
        if f == 731 { println!("--- 731 帧分界 ---"); }
        if f == 770 { break; }
        sys.run_frame();
    }
}
