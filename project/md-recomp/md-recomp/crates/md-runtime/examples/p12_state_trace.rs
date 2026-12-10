//! P12 诊断：Z80 驱动 $1FE0-$1FEF 状态区 + DAC 处理器寄存器追踪。
//!
//! 目标：定位引擎侧 $1FE2-$1FE3（$0C00 缓冲读游标）高字节被清零的
//! 写者与时刻；对照 v9 dump 六帧快照（GPGX 侧同区值）。
//!
//! 观测：
//! - Z80 执行侧写 $1F00-$1FFF（exec_write_watch）：逐条 (frame,line,
//!   pc,addr,val)——只含 Z80 指令写；
//! - 68k 镜像写 $1F00-$1FFF（write8_watch）：逐条，pc 为 Z80 当前 PC
//!   （仅参考；68k PC 不在本钩子内）；
//! - 逐帧快照 $1FE0-$1FEF 与 $0C00-$0C0F；
//! - 窗口帧 $0100-$01F0（DAC 处理器）指令级寄存器。
//!
//! 用法：cargo run -p md-runtime --example p12_state_trace --
//!       <rom> <frames> <f0> <f1> <out_dir>
use md_runtime::system::System;
use std::cell::RefCell;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p12_state_trace <rom> <frames> <f0> <f1> <out_dir>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let f1: u64 = args[4].parse().unwrap();
    let out_dir = &args[5];
    std::fs::create_dir_all(out_dir).expect("建输出目录失败");

    let mut sys = System::new(rom);

    #[derive(Default)]
    struct Ctx {
        frame: u64,
        line: u16,
    }
    let ctx = Rc::new(RefCell::new(Ctx::default()));

    // 1) Z80 执行侧写 $1F00-$1FFF
    let c1 = ctx.clone();
    let w = Rc::new(RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/p12_z80_writes.csv")).unwrap(),
    )));
    writeln!(w.borrow_mut(), "frame,line,pc,addr,val").unwrap();
    let ww = w.clone();
    sys.z80.exec_write_watch = Some(Box::new(move |addr, val, pc| {
        let g = c1.borrow();
        if g.frame >= f0 && g.frame <= f1 {
            let mut o = ww.borrow_mut();
            writeln!(o, "{},{},{:#06x},{:04X},{:02X}", g.frame, g.line, pc, addr, val).unwrap();
        }
    }));

    // 2) 68k 镜像写 $1F00-$1FFF
    let c2 = ctx.clone();
    let w2 = Rc::new(RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/p12_68k_writes.csv")).unwrap(),
    )));
    writeln!(w2.borrow_mut(), "frame,line,zpc,addr,val").unwrap();
    let ww2 = w2.clone();
    sys.z80.write8_watch = Some(Box::new(move |addr, val, zpc| {
        let g = c2.borrow();
        if g.frame >= f0 && g.frame <= f1 {
            let mut o = ww2.borrow_mut();
            writeln!(o, "{},{},{:#06x},{:04X},{:02X}", g.frame, g.line, zpc, addr, val).unwrap();
        }
    }));

    // 3) DAC 处理器指令级寄存器（pc $0100-$01F0）
    let c3 = ctx.clone();
    let rg = Rc::new(RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/p12_dac_regs.csv")).unwrap(),
    )));
    writeln!(rg.borrow_mut(), "frame,line,pc,cycles,hl,de,bc,iy,ix,sp,af").unwrap();
    let rgw = rg.clone();
    sys.z80.trace = Some(Box::new(move |ev| {
        let g = c3.borrow();
        if g.frame >= f0 && g.frame <= f1 {
            if let (true, Some(r)) = ((0x100..=0x1F0).contains(&ev.pc), ev.regs) {
                let mut o = rgw.borrow_mut();
                writeln!(
                    o,
                    "{},{},{:#06x},{},{:04X},{:04X},{:04X},{:04X},{:04X},{:04X},{:04X}",
                    g.frame, g.line, ev.pc, ev.cycles, r.hl, r.de, r.bc, r.iy, r.ix, r.sp, r.af
                )
                .unwrap();
            }
        }
    }));

    // 4) 逐帧快照
    let mut snap = BufWriter::new(File::create(format!("{out_dir}/p12_state_frames.csv")).unwrap());
    writeln!(snap, "frame,zpc,bank,e0,e1,e2,e3,e4,e5,e6,e7,e8,e9,ea,eb,ec,ed,ee,ef,c000,c001,c002,c003,c004,c005,c006,c007").unwrap();

    for f in 0..frames {
        ctx.borrow_mut().frame = f;
        for line in 0..262u16 {
            ctx.borrow_mut().line = line;
            sys.run_line();
        }
        let z = &sys.z80;
        let state: String = (0x1FE0..=0x1FEF).map(|a| format!("{:02X}", z.ram[a])).collect::<Vec<_>>().join(",");
        let c0: String = (0..8).map(|i| format!("{:02X}", z.ram[0x0C00 + i])).collect::<Vec<_>>().join(",");
        writeln!(
            snap,
            "{},{:#06x},{:03X},{},{},{}",
            f, z.pc, z.bank, state, c0, ""
        )
        .unwrap();
    }
    snap.flush().unwrap();
    w.clone().borrow_mut().flush().unwrap();
    w2.clone().borrow_mut().flush().unwrap();
    rg.clone().borrow_mut().flush().unwrap();
    println!(
        "p12_state_trace 完成: {} 帧（窗口 {f0}-{f1}）→ {out_dir}/（$1FE2-3={:02X}{:02X}）",
        frames, sys.z80.ram[0x1FE3], sys.z80.ram[0x1FE2]
    );
}
