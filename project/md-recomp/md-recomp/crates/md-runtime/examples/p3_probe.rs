//! P3-GATE-001 诊断 example：引擎侧 WRAM 写监视 + 关键帧快照导出。
//!
//! 与 BizHawk v3 dump（bizhawk_p3_gate_trace_v3.lua）对齐：
//!   1. 监视 WRAM $F500-$F7FF 的每笔 68k 写（frame, pc, addr, val），
//!      输出 md_engine_wram_watch.csv（对应 GPGX 侧 W_STRUCT 事件流；
//!      帧口径 = 事件发生在第 f 帧模拟内，与 GPGX 事件 frame 列同语义）；
//!   2. 在 GPGX 同款关键帧导出引擎快照：WRAM 64KB / Z80 8KB / task 区
//!      768B（$FFF500 起）/ VRAM / CRAM / VSRAM，
//!      文件名 md_engine_diag_*_fXXXX.bin（f = 已完成帧数，与 GPGX
//!      行号口径一致）。
//!
//! 用法：cargo run -p md-runtime --example p3_probe -- <rom> <frames> <out_dir> [watch_lo_hex watch_hi_hex [watch_stop_frame]]
use md_runtime::system::{System, TraceKind};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{BufWriter, Write};
use std::rc::Rc;

const KEY_FRAMES: [u64; 16] = [
    10, 100, 300, 344, 345, 350, 400, 500, 600, 700, 743, 744, 745, 750, 1799, 1800,
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p3_probe <rom> <frames> <out_dir>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().expect("frames 需为数字");
    let outdir = &args[3];
    fs::create_dir_all(outdir).expect("创建输出目录失败");

    let mut sys = System::new(rom);
    // 监视区间可配置（十六进制 WRAM 偏移）；默认 $F500-$F7FF。
    // watch_stop_frame 后停止落盘（防止长跑爆文件），帧标记仍写。
    let (lo, hi, watch_stop) = match args.len() {
        6 | 7 => (
            u16::from_str_radix(args[4].trim_start_matches("0x"), 16).expect("watch_lo"),
            u16::from_str_radix(args[5].trim_start_matches("0x"), 16).expect("watch_hi"),
            args.get(6).and_then(|s| s.parse().ok()).unwrap_or(u64::MAX),
        ),
        _ => (0xF500, 0xF7FF, u64::MAX),
    };
    sys.wram_watch = Some((lo, hi));

    let watch: Rc<RefCell<BufWriter<fs::File>>> = Rc::new(RefCell::new(BufWriter::new(
        fs::File::create(format!("{outdir}/md_engine_wram_watch.csv")).expect("创建 watch 失败"),
    )));
    let cur_frame: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    {
        let w2 = Rc::clone(&watch);
        let f2 = Rc::clone(&cur_frame);
        let stop = watch_stop;
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::WramWrite && f2.get() <= stop {
                let mut w = w2.borrow_mut();
                let _ = writeln!(
                    w,
                    "{},{:04X},{:04X},{:02X}",
                    f2.get(),
                    ev.pc,
                    ev.addr,
                    ev.value
                );
            }
        }));
    }

    let dumped = RefCell::new(vec![false; KEY_FRAMES.len()]);
    // 逐帧驱动：run_frame 调用前 cur_frame = sys.frame（本帧模拟期事件帧号），
    // 帧界后检查关键帧导出快照。
    for _ in 0..frames {
        cur_frame.set(sys.frame);
        sys.run_frame();
        let completed = sys.frame; // 已完成帧数 = 行号口径（与 --oracle-csv 一致）
        for (k, &kf) in KEY_FRAMES.iter().enumerate() {
            if completed == kf && !dumped.borrow()[k] {
                dumped.borrow_mut()[k] = true;
                dump_keyframe(&sys, kf, outdir);
            }
        }
    }

    let _ = watch.borrow_mut().flush();
    // 摘要
    let r16be = |m: &[u8], o: usize| ((m[o] as u16) << 8) | m[o + 1] as u16;
    println!("---- p3_probe 完成：{} 帧 ----", frames);
    println!(
        "CPU: pc={:06X} sp={:08X} instr={} stopped={} exc={} last_vec={}",
        sys.cpu.pc,
        sys.cpu.a[7],
        sys.cpu.instr_count,
        sys.cpu.stopped,
        sys.cpu.exc_count,
        sys.cpu.last_vector
    );
    println!(
        "状态机: F500={:04X} F50E={:02X} F50F={:02X} F512={:04X} F510={:04X} F514={:04X} F530={:04X} F540={:04X} F54E={:02X} F552={:04X} F554={:04X}",
        r16be(&sys.wram, 0xF500),
        sys.wram[0xF50E],
        sys.wram[0xF50F],
        r16be(&sys.wram, 0xF512),
        r16be(&sys.wram, 0xF510),
        r16be(&sys.wram, 0xF514),
        r16be(&sys.wram, 0xF530),
        r16be(&sys.wram, 0xF540),
        sys.wram[0xF54E],
        r16be(&sys.wram, 0xF552),
        r16be(&sys.wram, 0xF554)
    );
    println!("F700 头16字节: {}", hex16(&sys.wram[0xF700..0xF710]));
    println!(
        "VDP: reg#0={:02X} reg#1={:02X} vram_writes={}",
        sys.vdp.regs[0],
        sys.vdp.regs[1],
        sys.vdp.stat.vram_writes
    );
    let ready = r16be(&sys.z80.ram, 0x1F2A);
    println!(
        "Z80: ready_1f2a={:04X} instr={} pc={:04X} busreq={} bank={:02X}",
        ready,
        sys.z80.instr_count,
        sys.z80.pc,
        sys.z80.busreq,
        sys.z80.bank
    );
    println!("快照与 watch 已输出到 {outdir}");
}

fn hex16(b: &[u8]) -> String {
    b.iter().map(|&x| format!("{x:02X}")).collect()
}

fn dump_keyframe(sys: &System, f: u64, outdir: &str) {
    let z = format!("{f:04}");
    let _ = fs::write(format!("{outdir}/md_engine_diag_wram_f{z}.bin"), &sys.wram);
    let _ = fs::write(format!("{outdir}/md_engine_diag_z80_f{z}.bin"), &sys.z80.ram);
    let _ = fs::write(
        format!("{outdir}/md_engine_diag_task_f{z}.bin"),
        &sys.wram[0xF500..0xF800],
    );
    let _ = fs::write(format!("{outdir}/md_engine_diag_vram_f{z}.bin"), &sys.vdp.vram);
    let _ = fs::write(format!("{outdir}/md_engine_diag_cram_f{z}.bin"), &sys.vdp.cram);
    let _ = fs::write(
        format!("{outdir}/md_engine_diag_vsram_f{z}.bin"),
        &sys.vdp.vsram,
    );
    println!("[快照] f={f} 已导出（md_engine_diag_*_f{z}.bin）");
}
