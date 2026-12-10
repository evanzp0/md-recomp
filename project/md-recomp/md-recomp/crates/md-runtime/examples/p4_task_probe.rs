//! P4 根因十诊断 example：f0-f40 逐帧任务区快照（1360B，$F500-$FA50，
//! 与 bizhawk_p4_branch_trace_v4.lua 的 md_diag_task_fXXXX.bin 同格式同帧口径）
//! + WRAM $F500-$F9FF 写监视 CSV（f<=watch_stop）。
//!
//! 用法：cargo run -p md-runtime --example p4_task_probe -- <rom> <frames> <out_dir> [watch_stop_frame]
use md_runtime::system::{System, TraceKind};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p4_task_probe <rom> <frames> <out_dir> [watch_stop_frame]");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().expect("frames 需为数字");
    let outdir = &args[3];
    let watch_stop: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(u64::MAX);
    fs::create_dir_all(outdir).expect("创建输出目录失败");

    let mut sys = System::new(rom);
    sys.wram_watch = Some((0x0000, 0xFFFF));

    let watch: Rc<RefCell<BufWriter<fs::File>>> = Rc::new(RefCell::new(BufWriter::new(
        fs::File::create(format!("{outdir}/md_engine_watch.csv")).expect("创建 watch 失败"),
    )));
    let cur_frame: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    {
        let w2 = Rc::clone(&watch);
        let f2 = Rc::clone(&cur_frame);
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::WramWrite && f2.get() <= watch_stop {
                let mut w = w2.borrow_mut();
                let _ = writeln!(w, "{},{:04X},{:04X},{:02X}", f2.get(), ev.pc, ev.addr, ev.value);
            }
        }));
    }

    for _ in 0..frames {
        cur_frame.set(sys.frame);
        sys.run_frame();
        let completed = sys.frame;
        if completed <= 40 {
            let z = format!("{completed:04}");
            let _ = fs::write(
                format!("{outdir}/md_diag_task_f{z}.bin"),
                &sys.wram[0xF500..0xFA50],
            );
        }
    }
    watch.borrow_mut().flush().unwrap();

    let r16be = |m: &[u8], o: usize| ((m[o] as u16) << 8) | m[o + 1] as u16;
    println!(
        "---- p4_task_probe 完成：{} 帧 CPU pc={:06X} stopped={} exc={} F54E={:02X} F530={:08X}",
        frames,
        sys.cpu.pc,
        sys.cpu.stopped,
        sys.cpu.exc_count,
        sys.wram[0xF54E],
        ((sys.wram[0xF530] as u32) << 24) | ((sys.wram[0xF531] as u32) << 16) | r16be(&sys.wram, 0xF532) as u32
    );
}
