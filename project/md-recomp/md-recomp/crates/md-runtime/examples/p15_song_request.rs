//! P15 诊断：声音驱动歌曲请求（$F828/$F82B）与通道装载时序。
//!
//! 目标：判定引擎的"歌曲切换请求"何时置位、由谁置位（68k PC），以及
//! 声音驱动调用（$219D8/$219F0）与歌曲装载（$38500 段）的相对顺序。
//! GPGX v11 在 f744 的 V-int 链内处理大编程命令；引擎对应窗口的链内
//! 只处理小命令，大命令落到链外——本探针用于钉死该相位差的来源。
//!
//! 用法：cargo run -p md-runtime --example p15_song_request --
//!       <rom> <frames> <f0> <f1> <out_csv>
use md_runtime::system::{System, TraceKind};
use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p15_song_request <rom> <frames> <f0> <f1> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let f1: u64 = args[4].parse().unwrap();
    let out = &args[5];

    let mut sys = System::new(rom);
    sys.wram_watch = Some((0xF800, 0xF810));

    let w = Rc::new(RefCell::new(BufWriter::new(File::create(out).unwrap())));
    let cf = Rc::new(Cell::new(0u64));
    let cl = Rc::new(Cell::new(0u16));
    {
        let w = Rc::clone(&w);
        let cf = Rc::clone(&cf);
        let cl = Rc::clone(&cl);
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
    writeln!(rows, "frame,line,pc,f807,f809,f80e,f828,f82b,f500,f501,f504,f50e,f510,f512").unwrap();

    for f in 0..frames {
        cf.set(f);
        for line in 0..262u16 {
            cl.set(line);
            sys.run_line();
            if f < f0 || f > f1 {
                continue;
            }
            writeln!(
                rows,
                "{},{},{:06X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:04X},{:04X}",
                f,
                line,
                sys.cpu.pc,
                sys.wram[0xF807],
                sys.wram[0xF809],
                sys.wram[0xF80E],
                sys.wram[0xF828],
                sys.wram[0xF82B],
                sys.wram[0xF500],
                sys.wram[0xF501],
                sys.wram[0xF504],
                sys.wram[0xF50E],
                u16::from_be_bytes([sys.wram[0xF510], sys.wram[0xF511]]),
                u16::from_be_bytes([sys.wram[0xF512], sys.wram[0xF513]]),
            )
            .unwrap();
        }
    }
    rows.flush().unwrap();
    w.borrow_mut().flush().unwrap();
    println!("p15_song_request 完成 → {out} (+ .rows.csv)");
}
