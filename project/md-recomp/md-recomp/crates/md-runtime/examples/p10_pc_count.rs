//! P10 临时探针：关键声音链 PC 执行计数。
use md_runtime::system::System;
use std::cell::RefCell;
use std::rc::Rc;

const WATCH: [(u32, &str); 12] = [
    (0x319A, "Hint入口(蹦床源)"),
    (0x31AC, "Hint<2分支(B8)"),
    (0x3236, "Hint==2分支(DF)"),
    (0x3244, "Hint稳态分支"),
    (0x3254, "稳态:$A01FFF=1"),
    (0x32D6, "稳态尾:$32D6(bit6设)"),
    (0x32DC, "bset#6,$F50E"),
    (0x32EC, "稳态尾:$A01FFF=0"),
    (0x2E5E, "Vint入口"),
    (0x2E6C, "Vint:$A01FFF=1"),
    (0x307C, "VM入口"),
    (0x37704, "VM邮箱提交点"),
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).unwrap();
    let frames: u64 = args[2].parse().unwrap();
    let mut sys = System::new(rom);
    let counts = Rc::new(RefCell::new(vec![0u64; WATCH.len()]));
    let c2 = counts.clone();
    sys.cpu.trace_instr = Some(Box::new(move |pc, _op, _cpu| {
        let mut c = c2.borrow_mut();
        for (i, (w, _)) in WATCH.iter().enumerate() {
            if pc == *w {
                c[i] += 1;
            }
        }
    }));
    for f in 0..frames {
        sys.run_frame();
    }
    let c = counts.borrow();
    println!("=== {} 帧关键 PC 执行计数 ===", frames);
    for (i, (_, name)) in WATCH.iter().enumerate() {
        println!("  ${:06X} {}: {}", WATCH[i].0, name, c[i]);
    }
}
