//! P19a 诊断：标题等待段（f29-f330）节拍源定位探针。
//!
//! 输出（out_dir 下）：
//! 1. hist68k.csv    — 68k PC 直方图（f100-f320 窗口，按次数降序）；
//! 2. histz80.csv    — Z80 (pc,cycles) 直方图（同窗口，pc+cycles+次数）；
//! 3. z80ram_diff.txt— Z80 RAM $0000-$0200 在 f40..f320 多帧快照差分；
//! 4. z80ram_f0100.bin — f100 时刻 Z80 RAM $0000-$0100 原始导出。
//!
//! 用法: p19_wait_probe <rom> <frames> <out_dir>
use md_runtime::system::System;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p19_wait_probe <rom> <frames> <out_dir>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let outdir = &args[3];
    std::fs::create_dir_all(outdir).unwrap();

    let mut sys = System::new(rom);
    let hist68k: Rc<RefCell<HashMap<u32, u64>>> = Rc::new(RefCell::new(HashMap::new()));
    let histz80: Rc<RefCell<HashMap<(u16, u32), u64>>> = Rc::new(RefCell::new(HashMap::new()));

    const SNAP_FRAMES: [u64; 9] = [40, 80, 120, 160, 200, 240, 280, 300, 320];
    let mut snaps: Vec<(u64, Vec<u8>)> = Vec::new();
    let mut dumped100 = false;

    for f in 0..frames {
        if f == 100 {
            let h1 = Rc::clone(&hist68k);
            let h2 = Rc::clone(&histz80);
            sys.cpu.trace_instr = Some(Box::new(move |pc, _op, _cpu| {
                *h1.borrow_mut().entry(pc).or_insert(0) += 1;
            }));
            sys.z80.trace = Some(Box::new(move |ev| {
                if ev.kind == md_runtime::z80::Z80TraceKind::Exec {
                    *h2.borrow_mut().entry((ev.pc, ev.cycles)).or_insert(0) += 1;
                }
            }));
        }
        if f == 320 {
            sys.cpu.trace_instr = None;
            sys.z80.trace = None;
        }
        if SNAP_FRAMES.contains(&f) {
            snaps.push((f, sys.z80.ram[0..0x200].to_vec()));
        }
        if f == 100 && !dumped100 {
            dumped100 = true;
            let mut w = BufWriter::new(File::create(format!("{outdir}/z80ram_f0100.bin")).unwrap());
            w.write_all(&sys.z80.ram[0..0x100]).unwrap();
            w.flush().unwrap();
        }
        sys.run_frame();
    }

    // 输出直方图
    let mut w = BufWriter::new(File::create(format!("{outdir}/hist68k.csv")).unwrap());
    writeln!(w, "pc,count").unwrap();
    let mut v68: Vec<(u32, u64)> = hist68k.borrow().iter().map(|(k, c)| (*k, *c)).collect();
    v68.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (pc, c) in &v68 {
        writeln!(w, "{pc:06X},{c}").unwrap();
    }
    w.flush().unwrap();

    let mut w = BufWriter::new(File::create(format!("{outdir}/histz80.csv")).unwrap());
    writeln!(w, "pc,cycles,count").unwrap();
    let mut vz: Vec<((u16, u32), u64)> = histz80.borrow().iter().map(|(k, c)| (*k, *c)).collect();
    vz.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for ((pc, cy), c) in &vz {
        writeln!(w, "{pc:04X},{cy},{c}").unwrap();
    }
    w.flush().unwrap();

    // Z80 RAM 差分
    let mut w = BufWriter::new(File::create(format!("{outdir}/z80ram_diff.txt")).unwrap());
    for pair in snaps.windows(2) {
        let (f0, s0) = &pair[0];
        let (f1, s1) = &pair[1];
        let diff: Vec<usize> = s0
            .iter()
            .zip(s1.iter())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        let _ = writeln!(w, "f{f0}→f{f1}: {} 字节变化", diff.len());
        let mut shown = 0;
        let mut i = 0;
        while i < diff.len() && shown < 24 {
            // 折叠连续区间
            let st = diff[i];
            let mut en = st;
            while i + 1 < diff.len() && diff[i + 1] == en + 1 {
                i += 1;
                en += 1;
            }
            let _ = writeln!(
                w,
                "  ${st:04X}-${en:04X}: {:02X}→{:02X}",
                s0[st],
                s1[en]
            );
            shown += 1;
            i += 1;
        }
    }
    w.flush().unwrap();
    eprintln!("p19_wait_probe 完成 → {outdir}");
}
