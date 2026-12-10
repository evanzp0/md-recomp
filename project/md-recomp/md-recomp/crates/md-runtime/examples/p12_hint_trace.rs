//! P12 诊断：reg#10 写时序 + h_counter 逐行 + H-int 触发计数。
//!
//! 目标：验证 VBlank 入口（行 224）H-int 是否因 h_counter≠0 而漏触发。
//! GPGX 在行 224 的入口 H-int 会执行 $32D6 的 bit7 置位分支 → $F50E bit6
//! → 声音 VM 门控；引擎侧 $F50E 从未出现 bit6。
//!
//! 用法：cargo run -p md-runtime --example p12_hint_trace -- <rom> <frames> <f0> <f1>
use md_runtime::system::{System, SystemTraceEvent, TraceKind};
use std::cell::Cell;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("用法: p12_hint_trace <rom> <frames> <f0> <f1>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let f1: u64 = args[4].parse().unwrap();

    let mut sys = System::new(rom);
    let frame = Rc::new(Cell::new(0u64));
    let line = Rc::new(Cell::new(0u16));
    let last_fire = Cell::new(0u64);
    let fc = frame.clone();
    let lc = line.clone();
    sys.trace = Some(Box::new(move |ev: &SystemTraceEvent| {
        if ev.kind == TraceKind::VdpRegWrite && ev.addr == 10 {
            println!(
                "REG10 f={} l={} val={:#04X}",
                fc.get(),
                lc.get(),
                ev.value
            );
        }
    }));

    for f in 0..frames {
        frame.set(f);
        for l in 0..262u16 {
            line.set(l);
            sys.run_line();
            if f >= f0 && f <= f1 && (200..=230).contains(&l) {
                println!(
                    "LINE f={f} l={l} h_counter={} fire={}",
                    sys.h_counter, sys.hint_fire_count
                );
            }
        }
        if f >= f0 && f <= f1 {
            println!(
                "FRAME f={f} fire_total={} delta={}",
                sys.hint_fire_count,
                sys.hint_fire_count - last_fire.get()
            );
        }
        last_fire.set(sys.hint_fire_count);
    }
}
