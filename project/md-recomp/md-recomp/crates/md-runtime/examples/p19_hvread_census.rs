//! P19d 诊断：引擎 68k HV 区读普查（$C00008-$C0000F 逐字节）。
//!
//! 目的（P19d）：把 GPGX/BizHawk 读回调 value 语义钉死 —— v17 dump 的
//! hvcb_first val=9 需要引擎侧基准：引擎第一条 $C00008 访问发生在哪一
//! 帧/哪一行（引擎 V 字节 = line & 0xFF，H 字节 = line_cycle/4 = 0）。
//! 若引擎首访问 V 字节 = 9 → "GPGX 回调值 = 基地址首字节（V 行号）"
//! 成立；若不匹配而 H 字节可配 → 回调值 = 低字节（H 计数），v18 需换
//! 钩子策略。同时给出逐帧访问数分布，用于与 GPGX mirrors 总数对形状。
//!
//! 输出：
//!   <out_prefix>_hvread.csv  frame,line,addr,byte,pc（每笔 HV 区字节读）
//!   stdout                   简要统计（详析在 Python 侧做）
//!
//! 用法: p19_hvread_census <rom> <frames> <out_prefix>
use md_runtime::system::{System, TraceKind};
use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p19_hvread_census <rom> <frames> <out_prefix>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let out = &args[3];

    let mut sys = System::new(rom);
    let w = Rc::new(RefCell::new(BufWriter::new(File::create(format!(
        "{}_hvread.csv",
        out
    ))
    .unwrap())));
    let cf = Rc::new(Cell::new(0u64));
    let cl = Rc::new(Cell::new(0u16));
    {
        let w = Rc::clone(&w);
        let cf = Rc::clone(&cf);
        let cl = Rc::clone(&cl);
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::HvRead {
                let _ = writeln!(
                    w.borrow_mut(),
                    "{},{},{:06X},{:02X},{:06X}",
                    cf.get(),
                    cl.get(),
                    ev.addr,
                    ev.value,
                    ev.pc
                );
            }
        }));
    }
    let _ = writeln!(
        w.borrow_mut(),
        "frame,line,addr,byte,pc"
    );

    for f in 0..frames {
        cf.set(f);
        for line in 0..262u16 {
            cl.set(line);
            sys.run_line();
        }
    }
    w.borrow_mut().flush().unwrap();
    eprintln!(
        "p19_hvread_census 完成 → {}_hvread.csv (frames={})",
        out, frames
    );
}
