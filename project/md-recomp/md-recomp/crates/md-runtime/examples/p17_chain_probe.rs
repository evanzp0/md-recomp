//! P17 诊断：大编程链路周期级探针（链闭合时长标定）。
//!
//! 观测口径（对齐 GPGX v12 事件流 + P16 结论）：
//! - 68k YM 写例程关键指令（$38B42 YM0W 入口 d0=reg/d1=val、$38B8C $4001
//!   数据写、$38B9C YM1W 入口、$38BFC $4003 数据写、$38B68/$38BD8 $A01F2A
//!   轮询、$38B70/$38BE0 忙路径释放）—— cpu.cycles 指令起始时戳；
//! - $A01F2A 读钩子（镜像 R_A01F2A）：值 + pc；
//! - Z80 RAM 写钩子（$1F2A/$1FFD/$1FFE/$1FFF/$1F87）：Z80 侧写者；
//! - WRAM 写监视 $F500-$F5FF（P19f 扩范围：原 $F50E-$F517 不含 $F501
//!   停止任务写点，扩为全段以收口任务 5；wram_watch → WramWrite 事件）。
//! 输出 CSV：seq,frame,line,cyc,kind,info（仅 frame>=fmin 记录）。
//!
//! 用法: p17_chain_probe <rom> <frames> <fmin> <out_csv>
use md_runtime::system::{System, TraceKind};
use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("用法: p17_chain_probe <rom> <frames> <fmin> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let fmin: u64 = args[3].parse().unwrap();
    let out = &args[4];

    let mut sys = System::new(rom);
    let w = Rc::new(RefCell::new(BufWriter::new(File::create(out).unwrap())));
    let seq = Rc::new(Cell::new(0u64));
    let cf = Rc::new(Cell::new(0u64));
    let cl = Rc::new(Cell::new(0u16));

    writeln!(w.borrow_mut(), "seq,frame,line,cyc,kind,info").unwrap();

    macro_rules! log {
        ($w:expr, $seq:expr, $cf:expr, $cl:expr, $cyc:expr, $kind:expr, $info:expr) => {
            let s = $seq.get();
            $seq.set(s + 1);
            writeln!(
                $w.borrow_mut(),
                "{},{},{},{},{},{}",
                s,
                $cf.get(),
                $cl.get(),
                $cyc,
                $kind,
                $info
            )
            .unwrap();
        };
    }

    // 1) 68k 逐指令 trace（关键 PC 过滤）
    {
        let w = Rc::clone(&w);
        let seq = Rc::clone(&seq);
        let cf = Rc::clone(&cf);
        let cl = Rc::clone(&cl);
        let fmin = fmin;
        sys.cpu.trace_instr = Some(Box::new(move |pc, _op, cpu| {
            if cf.get() < fmin {
                return;
            }
            let cyc = cpu.cycles;
            let (kind, info) = match pc {
                0x38B42 => (
                    "YM0W",
                    format!("entry reg={:02X} val={:02X} a5={:06X}", cpu.d[0], cpu.d[1], cpu.a[5]),
                ),
                0x38B8C => ("YM0W_DATA", format!("w4001 val={:02X}", cpu.d[1])),
                0x38B9C => (
                    "YM1W",
                    format!("entry reg={:02X} val={:02X} d2={:02X}", cpu.d[0], cpu.d[1], cpu.d[2]),
                ),
                0x38BFC => ("YM1W_DATA", format!("w4003 val={:02X}", cpu.d[1])),
                0x38B68 => ("POLL0", format!("tst1f2a a5={:06X}", cpu.a[5])),
                0x38BD8 => ("POLL1", format!("tst1f2a a5={:06X}", cpu.a[5])),
                0x38B70 => ("BUSY0", "release+delay".to_string()),
                0x38BE0 => ("BUSY1", "release+delay".to_string()),
                0x38B5E => ("GRANT0", "bset a11100".to_string()),
                0x38BCE => ("GRANT1", "bset a11100".to_string()),
                _ => return,
            };
            log!(w, seq, cf, cl, cyc, kind, info);
        }));
    }

    // 2) $A01F2A 读钩子（68k 轮询读值）
    {
        let w = Rc::clone(&w);
        let seq = Rc::clone(&seq);
        let cf = Rc::clone(&cf);
        let cl = Rc::clone(&cl);
        let fmin = fmin;
        sys.a01f2a_read_watch = Some(Box::new(move |pc, val| {
            if cf.get() < fmin {
                return;
            }
            log!(w, seq, cf, cl, "-", "R_1F2A", format!("val={:02X} pc={:06X}", val, pc));
        }));
    }

    // 3) Z80 RAM 写钩子（Z80 侧 $1F2A/$1FFD/$1FFE/$1FFF 写者）
    {
        let w = Rc::clone(&w);
        let seq = Rc::clone(&seq);
        let cf = Rc::clone(&cf);
        let cl = Rc::clone(&cl);
        let fmin = fmin;
        sys.z80.ram_write_watch = Some(Box::new(move |addr, val, pc| {
            if cf.get() < fmin {
                return;
            }
            if matches!(addr, 0x1F2A | 0x1FFD | 0x1FFE | 0x1FFF | 0x1F87) {
                log!(
                    w,
                    seq,
                    cf,
                    cl,
                    "-",
                    "Z80W",
                    format!("ram={:04X} val={:02X} zpc={:04X}", addr, val, pc)
                );
            }
        }));
    }

    // 4) WRAM 写监视（P19f：$F500-$F5FF 全段；P17-P19e 为 $F50E-$F517）
    sys.wram_watch = Some((0xF500, 0xF5FF));
    {
        let w = Rc::clone(&w);
        let seq = Rc::clone(&seq);
        let cf = Rc::clone(&cf);
        let cl = Rc::clone(&cl);
        let fmin = fmin;
        sys.trace = Some(Box::new(move |ev| {
            if cf.get() < fmin {
                return;
            }
            match ev.kind {
                TraceKind::WramWrite => {
                    log!(
                        w,
                        seq,
                        cf,
                        cl,
                        "-",
                        "WRAMW",
                        format!("off={:04X} val={:02X} pc={:06X}", ev.addr, ev.value, ev.pc)
                    );
                }
                TraceKind::Vint => {
                    log!(w, seq, cf, cl, "-", "VINT", format!("pc={:06X}", ev.pc));
                }
                TraceKind::DmaStart => {
                    log!(
                        w,
                        seq,
                        cf,
                        cl,
                        "-",
                        "DMA",
                        format!("addr={:04X} stall={}", ev.addr, ev.value)
                    );
                }
                _ => {}
            }
        }));
    }

    for f in 0..frames {
        cf.set(f);
        for line in 0..262u16 {
            cl.set(line);
            sys.run_line();
        }
    }
    w.borrow_mut().flush().unwrap();
    eprintln!(
        "p17_chain_probe 完成 → {} (instr={})",
        out,
        sys.cpu.instr_count
    );
}
