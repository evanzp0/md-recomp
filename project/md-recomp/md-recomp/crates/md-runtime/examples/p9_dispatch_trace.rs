//! P9 诊断：装配期输入分派循环（$2C9E-$2D0A）逐指令轨迹。
//!
//! 目的：钉死 $2D20（bset #7,$50(a1)）的真实调用路径 —— 分派时刻
//! d0（=槽字）、a0（槽基址）、a1（通道基址）、$2CC6 flag-check 路径。
//!
//! 用法：cargo run -p md-runtime --example p9_dispatch_trace -- <rom> <f_from> <f_to> <out_csv>
//! 输出：frame,pc,d0,a0,a1（分派关键 PC 行，CSV）
use md_runtime::system::System;
use std::cell::RefCell;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("用法: p9_dispatch_trace <rom> <f_from> <f_to> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let f_from: u64 = args[2].parse().unwrap();
    let f_to: u64 = args[3].parse().unwrap();
    let out = &args[4];

    let mut sys = System::new(rom);
    let w = Rc::new(RefCell::new(BufWriter::new(std::fs::File::create(out).unwrap())));
    let frame_cell = Rc::new(std::cell::Cell::new(0u64));
    let w2 = Rc::clone(&w);
    let fc = Rc::clone(&frame_cell);

    sys.cpu.trace_instr = Some(Box::new(move |pc, _op, cpu| {
        // 全窗口记录：$2C90-$2DB0 每条指令的执行后状态（POST 语义）
        if (0x2C90..=0x2DB0).contains(&pc) {
            let line = format!(
                "{:04},{:06X},{:04X},{:06X},{:06X},{:02X}\n",
                fc.get(),
                pc,
                cpu.d[0] & 0xFFFF,
                cpu.a[0],
                cpu.a[1],
                cpu.a[2] & 0xFF,
            );
            let _ = w2.borrow_mut().write_all(line.as_bytes());
        }
    }));

    for f in 0..=f_to {
        frame_cell.set(f);
        sys.run_frame();
    }
    w.borrow_mut().flush().unwrap();
    println!("完成: 帧 0..{f_to}（记录全部，分析时过滤 >=f_from）-> {out}");
}
