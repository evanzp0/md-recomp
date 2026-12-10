//! P6 探针 3：WRAM 写监视（定位 $F50E/$F50F/$F500 写者 PC）。
//!
//! 用法：cargo run -p md-runtime --example p6_wram_writers -- <frames> <rom_path> <out_csv> <lo> <hi>
//! lo/hi = WRAM 偏移区间（十六进制，如 F50E F50F）。输出: frame,pc,addr,value

use md_runtime::system::{System, TraceKind};
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p6_wram_writers <frames> <rom_path> <out_csv> <lo_hex> <hi_hex>");
        std::process::exit(2);
    }
    let frames: u64 = args[1].parse().unwrap();
    let rom = std::fs::read(&args[2]).expect("读 ROM 失败");
    let out = &args[3];
    let lo = u16::from_str_radix(&args[4].trim_start_matches("0x"), 16).unwrap();
    let hi = u16::from_str_radix(&args[5].trim_start_matches("0x"), 16).unwrap();

    let mut sys = System::new(rom);
    sys.wram_watch = Some((lo, hi));

    let frame_tag: Rc<std::cell::Cell<u64>> = Rc::new(std::cell::Cell::new(0));
    let w = Rc::new(RefCell::new(std::io::BufWriter::new(std::fs::File::create(out).unwrap())));
    let tag2 = Rc::clone(&frame_tag);
    let w2 = Rc::clone(&w);
    sys.trace = Some(Box::new(move |ev| {
        if ev.kind == TraceKind::WramWrite {
            use std::io::Write;
            let _ = writeln!(w2.borrow_mut(), "{},{:06X},{:04X},{:02X}", tag2.get(), ev.pc, ev.addr, ev.value);
        }
    }));

    for f in 0..frames {
        frame_tag.set(f);
        sys.run_frame();
    }
    use std::io::Write;
    w.borrow_mut().flush().unwrap();
    println!("WRAM writer 探针完成: 区间 {:04X}-{:04X} -> {}", lo, hi, out);
}
