//! P4 根因十分析 probe：合并 trace_instr（分支状态机关键 PC + V-int ISR
//! 入口/出口）与 WRAM 写监视，按时间序落盘，用于重建引擎侧 $080C 调度流。
//!
//! 用法：cargo run -p md-runtime --example p4_exec_trace -- <rom> <frames> <out_csv>
use md_runtime::system::{System, TraceKind};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{BufWriter, Write};
use std::rc::Rc;

/// 关注的 PC（分支状态机 + ISR 界标）
const WATCH_PCS: [(u32, &str); 57] = [
    (0x0800, "BM_LOAD"),      // 步列表装载
    (0x0804, "BM_GATE3"),
    (0x080C, "BM_STEP"),
    (0x0814, "BM_BCLR"),
    (0x081C, "BM_FETCH"),
    (0x082C, "BM_DISPATCH"),
    (0x0838, "BM_END"),
    (0x0846, "BM_COPY"),
    (0x084A, "BM_C_RDDEST"),
    (0x084E, "BM_C_RDCNT"),
    (0x0850, "BM_COPY_SAVE"),
    (0x0854, "BM_C_MVD1"),
    (0x0856, "BM_C_LSR"),
    (0x0858, "BM_C_SUBQ"),
    (0x085A, "BM_C_LONGLP"),
    (0x085C, "BM_C_DBRA"),
    (0x0860, "BM_C_ANDI"),
    (0x0864, "BM_C_BEQ"),
    (0x0866, "BM_C_SUBQ1"),
    (0x0868, "BM_COPY_TAIL"),
    (0x086A, "BM_C_DBRA1"),
    (0x086E, "BM_COPY_DONE"),
    (0x0876, "BM_ST2"),
    (0x08A2, "BM_ST4"),
    (0x08C8, "BM_ST6"),
    (0x2E5E, "ISR_ENTER"),
    (0x2E9A, "ISR_MOVEM"),
    (0x2E9E, "ISR_RTE"),
    (0x2EDE, "ISR_JMPMT"),
    (0x40D0, "HK_40D0"),
    (0x40FA, "HK_40FA"),
    (0x4120, "HK_4120"),
    (0x4136, "HK_4136"),
    (0x4140, "HK_4140"),
    (0x415E, "HK_415E"),
    (0x4196, "HK_4196"),
    (0x419A, "HK_419A"),
    (0x41A4, "HK_41A4"),
    (0x41B6, "HK_41B6"),
    (0x41BC, "HK_41BC"),
    (0x41C8, "HK_41C8"),
    (0x41D2, "HK_41D2"),
    (0x4302, "CK_START"),
    (0x4318, "CK_DONE"),
    (0x431E, "CK_CMP"),
    (0x4320, "CK_BEQ"),
    (0x3592, "TD_START"),
    (0x219AC, "HK_MTASK"),
    (0x219D6, "MT_RET1"),
    (0x219E8, "MT_RET2"),
    (0x375A6, "HK_CVM"),
    (0x307C, "HK_307C"),
    (0x3596, "TD_REC"),
    (0x35A4, "TD_STEP"),
    (0x359E, "TD_PUSH"),
    (0x35AE, "TD_SKIP40"),
    (0x35B6, "TD_SKIPLP"),];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p4_exec_trace <rom> <frames> <out_csv>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().expect("frames");
    let out = &args[3];

    let mut sys = System::new(rom);
    // P4 验证轮：全 WRAM 写监视（含 $FFFE00-$FFFFFF 栈区）——验证主任务
    // rts($219E8, a7=$FFFE2C) 与 ISR movem(a7=$FFFE64) 之间 a7 漂移 0x38 的
    // 假设：bsr 返回地址槽 $FFFE28 被通道 VM 覆写。
    sys.wram_watch = Some((0x0000, 0xFFFF));

    let log: Rc<RefCell<BufWriter<fs::File>>> = Rc::new(RefCell::new(BufWriter::new(
        fs::File::create(out).expect("创建输出失败"),
    )));
    let cur_frame: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    let seq: Rc<Cell<u64>> = Rc::new(Cell::new(0));

    // WRAM 写事件（含写者 PC）
    {
        let lg = Rc::clone(&log);
        let f2 = Rc::clone(&cur_frame);
        let sq = Rc::clone(&seq);
        sys.trace = Some(Box::new(move |ev| {
            if ev.kind == TraceKind::WramWrite {
                let n = sq.get();
                sq.set(n + 1);
                let mut w = lg.borrow_mut();
                let _ = writeln!(w, "{n},f={},WR,pc={:04X},a={:04X},v={:02X}", f2.get(), ev.pc, ev.addr, ev.value);
            }
        }));
    }
    // 指令尾环：MT_RET2 ($219E8) 命中时 dump 前 140 条指令流 + 栈窗
    // $FFFE1C-$FFFE30，用于钉死 a7 由 $FFFE28 漂移到 $FFFE2C 的指令级来源。
    let ring: Rc<std::cell::RefCell<Vec<(u32, u16)>>> =
        Rc::new(std::cell::RefCell::new(Vec::with_capacity(144)));
    {
        let lg = Rc::clone(&log);
        let f2 = Rc::clone(&cur_frame);
        let sq = Rc::clone(&seq);
        let ring_w = Rc::clone(&ring);
        sys.cpu.trace_instr = Some(Box::new(move |pc, op, cpu| {
            {
                let mut r = ring_w.borrow_mut();
                if r.len() >= 140 {
                    r.remove(0);
                }
                r.push((pc, op));
            }
            if let Some((_, tag)) = WATCH_PCS.iter().find(|(p, _)| *p == pc) {
                let n = sq.get();
                sq.set(n + 1);
                let mut w = lg.borrow_mut();
                let _ = writeln!(
                    w,
                    "{n},f={},EX,pc={pc:04X},tag={tag},d0={:08X},d1={:08X},a0={:08X},a1={:08X},a2={:08X},a3={:08X},a5={:08X},a7={:08X}",
                    f2.get(), cpu.d[0], cpu.d[1], cpu.a[0], cpu.a[1], cpu.a[2], cpu.a[3], cpu.a[5], cpu.a[7]
                );
                if *tag == "MT_RET2" {
                    // 指令尾环：MT_RET2 前的精确指令流（栈窗已由 WR 事件重建）
                    let tail: String = ring_w
                        .borrow()
                        .iter()
                        .map(|(p, o)| format!("{p:04X}:{o:04X}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    let _ = writeln!(w, "{n},f={},RING,mt_ret2,sp={:08X}| {tail}", f2.get(), cpu.a[7]);
                }
            }
        }));
    }

    for _ in 0..frames {
        cur_frame.set(sys.frame);
        sys.run_frame();
    }
    log.borrow_mut().flush().unwrap();
    println!(
        "p4_exec_trace 完成：{} 帧，CPU pc={:06X} stopped={} exc={}",
        frames, sys.cpu.pc, sys.cpu.stopped, sys.cpu.exc_count
    );
}
