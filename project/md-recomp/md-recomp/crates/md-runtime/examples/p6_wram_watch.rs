//! P6 §6.2 诊断探针 2：帧界 WRAM 观测（对齐 v4 frames.csv 扩列）。
//!
//! 用法：cargo run -p md-runtime --example p6_wram_watch -- <frames> <rom_path> <out_csv>
//!
//! 每 帧 界（run_frame 后）采样与 bizhawk_p4_branch_trace_v4.lua 同名地址：
//!   r16be: F500/F514/F518/F52E/F530/F540/F552/F554/F560/F532/F534/F542/F544
//!          F566/F568/F578/F57A/F57C/F57E/F582/F584/F586/F588/F512/F510/F563/F807
//!   u8   : F50E/F50F/F54E/F55A/F55B/F562/F80E
//! 输出 CSV：frame + 十六进制值列（与 GPGX frames.csv 同名列可直接 diff）。

use md_runtime::system::System;

/// (列名, 地址, 是否字读)
const WATCHES: &[(&str, u32, bool)] = &[
    ("f500", 0xF500, true),
    ("f50e", 0xF50E, false),
    ("f50f", 0xF50F, false),
    ("f514", 0xF514, true),
    ("f518", 0xF518, true),
    ("f52e", 0xF52E, true),
    ("f530", 0xF530, true),
    ("f540", 0xF540, true),
    ("f54e", 0xF54E, false),
    ("f552", 0xF552, true),
    ("f554", 0xF554, true),
    ("f55a", 0xF55A, false),
    ("f55b", 0xF55B, false),
    ("f560", 0xF560, true),
    ("f562", 0xF562, false),
    ("f512", 0xF512, true),
    ("f510", 0xF510, true),
    ("f563", 0xF563, true),
    ("f807", 0xF807, true),
    ("f80e", 0xF80E, false),
    ("f532", 0xF532, true),
    ("f534", 0xF534, true),
    ("f542", 0xF542, true),
    ("f544", 0xF544, true),
    ("f566", 0xF566, true),
    ("f568", 0xF568, true),
    ("f578", 0xF578, true),
    ("f57a", 0xF57A, true),
    ("f57c", 0xF57C, true),
    ("f57e", 0xF57E, true),
    ("f582", 0xF582, true),
    ("f584", 0xF584, true),
    ("f586", 0xF586, true),
    ("f588", 0xF588, true),
    ("f516", 0xF516, true),
    ("f500w", 0xF500, true),
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p6_wram_watch <frames> <rom_path> <out_csv>");
        std::process::exit(2);
    }
    let frames: u64 = args[1].parse().unwrap();
    let rom = std::fs::read(&args[2]).expect("读 ROM 失败");
    let mut sys = System::new(rom);

    let mut w = csv::Writer::from_writer(std::fs::File::create(&args[3]).unwrap());
    let header: Vec<String> = std::iter::once("frame".to_string())
        .chain(WATCHES.iter().map(|(n, _, _)| n.to_string()))
        .chain(["r0", "r10", "z1ffe", "z1fff", "ipl", "iff1", "hint_hit", "hint_fire"]
            .iter().map(|s| s.to_string()))
        .collect();
    w.write_record(&header).unwrap();

    let mut prev_hit = sys.hint_gate_hit;
    let mut prev_fire = sys.hint_fire_count;
    let mut row: Vec<String> = Vec::new();
    for f in 0..=frames {
        if f > 0 {
            sys.run_frame();
        }
        row.clear();
        row.push(f.to_string());
        for (_, addr, is_word) in WATCHES {
            let off = (*addr & 0xFFFF) as usize;
            let v = if *is_word {
                let hi = sys.wram[off] as u16;
                let lo = sys.wram[(off + 1) & 0xFFFF] as u16;
                (hi << 8) | lo
            } else {
                sys.wram[off] as u16
            };
            row.push(format!("{v:04X}"));
        }
        // P6 追加诊断列：VDP reg#0（H-int 使能 bit4）/ reg#10（间隔）/
        // Z80 RAM $1FFE（命令邮箱）/$1FFF / 68k IPL 掩码 / z80 iff1
        // P6 追加诊断列：VDP reg#0（H-int 使能 bit4）/ reg#10（间隔）/
        // Z80 RAM $1FFE（命令邮箱）/$1FFF / 68k IPL 掩码 / z80 iff1 /
        // 本帧 gate_hit / fire 增量
        let hit_now = sys.hint_gate_hit;
        let fire_now = sys.hint_fire_count;
        let hit_d = hit_now - prev_hit;
        let fire_d = fire_now - prev_fire;
        prev_hit = hit_now;
        prev_fire = fire_now;
        row.push(format!("{:02X}", sys.vdp.regs[0]));
        row.push(format!("{:02X}", sys.vdp.regs[10]));
        row.push(format!("{:02X}", sys.z80.ram[0x1FFE]));
        row.push(format!("{:02X}", sys.z80.ram[0x1FFF]));
        row.push(format!("{}", sys.cpu.ipl));
        row.push(format!("{}", sys.z80.iff1 as u8));
        row.push(format!("{}", hit_d));
        row.push(format!("{}", fire_d));
        w.write_record(&row).unwrap();
    }
    w.flush().unwrap();
    println!(
        "WRAM watch 完成: {} 帧 -> {} | fire={} gate_hit={} gate_blocked={} exc={} instr={}",
        frames, args[3], sys.hint_fire_count, sys.hint_gate_hit,
        sys.hint_gate_blocked, sys.cpu.exc_count, sys.cpu.instr_count
    );
}
