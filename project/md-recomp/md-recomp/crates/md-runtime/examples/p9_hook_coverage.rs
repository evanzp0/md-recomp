//! P9 诊断：验证 trace_instr 钩子覆盖率（对照 instr_count 差值）。
//!
//! 用法：cargo run -p md-runtime --example p9_hook_coverage -- <rom> <frame_target> <out_txt>
use md_runtime::system::System;
use std::cell::RefCell;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p9_hook_coverage <rom> <frame_target> <out_txt>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let target: u64 = args[2].parse().unwrap();
    let out = &args[3];

    let mut sys = System::new(rom);
    let w = Rc::new(RefCell::new(BufWriter::new(std::fs::File::create(out).unwrap())));
    let logged = Rc::new(std::cell::Cell::new(0u64));
    let l2 = Rc::clone(&logged);
    let l3 = Rc::clone(&logged);

    sys.cpu.trace_instr = Some(Box::new(move |_pc, _op, _cpu| {
        l2.set(l2.get() + 1);
    }));

    for f in 0..target {
        sys.run_frame();
    }
    let instr_before = sys.cpu.instr_count;
    logged.set(0);
    sys.run_frame();
    let instr_delta = sys.cpu.instr_count - instr_before;
    let hook_delta = logged.get();

    let mut w = w.borrow_mut();
    let _ = writeln!(w, "frame {target}: instr_count 增量 = {instr_delta}, hook 触发次数 = {hook_delta}");
    let _ = writeln!(w, "覆盖率 = {:.2}%", 100.0 * hook_delta as f64 / instr_delta as f64);
    w.flush().unwrap();
    println!("frame {target}: instr 增量 = {instr_delta}, hook 触发 = {hook_delta}, 覆盖率 = {:.2}%",
        100.0 * hook_delta as f64 / instr_delta as f64);
}
