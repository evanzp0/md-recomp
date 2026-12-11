//! P19a 诊断：VDP DMA 记录日志（事件重构，零引擎改动）。
//!
//! 通过 trace 事件镜像 VDP 控制字状态机（ctrl_phase1/2 + 寄存器写），
//! 在 DmaStart 时重构记录：帧号、模式（ROM/copy/fill）、目的地址、
//! 长度（字）、源地址、auto_inc。输出 CSV 供热块溯源。
//!
//! 用法: p19_dma_log <rom> <frames> <out_csv>
use md_runtime::system::{System, TraceKind};
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p19_dma_log <rom> <frames> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let out = &args[3];

    let mut sys = System::new(rom);
    let mut regs = [0u8; 32];
    let mut pending = false;
    let mut addr_low: u32 = 0;
    let mut mode_base: u8 = 0;
    let cur_frame = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let log: std::rc::Rc<std::cell::RefCell<Vec<(u64, u8, u32, u32, u32, u16)>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

    {
        let cf = std::rc::Rc::clone(&cur_frame);
        let lg = std::rc::Rc::clone(&log);
        sys.trace = Some(Box::new(move |ev| match ev.kind {
            TraceKind::VdpRegWrite => {
                let reg = ev.addr as usize;
                if reg < 32 {
                    regs[reg] = ev.value as u8;
                }
            }
            TraceKind::CtrlWord => {
                let w = ev.value as u16;
                if (w & 0xC000) == 0x8000 {
                    // 寄存器写：VdpRegWrite 事件已记账
                } else if pending {
                    // 阶段 2
                    pending = false;
                    let addr = addr_low | (((w as u32) & 3) << 14);
                    let code_hi = (w >> 2) & 0x3C;
                    // ADR-0038 触发条件镜像：CD5 + reg#1 DMA 使能 + 非 fill 模式
                    let trigger = code_hi & 0x20 != 0
                        && regs[1] & 0x10 != 0
                        && regs[23] >> 6 != 2;
                    if trigger {
                        let len_words =
                            ((regs[19] as u16) | ((regs[20] as u16) << 8)) as u32 + 1;
                        let auto_inc = regs[15] as u32;
                        let mode = regs[23] >> 6;
                        let src = (regs[21] as u32) << 8 | (regs[22] as u32);
                        let dst = addr.wrapping_sub(auto_inc * 2 * len_words) & 0xFFFF;
                        lg.borrow_mut().push((
                            cf.get(),
                            mode,
                            dst,
                            len_words,
                            src,
                            regs[15] as u16,
                        ));
                    }
                } else {
                    // 阶段 1
                    pending = true;
                    addr_low = ((w & 0x3FFF) as u32) << 1;
                    mode_base = ((w >> 14) & 3) as u8;
                    let _ = mode_base;
                }
            }
            _ => {}
        }));
    }

    for f in 0..frames {
        cur_frame.set(f);
        sys.run_frame();
    }

    let mut w = BufWriter::new(File::create(out).unwrap());
    writeln!(w, "frame,mode,dst,len_words,src,auto_inc").unwrap();
    for (f, mode, dst, len, src, ai) in log.borrow().iter() {
        writeln!(w, "{f},{mode},{dst:04X},{len},{src:06X},{ai}").unwrap();
    }
    w.flush().unwrap();
    eprintln!("p19_dma_log 完成 → {out}（共 {} 笔）", log.borrow().len());
}
