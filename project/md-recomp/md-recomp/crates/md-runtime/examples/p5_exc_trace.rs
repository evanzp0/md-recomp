//! P5 根因十探针：异常逐笔记录（向量/保存PC/故障地址/帧号）+ VDP reg#1 与
//! CPU 停机态帧界快照。用于定位引擎 f294 CK_DONE 后 3 次异常与 STOP $3FE。
//!
//! 用法：cargo run -p md-runtime --example p5_exc_trace -- <rom> <frames> <out_csv>
use md_runtime::system::{System, TraceKind};
use std::cell::Cell;
use std::fs;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p5_exc_trace <rom> <frames> <out_csv>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap_or(310);
    let out = &args[3];

    let mut sys = System::new(rom);
    sys.wram_watch = Some((0x0000, 0xFFFF));

    let cur_frame = Rc::new(Cell::new(0u64));
    let log = Rc::new(std::cell::RefCell::new(BufWriter::new(
        fs::File::create(out).expect("创建输出失败"),
    )));

    // 异常逐笔记录
    {
        let lg = Rc::clone(&log);
        let fr = Rc::clone(&cur_frame);
        sys.cpu.on_exception = Some(Box::new(move |vector, pc, fault| {
            let mut w = lg.borrow_mut();
            let _ = writeln!(
                w,
                "{},EXC,vec={},pc={:04X},fault={:08X}",
                fr.get(),
                vector,
                pc,
                fault
            );
        }));
    }
    // WRAM 写事件（含写者 PC）
    {
        let lg = Rc::clone(&log);
        let fr = Rc::clone(&cur_frame);
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::WramWrite {
                let mut w = lg.borrow_mut();
                let _ = writeln!(
                    w,
                    "{},WR,pc={:04X},a={:04X},v={:02X}",
                    fr.get(),
                    ev.pc,
                    ev.addr,
                    ev.value
                );
            }
        }));
    }
    // 帧界快照：reg#1 / ipl / stopped / pc / F501 / FF08
    {
        let lg = Rc::clone(&log);
        let fr = Rc::clone(&cur_frame);
        sys.frame_boundary_cb = Some(Box::new(move |s| {
            let f501 = s.wram[0xF501];
            let ff08 = s.wram[0xFF08];
            let mut w = lg.borrow_mut();
            let _ = writeln!(
                w,
                "{},BND,reg1={:02X},ipl={},stopped={},pc={:04X},f501={:02X},ff08={:02X},exc={},vint_line_done",
                fr.get(),
                s.vdp.regs[1],
                s.cpu.ipl,
                s.cpu.stopped,
                s.cpu.pc,
                f501,
                ff08,
                s.cpu.exc_count
            );
        }));
    }

    // 帧号同步：frame_boundary_cb 在帧界以 &System 调用；这里用包装法在 run_frames
    // 外层维护帧号 —— System 无公开帧号回调前的简法：逐帧手动跑。
    let mut w = log.borrow_mut();
    let _ = writeln!(w, "# p5_exc_trace frames={} rom_hash_idx=0", frames);
    drop(w);

    for _ in 0..frames {
        sys.run_frame();
        cur_frame.set(sys.frame);
    }

    let mut w = log.borrow_mut();
    let _ = writeln!(
        w,
        "# final: pc={:04X} sp={:08X} stopped={} halted={} exc={} last_vec={} instr={} cycles={}",
        sys.cpu.pc,
        sys.cpu.a[7],
        sys.cpu.stopped,
        sys.cpu.halted,
        sys.cpu.exc_count,
        sys.cpu.last_vector,
        sys.cpu.instr_count,
        sys.cpu.cycles
    );
    let _ = writeln!(
        w,
        "# vdp regs[0]={:02X} regs[1]={:02X} regs[10]={:02X} vram_w={} dma_fill={} dma_copy={}",
        sys.vdp.regs[0],
        sys.vdp.regs[1],
        sys.vdp.regs[10],
        sys.vdp.stat.vram_writes,
        sys.vdp.stat.dma_fill_count,
        sys.vdp.stat.dma_copy_count    );
    w.flush().ok();
    println!("p5_exc_trace 完成 -> {}", out);
}
