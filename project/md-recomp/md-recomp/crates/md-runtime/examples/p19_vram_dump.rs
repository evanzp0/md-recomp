//! P19a 诊断：指定帧导出引擎 VRAM/CRAM/VSRAM + VDP 寄存器（对齐 v13 dump 口径）。
//!
//! 用法: p19_vram_dump <rom> <f1,f2,...> <out_dir>
use md_runtime::system::System;
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p19_vram_dump <rom> <f1,f2,...> <out_dir>");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let targets: Vec<u64> = args[2]
        .split(',')
        .map(|s| s.trim().parse().expect("帧号需为数字"))
        .collect();
    let outdir = &args[3];
    fs::create_dir_all(outdir).unwrap();

    let mut sys = System::new(rom);
    for f in 0..=*targets.iter().max().unwrap_or(&0) {
        sys.run_frame();
        if targets.contains(&(f + 1)) {
            // 帧界（run_frame 结束 = 帧末稳定点）
            let fr = f + 1;
            fs::write(
                format!("{outdir}/eng_vram_f{fr:04}.bin"),
                &sys.vdp.vram,
            )
            .unwrap();
            fs::write(
                format!("{outdir}/eng_cram_f{fr:04}.bin"),
                &sys.vdp.cram,
            )
            .unwrap();
            fs::write(
                format!("{outdir}/eng_vsram_f{fr:04}.bin"),
                &sys.vdp.vsram,
            )
            .unwrap();
            let regs: String = sys
                .vdp
                .regs
                .iter()
                .enumerate()
                .map(|(i, r)| format!("reg{:02X}={:02X}", i, r))
                .collect::<Vec<_>>()
                .join(" ");
            fs::write(format!("{outdir}/eng_regs_f{fr:04}.txt"), regs).unwrap();
            fs::write(format!("{outdir}/eng_wram_f{fr:04}.bin"), &sys.wram).unwrap();
            eprintln!(
                "f{fr}: DMA rom={} copy={} fill={} vram_writes={}",
                sys.vdp.stat.dma_from_rom_count,
                sys.vdp.stat.dma_copy_count,
                sys.vdp.stat.dma_fill_count,
                sys.vdp.stat.vram_writes,
            );
            eprintln!("已导出 f{fr}");
        }
    }
    eprintln!("p19_vram_dump 完成 → {outdir}");
}
