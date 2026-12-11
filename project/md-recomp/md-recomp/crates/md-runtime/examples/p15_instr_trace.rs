//! P15 诊断：指定窗口内逐指令 PC 轨迹（调用结构重建）。
//!
//! 用法：cargo run -p md-runtime --example p15_instr_trace --
//!       <rom> <frames> <f0> <l0> <f1> <l1> <out_csv>
use md_runtime::system::System;
use std::cell::Cell;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 8 {
        eprintln!("用法: p15_instr_trace <rom> <frames> <f0> <l0> <f1> <l1> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let l0: u16 = args[4].parse().unwrap();
    let f1: u64 = args[5].parse().unwrap();
    let l1: u16 = args[6].parse().unwrap();
    let out = &args[7];

    let mut sys = System::new(rom);
    let w = Rc::new(std::cell::RefCell::new(BufWriter::new(File::create(out).unwrap())));
    let cf = Rc::new(Cell::new(0u64));
    let cl = Rc::new(Cell::new(0u16));
    {
        let w = Rc::clone(&w);
        let cf = Rc::clone(&cf);
        let cl = Rc::clone(&cl);
        sys.cpu.trace_instr = Some(Box::new(move |pc, _op, cpu| {
            let f = cf.get();
            let l = cl.get();
            if (f > f0 || (f == f0 && l >= l0)) && (f < f1 || (f == f1 && l <= l1)) {
                let _ = writeln!(w.borrow_mut(), "{},{},{:06X},{:06X}", f, l, pc, cpu.a[5]);
            }
        }));
    }

    for f in 0..frames {
        cf.set(f);
        for line in 0..262u16 {
            cl.set(line);
            sys.run_line();
        }
    }
    w.borrow_mut().flush().unwrap();
    println!("p15_instr_trace 完成 → {out}");
}
