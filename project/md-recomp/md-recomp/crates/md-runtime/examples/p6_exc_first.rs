//! P6 快速探针：定位首个非法指令（vec4）PC 与异常序列。
//! 用法: cargo run -p md-runtime --example p6_exc_first -- <frames> <rom_path>

use md_runtime::system::System;
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let frames: u64 = args[1].parse().unwrap();
    let rom = std::fs::read(&args[2]).expect("读 ROM 失败");
    let mut sys = System::new(rom);
    let log: Rc<RefCell<Vec<(u64, u8, u32)>>> = Rc::new(RefCell::new(Vec::new()));
    let log2 = Rc::clone(&log);
    let frame_tag = Rc::new(std::cell::Cell::new(0u64));
    let tag2 = Rc::clone(&frame_tag);
    sys.cpu.on_exception = Some(Box::new(move |vec, pc, fault| {
        if vec == 4 {
            let mut l = log2.borrow_mut();
            if l.len() < 40 {
                l.push((tag2.get(), vec, pc));
            }
        }
        let _ = fault;
    }));
    for f in 0..frames {
        frame_tag.set(f);
        sys.run_frame();
        if sys.cpu.stopped {
            println!("STOP @ frame {} pc={:06X}", f, sys.cpu.pc);
            break;
        }
    }
    for (f, vec, pc) in log.borrow().iter() {
        println!("frame={} vec={} pc={:06X}", f, vec, pc);
    }
    println!(
        "final: pc={:06X} stopped={} exc={} last_vec={}",
        sys.cpu.pc, sys.cpu.stopped, sys.cpu.exc_count, sys.cpu.last_vector
    );
}
