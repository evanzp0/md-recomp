//! P5 校验和对拍探针：追踪引擎校验和循环 $4312（add.w (a0)+,d1）执行，
//! 每隔 K 次输出 (序号, a0, d1)，帧界输出快照。用于与 Python 逐字累加对照
//! 定位首个分歧迭代。
//!
//! 用法：cargo run -p md-runtime --example p5_cksum_trace -- <rom> <frames> <out_csv> [K]
use md_runtime::system::{System, TraceKind};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p5_cksum_trace <rom> <frames> <out_csv> [K]");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap_or(310);
    let out = &args[3];
    let k: u32 = if args.len() > 4 { args[4].parse().unwrap_or(65536) } else { 65536 };

    let mut sys = System::new(rom);
    let cur_frame = Rc::new(Cell::new(0u64));
    let log = Rc::new(std::cell::RefCell::new(BufWriter::new(
        fs::File::create(out).expect("创建输出失败"),
    )));

    // WRAM 写（F50x/F54E 简化监视：全 WRAM 太大，只留 checksum 相关段）
    {
        let lg = Rc::clone(&log);
        let fr = Rc::clone(&cur_frame);
        sys.wram_watch = Some((0xF500, 0xF507));
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::WramWrite {
                let mut w = lg.borrow_mut();
                let _ = writeln!(w, "{},WR,pc={:04X},a={:04X},v={:02X}", fr.get(), ev.pc, ev.addr, ev.value);
            }
        }));
    }

    // 校验和循环跟踪：pc=4312（add.w (a0)+,d1）执行后快照（trace = 执行后）
    {
        let lg = Rc::clone(&log);
        let fr = Rc::clone(&cur_frame);
        let hit = Rc::new(Cell::new(0u32));
        sys.cpu.trace_instr = Some(Box::new(move |pc, _op, cpu| {
            if pc == 0x4312 {
                let n = hit.get();
                hit.set(n + 1);
                if n % k == 0 {
                    let mut w = lg.borrow_mut();
                    let _ = writeln!(
                        w,
                        "{},CK,n={},a0={:06X},d1={:04X}",
                        fr.get(),
                        n,
                        cpu.a[0],
                        cpu.d[1] & 0xFFFF
                    );
                }
            }
        }));
    }

    // 帧界快照
    {
        let lg = Rc::clone(&log);
        let fr = Rc::clone(&cur_frame);
        sys.frame_boundary_cb = Some(Box::new(move |s| {
            let mut w = lg.borrow_mut();
            let _ = writeln!(
                w,
                "{},BND,pc={:04X},a0={:06X},d1={:04X},d0={:08X},ipl={},stopped={}",
                fr.get(),
                s.cpu.pc,
                s.cpu.a[0],
                s.cpu.d[1] & 0xFFFF,
                s.cpu.d[0],
                s.cpu.ipl,
                s.cpu.stopped
            );
        }));
    }

    for _ in 0..frames {
        sys.run_frame();
        cur_frame.set(sys.frame);
    }

    let mut w = log.borrow_mut();
    let _ = writeln!(w, "# final pc={:04X} exc={} d1={:04X}", sys.cpu.pc, sys.cpu.exc_count, sys.cpu.d[1] & 0xFFFF);
    w.flush().ok();
    println!("p5_cksum_trace 完成 -> {}", out);
}
