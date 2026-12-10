use md_runtime::system::System;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).unwrap();
    let frames: u64 = args[2].parse().unwrap();
    let mut sys = System::new(rom);
    for _ in 0..frames { sys.run_frame(); }
    let nz: Vec<usize> = sys.low_ram.iter().enumerate().filter(|(_, &b)| b != 0).map(|(i, _)| i).collect();
    println!("frame={} low_ram 非零字节数: {}", frames, nz.len());
    if !nz.is_empty() {
        // 压缩成区间
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < nz.len() {
            let st = nz[i]; let mut en = nz[i];
            while i + 1 < nz.len() && nz[i+1] == nz[i]+1 { i += 1; en = nz[i]; }
            runs.push((st, en)); i += 1;
        }
        for (s, e) in runs.iter().take(20) {
            let seg: Vec<String> = sys.low_ram[*s..=*e].iter().map(|b| format!("{b:02X}")).collect();
            println!("  ${:04X}-${:04X}: {}", s+0x8000, e+0x8000, seg.join(" "));
        }
        if runs.len() > 20 { println!("  ...共 {} 段", runs.len()); }
    }
}
