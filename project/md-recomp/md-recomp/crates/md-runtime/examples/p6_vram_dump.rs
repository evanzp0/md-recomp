//! P6 §6.4 探针：跑 N 帧后导出引擎 VRAM/CRAM/VSRAM 快照。
//! 用法: cargo run -p md-runtime --example p6_vram_dump -- <rom> <frames> <out_prefix>

use md_runtime::system::System;
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p6_vram_dump <rom> <frames> <out_prefix>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().expect("frames 需为数字");
    let prefix = &args[3];

    let mut sys = System::new(rom);
    sys.run_frames(frames);

    fs::write(format!("{prefix}_vram_f{frames:04}.bin"), &sys.vdp.vram).unwrap();
    fs::write(format!("{prefix}_cram_f{frames:04}.bin"), &sys.vdp.cram).unwrap();
    fs::write(format!("{prefix}_vsram_f{frames:04}.bin"), &sys.vdp.vsram).unwrap();
    println!(
        "f{frames}: vram_writes={} dma_copy={} dma_fill={} pc={:06X}",
        sys.vdp.stat.vram_writes,
        sys.vdp.stat.dma_copy_count,
        sys.vdp.stat.dma_fill_count,
        sys.cpu.pc
    );
}
