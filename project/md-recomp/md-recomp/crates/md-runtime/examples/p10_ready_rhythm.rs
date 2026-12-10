//! P10 诊断：ready（Z80 RAM $1F2A）脉冲节奏引擎侧观测。
//!
//! 与 v7 dump（bizhawk_p9_ready_train_v7.lua）观测口径对齐：
//! - 逐扫描线采样 $1F2A，记录 00↔非0 转变（kind=READY 行，帧/行时间戳）；
//! - 逐帧界快照：ready 值、YM Timer A/B 溢出累计、timer 重载值/控制、
//!   分侧 YM 写计数、Z80 PC/bank/halted、YM INT 线（kind=FRAME 行）；
//! - 68k 读/写 $A01F2A 事件流（镜像 Lua R_A01F2A/W_A01F2A 钩子：每帧限
//!   8 条常规 + 值翻转不限；全量计数经 events 摘要行 [COUNTS] 输出），
//!   事件 CSV 格式与 GPGX v7 完全一致（frame,kind,dom,addr,value,pc）。
//!
//! 用法：cargo run -p md-runtime --example p10_ready_rhythm --
//!       <rom> <frames> <out_rhythm.csv> <out_events.csv>
use md_runtime::system::System;
use std::cell::RefCell;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

const POLL_LOG_PER_FRAME: u32 = 8;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p10_ready_rhythm <rom> <frames> <out_rhythm.csv> [out_events.csv]");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let out = &args[3];
    let out_ev = if args.len() > 4 {
        args[4].clone()
    } else {
        format!("{}.events.csv", out.trim_end_matches(".csv"))
    };

    let mut sys = System::new(rom);

    // 事件流共享状态（probe 循环与钩子闭包之间）
    #[derive(Default)]
    struct EvCtx {
        frame: u64,
        cnt: u32,
        last: Option<u8>,
        n_r: u64,
        n_w: u64,
    }
    let ctx = Rc::new(RefCell::new(EvCtx::default()));
    let ev_file = File::create(&out_ev).expect("建事件流输出失败");
    let ev_writer = Rc::new(RefCell::new(BufWriter::new(ev_file)));
    writeln!(ev_writer.borrow_mut(), "frame,kind,dom,addr,value,pc").unwrap();

    // R_A01F2A 读钩子（镜像 Lua on_poll_read：计数全量，限流记录）
    let ctx_r = ctx.clone();
    let w_r = ev_writer.clone();
    sys.a01f2a_read_watch = Some(Box::new(move |pc, val| {
        let mut c = ctx_r.borrow_mut();
        c.n_r += 1;
        let flip = c.last.map_or(true, |lv| lv != val);
        if c.cnt < POLL_LOG_PER_FRAME || flip {
            c.cnt += 1;
            c.last = Some(val);
            let mut w = w_r.borrow_mut();
            writeln!(w, "{},R_A01F2A,MAIN,A01F2A,{:02X},{:06X}", c.frame, val, pc).unwrap();
        }
    }));
    // W_A01F2A 写钩子（全量）
    let ctx_w = ctx.clone();
    let w_w = ev_writer.clone();
    sys.a01f2a_write_watch = Some(Box::new(move |pc, val| {
        let mut c = ctx_w.borrow_mut();
        c.n_w += 1;
        let mut w = w_w.borrow_mut();
        writeln!(w, "{},W_A01F2A,MAIN,A01F2A,{:02X},{:06X}", c.frame, val, pc).unwrap();
    }));
    // Z80 RAM 写监视（$1F2A/$1FFE/$1FFD/$1FFF，Z80 总线级；写者两侧均可捕获）
    let ctx_z = ctx.clone();
    let w_z = ev_writer.clone();
    sys.z80.ram_write_watch = Some(Box::new(move |addr, val, pc| {
        if matches!(addr, 0x1F2A | 0x1FFE | 0x1FFD | 0x1FFF) {
            let c = ctx_z.borrow();
            let mut w = w_z.borrow_mut();
            writeln!(w, "{},ZW,MAIN,{:04X},{:02X},{:04X}", c.frame, addr, val, pc).unwrap();
        }
    }));

    let f = File::create(out).expect("建输出失败");
    let mut w = BufWriter::new(f);
    writeln!(
        w,
        "kind,frame,line,ready,ovf_a_cnt,ovf_b_cnt,ta_load,tb_load,ctl27,int_line,w68k_w,z80_w,z80_pc,z80_bank,z80_halted,r_polls"
    )
    .unwrap();

    let mut prev_ready = sys.z80.ram[0x1F2A];
    let mut fidx: u64 = 0;
    for _ in 0..frames {
        {
            let mut c = ctx.borrow_mut();
            c.frame = fidx;
            c.cnt = 0;
        }
        for line in 0..262u16 {
            sys.run_line();
            let cur = sys.z80.ram[0x1F2A];
            if cur != prev_ready {
                writeln!(
                    w,
                    "READY,{},{},{:#04x},{},{},{},{},{},{},{},{},{:#06x},{},{},{}",
                    fidx,
                    line,
                    cur,
                    sys.ym.stat.ovf_a_count,
                    sys.ym.stat.ovf_b_count,
                    sys.ym.timer_a_load(),
                    sys.ym.timer_b_load(),
                    sys.ym.timer_ctl(),
                    sys.ym.int_line() as u8,
                    sys.ym.stat.w68k_writes,
                    sys.ym.stat.z80_writes,
                    sys.z80.pc,
                    sys.z80.bank,
                    sys.z80.halted as u8,
                    ctx.borrow().n_r
                )
                .unwrap();
                prev_ready = cur;
            }
        }
        // 帧界快照（本帧 262 行跑完；采样值取帧末）
        writeln!(
            w,
            "FRAME,{},{},{:#04x},{},{},{},{},{},{},{},{},{:#06x},{},{},{}",
            fidx,
            262,
            sys.z80.ram[0x1F2A],
            sys.ym.stat.ovf_a_count,
            sys.ym.stat.ovf_b_count,
            sys.ym.timer_a_load(),
            sys.ym.timer_b_load(),
            sys.ym.timer_ctl(),
            sys.ym.int_line() as u8,
            sys.ym.stat.w68k_writes,
            sys.ym.stat.z80_writes,
            sys.z80.pc,
            sys.z80.bank,
            sys.z80.halted as u8,
            ctx.borrow().n_r
        )
        .unwrap();
        fidx += 1;
    }
    w.flush().unwrap();
    ev_writer.borrow_mut().flush().unwrap();
    let c = ctx.borrow();
    let ev_lines = std::fs::read_to_string(&out_ev).unwrap().lines().count() as u64 - 1;
    println!(
        "p10_ready_rhythm 完成: {} 帧 -> {}（ovf_a={} ovf_b={} w68k={} z80={} R_A01F2A 总读={} 事件流行数={} W_A01F2A 总写={}; 事件流 {}）",
        frames,
        out,
        sys.ym.stat.ovf_a_count,
        sys.ym.stat.ovf_b_count,
        sys.ym.stat.w68k_writes,
        sys.ym.stat.z80_writes,
        c.n_r,
        ev_lines,
        c.n_w,
        out_ev
    );
}
