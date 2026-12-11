//! P13 诊断：声音 VM 层 WRAM 变量写者追踪（$F500-$F51F + $F6D0-$F6DF）。
//!
//! 背景（P12→P13）：$F50E bit6（声音 VM 门控）在引擎侧从未置位；P12 定位
//! 到 H-int 相位。P13 静态反汇编发现真正的使能链：
//!   $3054（帧例程每帧调用）→ bsr $3090（VM 状态分发，按 $F512）→
//!   btst #4,$F6D1 → $F50F = $F6D1 bit4（VM 使能）→ $307C tst $F50F。
//! VM 状态 $F512=2（$313E）每帧写 reg#10=0x09（$315E）并 btst #6,$F50E。
//! 本探针监视：$F500-$F51F（VM 状态区）+ $F6D0-$F6DF（VDP 影子/标志区）
//! 的全部 68k 写（带写者 PC），以及 V-int 事件 —— 用于对拍 GPGX 观测：
//!   GPGX f743 span 内 $F512→0002；f745 span 起点 $F510=0004、$F50E=C0。
//!
//! 用法：cargo run -p md-runtime --example p13_vm_writer_trace --
//!       <rom> <frames> <f0> <f1>
use md_runtime::system::{System, SystemTraceEvent, TraceKind};
use std::cell::Cell;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("用法: p13_vm_writer_trace <rom> <frames> <f0> <f1>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let f1: u64 = args[4].parse().unwrap();

    let mut sys = System::new(rom);
    sys.wram_watch = Some((0xF500, 0xF6FF));
    let frame = Rc::new(Cell::new(0u64));
    let line = Rc::new(Cell::new(0u16));
    let fc = frame.clone();
    let lc = line.clone();
    sys.trace = Some(Box::new(move |ev: &SystemTraceEvent| {
        if ev.kind == TraceKind::WramWrite {
            let a = ev.addr;
            // 只保留 VM 状态区 + VDP 影子区，避免 $F700 区噪音
            let keep = (0xF500..=0xF51F).contains(&a) || (0xF6D0..=0xF6DF).contains(&a);
            if keep {
                println!(
                    "W f={} l={} pc={:06X} ${:04X}={:02X}",
                    fc.get(),
                    lc.get(),
                    ev.pc,
                    a,
                    ev.value
                );
            }
        } else if ev.kind == TraceKind::Vint {
            println!("VINT f={} l={}", fc.get(), lc.get());
        }
    }));

    for f in 0..frames {
        frame.set(f);
        for l in 0..262u16 {
            line.set(l);
            sys.run_line();
        }
        if f >= f0 && f <= f1 {
            // 帧末快照（帧界 = V-int 行末；此处为行 261 末，下一 V-int 前）
            let b = |i: u32| sys.wram[i as usize];
            println!(
                "SNAP f={} F50E={:02X} F50F={:02X} F510={:04X} F512={:04X} F514={:04X} F516={:04X} F500={:02X} F6D0={:04X} F6D2={:04X}",
                f,
                b(0xF50E),
                b(0xF50F),
                ((b(0xF510) as u16) << 8) | b(0xF511) as u16,
                ((b(0xF512) as u16) << 8) | b(0xF513) as u16,
                ((b(0xF514) as u16) << 8) | b(0xF515) as u16,
                ((b(0xF516) as u16) << 8) | b(0xF517) as u16,
                b(0xF500),
                ((b(0xF6D0) as u16) << 8) | b(0xF6D1) as u16,
                ((b(0xF6D2) as u16) << 8) | b(0xF6D3) as u16,
            );
        }
    }
}
