//! P6 探针：追踪首个 vec4 前的 68k 指令流（含 STOP 帧定位）。
//! 用法: cargo run -p md-runtime --example p6_illegal_trace -- <frames> <rom_path>

use md_runtime::cpu::M68000;
use md_runtime::system::System;
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let frames: u64 = args[1].parse().unwrap();
    let rom = std::fs::read(&args[2]).expect("读 ROM 失败");
    let mut sys = System::new(rom);
    let log: Rc<RefCell<Vec<(u64, u32, u16)>>> = Rc::new(RefCell::new(Vec::new()));
    let log2 = Rc::clone(&log);
    let frame_tag = Rc::new(std::cell::Cell::new(0u64));
    let tag2 = Rc::clone(&frame_tag);
    let recording = Rc::new(std::cell::Cell::new(false));
    let rec2 = Rc::clone(&recording);
    sys.cpu.on_exception = Some(Box::new(move |vec, _pc, _fault| {
        if vec == 4 {
            rec2.set(true);
        }
    }));
    let rec3 = Rc::clone(&recording);
    sys.cpu.trace_instr = Some(Box::new(move |pc: u32, op: u16, _cpu: &M68000| {
        if rec3.get() {
            let mut l = log2.borrow_mut();
            l.push((tag2.get(), pc, op));
            if l.len() > 80 {
                let drop = l.len() - 60;
                l.drain(0..drop);
            }
        }
    }));
    for f in 0..frames {
        frame_tag.set(f);
        sys.run_frame();
        if sys.cpu.stopped {
            break;
        }
    }
    for (f, pc, op) in log.borrow().iter() {
        println!("frame={} pc={:06X} op={:04X}", f, pc, op);
    }
    println!(
        "final: pc={:06X} stopped={} exc={}",
        sys.cpu.pc, sys.cpu.stopped, sys.cpu.exc_count
    );
}
