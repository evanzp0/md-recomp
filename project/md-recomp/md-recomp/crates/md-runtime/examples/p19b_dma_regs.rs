//! P19b 诊断：DMA 触发时原始寄存器快照 + CPU 数据口写流 + $1FFB/$1FFD/$1FFE 邮箱写。
//!
//! 对齐 GPGX vdp_ctrl.c 源语义做离线分析：
//!   dma_src = (reg[22]<<8)|reg[21]          （reg21 = 源 A7-A1 低位字节）
//!   source  = (reg[23]<<17) | (dma_src<<1)  （reg23 低 7 位 = A17-A23，位 7-6 = 类型）
//!   类型    = reg[23]>>4：0-3 = ROM（128K 窗口回绕）；4-7 = WRAM；
//!             8-B = fill；C-F = VRAM copy
//!   长度    = reg[19]|reg[20]<<8，0 → 0x10000（预递减计数器）
//!
//! 用法: p19b_dma_regs <rom> <frames> <out_prefix>
//! 输出: <prefix>_dma.csv（frame,pc,r19..r23,addr_post,len_raw,inc,code,cycles）
//!       <prefix>_cpuw.csv（frame,pc,addr,value）
//!       <prefix>_mailbox.csv（frame,pc,addr,value）
use md_runtime::system::{System, TraceKind};
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p19b_dma_regs <rom> <frames> <out_prefix>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let prefix = &args[3];

    let mut sys = System::new(rom);
    let mut regs = [0u8; 32];
    let mut code: u8 = 0;
    let cur_frame = std::rc::Rc::new(std::cell::Cell::new(0u64));

    let dma: std::rc::Rc<std::cell::RefCell<Vec<String>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let cpuw: std::rc::Rc<std::cell::RefCell<Vec<String>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mailbox: std::rc::Rc<std::cell::RefCell<Vec<String>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

    {
        let cf = std::rc::Rc::clone(&cur_frame);
        let dg = std::rc::Rc::clone(&dma);
        let cg = std::rc::Rc::clone(&cpuw);
        let mg = std::rc::Rc::clone(&mailbox);
        sys.trace = Some(Box::new(move |ev| match ev.kind {
            TraceKind::VdpRegWrite => {
                let r = ev.addr as usize;
                if r < 32 {
                    regs[r] = ev.value as u8;
                }
            }
            TraceKind::CtrlWord => {
                let w = ev.value as u16;
                if (w & 0xC000) != 0x8000 {
                    code = (code & 0x03) | ((w >> 2) & 0x3C) as u8;
                }
            }
            TraceKind::DmaStart => {
                dg.borrow_mut().push(format!(
                    "{},{:06X},{:02X},{:02X},{:02X},{:02X},{:02X},{:04X},{:02X},{:02X},{},{}",
                    cf.get(),
                    ev.pc,
                    regs[19],
                    regs[20],
                    regs[21],
                    regs[22],
                    regs[23],
                    ev.addr & 0xFFFF,
                    regs[15],
                    code,
                    (regs[19] as u32) | ((regs[20] as u32) << 8),
                    ev.value
                ));
            }
            TraceKind::VdpDataWrite => {
                cg.borrow_mut().push(format!(
                    "{},{:06X},{:04X},{:04X}",
                    cf.get(),
                    ev.pc,
                    ev.addr & 0xFFFF,
                    ev.value & 0xFFFF
                ));
            }
            TraceKind::WramWrite => {
                let o = ev.addr;
                // $1FFB/$1FFC/$1FFD/$1FFE/$1FFF = WRAM 偏移（$A01Fxx = $FF1Fxx
                // 别名窗口，ADR 口径：总线写 $A01FFB 落 WRAM $1FFB）
                if (0x1FFB..=0x1FFF).contains(&o) {
                    mg.borrow_mut().push(format!(
                        "{},{:06X},{:04X},{:02X}",
                        cf.get(),
                        ev.pc,
                        o,
                        ev.value & 0xFF
                    ));
                }
            }
            _ => {}
        }));
    }

    // $A01Fxx 写落在 WRAM $1Fxx 偏移（wram_watch 域 = WRAM 偏移口径）
    sys.wram_watch = Some((0x1FFB, 0x1FFF));

    let mut dma_w = BufWriter::new(File::create(format!("{prefix}_dma.csv")).unwrap());
    writeln!(dma_w, "frame,pc,r19,r20,r21,r22,r23,addr_post,inc,code,len_raw,cycles").unwrap();
    let mut cpuw_w = BufWriter::new(File::create(format!("{prefix}_cpuw.csv")).unwrap());
    writeln!(cpuw_w, "frame,pc,addr,value").unwrap();
    let mut mb_w = BufWriter::new(File::create(format!("{prefix}_mailbox.csv")).unwrap());
    writeln!(mb_w, "frame,pc,addr,value").unwrap();

    for f in 0..frames {
        cur_frame.set(f);
        sys.run_frame();
        for l in dma.borrow_mut().drain(..) {
            writeln!(dma_w, "{l}").unwrap();
        }
        for l in cpuw.borrow_mut().drain(..) {
            writeln!(cpuw_w, "{l}").unwrap();
        }
        for l in mailbox.borrow_mut().drain(..) {
            writeln!(mb_w, "{l}").unwrap();
        }
    }
    dma_w.flush().unwrap();
    cpuw_w.flush().unwrap();
    mb_w.flush().unwrap();
    eprintln!(
        "p19b_dma_regs 完成 → {prefix}_{{dma,cpuw,mailbox}}.csv"
    );
}
