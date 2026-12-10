//! P11 诊断：$1FFD 解除链 / 邮箱命令流 / banked 区读观测。
//!
//! 观测项（全部引擎侧，无需 GPGX dump）：
//! - Z80 banked 区读（addr ≥ $4000）：窗口 [$f0,$f1] 内逐条记录
//!   (frame,line,pc,addr,val,bank,rom_off)——驱动 [$8000] 指针表读 +
//!   拷贝源读 + bank 写副作用核对；
//! - Z80 写 $0800-$0FFF（音乐暂存/缓冲）：窗口内逐条；
//! - 邮箱写（$1FFB/$1FFC/$1FFD/$1FFE/$1FFF/$1F2A/$1FE6-$1FE9，两侧
//!   写者）：全程逐条；
//! - 逐帧快照：z80 bank/pc、$1FFD/$1FFE、$0C00 头 8 字节、通道块
//!   $1FC0-$1FCF、$1F2A ready。
//!
//! 用法：cargo run -p md-runtime --example p11_mailbox_trace --
//!       <rom> <frames> <f0> <f1> <out_dir>
use md_runtime::system::System;
use std::cell::RefCell;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p11_mailbox_trace <rom> <frames> <f0> <f1> <out_dir>");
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

    // 1) banked 区读（窗口内）
    let c = ctx.clone();
    let rd = Rc::new(RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/p11_reads.csv")).unwrap(),
    )));
    writeln!(rd.borrow_mut(), "frame,line,pc,addr,val,bank,rom_off").unwrap();
    let rd_w = rd.clone();
    sys.z80.banked_read_watch = Some(Box::new(move |addr, val, pc, bank, off| {
        let g = c.borrow();
        if g.frame >= f0 && g.frame <= f1 {
            let mut w = rd_w.borrow_mut();
            writeln!(
                w,
                "{},{},{:#06x},{:04X},{:02X},{:02X},{:#x}",
                g.frame, g.line, pc, addr, val, bank, off
            )
            .unwrap();
        }
    }));
    // 2) $0800-$0FFF 写（窗口内）
    let c2 = ctx.clone();
    let lw = Rc::new(RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/p11_low_writes.csv")).unwrap(),
    )));
    writeln!(lw.borrow_mut(), "frame,line,pc,addr,val").unwrap();
    let lw_w = lw.clone();
    sys.z80.low_write_watch = Some(Box::new(move |addr, val, pc| {
        let g = c2.borrow();
        if g.frame >= f0 && g.frame <= f1 {
            let mut w = lw_w.borrow_mut();
            writeln!(w, "{},{},{:#06x},{:04X},{:02X}", g.frame, g.line, pc, addr, val).unwrap();
        }
    }));
    // 3) 邮箱写（全程）
    let c3 = ctx.clone();
    let mb = Rc::new(RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/p11_mailbox_writes.csv")).unwrap(),
    )));
    writeln!(mb.borrow_mut(), "frame,line,pc,addr,val").unwrap();
    let mb_w = mb.clone();
    sys.z80.ram_write_watch = Some(Box::new(move |addr, val, pc| {
        if matches!(
            addr,
            0x1FFB | 0x1FFC | 0x1FFD | 0x1FFE | 0x1FFF | 0x1F2A | 0x1F2C | 0x1FE6 | 0x1FE7 | 0x1FE8 | 0x1FE9
        ) {
            let g = c3.borrow();
            let mut w = mb_w.borrow_mut();
            writeln!(w, "{},{},{:#06x},{:04X},{:02X}", g.frame, g.line, pc, addr, val).unwrap();
        }
    }));

    // 4) 指令级寄存器追踪（窗口内、分发/拷贝区 PC $005D-$0100）
    let c4 = ctx.clone();
    let rg = Rc::new(RefCell::new(BufWriter::new(
        File::create(format!("{out_dir}/p11_regs.csv")).unwrap(),
    )));
    writeln!(rg.borrow_mut(), "frame,line,pc,cycles,hl,de,bc,iy,ix,sp,af").unwrap();
    let rg_w = rg.clone();
    sys.z80.trace = Some(Box::new(move |ev| {
        let g = c4.borrow();
        if g.frame >= f0 && g.frame <= f1 {
            if let (true, Some(r)) = ((0x5D..=0x100).contains(&ev.pc), ev.regs) {
                let mut w = rg_w.borrow_mut();
                writeln!(
                    w,
                    "{},{},{:#06x},{},{:04X},{:04X},{:04X},{:04X},{:04X},{:04X},{:04X}",
                    g.frame, g.line, ev.pc, ev.cycles, r.hl, r.de, r.bc, r.iy, r.ix, r.sp, r.af
                )
                .unwrap();
            }
        }
    }));

    // 逐帧快照
    let mut snap = BufWriter::new(File::create(format!("{out_dir}/p11_frames.csv")).unwrap());
        writeln!(snap, "frame,bank,pc,ffd,ffe,fff,ready,c000,c001,c002,c003,c004,c005,c006,c007,ch").unwrap();

    for f in 0..frames {
        ctx.borrow_mut().frame = f;
        for line in 0..262u16 {
            ctx.borrow_mut().line = line;
            sys.run_line();
        }
        let z = &sys.z80;
        let ch: String = (0..16)
            .map(|i| format!("{:02X}", z.ram[0x1FC0 + i]))
            .collect();
        writeln!(
            snap,
            "{},{:03X},{:#06x},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{}",
            f,
            z.bank,
            z.pc,
            z.ram[0x1FFD],
            z.ram[0x1FFE],
            z.ram[0x1FFF],
            z.ram[0x1F2A],
            z.ram[0x0C00],
            z.ram[0x0C01],
            z.ram[0x0C02],
            z.ram[0x0C03],
            z.ram[0x0C04],
            z.ram[0x0C05],
            z.ram[0x0C06],
            z.ram[0x0C07],
            ch
        )
        .unwrap();
    }
    snap.flush().unwrap();
    rd.clone().borrow_mut().flush().unwrap();
    lw.clone().borrow_mut().flush().unwrap();
    mb.clone().borrow_mut().flush().unwrap();
    println!(
        "p11_mailbox_trace 完成: {} 帧（窗口 {f0}-{f1}）→ {out_dir}/（bank 终值={:02X} $1FFD 终值={:02X}）",
        frames,
        sys.z80.bank,
        sys.z80.ram[0x1FFD]
    );
}
