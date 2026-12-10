//! P4 异常追踪：记录每次 68000 异常（帧、PC、向量号），异常时 dump 前 60 条
//! 指令尾环（pc:opcode），用于捕获野跳转来源。
//! 用法：cargo run -p md-runtime --example p4_exc_trace -- <rom> <frames>
use md_runtime::system::System;
use std::cell::Cell;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("用法: p4_exc_trace <rom> <frames>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();

    let mut sys = System::new(rom);
    let cur = Rc::new(Cell::new(0u64));
    let n_exc = Rc::new(Cell::new(0u32));
    let n_exc2 = Rc::clone(&n_exc);
    // 指令尾环：异常发生时 dump 前 60 条 (pc:op)
    let ring: Rc<std::cell::RefCell<Vec<(u32, u16)>>> =
        Rc::new(std::cell::RefCell::new(Vec::with_capacity(64)));
    let ring2 = Rc::clone(&ring);
    sys.cpu.trace_instr = Some(Box::new(move |pc, op, _cpu| {
        let mut r = ring2.borrow_mut();
        if r.len() >= 60 {
            r.remove(0);
        }
        r.push((pc, op));
    }));
    let ring3 = Rc::clone(&ring);
    sys.cpu.on_exception = Some(Box::new(move |vector, pc, fault| {
        let n = n_exc2.get();
        n_exc2.set(n + 1);
        if n >= 20 {
            println!("--- exc#{n} vec={vector:02X} pc={pc:06X} fault={fault:06X} 前 60 条指令 ---");
            for (p, o) in ring3.borrow().iter() {
                print!("{p:04X}:{o:04X} ");
            }
            println!();
        }
    }));
    for _ in 0..frames {
        cur.set(sys.frame);
        sys.run_frame();
    }
    println!(
        "终态: f={} pc={:06X} sp={:08X} exc={} last_vec={:02X} stopped={} F512={:04X} F510={:04X} ready={:04X}",
        sys.frame,
        sys.cpu.pc,
        sys.cpu.a[7],
        sys.cpu.exc_count,
        sys.cpu.last_vector,
        sys.cpu.stopped,
        ((sys.wram[0xF512] as u16) << 8) | sys.wram[0xF513] as u16,
        ((sys.wram[0xF510] as u16) << 8) | sys.wram[0xF511] as u16,
        ((sys.z80.ram[0x1F2A] as u16) << 8) | sys.z80.ram[0x1F2B] as u16,
    );
    println!(
        "任务表 WRAM[$8000-$800F]: {}",
        sys.wram[0x8000..0x8010].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
    );
}
