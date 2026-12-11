//! P16 诊断：引擎 H-int 触发行为观测。
//!
//! 跑 0..frames 帧，逐帧输出：
//! - 每次 H-int fire 的帧/行（通过 hint_fire_count 增量 + 行号推定）
//! - h_counter 状态（帧末/行 224/行 261）
//! - reg#0 (IE0) / reg#10 当前值
//! - $F50E 值在 l204/l224 的关键采样
//!
//! 用法: p16_hint_probe <rom> <frames> <out_csv>
use md_runtime::system::{System, TraceKind};
use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p16_hint_probe <rom> <frames> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let out = &args[3];

    let mut sys = System::new(rom);
    let w = Rc::new(RefCell::new(BufWriter::new(File::create(out).unwrap())));
    let cf = Rc::new(Cell::new(0u64));
    let cl = Rc::new(Cell::new(0u16));
    let last_fire = Rc::new(Cell::new(0u64));
    {
        let w = Rc::clone(&w);
        let cf = Rc::clone(&cf);
        let cl = Rc::clone(&cl);
        let last_fire = Rc::clone(&last_fire);
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::Vint {
                let _ = writeln!(w.borrow_mut(), "{},{},VINT,pc={:06X}", cf.get(), cl.get(), ev.pc);
            }
            if ev.kind == TraceKind::DmaStart {
                let _ = writeln!(
                    w.borrow_mut(),
                    "{},{},DMA,addr={:04X} stall={}",
                    cf.get(),
                    cl.get(),
                    ev.addr,
                    ev.value
                );
            }
        }));
    }
    // H-int fire 无 trace 事件：用 run_line 前后 hint_fire_count 差推定
    writeln!(
        w.borrow_mut(),
        "frame,line,kind,detail"
    )
    .unwrap();

    for f in 0..frames {
        cf.set(f);
        let mut prev_fire = sys.hint_fire_count;
        for line in 0..262u16 {
            cl.set(line);
            sys.run_line();
            let now_fire = sys.hint_fire_count;
            if now_fire != prev_fire {
                let n = now_fire - prev_fire;
                let _ = writeln!(
                    w.borrow_mut(),
                    "{},{},HINT_FIRE,x{} ipl={} int_pend={:?} deferred={} hctr={} r0={:02X} r10={:02X} f50e={:02X}",
                    f, line, n,
                    sys.cpu.ipl, sys.cpu.int_pending, sys.hint_pending_deferred,
                    sys.h_counter, sys.vdp.regs[0], sys.vdp.regs[10],
                    sys.wram[0xF50E - 0xF000],
                );
                prev_fire = now_fire;
            }
            if line == 224 || line == 261 {
                let _ = writeln!(
                    w.borrow_mut(),
                    "{},{},SAMPLE,fire={} hctr={} r0={:02X} r10={:02X} f50e={:02X} pend={:?} defr={}",
                    f, line, sys.hint_fire_count, sys.h_counter,
                    sys.vdp.regs[0], sys.vdp.regs[10],
                    sys.wram[0xF50E - 0xF000], sys.cpu.int_pending, sys.hint_pending_deferred,
                );
            }
        }
        last_fire.set(sys.hint_fire_count);
    }
    eprintln!("p16_hint_probe 完成 → {} (hint_fire_total={})", out, sys.hint_fire_count);
}
