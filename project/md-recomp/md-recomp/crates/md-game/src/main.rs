//! md-game：平台壳 —— headless CLI（M1 交付物）。
//!
//! 用法：
//!   md-game --headless N --rom <path> [--dump frames.jsonl] [--trace-cpu]
//!           [--trace-vdp] [--trace-pc] [--max-instructions K]
//!           [--oracle-csv oracle.csv]
//!
//! 验收命令（task M1-CORE）：
//!   cargo run -p md-game -- --headless 600 --rom <path> --dump frames.jsonl
//!
//! oracle 对照导出（P2 验证文档 §7.2，与 bizhawk_oracle_dump.lua 方法 B
//! 产出的 CSV 逐列对齐，可直接 diff）：
//!   cargo run -p md-game -- --headless 1800 --rom upload/md_yuyusfws.BIN \
//!       --dump frames.jsonl --oracle-csv md_oracle.csv

use md_runtime::system::{System, TraceKind};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut frames: u64 = 60;
    let mut rom_path: Option<String> = None;
    let mut dump_path: Option<String> = None;
    let mut oracle_path: Option<String> = None;
    let mut trace_cpu = false;
    let mut trace_vdp = false;
    let mut trace_pc = false;
    let mut max_instr: u64 = 0;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--headless" => {
                i += 1;
                frames = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(60);
            }
            "--rom" => {
                i += 1;
                rom_path = args.get(i).cloned();
            }
            "--dump" => {
                i += 1;
                dump_path = args.get(i).cloned();
            }
            "--oracle-csv" => {
                i += 1;
                oracle_path = args.get(i).cloned();
            }
            "--trace-cpu" => trace_cpu = true,
            "--trace-vdp" => trace_vdp = true,
            "--trace-pc" => trace_pc = true,
            "--max-instructions" => {
                i += 1;
                max_instr = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(0);
            }
            "--help" | "-h" => {
                print_help();
                return;
            }
            other => {
                eprintln!("未知参数: {other}");
                print_help();
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let rom_path = match rom_path {
        Some(p) => p,
        None => {
            eprintln!("缺少 --rom <path>");
            print_help();
            std::process::exit(2);
        }
    };

    let rom = match std::fs::read(&rom_path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("读取 ROM 失败: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "ROM: {} ({} bytes = {:.1} Mbit)",
        rom_path,
        rom.len(),
        rom.len() as f64 / 131072.0
    );

    let mut sys = System::new(rom);
    let pc_samples = std::rc::Rc::new(std::cell::RefCell::new(Vec::<u32>::new()));
    let pc_sink = std::rc::Rc::clone(&pc_samples);
    if trace_cpu || trace_vdp || trace_pc {
        let mut instr_since_print = 0u64;
        sys.trace = Some(Box::new(move |ev| match ev.kind {
            TraceKind::VdpRegWrite => {
                if trace_vdp {
                    println!("[VDP] reg#{} = {:02X}", ev.addr, ev.value);
                }
            }
            TraceKind::Vint => {
                println!("[INT] V-int @frame line {}", ev.addr);
            }
            TraceKind::DmaStart => {
                if trace_vdp {
                    println!("[DMA] addr={:04X} cycles={}", ev.addr, ev.value);
                }
            }
            TraceKind::Busreq => {
                println!("[Z80] busreq write {:02X}", ev.value);
            }
            TraceKind::CtrlWord => {
                if trace_vdp {
                    println!("[VDP] ctrl {:04X}", ev.value);
                }
            }
            TraceKind::PcSample => {
                pc_sink.borrow_mut().push(ev.addr);
            }
            TraceKind::Exception => {}
            TraceKind::WramWrite => {}
            TraceKind::Z80Reset => {
                println!(
                    "[Z80] reset write {:02X} (op pc={:06X})",
                    ev.value, ev.pc
                );
            }
            TraceKind::VdpDataWrite => {}
            TraceKind::MailboxWrite => {}
            TraceKind::HvRead => {} // P19d 纯诊断事件，平台壳不消费
        }));
        let _ = &mut instr_since_print;
    }

    // --oracle-csv：逐帧观测导出（P2 验证文档 §4/§7.2）。列名与
    // bizhawk_oracle_dump.lua 逐字对齐；第 0 行 = 上电初始快照，之后每帧
    // 帧界（V-int 行末，与帧哈希同点）一行，行号 = 完成帧数（BizHawk
    // framecount 语义）。行 0 两侧恒为全 0（RAM 上电全零）。
    let oracle = match &oracle_path {
        Some(p) => match OracleCsv::create(p) {
            Ok(o) => Some(std::rc::Rc::new(std::cell::RefCell::new(o))),
            Err(e) => {
                eprintln!("创建 oracle CSV 失败: {e}");
                std::process::exit(1);
            }
        },
        None => None,
    };
    if let Some(o) = &oracle {
        o.borrow_mut().write_row(0, &sys);
        let sink = std::rc::Rc::clone(o);
        sys.frame_boundary_cb = Some(Box::new(move |s: &System| {
            sink.borrow_mut().write_row(s.frame + 1, s);
        }));
    }

    let t0 = Instant::now();
    let hashes = sys.run_frames(frames);
    let dt = t0.elapsed();

    // pc 采样直方图（256B 窗口聚合）
    if trace_pc && !pc_samples.borrow().is_empty() {
        let mut hist: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
        for &pc in pc_samples.borrow().iter() {
            *hist.entry(pc & 0xFFFF_FF00).or_insert(0) += 1;
        }
        let total = pc_samples.borrow().len();
        println!("---- pc 采样直方图（256B 窗口，共 {} 采样）----", total);
        let mut v: Vec<_> = hist.into_iter().collect();
        v.sort_by_key(|&(_, c)| std::cmp::Reverse(c));
        for (win, c) in v.iter().take(60) {
            println!("  {:06X}-{:06X}: {:5} ({:4.1}%)", win, win + 0xFF, c, 100.0 * *c as f64 / total as f64);
        }
    }

    // 摘要
    let cpu = &sys.cpu;
    println!("---- headless {} 帧结果 ----", frames);
    println!(
        "CPU: pc={:06X} sp={:08X} instr={} cycles={} exc={} last_vec={} halted={} stopped={}",
        cpu.pc,
        cpu.a[7],
        cpu.instr_count,
        cpu.cycles,
        cpu.exc_count,
        cpu.last_vector,
        cpu.halted,
        cpu.stopped
    );
    println!(
        "VDP: vram writes={} dma fill={} copy={} fromROM={} regs[1]={:02X} regs[23]={:02X}",
        sys.vdp.stat.vram_writes,
        sys.vdp.stat.dma_fill_count,
        sys.vdp.stat.dma_copy_count,
        sys.vdp.stat.dma_from_rom_count,
        sys.vdp.regs[1],
        sys.vdp.regs[23]
    );

    println!(
        "Z80: bank={:02X} busreq={} ram_nonzero={}",
        sys.z80.bank,
        sys.z80.busreq,
        sys.z80.ram.iter().any(|&b| b != 0)
    );
    {
        // Z80 RAM 上传概况（boot 是否上传了驱动）
        let nonzero = sys.z80.ram.iter().filter(|&&b| b != 0).count();
        println!("  Z80RAM: {nonzero} 个非零字节（驱动上传量）");
    }
    {
        // P2 摘要：Z80 执行状态 + 声音握手
        let ready = sys.z80.ram[0x1F2A];
        println!(
            "  Z80CPU: instr={} pc={:04X} halted={} im={} bank={:02X} unknown={}",
            sys.z80.instr_count, sys.z80.pc, sys.z80.halted, sys.z80.im, sys.z80.bank, sys.z80.unknown_ops
        );
        println!(
            "  声音握手: 就绪标志 $1F2A={:02X} YM寄存器写={} PSG写={} YM.INT={}",
            ready, sys.ym.stat.reg_writes, sys.psg.stat.reg_writes, sys.ym.int_line()
        );
    }
    if !hashes.is_empty() {
        let last = hashes.last().unwrap();
        println!(
            "帧哈希: frame={} pc={:06X} full={}",
            last.frame, last.pc, last.hash_full
        );
    }

    if max_instr > 0 && cpu.instr_count > max_instr {
        println!("警告：指令数超过 --max-instructions {}", max_instr);
    }

    // 帧 0/1 的哈希序列（供逐帧比对）
    if let Some(p) = dump_path {
        let f = File::create(&p).expect("创建 dump 文件失败");
        let mut w = BufWriter::new(f);
        for h in &hashes {
            writeln!(w, "{}", h.to_json_line()).expect("写 dump 失败");
        }
        println!("帧哈希已写入 {}", p);
    }

    // oracle CSV 收尾（显式 flush 报告磁盘错误）
    if let Some(o) = &oracle {
        let mut o = o.borrow_mut();
        if let Err(e) = o.flush() {
            eprintln!("oracle CSV 写入失败: {e}");
        }
        println!(
            "oracle CSV 已写入 {}（数据 {} 行 = 上电快照 + {} 帧，含表头共 {} 行）",
            oracle_path.as_deref().unwrap_or(""),
            o.rows,
            o.rows.saturating_sub(1),
            o.rows + 1
        );
    }

    println!("耗时: {:.2?}（{:.1} fps 模拟速率）", dt, frames as f64 / dt.as_secs_f64().max(1e-9));
}

fn print_help() {
    println!("md-game headless runner (M1-CORE)");
    println!("  --headless N        运行 N 帧（默认 60）");
    println!("  --rom PATH          ROM 路径");
    println!("  --dump PATH         帧哈希 JSONL 输出");
    println!(
        "  --oracle-csv PATH   逐帧 oracle CSV 输出（列名对齐 bizhawk_oracle_dump.lua，可 diff）"
    );
    println!("  --trace-cpu         CPU 事件 trace");
    println!("  --trace-vdp         VDP 寄存器/DMA trace");
    println!("  --trace-pc          pc 采样直方图（诊断执行热点）");
}

// ---------- --oracle-csv：与 bizhawk_oracle_dump.lua（P2 验证文档 §4）对齐的导出器 ----------

/// CSV 表头（与脚本逐字一致：8 列，无末尾逗号）。z80_dirty 在脚本中为
/// 占位空列，这里同样输出空，保证两侧行结构完全一致、可直接 diff。
const ORACLE_CSV_HEADER: &str =
    "frame,ready_1f2a,ram_fff807,ram_fff512,ram_fff510,ram_fff563,z80ram_sum,z80_dirty";

/// 复刻脚本 z80ram_sum 规则：仅当帧号 f % 10 == 0 时重算 8KB 字节和，
/// 其余行沿用上次结果（zsum_prev）。保持与 oracle 完全可 diff：即便两引擎
/// 帧界相位存在 ≤1 帧差，也不会引入额外的校验和噪声。
fn z80ram_sum(prev: Option<u64>, frame: u64, ram: &[u8]) -> u64 {
    if frame % 10 == 0 || prev.is_none() {
        ram.iter().map(|&b| b as u64).sum()
    } else {
        prev.unwrap()
    }
}

/// --oracle-csv 写出器。
///
/// 列语义（对齐脚本 r16be 大端字读，规避 BizHawk read_u16 小端陷阱）：
///   - ready_1f2a：Z80 RAM 域 $1F2A 起的大端字（GPGX Z80 RAM 域内地址）
///   - ram_fff8xx…：Main RAM 域 $FFF807/$FFF512/$FFF510/$FFF563 的大端字
///     （GPGX Main RAM 域按全长总线地址暴露、基址 $FF0000 → 本实现
///     WRAM 索引 = 总线地址 & 0xFFFF）
///   - z80ram_sum：见 z80ram_sum()（10 行重算规则）
struct OracleCsv {
    w: BufWriter<File>,
    /// 上次 z80ram_sum（复刻脚本 zsum_prev）
    zsum_prev: Option<u64>,
    /// 已写数据行数（不含表头）
    rows: u64,
}

impl OracleCsv {
    fn create(path: &str) -> std::io::Result<Self> {
        let f = File::create(path)?;
        let mut w = BufWriter::new(f);
        writeln!(w, "{ORACLE_CSV_HEADER}")?;
        Ok(OracleCsv {
            w,
            zsum_prev: None,
            rows: 0,
        })
    }

    /// 大端字读（脚本 r16be：两个 u8 手工拼高低位）。
    fn r16be(mem: &[u8], off: usize) -> u16 {
        ((mem[off] as u16) << 8) | mem[off + 1] as u16
    }

    /// 行文本：Lua string.format("%d,%d,%d,%d,%d,%d,%s,\n", …) 同构
    /// （十进制、末列 z80_dirty 恒空）。独立成函数供单元测试直接对齐。
    fn format_row(
        frame: u64,
        ready: u16,
        v807: u16,
        v512: u16,
        v510: u16,
        v563: u16,
        zsum: u64,
    ) -> String {
        format!("{frame},{ready},{v807},{v512},{v510},{v563},{zsum},")
    }

    /// 采一行当前系统状态（frame 为行号：0 = 上电快照，f = 第 f 帧）。
    fn write_row(&mut self, frame: u64, sys: &System) {
        let ready = Self::r16be(&sys.z80.ram, 0x1F2A);
        let v807 = Self::r16be(&sys.wram, 0xF807);
        let v512 = Self::r16be(&sys.wram, 0xF512);
        let v510 = Self::r16be(&sys.wram, 0xF510);
        let v563 = Self::r16be(&sys.wram, 0xF563);
        let zsum = z80ram_sum(self.zsum_prev, frame, &sys.z80.ram);
        self.zsum_prev = Some(zsum);
        self.rows += 1;
        let _ = writeln!(
            self.w,
            "{}",
            Self::format_row(frame, ready, v807, v512, v510, v563, zsum)
        );
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.w.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 表头与 bizhawk_oracle_dump.lua 逐字一致（P2 验证文档 §4）。
    #[test]
    fn oracle_csv_header_matches_lua_script() {
        assert_eq!(
            ORACLE_CSV_HEADER,
            "frame,ready_1f2a,ram_fff807,ram_fff512,ram_fff510,ram_fff563,z80ram_sum,z80_dirty"
        );
    }

    /// 行格式与 Lua string.format("%d,%d,%d,%d,%d,%d,%s,\n", …) 同构：
    /// 十进制、末列 z80_dirty 恒空（trailing comma）。
    #[test]
    fn oracle_csv_row_format_matches_lua_format_string() {
        let row = OracleCsv::format_row(1800, 0x5500, 0x1234, 0x5678, 0x9ABC, 0x0042, 85);
        assert_eq!(row, "1800,21760,4660,22136,39612,66,85,");
    }

    /// z80ram_sum 复刻脚本规则：f%10==0 重算，否则沿用 zsum_prev。
    #[test]
    fn oracle_zsum_recurrence_follows_lua_rule() {
        assert_eq!(z80ram_sum(None, 0, &[1, 2, 3]), 6);
        assert_eq!(z80ram_sum(Some(6), 3, &[9, 9]), 6, "非 10 倍数帧沿用上次值");
        assert_eq!(z80ram_sum(Some(6), 10, &[9, 9]), 18, "10 倍数帧重算");
        assert_eq!(z80ram_sum(None, 7, &[255; 4]), 1020, "首行缺 prev 时强制重算");
    }

    /// 大端字读（脚本 r16be 语义，规避 read_u16 小端陷阱）。
    #[test]
    fn oracle_r16be_is_big_endian() {
        let mem = [0x12, 0x34, 0xAB, 0xCD];
        assert_eq!(OracleCsv::r16be(&mem, 0), 0x1234);
        assert_eq!(OracleCsv::r16be(&mem, 2), 0xABCD);
    }
}
