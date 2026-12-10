//! boot 指令级 trace（P2-ORACLE-FIX-001 诊断）：
//! 抓取 boot 前 N 帧的 68k 指令流，定位与 GPGX 的首个控制流分歧点。
//! 用法：cargo run -p md-runtime --example boot_trace -- <rom> <frames> <max_out>
use md_runtime::system::System;
use std::cell::RefCell;
use std::rc::Rc;
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: boot_trace <rom> <frames> <max_out>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let max_out: usize = args[3].parse().unwrap();

    let mut sys = System::new(rom);
    let sink: Rc<RefCell<Vec<(u32, u16)>>> = Rc::new(RefCell::new(Vec::new()));
    let s2 = Rc::clone(&sink);
    sys.cpu.trace_instr = Some(Box::new(move |pc, op, _cpu| {
        let mut v = s2.borrow_mut();
        if v.len() < 4_000_000 {
            v.push((pc, op));
        }
    }));
    sys.run_frames(frames);
    drop(sys);

    let v = sink.borrow();
    let out: Vec<String> = v
        .iter()
        .take(max_out)
        .map(|(pc, op)| format!("{:06X}:{:04X}", pc, op))
        .collect();
    fs::write("/tmp/boot_trace.txt", out.join("\n")).expect("写 trace 失败");
    println!("总指令数 {}，已输出前 {} 条到 /tmp/boot_trace.txt", v.len(), max_out);
}
