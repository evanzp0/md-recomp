//! P7 探针：F50E 写事件的 (frame, line) 级定位 + V-int/H-int fire 行号。
//!
//! 用法: cargo run -p md-runtime --example p7_tail_timing -- <frames> <rom_path> <out_csv> <from_frame> <to_frame>
//!
//! 手动逐行推进（run_line），trace 闭包经 Cell 读取当前行号，输出：
//!   frame,line,pc,addr,value  （仅 F500-F51F 区间写 + V-int 事件）

use md_runtime::system::{System, TraceKind};
use std::cell::Cell;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p7_tail_timing <frames> <rom_path> <out_csv> <from_frame> <to_frame>");
        std::process::exit(2);
    }
    let frames: u64 = args[1].parse().unwrap();
    let rom = std::fs::read(&args[2]).expect("读 ROM 失败");
    let out = &args[3];
    let from_f: u64 = args[4].parse().unwrap();
    let to_f: u64 = args[5].parse().unwrap();

    let mut sys = System::new(rom);
    sys.wram_watch = Some((0xF500, 0xF51F));

    let cur_frame = Rc::new(Cell::new(0u64));
    let cur_line = Rc::new(Cell::new(0u32));
    let w = Rc::new(std::cell::RefCell::new(BufWriter::new(
        std::fs::File::create(out).unwrap(),
    )));
    let f2 = Rc::clone(&cur_frame);
    let l2 = Rc::clone(&cur_line);
    let w2 = Rc::clone(&w);
    sys.trace = Some(Box::new(move |ev| {
        let f = f2.get();
        if f < from_f || f > to_f {
            return;
        }
        match ev.kind {
            TraceKind::WramWrite => {
                let _ = writeln!(w2.borrow_mut(), "{},{},{:06X},{:04X},{:02X}", f, l2.get(), ev.pc, ev.addr, ev.value);
            }
            TraceKind::Vint => {
                let _ = writeln!(w2.borrow_mut(), "{},{},VINT,,,", f, l2.get());
            }
            TraceKind::DmaStart => {
                let _ = writeln!(w2.borrow_mut(), "{},{},DMA_cycles={},{:04X},", f, l2.get(), ev.value, ev.addr);
            }
            _ => {}
        }
    }));

    // 指令 PC 监视：$3A2E 入口 / 返回后 btst / 关键写点，(frame,line) 级定位。
    const WATCH: &[u32] = &[0x3A2E, 0x2F3C, 0x3364, 0x3390, 0x2F6E, 0x32D6, 0x32DC, 0x3314, 0x2300];
    let f3 = Rc::clone(&cur_frame);
    let l3 = Rc::clone(&cur_line);
    let w3 = Rc::clone(&w);
    let ff3 = from_f;
    let ft3 = to_f;
    let dump_all = std::env::var("P7_DUMP_PC").ok().map(|s| s == "1").unwrap_or(false);
    sys.cpu.trace_instr = Some(Box::new(move |pc: u32, _op: u16, cpu: &md_runtime::cpu::M68000| {
        let f = f3.get();
        if f < ff3 || f > ft3 {
            return;
        }
        if WATCH.contains(&pc) {
            let _ = writeln!(w3.borrow_mut(), "{},{},PC_{:06X},{},cycles={}", f, l3.get(), pc, cpu.instr_count, cpu.cycles);
        }
        if dump_all {
            let _ = writeln!(w3.borrow_mut(), "{},{},I_{:06X},,,", f, l3.get(), pc);
        }
    }));

    let mut prev_fire = sys.hint_fire_count;
    for f in 0..frames {
        cur_frame.set(f);
        for line in 0..md_runtime::system::TOTAL_LINES {
            cur_line.set(line as u32);
            sys.run_line();
            let fire = sys.hint_fire_count;
            if fire > prev_fire && f >= from_f && f <= to_f {
                let _ = writeln!(w.borrow_mut(), "{},{},HINT,,,", f, line);
                prev_fire = fire;
            } else {
                prev_fire = fire;
            }
        }
    }
    w.borrow_mut().flush().unwrap();
    println!("tail_timing 完成: {} 帧 -> {}", frames, out);
}
