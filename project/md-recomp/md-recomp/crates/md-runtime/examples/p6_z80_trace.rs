//! P6 §6.2 诊断探针：68k busreq/reset 写事件 + Z80 逐指令执行 trace。
//!
//! 用法：
//!   cargo run -p md-runtime --example p6_z80_trace -- <frames> <rom_path> <out_dir> [zlog_from] [zlog_to]
//!
//! Z80 逐指令 trace 仅在帧号 ∈ [zlog_from, zlog_to] 时写入（默认 0..frames 全量）。
//!
//! 输出（out_dir 下）：
//!   z80_exec.csv      frame,seq,kind,pc,cycles   （Z80 每指令/中断接受）
//!   sys_handshake.csv frame,seq,pc,addr,value     （68k 写 $A11100/$A11200）
//!   frame_state.csv   frame,z80_instr,z80_pc,z80_halted,iff1,busreq,reset_line,z80_debt
//!
//! 全程串行前台；确定性模型，不改任何仿真状态。

use md_runtime::system::{System, TraceKind};
use md_runtime::z80::{Z80TraceEvent, Z80TraceKind};
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p6_z80_trace <frames> <rom_path> <out_dir>");
        std::process::exit(2);
    }
    let frames: u64 = args[1].parse().unwrap();
    let rom = std::fs::read(&args[2]).expect("读 ROM 失败");
    let out_dir = &args[3];
    let zlog_from: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let zlog_to: u64 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(u64::MAX);
    std::fs::create_dir_all(out_dir).unwrap();

    let mut sys = System::new(rom);

    // frame 标签探针侧维护：Z80/sys trace 闭包经 RefCell 读取。
    let frame_tag = std::rc::Rc::new(std::cell::Cell::new(0u64));

    // Z80 逐指令 trace
    let tag_z = std::rc::Rc::clone(&frame_tag);
    let wz = std::rc::Rc::new(std::cell::RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/z80_exec.csv")).unwrap(),
    )));
    let seq_z = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let seq_z2 = std::rc::Rc::clone(&seq_z);
    let wz2 = std::rc::Rc::clone(&wz);
    let zf = std::rc::Rc::new(std::cell::Cell::new((zlog_from, zlog_to)));
    let zf2 = std::rc::Rc::clone(&zf);
    sys.z80.trace = Some(Box::new(move |ev: &Z80TraceEvent| {
        let (lo, hi) = zf2.get();
        if tag_z.get() < lo || tag_z.get() > hi {
            return;
        }
        let kind = match ev.kind {
            Z80TraceKind::Exec => "exec",
            Z80TraceKind::IntAccept => "int",
        };
        let _ = writeln!(
            wz2.borrow_mut(),
            "{},{},{},{:04X},{}",
            tag_z.get(),
            seq_z2.get(),
            kind,
            ev.pc,
            ev.cycles
        );
        seq_z2.set(seq_z2.get() + 1);
    }));

    // 68k 侧 busreq/reset 写事件
    let tag_s = std::rc::Rc::clone(&frame_tag);
    let ws = std::rc::Rc::new(std::cell::RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/sys_handshake.csv")).unwrap(),
    )));
    let seq_s = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let seq_s2 = std::rc::Rc::clone(&seq_s);
    let ws2 = std::rc::Rc::clone(&ws);
    sys.trace = Some(Box::new(move |ev| match ev.kind {
        TraceKind::Busreq | TraceKind::Z80Reset => {
            let _ = writeln!(
                ws2.borrow_mut(),
                "{},{},{:06X},{:06X},{:02X}",
                tag_s.get(),
                seq_s2.get(),
                ev.pc,
                ev.addr,
                ev.value
            );
            seq_s2.set(seq_s2.get() + 1);
        }
        TraceKind::VdpRegWrite if ev.addr == 0 || ev.addr == 10 => {
            let _ = writeln!(
                ws2.borrow_mut(),
                "{},{},{:06X},{:06X},{:02X}",
                tag_s.get(),
                seq_s2.get(),
                ev.pc,
                0xC000_0000 + ev.addr as u32,
                ev.value
            );
            seq_s2.set(seq_s2.get() + 1);
        }
        _ => {}
    }));

    // 帧界状态
    let wf = BufWriter::new(File::create(format!("{out_dir}/frame_state.csv")).unwrap());
    let mut wf = wf;
    let _ = writeln!(
        wf,
        "frame,z80_instr,z80_pc,z80_halted,iff1,busreq,reset_line,z80_debt"
    );

    for f in 0..frames {
        frame_tag.set(f);
        sys.run_frame();
        let _ = writeln!(
            wf,
            "{},{},{:04X},{},{},{},{},{}",
            f,
            sys.z80.instr_count,
            sys.z80.pc,
            sys.z80.halted as u8,
            sys.z80.iff1 as u8,
            sys.z80.busreq as u8,
            sys.z80.reset_line as u8,
            sys.z80_debt()
        );
    }
    let _ = wf.flush();
    println!("P6 探针完成: {} 帧", frames);
    println!(
        "Z80: instr={} pc={:04X} halted={} iff1={} busreq={} reset_line={} unknown={}",
        sys.z80.instr_count,
        sys.z80.pc,
        sys.z80.halted,
        sys.z80.iff1,
        sys.z80.busreq,
        sys.z80.reset_line,
        sys.z80.unknown_ops
    );
    println!(
        "68k: pc={:06X} instr={} exc={}",
        sys.cpu.pc, sys.cpu.instr_count, sys.cpu.exc_count
    );
    let ready = ((sys.z80.ram[0x1F2A] as u16) << 8) | sys.z80.ram[0x1F2B] as u16;
    println!("ready_1f2a={:04X} ym_reg_writes={} ym_int={}", ready, sys.ym.stat.reg_writes, sys.ym.int_line());
}
