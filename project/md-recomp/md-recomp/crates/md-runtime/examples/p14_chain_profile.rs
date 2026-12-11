//! P14 诊断：声音 V-int 链路时长与 YM 写节奏剖析（对拍 GPGX v10）。
//!
//! 背景（P13→P14）：GPGX v10 在 f744 的 09 态 H-int（l≈204）进入时
//! $F50E bit7 仍为 1（V-int $2EE4 写 0x80 后链路尚未到 $2F6E clr），
//! 于是 bset#6 → C1/C0（bit6 首次出现）。引擎侧同一长链在 92 行内
//! 完成（clr 早于 l=204），bit7 被清 → 无 bit6。本探针逐行记录：
//!   - $F50E/$F510/$F512 变化
//!   - 68k 直写 YM 数据口计数增量（w68k_writes）
//!   - Z80 侧 YM 写增量（z80_writes）
//!   - 行末 68k PC（判定是否停在 $38B56 直写轮询环）
//!   - 68k 指令数增量
//! 用于量化引擎链路时长构成，并与 GPGX v10 的 158 次/帧 YM 突发对拍。
//!
//! 用法：cargo run -p md-runtime --example p14_chain_profile --
//!       <rom> <frames> <f0> <f1> <out_csv>
use md_runtime::system::System;
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("用法: p14_chain_profile <rom> <frames> <f0> <f1> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let f0: u64 = args[3].parse().unwrap();
    let f1: u64 = args[4].parse().unwrap();
    let out = &args[5];

    let mut sys = System::new(rom);
    let mut w = BufWriter::new(File::create(out).unwrap());
    writeln!(
        w,
        "frame,line,f50e,f510h,f510l,f512h,f512l,ym68k_d,z80w_d,pc,instr_d"
    )
    .unwrap();

    let mut last = (
        sys.ym.stat.w68k_writes,
        sys.ym.stat.z80_writes,
        sys.cpu.instr_count,
    );
    for f in 0..frames {
        for line in 0..262u16 {
            let (y0, z0, i0) = last;
            sys.run_line();
            let y1 = sys.ym.stat.w68k_writes;
            let z1 = sys.ym.stat.z80_writes;
            let i1 = sys.cpu.instr_count;
            last = (y1, z1, i1);
            if f < f0 || f > f1 {
                continue;
            }
            // 只记录有 YM 写或有 VM 链状态变化的行 + 每行 PC 快照
            writeln!(
                w,
                "{},{},{:02X},{:02X},{:02X},{:02X},{:02X},{},{},{:06X},{}",
                f,
                line,
                sys.wram[0xF50E],
                sys.wram[0xF510],
                sys.wram[0xF511],
                sys.wram[0xF512],
                sys.wram[0xF513],
                y1 - y0,
                z1 - z0,
                sys.cpu.pc,
                i1 - i0
            )
            .unwrap();
        }
    }
    w.flush().unwrap();
    println!("p14_chain_profile 完成 → {out}");
}
