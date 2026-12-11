//! P16 诊断：引导期 VDP reg 写观测（reg#0/#1/#10/#23 与 DMA 触发）。
//! 用法: p16_boot_regs <rom> <frames>
use md_runtime::system::{System, TraceKind};
use std::cell::Cell;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let mut sys = System::new(rom);
    let cf = Rc::new(Cell::new(0u64));
    {
        let cf = Rc::clone(&cf);
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::VdpRegWrite {
                let reg = ev.addr;
                if reg <= 1 || reg == 10 || reg == 23 {
                    println!(
                        "f{} reg#{} = {:02X}",
                        cf.get(),
                        reg,
                        ev.value
                    );
                }
            }
            if ev.kind == TraceKind::DmaStart {
                println!("f{} DMA stall={}", cf.get(), ev.value);
            }
        }));
    }
    for f in 0..frames {
        cf.set(f);
        for _ in 0..262u16 {
            sys.run_line();
        }
        if f < 8 {
            println!(
                "f{} 末态: r0={:02X} r1={:02X} r10={:02X} r23={:02X} fires={} dma_stall_now={}",
                f, sys.vdp.regs[0], sys.vdp.regs[1], sys.vdp.regs[10],
                sys.vdp.regs[23], sys.hint_fire_count, sys.vdp.dma_stall_pending
            );
        }
    }
    println!(
        "总: fires={} gate_hit={} blocked={} stall累计=无",
        sys.hint_fire_count, sys.hint_gate_hit, sys.hint_gate_blocked
    );
}
