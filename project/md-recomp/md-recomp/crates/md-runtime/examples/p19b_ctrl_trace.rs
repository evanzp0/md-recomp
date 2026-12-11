//! P19b 一次性诊断：VDP 控制字两阶段原始序列 + 数据口字写（addr 前值）。
//!
//! 用法: p19b_ctrl_trace <rom> <frame_lo> <frame_hi> <out_csv>
//! 输出列: frame,kind,w_or_addr,seq（kind: P1/P2/REG/DW）
use md_runtime::system::{System, TraceKind};
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("用法: p19b_ctrl_trace <rom> <frame_lo> <frame_hi> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let lo: u64 = args[2].parse().unwrap();
    let hi: u64 = args[3].parse().unwrap();
    let out = &args[4];

    let mut sys = System::new(rom);
    let cf = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let rows: std::rc::Rc<std::cell::RefCell<Vec<String>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut pending_word: Option<u16> = None;
    {
        let cf2 = std::rc::Rc::clone(&cf);
        let rg = std::rc::Rc::clone(&rows);
        sys.trace = Some(Box::new(move |ev| match ev.kind {
            TraceKind::CtrlWord => {
                let w = ev.value as u16;
                let kind = if (w & 0xC000) == 0x8000 {
                    "REG"
                } else if pending_word.is_some() {
                    "P2"
                } else {
                    "P1"
                };
                if kind == "P1" {
                    pending_word = Some(w);
                } else {
                    pending_word = None;
                }
                rg.borrow_mut().push(format!(
                    "{},P{:02X},{:04X},{}",
                    cf2.get(),
                    if kind == "P1" { 1 } else { 2 },
                    w,
                    format!("{:06X}", ev.pc)
                ));
            }
            TraceKind::VdpDataWrite => {
                rg.borrow_mut().push(format!(
                    "{},DW,{:04X},{}",
                    cf2.get(),
                    ev.addr & 0xFFFF,
                    format!("{:04X}", ev.value & 0xFFFF)
                ));
            }
            _ => {}
        }));
    }

    let mut w = BufWriter::new(File::create(out).unwrap());
    writeln!(w, "frame,kind,word,pc_or_val").unwrap();
    for f in 0..hi {
        cf.set(f);
        sys.run_frame();
        if f + 1 >= lo {
            for l in rows.borrow_mut().drain(..) {
                writeln!(w, "{l}").unwrap();
            }
        } else {
            rows.borrow_mut().clear();
        }
    }
    w.flush().unwrap();
    eprintln!("p19b_ctrl_trace 完成 → {out}");
}
