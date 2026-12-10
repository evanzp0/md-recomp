//! 校验和循环探针（根因三上游定位，P2-ORACLE-FIX-001 诊断）：
//! 用真实 ROM 字节 + 最小总线，逐条 step 68k 观察 ROM $4302 起的
//! 校验和循环（ADD.W (A0)+,D1 / 0xB088 / BCC $4312）的引擎实际行为，
//! 与 GPGX oracle（f30-f394 帧界 PC 恒 4312/4314/4316，约 1.5M 迭代）
//! 对拍。
//!
//! 用法：cargo run -p md-runtime --example checksum_probe -- <rom> [max_instr]
use md_runtime::bus::Bus;
use md_runtime::cpu::M68000;
use std::fs;

struct ProbeBus {
    rom: Vec<u8>,
}

impl ProbeBus {
    fn l(&self, a: u32) -> u32 {
        let a = (a as usize) & 0xFFFFFF;
        if a + 4 <= self.rom.len() {
            ((self.rom[a] as u32) << 24)
                | ((self.rom[a + 1] as u32) << 16)
                | ((self.rom[a + 2] as u32) << 8)
                | (self.rom[a + 3] as u32)
        } else {
            0xFFFF_FFFF
        }
    }
}

impl Bus for ProbeBus {
    fn read8(&mut self, addr: u32) -> u8 {
        let a = (addr & 0xFFFFFF) as usize;
        if a < self.rom.len() {
            self.rom[a]
        } else {
            0xFF
        }
    }
    fn write8(&mut self, _addr: u32, _val: u8) {}
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("用法: checksum_probe <rom> [max_instr]");
        std::process::exit(2);
    }
    let rom = fs::read(&args[1]).expect("读 ROM 失败");
    let max_instr: u64 = if args.len() > 2 { args[2].parse().unwrap() } else { 60000 };

    println!("ROM len = 0x{:X}", rom.len());
    println!("头部 $18E 校验和 = {:04X}", ((rom[0x18E] as u16) << 8) | rom[0x18F] as u16);
    println!("mem32[$1A4]（EOR/CMP 目标初值候选）= {:08X}", {
        let b = &rom[0x1A4..0x1A8];
        (b[0] as u32) << 24 | (b[1] as u32) << 16 | (b[2] as u32) << 8 | b[3] as u32
    });

    // 手动搭建：PC=$4302（循环入口前三条：A0/D0 已由 $4302-$430E 建立）。
    // 这里从 $4302 完整跑（MOVEA/MOVEA/MOVE.L/MOVEQ 循环引导 4 条）。
    let mut cpu = M68000::new();
    cpu.pc = 0x0004_302;
    cpu.a[7] = 0x0100_0000;
    cpu.supervisor = true;
    cpu.ipl = 7;
    let mut bus = ProbeBus { rom };

    // 逐条 step，观测 A0/D0/D1 与 PC。
    let mut iter = 0u64;
    let mut cycles_at_iter_start = 0u64;
    let mut last_pc = 0u32;
    let mut first = true;
    for i in 0..max_instr {
        let pc0 = cpu.pc;
        let a0 = cpu.a[0];
        let d0 = cpu.d[0];
        let d1 = cpu.d[1];
        let c = cpu.step(&mut bus) as u64;
        let _ = c;
        if i < 6 || first {
            println!(
                "step {:>8}: pc={:06X}→{:06X} A0={:06X} D0={:08X} D1={:04X} cycles={}",
                i, pc0, cpu.pc, cpu.a[0], cpu.d[0], cpu.d[1] & 0xFFFF, cpu.cycles
            );
            first = false;
        }
        // 统计循环迭代：pc 回到 0x4312 视为一次迭代头
        if cpu.pc == 0x4312 {
            if iter > 0 && iter % 200000 == 0 {
                let dc = cpu.cycles - cycles_at_iter_start;
                println!(
                    "  iter {}: 平均 {:.2} cy/迭代（最近 200k 迭代 {} cy，pc 前值 {:06X}）",
                    iter,
                    dc as f64 / 200000.0,
                    dc,
                    last_pc
                );
            }
            cycles_at_iter_start = cpu.cycles;
            iter += 1;
        }
        last_pc = cpu.pc;
        // 循环退出：PC 离开 0x4312..=0x4318 区间（BCC 目标之外）
        if cpu.pc > 0x4318 && !((0x4312..=0x4317).contains(&cpu.pc)) {
            println!(
                "*** 循环退出于 step {}：pc={:06X} A0={:06X} D0={:08X} D1={:04X} 迭代数≈{}",
                i, cpu.pc, cpu.a[0], cpu.d[0], cpu.d[1] & 0xFFFF, iter
            );
            println!(
                "    退出点 mem32[A0]（若仍在 ROM）= {:08X}，总周期 {}，cy/迭代 = {:.2}",
                bus.l(cpu.a[0]),
                cpu.cycles,
                cpu.cycles as f64 / iter.max(1) as f64
            );
            return;
        }
    }
    println!("*** {} 条指令内循环未退出（A0={:06X} 迭代数≈{}）", max_instr, cpu.a[0], iter);
}
