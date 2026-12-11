//! P19c 任务 2 诊断：$A01FFB/$A01FFC VM 门参数写者定位。
//!
//! 三路留痕（ADR 口径：写者 pc = 指令起始，与本轮 ADR-0041 后探针一致）：
//!   1. 68k 侧邮箱写（TraceKind::MailboxWrite，$A01F00-$A01FFF 全量）
//!   2. Z80 侧自写（z80.ram_write_watch，与 68k 侧按同笔去重：
//!      68k 写路径 = MailboxWrite 事件 → z80.write8 → ram_write_watch，
//!      后者看到同笔标志置位即跳过，余下即 Z80 程序自身写）
//!   3. WRAM 别名验证（wram_watch $1F00-$1FFF 偏移， settles p19b 探针
//!      注释中 "$A01Fxx = $FF1Fxx 别名窗口" 是否真实发生）
//!
//! 用法: p19c_vm_gate <rom> <frames> <out_prefix>
//! 输出: <prefix>_mailbox68.csv（frame,pc,addr,value）
//!       <prefix>_mailboxz80.csv（frame,zpc,addr,value）
//!       <prefix>_wramalias.csv（frame,pc,addr,value）
use md_runtime::system::{System, TraceKind};
use std::cell::Cell;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法: p19c_vm_gate <rom> <frames> <out_prefix>");
        std::process::exit(2);
    }
    let rom = std::fs::read(&args[1]).expect("读 ROM 失败");
    let frames: u64 = args[2].parse().unwrap();
    let prefix = &args[3];

    let mut sys = System::new(rom);
    let cur_frame = Rc::new(Cell::new(0u64));

    let mb68: Rc<std::cell::RefCell<Vec<String>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));
    let mbz: Rc<std::cell::RefCell<Vec<String>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));
    let wram: Rc<std::cell::RefCell<Vec<String>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));
    let f809: Rc<std::cell::RefCell<Vec<String>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));

    // 同笔去重标志：MailboxWrite（68k 路径）先置位，紧随的
    // ram_write_watch 消费掉即跳过；未置位 = Z80 程序自身写。
    let flag68 = Rc::new(Cell::new(false));
    let n68 = Rc::new(Cell::new(0u64));
    let nz = Rc::new(Cell::new(0u64));

    {
        let cf = Rc::clone(&cur_frame);
        let dg = Rc::clone(&mb68);
        let wg = Rc::clone(&wram);
        let fg = Rc::clone(&f809);
        let fl = Rc::clone(&flag68);
        let n68c = Rc::clone(&n68);
        sys.trace = Some(Box::new(move |ev| match ev.kind {
            TraceKind::MailboxWrite => {
                fl.set(true);
                n68c.set(n68c.get() + 1);
                dg.borrow_mut().push(format!(
                    "{},{:06X},{:04X},{:02X}",
                    cf.get(),
                    ev.pc,
                    ev.addr & 0xFFFF,
                    ev.value & 0xFF
                ));
            }
            TraceKind::WramWrite => {
                let o = ev.addr;
                if (0x1F00..=0x1FFF).contains(&o) {
                    wg.borrow_mut().push(format!(
                        "{},{:06X},{:04X},{:02X}",
                        cf.get(),
                        ev.pc,
                        o,
                        ev.value & 0xFF
                    ));
                }
                // P19c：$F809 = VM 命令邮箱（d7 源，037CB6 读 / 037CBA 消费
                // 写 FF）；生产者 pc 即命令源头。
                if o == 0xF809 {
                    fg.borrow_mut().push(format!(
                        "{},{:02X},{:06X}",
                        cf.get(),
                        ev.value & 0xFF,
                        ev.pc
                    ));
                }
            }
            _ => {}
        }));
    }

    {
        let cf = Rc::clone(&cur_frame);
        let zg = Rc::clone(&mbz);
        let fl = Rc::clone(&flag68);
        let nz2 = Rc::clone(&nz);
        sys.z80.ram_write_watch = Some(Box::new(move |addr: u16, val: u8, zpc: u16| {
            if fl.get() {
                // 68k 经窗口镜像写，68k 侧行已由 MailboxWrite 记录
                fl.set(false);
                return;
            }
            nz2.set(nz2.get() + 1);
            zg.borrow_mut().push(format!(
                "{},{:04X},{:04X},{:02X}",
                cf.get(),
                zpc,
                addr,
                val
            ));
        }));
    }

    // WRAM 别名验证（p19b 注释口径复核）+ $F809 命令邮箱监视
    sys.wram_watch = Some((0x1F00, 0x1FFF));
    sys.wram_watch_b = Some((0xF809, 0xF809));

    // Z80 RAM 快照帧（与 BizHawk v16 Z80_SNAP_FRAMES 对齐，逐字节对拍用）
    let mut z80_snap: std::collections::BTreeSet<u64> = Default::default();
    for f in 720..=760 {
        z80_snap.insert(f);
    }
    for f in [800u64, 900, 1200, 1800] {
        z80_snap.insert(f);
    }

    let mut w68 = BufWriter::new(File::create(format!("{prefix}_mailbox68.csv")).unwrap());
    writeln!(w68, "frame,pc,addr,value").unwrap();
    let mut wz = BufWriter::new(File::create(format!("{prefix}_mailboxz80.csv")).unwrap());
    writeln!(wz, "frame,zpc,addr,value").unwrap();
    let mut ww = BufWriter::new(File::create(format!("{prefix}_wramalias.csv")).unwrap());
    writeln!(ww, "frame,pc,addr,value").unwrap();
    let mut wf = BufWriter::new(File::create(format!("{prefix}_f809.csv")).unwrap());
    writeln!(wf, "frame,value,pc").unwrap();

    for f in 0..frames {
        cur_frame.set(f);
        sys.run_frame();
        if z80_snap.contains(&f) {
            let p = format!("{prefix}_z80_f{f:04}.bin");
            std::fs::write(&p, &sys.z80.ram[..]).expect("写 Z80 快照失败");
        }
        for l in mb68.borrow_mut().drain(..) {
            writeln!(w68, "{l}").unwrap();
        }
        for l in mbz.borrow_mut().drain(..) {
            writeln!(wz, "{l}").unwrap();
        }
        for l in wram.borrow_mut().drain(..) {
            writeln!(ww, "{l}").unwrap();
        }
        for l in f809.borrow_mut().drain(..) {
            writeln!(wf, "{l}").unwrap();
        }
    }
    w68.flush().unwrap();
    wz.flush().unwrap();
    ww.flush().unwrap();
    wf.flush().unwrap();
    eprintln!(
        "p19c_vm_gate 完成: 68k侧 {} 笔, Z80侧 {} 笔 → {prefix}_{{mailbox68,mailboxz80,wramalias,f809}}.csv",
        n68.get(),
        nz.get()
    );
}
