//! P8 状态探针：① boot 期 F57D/F57F/F7D1 写事件（wram_watch 区间）
//! ② e700+ low_ram $8000-$A000 任务表活跃槽快照。
//!
//! 用法：cargo run -p md-runtime --example p8_state_probe -- <rom> <out_csv>
use md_runtime::system::{System, TraceKind};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("用法: p8_state_probe <rom> <out_csv>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let out = &args[2];

    let mut sys = System::new(rom);
    // 监视 F57D-$F7D1 区间（覆盖 F57D/F57F/F7D1）
    sys.wram_watch = Some((0xF57D, 0xF7D1));

    let w = Rc::new(RefCell::new(
        std::io::BufWriter::new(std::fs::File::create(out).unwrap()),
    ));
    let f2 = Rc::new(std::cell::Cell::new(0u64));
    let w2 = Rc::clone(&w);
    let f3 = Rc::clone(&f2);
    sys.trace = Some(Box::new(move |ev| {
        if let TraceKind::WramWrite = ev.kind {
            let _ = writeln!(
                w2.borrow_mut(),
                "{},{:04X},{:02X},{:06X}",
                f3.get(),
                ev.addr,
                ev.value,
                ev.pc
            );
        }
    }));

    for f in 0..=715u64 {
        f2.set(f);
        sys.run_frame();
        if (700..=715).contains(&f) {
            // 任务表活跃槽：低 RAM $8000-$A000，0x40 步长
            let mut active = Vec::new();
            for slot in 0..128usize {
                let off = slot * 0x40;
                let p = ((sys.low_ram[off] as u32) << 24)
                    | ((sys.low_ram[off + 1] as u32) << 16)
                    | ((sys.low_ram[off + 2] as u32) << 8)
                    | (sys.low_ram[off + 3] as u32);
                if p != 0 {
                    active.push(format!("slot{slot}={p:06X}"));
                }
            }
            let nz: usize = sys.low_ram.iter().filter(|&&b| b != 0).count();
            let _ = writeln!(
                w.borrow_mut(),
                "SLOT,e{f:04},active={},nonzero={},{}",
                active.len(),
                nz,
                active.join(" ")
            );
        }
    }
    w.borrow_mut().flush().unwrap();
    println!("完成 -> {out}");
}
