//! P19a 诊断：标题校验和段（f29-f330）机制探针。
//!
//! 输出：
//! 1. f50x 写者事件（wram_watch $F500-$F51F，f0-f40 与 f310-f325 全量）；
//! 2. 每帧 $004312 校验和循环迭代数（f28-f322，逐帧输出）；
//! 3. 每帧 Z80 空闲循环（$005D/$0060/$0061）迭代数（同窗口）。
//!
//! 用法: p19_phase_probe <rom> <frames> <out_dir>
use md_runtime::system::{System, TraceKind};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p19_phase_probe <rom> <frames> <out_dir>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let outdir = &args[3];
    std::fs::create_dir_all(outdir).unwrap();

    let mut sys = System::new(rom);
    sys.wram_watch = Some((0xF500, 0xF51F));

    let w68k: Rc<RefCell<HashMap<u32, u64>>> = Rc::new(RefCell::new(HashMap::new())); // pc → 当前帧计数
    let wz80: Rc<RefCell<HashMap<u16, u64>>> = Rc::new(RefCell::new(HashMap::new()));
    let writes: Rc<RefCell<Vec<(u64, u32, u32, u32)>>> =
        Rc::new(RefCell::new(Vec::new())); // frame, addr, val, pc
    let cur_frame: Rc<std::cell::Cell<u64>> = Rc::new(std::cell::Cell::new(0));

    {
        let cf = Rc::clone(&cur_frame);
        let w1 = Rc::clone(&w68k);
        sys.cpu.trace_instr = Some(Box::new(move |pc, _op, _cpu| {
            *w1.borrow_mut().entry(pc).or_insert(0) += 1;
        }));
        let _ = &cf;
        let w2 = Rc::clone(&wz80);
        sys.z80.trace = Some(Box::new(move |ev| {
            if ev.kind == md_runtime::z80::Z80TraceKind::Exec {
                *w2.borrow_mut().entry(ev.pc).or_insert(0) += 1;
            }
        }));
        let w3 = Rc::clone(&writes);
        let cf3 = Rc::clone(&cur_frame);
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::WramWrite {
                w3.borrow_mut()
                    .push((cf3.get(), ev.addr as u32, ev.value, ev.pc));
            }
        }));
    }

    let mut w = BufWriter::new(File::create(format!("{outdir}/perframe.csv")).unwrap());
    writeln!(w, "frame,cksum_iters,z80_idle_iters").unwrap();

    for f in 0..frames {
        cur_frame.set(f);
        w68k.borrow_mut().clear();
        wz80.borrow_mut().clear();
        sys.run_frame();
        let ck = w68k.borrow().get(&0x4312).copied().unwrap_or(0);
        let zi = wz80.borrow().get(&0x5D).copied().unwrap_or(0)
            + wz80.borrow().get(&0x60).copied().unwrap_or(0)
            + wz80.borrow().get(&0x61).copied().unwrap_or(0);
        writeln!(w, "{f},{ck},{zi}").unwrap();
    }
    w.flush().unwrap();

    // F50x 写者事件输出
    let mut w = BufWriter::new(File::create(format!("{outdir}/f50x_writes.csv")).unwrap());
    writeln!(w, "frame,addr,value,pc").unwrap();
    for (f, addr, val, pc) in writes.borrow().iter() {
        let in_win = *f <= 40 || (*f >= 310 && *f <= 325);
        if in_win {
            writeln!(w, "{f},{addr:04X},{val:02X},{pc:06X}").unwrap();
        }
    }
    w.flush().unwrap();
    eprintln!("p19_phase_probe 完成 → {outdir}");
}
