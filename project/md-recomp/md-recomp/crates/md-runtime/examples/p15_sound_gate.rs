//! P15 诊断：声音驱动更新门控（$F560/$F562/$F564）逐行 + 写者追踪。
//!
//! 背景：GPGX v11 f744 在 V-int 链内处理"大编程命令"（邮箱命令 + 158 次
//! 68k YM 写），引擎对应帧（f732/f733）链内只处理 2 次，大命令落到链外。
//! `$219AC`（V-int 链内）按 `$F560`（节拍倒计数）与 `$F564`（忙标志）
//! 决定是否调用声音驱动入口 `$375A6`。本探针逐行记录三门控字节与
//! WRAM 写者 PC，用于判定引擎与 GPGX 的帧内/帧间相位差。
//!
//! 用法：cargo run -p md-runtime --example p15_sound_gate --
//!       <rom> <frames> <f0> <f1> <out_csv>
use md_runtime::system::{System, TraceKind};
use std::cell::RefCell;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p15_sound_gate <rom> <frames> <f0> <f1> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let f1: u64 = args[4].parse().unwrap();
    let out = &args[5];

    let mut sys = System::new(rom);
    sys.wram_watch = Some((0xF560, 0xF564));

    let w = Rc::new(RefCell::new(BufWriter::new(File::create(out).unwrap())));
    let cur_frame = Rc::new(std::cell::Cell::new(0u64));
    let cur_line = Rc::new(std::cell::Cell::new(0u16));

    {
        let w = Rc::clone(&w);
        let cf = Rc::clone(&cur_frame);
        let cl = Rc::clone(&cur_line);
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::WramWrite {
                let _ = writeln!(
                    w.borrow_mut(),
                    "{},{},W,{:04X},{:02X},{:06X}",
                    cf.get(),
                    cl.get(),
                    ev.addr,
                    ev.value,
                    ev.pc
                );
            }
        }));
    }

    let mut rows = BufWriter::new(File::create(format!("{out}.rows.csv")).unwrap());
    writeln!(rows, "frame,line,pc,f560h,f560l,f562,f564,f50e,ymw_d").unwrap();

    let mut last_ym = sys.ym.stat.w68k_writes;
    for f in 0..frames {
        cur_frame.set(f);
        for line in 0..262u16 {
            cur_line.set(line);
            sys.run_line();
            let y = sys.ym.stat.w68k_writes;
            let dy = y - last_ym;
            last_ym = y;
            if f < f0 || f > f1 {
                continue;
            }
            writeln!(
                rows,
                "{},{},{:06X},{:02X},{:02X},{:02X},{:02X},{:02X},{}",
                f,
                line,
                sys.cpu.pc,
                sys.wram[0xF560],
                sys.wram[0xF561],
                sys.wram[0xF562],
                sys.wram[0xF564],
                sys.wram[0xF50E],
                dy
            )
            .unwrap();
        }
    }
    rows.flush().unwrap();
    w.borrow_mut().flush().unwrap();
    println!("p15_sound_gate 完成 → {out} (+ .rows.csv)");
}
