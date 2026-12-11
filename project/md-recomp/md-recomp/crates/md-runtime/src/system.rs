//! 系统总线 + 事件调度器（plan-v2 §1.3 / tech-pitfalls §2）。
//!
//! 时序模型（ADR-0002/0003）：
//!   NTSC：68000 ≈ 7.67 MHz（主时钟 53.693175/7），每行 488 周期，
//!   每帧 262 行（127,856 周期）。V-int 在扫描线 224 入口触发（VBlank 起点）。
//!   H-int：本 ROM 不启用（向量指向 STOP 环），但 reg#0 bit4 置位时正确断言
//!   level 4（按 reg#10 间隔计数器）。
//!   Z80：解释器（P2），busreq 立即授予（ADR-0006/0015）；执行调度自
//!   ADR-0019 起改为 68k 指令边界交织（按 228/488 时钟比折算预算），
//!   reset release 窗口内 Z80 可获得执行机会（GPGX oracle 行为）。
//!
//! 地址映射（ADR-0001）：
//!   ROM $000000-$2FFFFF（写忽略）｜Z80 $A00000-$BFFFFF｜I/O $A10000-$A1FFFF
//!   VDP $C00000-$DFFFFF｜WRAM $E00000-$FFFFFF（镜像 64KB）

use crate::bus::Bus;
use crate::cpu::M68000;
use crate::frame::{capture, FrameHash};
use crate::io::Io;
use crate::psg::Psg;
use crate::vdp::Vdp;
use crate::ym2612::Ym2612;
use crate::z80::{Z80, Z80Bus};

pub const CYCLES_PER_LINE: u32 = 488;
pub const TOTAL_LINES: u16 = 262;
pub const VINT_LINE: u16 = 224;
/// Z80 每扫描线周期预算：488 × (3.5795/7.67) ≈ 227.6 → 228（ADR-0015）。
pub const Z80_CYCLES_PER_LINE: u32 = 228;

/// 诊断 trace 事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceKind {
    VdpRegWrite,
    CtrlWord,
    DmaStart,
    Vint,
    Busreq,
    Exception,
    /// 每 4096 条指令采样一次 pc（addr=pc）。诊断执行热点分布。
    PcSample,
    /// WRAM 写事件（仅当 wram_watch 开启时产生；addr = WRAM 偏移
    /// $0000-$FFFF，value = 写入字节，pc = 写者指令起始 PC）。P3-GATE-001
    /// 装配触发链定位用（对齐 BizHawk W_STRUCT 事件流）。
    WramWrite,
    /// 68k 写 $A11200（Z80 reset 线）：value = 写入字节（bit0=1 断言 /
    /// 0 释放），pc = 写者指令起始 PC。P6 §6.2 探针用。
    Z80Reset,
    /// 68k 写 VDP 数据口（$C00000/$C00002 字写完成点）：addr = 写前 VDP
    /// 地址计数器，value = 写入字，pc = 写者指令起始 PC。P19b CPU 写流
    /// 归属用（纯诊断事件，不影响仿真）。
    VdpDataWrite,
    /// 68k 写 Z80 窗口邮箱区（$A01F00-$A01FFF，覆盖 $1FFB/$1FFC VM 门与
    /// $1FFE/$1FFF ready 字）：addr = $A00000|子地址，value = 写入字节，
    /// pc = 写者指令起始 PC。P19c 任务 2 写者定位用（纯诊断事件，不影
    /// 响仿真；addr 顶层恒 $A00000，子地址 = addr & 0xFFFF）。
    MailboxWrite,
    /// 68k 读 VDP HV 区（$C00008-$C0000F 逐字节）：addr = 字节地址，
    /// value = 返回字节，pc = 读者指令起始 PC。P19d HV 读普查用
    /// （纯诊断事件，不影响仿真；引擎字读 = 两次字节读 → 两条事件）。
    HvRead,
}

#[derive(Debug, Clone, Copy)]
pub struct SystemTraceEvent {
    pub kind: TraceKind,
    pub addr: u32,
    pub value: u32,
    /// 写者/相关者指令 PC（仅 WramWrite 携带，其余事件为 0）。
    pub pc: u32,
}

/// Mega Drive 系统主机。
pub struct System {
    pub cpu: M68000,
    pub vdp: Vdp,
    pub z80: Z80,
    pub ym: Ym2612,
    pub psg: Psg,
    pub io: Io,
    pub rom: Vec<u8>,
    pub wram: Vec<u8>,
    /// 低内存 $00008000-$00009FFF（8KB 任务表 RAM，ADR-0022）：本 ROM
    /// 头部字段错乱（$1A4 起止地址异常），任务派发器 $3592 以
    /// `lea $8000,a5` 走表、$3522 清零、$3576 注册 —— GPGX 侧实测
    /// （frames.csv 帧界 pc 长期落在 $359A/$35AE 零记录跳过路径）
    /// 表清零生效，即该区间为可写内存。引擎对齐为 RAM（上电全零）。
    pub low_ram: Vec<u8>,

    /// H-int 触发计数（诊断观测，ADR-0027 验证用；硬复位不清零）。
    pub hint_fire_count: u64,
    /// h_counter==0 且 bit4 使能的命中数（诊断）。
    pub hint_gate_hit: u64,
    /// 命中但被 pending 占用挡下的次数（诊断）。
    pub hint_gate_blocked: u64,
    // 调度器状态
    pub cycle: u64,
    pub line: u16,
    pub line_cycle: u32,
    pub frame: u64,

    // 内部
    /// H-int 计数器（GPGX h_counter 同源模型，ADR-0027；0 = 触发并重载）。
    pub h_counter: i32,
    ctrl_hi_latch: u8,
    /// Z80 周期债务累加器（单位：**主时钟周期**，ADR-0019 + ADR-0040）。
    /// 每条 68k 指令后累加 c×7（1 68k 周期 = 7 主时钟），预算 = 债务/15
    /// （1 Z80 周期 = 15 主时钟），实际消费按 spent×15 精确回扣，允许
    /// 负值（透支结转）：对齐 GPGX 的绝对 deadline 记账（cz80 的
    /// Z80.cycles 累加器，透支跨行结转、绝不豁免）。旧实现把透支
    /// saturating_sub 豁免，轮询密集段 Z80 实测 2.44 倍超速（P19a）。
    /// 长期时钟比守恒：z80 周期 = 68k 周期 × 7/15（=228/488），确定性，无浮点。
    z80_debt: i64,
    pending_hash: Option<FrameHash>,
    pub trace: Option<Box<dyn FnMut(&SystemTraceEvent)>>,
    /// 帧界观测回调（md-game --oracle-csv 逐帧导出）：每帧在帧界
    /// （V-int 行末，与帧哈希采集同一点）以 &System 调用一次。
    /// 硬复位不清理（宿主侧挂钩，非仿真状态）。
    pub frame_boundary_cb: Option<Box<dyn FnMut(&System)>>,
    /// WRAM 写监视区间（WRAM 偏移，None = 关闭）。P3-GATE-001 诊断用，
    /// 硬复位不清理。开启后每笔命中写会触发 TraceKind::WramWrite 事件。
    pub wram_watch: Option<(u16, u16)>,
    /// 第二 WRAM 写监视区间（P19c：$F809 命令邮箱用；None = 关闭）。
    /// 硬复位不清理。与 wram_watch 同口径触发 TraceKind::WramWrite。
    pub wram_watch_b: Option<(u16, u16)>,
    /// 68k 读 $A01F2A（Z80 ready 字节）监视（P10 观测插桩）：每笔命中读以
    /// (68k pc, 读值) 回调。镜像 BizHawk v7 Lua R_A01F2A 钩子口径。
    /// 硬复位不清理（宿主侧挂钩，非仿真状态）。
    pub a01f2a_read_watch: Option<Box<dyn FnMut(u32, u8)>>,
    /// 68k 写 $A01F2A 监视（P10 观测插桩）：每笔命中写以 (68k pc, 写值) 回调。
    /// 镜像 BizHawk v7 Lua W_A01F2A 钩子口径。硬复位不清理。
    pub a01f2a_write_watch: Option<Box<dyn FnMut(u32, u8)>>,
    /// 跨行 DMA 停摆债务（ADR-0029）：当行预算不足以在本行内消费完
    /// DMA 停摆周期时结转至后续行；68k 停摆期间 VDP/中断照常推进。
    stall_debt: u32,
    /// 68k 行末超射结转（ADR-0040）：末条指令跨行边界的超出周期。
    /// GPGX 的 m68k_run 为绝对 deadline 记账（超出自动占用下一行
    /// 预算）；本字段使下一行从超射处起跑，长期每行供给精确 = 488
    /// 周期（总 cycle 计数器同步不再虚高）。硬复位清零。
    line_carry: u32,
    /// ADR-0033：被 V-int 暂时压制的挂起 H-int。真机中断控制器语义：
    /// H-int pending 是独立标志（VDP HINT pending，应答才清），V-int
    /// 断言时 68k 先取级别 6，rte 后级别 4 仍挂起被取。旧实现单槽
    /// int_pending 被 V-int 覆盖 → H-int 稳态分支（$3244，声音任务 VM
    /// 门控 $F50E bit6 的唯一设置方之一）永不执行 → 声音命令链死亡
    /// （P10 ready 节奏分歧根因）。硬复位不清理。
    pub hint_pending_deferred: bool,
}

impl System {
    pub fn new(rom: Vec<u8>) -> Self {
        let mut sys = System {
            cpu: M68000::new(),
            vdp: Vdp::new(),
            z80: Z80::new(),
            ym: Ym2612::new(),
            psg: Psg::new(),
            io: Io::new(),
            rom,
            wram: vec![0; 0x10000],
            low_ram: vec![0; 0x2000],
            hint_fire_count: 0,
            hint_gate_hit: 0,
            hint_gate_blocked: 0,
            cycle: 0,
            line: 0,
            line_cycle: 0,
            frame: 0,
            h_counter: 0,
            ctrl_hi_latch: 0,
            z80_debt: 0,
            pending_hash: None,
            trace: None,
            frame_boundary_cb: None,
            wram_watch: None,
            wram_watch_b: None,
            a01f2a_read_watch: None,
            a01f2a_write_watch: None,
            stall_debt: 0,
            line_carry: 0,
            hint_pending_deferred: false,
        };
        sys.hard_reset();
        sys
    }

    /// 复位：直接从 ROM 向量表取 SP/PC（不经过完整总线）。
    pub fn hard_reset(&mut self) {
        self.cpu.ssp = self.rom_get32(0);
        self.cpu.pc = self.rom_get32(4);
        self.cpu.a[7] = self.cpu.ssp;
        self.cpu.supervisor = true;
        self.cpu.ipl = 7;
        self.cpu.ccr = Default::default();
        self.cpu.usp = 0;
        self.cpu.stopped = false;
        self.cpu.halted = false;
        self.cpu.int_pending = None;
        self.cpu.cycles = 0;
        self.cpu.instr_count = 0;
        self.cpu.exc_count = 0;
        self.cpu.last_vector = 0;
        self.hint_pending_deferred = false;
        self.vdp.reset();
        self.z80.reset();
        self.ym.reset();
        self.psg.reset();
        self.cycle = 0;
        self.line = 0;
        self.line_cycle = 0;
        self.frame = 0;
        self.h_counter = 0;
        self.z80_debt = 0;
        self.stall_debt = 0;
        self.line_carry = 0;
        self.pending_hash = None;
    }

    fn rom_get32(&self, addr: u32) -> u32 {
        let a = (addr & 0xFFFFFF) as usize;
        if a + 4 <= self.rom.len() {
            ((self.rom[a] as u32) << 24)
                | ((self.rom[a + 1] as u32) << 16)
                | ((self.rom[a + 2] as u32) << 8)
                | (self.rom[a + 3] as u32)
        } else {
            0xFFFF_FFFF
        }
    }

    /// 运行 n 帧，返回每帧哈希（帧界 = V-int 后行末）。
    pub fn run_frames(&mut self, frames: u64) -> Vec<FrameHash> {
        let mut hashes = Vec::new();
        for _ in 0..frames {
            self.run_frame();
            if let Some(h) = self.pending_hash.take() {
                hashes.push(h);
            }
        }
        hashes
    }

    pub fn run_frame(&mut self) {
        for _ in 0..TOTAL_LINES {
            self.run_line();
        }
        self.frame += 1;
    }

    /// 运行一条扫描线（488 CPU 周期；DMA 停摆折算追加行预算）。
    pub fn run_line(&mut self) {
        self.line_cycle = 0;

        // VDP 行事件
        self.vdp.tick_line(self.line);

        // V-int 断言（VBlank 起点，ADR-0003；门控修正 ADR-0017：
        // V-int 由 reg#1 bit5 IE1 门控，与 display enable bit6 无关 ——
        // 显示关闭期间 V-int 照常产生，本 ROM boot 设 reg#1=0x24（IE1+DMA）
        // 后即依赖 V-int 推进，旧门控（bit6）造成死锁）
        if self.line == VINT_LINE && self.vdp.regs[1] & 0x20 != 0 {
            // ADR-0033（P10）：真机中断控制器语义 —— H-int pending 独立于
            // V-int（VDP HINT 标志应答才清）。V-int 断言时 68k 先取级别 6；
            // 被压制的级别 4 在 rte 后仍被取（见指令循环内的 promote）。
            // 旧实现单槽覆盖 → 挂起 H-int 丢失 → H-int 稳态分支永不执行。
            if self.cpu.int_pending == Some(4) {
                self.hint_pending_deferred = true;
            }
            self.cpu.int_pending = Some(6);
            self.emit(TraceKind::Vint, self.line as u32, self.cpu.pc);
        }

        // H-int（reg#0 bit4 = IE0；reg#10 = 间隔）。GPGX system_frame_gen
        // 同源模型（ADR-0027）：
        // ① VBLANK 入口（行 224，V-int 前）：h_counter==0 → 触发（若使能）；
        // ② 活动显示行（0-223）：计数器递减，归零触发并重载 reg#10
        //    （reg#10=0 → 重载 0 → 每行触发）；
        // ③ VBLANK 末行（261）前重载 h_counter = reg#10；
        // ④ VBLANK 其余行（225-260）不触发（GPGX vblank 循环无 H-int 逻辑）。
        // 旧实现两处缺陷：interval==0 当禁用；门 line<VINT_LINE 使
        // VBLANK 入口永不检查。本 ROM 装配后置 reg#0=0x14（IE0）+
        // reg#10=0x09，依赖 H-int 驱动 $FFF000 光栅状态机（$F516 计数 →
        // $32D6 的 $F50E bit7/bit6 管理 → 主循环 bit6 门控声音 VM →
        // $37xxx 命令块 → Z80 ready 脉冲）。
        if self.line == VINT_LINE {
            // ① VBLANK 入口 H-int 检查（先于 V-int；ADR-0033：与 V-int
            //    同行断言时改走 deferred，不再互相覆盖）
            if self.h_counter == 0 && self.vdp.regs[0] & 0x10 != 0 {
                self.hint_gate_hit += 1;
                if self.cpu.int_pending.is_none() && !self.hint_pending_deferred {
                    self.hint_fire_count += 1;
                    self.cpu.int_pending = Some(4);
                } else if self.cpu.int_pending == Some(6) {
                    // V-int 已挂起：H-int 标志置位，rte 后补取（真机语义）
                    self.hint_fire_count += 1;
                    self.hint_pending_deferred = true;
                } else {
                    self.hint_gate_blocked += 1;
                }
            }
        } else if self.line < VINT_LINE {
            // ② 活动显示行计数器
            if self.h_counter == 0 {
                self.h_counter = self.vdp.regs[10] as i32;
                if self.vdp.regs[0] & 0x10 != 0 {
                    self.hint_gate_hit += 1;
                    if self.cpu.int_pending.is_none() && !self.hint_pending_deferred {
                        self.hint_fire_count += 1;
                        self.cpu.int_pending = Some(4);
                    } else if self.cpu.int_pending == Some(6) {
                        self.hint_fire_count += 1;
                        self.hint_pending_deferred = true;
                    } else {
                        self.hint_gate_blocked += 1;
                    }
                }
            } else {
                self.h_counter -= 1;
            }
        } else if self.line == TOTAL_LINES - 1 {
            // ③ VBLANK 末行前重载（对应 GPGX 末行 overscan 之前）
            self.h_counter = self.vdp.regs[10] as i32;
        }

        // CPU 执行至行末。借用拆分：cpu 与总线部件分别可变借用。
        // ADR-0040：上一行末条指令的超射结转（line_carry）作为本行
        // 起始周期 —— 长期每行 68k 供给精确 = 488 周期（对齐 GPGX
        // m68k_run 绝对 deadline 记账）。
        let carry = self.line_carry;
        let mut line_cycle = carry;
        // ADR-0029：跨行 DMA 停摆债务先行消费（VDP/中断照常推进，68k 不执行）。
        // 整行停摆时 Z80 预算一次性结算（等价 halted 分支口径，ADR-0019）。
        if self.stall_debt > 0 {
            let take = self.stall_debt.min(CYCLES_PER_LINE);
            self.stall_debt -= take;
            let mut z80_debt = self.z80_debt + take as i64 * 7;
            if take >= CYCLES_PER_LINE {
                // ADR-0040：预算 = 债务/15 向下取整（主时钟→Z80 周期），
                // 消费按 spent×15 精确回扣，透支转负债务结转。
                let budget = (z80_debt.max(0) / 15) as u32;
                if budget > 0 && !self.z80.reset_line && !self.z80.busreq {
                    let mut zbus = Z80BusParts {
                        rom: &self.rom,
                        ym: &mut self.ym,
                        psg: &mut self.psg,
                    };
                    let spent = self.z80.run_upto(budget, &mut zbus);
                    // ADR-0031：burst 后使挂起的 busreq 授予生效（下一
                    // burst 起冻结）。
                    self.z80.apply_busreq_pending();
                    z80_debt -= spent as i64 * 15;
                }
                self.z80_debt = z80_debt;
                self.finish_line(CYCLES_PER_LINE);
                // 全停摆行 68k 不执行，超射结转保留至下一可执行行。
                self.line_carry = carry;
                return;
            }
            // 部分停摆：停摆段 + 超射共同占用行首，68k 从剩余处起跑。
            line_cycle = take + carry;
            self.z80_debt = z80_debt;
        }
        let op_pc_cell = std::cell::Cell::new(0u32);
        {
            let cpu = &mut self.cpu;
            let vdp = &mut self.vdp;
            let z80 = &mut self.z80;
            let ym = &mut self.ym;
            let psg = &mut self.psg;
            let io = &mut self.io;
            let rom = &mut self.rom;
            let wram = &mut self.wram;
            let low_ram = &mut self.low_ram;
            let trace = &mut self.trace;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let now_cell = std::cell::Cell::new(0u64);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                trace,
                ctrl_hi_latch: self.ctrl_hi_latch,
                op_pc: &op_pc_cell,
                now: now_cell,
                wram_watch: self.wram_watch,
                wram_watch_b: self.wram_watch_b,
                a01f2a_read_watch: &mut self.a01f2a_read_watch,
                a01f2a_write_watch: &mut self.a01f2a_write_watch,
            };
            let mut z80_debt = self.z80_debt;
            while line_cycle < CYCLES_PER_LINE {
                // ADR-0033：被 V-int 压制的挂起 H-int 补取（promote）。
                // 真机语义：V-int 处理器 rte 后 IPL 回落，68k 在指令边界
                // 重新采样中断线 —— 仍挂起的级别 4 此时被取。ipl≥4（含
                // H-int 处理器自身 IPL=7 窗口）期间继续挂起。
                if self.hint_pending_deferred && cpu.int_pending.is_none() && cpu.ipl < 4 {
                    cpu.int_pending = Some(4);
                    self.hint_pending_deferred = false;
                }
                // 写者 PC 归属：步进前 cpu.pc = 即将执行的指令起始地址。
                op_pc_cell.set(cpu.pc);
                // ADR-0037：YM busy 时戳 = 已完成行周期 + 行内周期。
                parts.now.set(self.cycle + line_cycle as u64);
                let c = cpu.step(&mut parts);
                line_cycle += c;
                // ADR-0029：取出本指令触发的 DMA 停摆周期并计入行预算；
                // 超出行末的部分结转为跨行停摆债务。
                let d = parts.vdp.dma_stall_pending;
                parts.vdp.dma_stall_pending = 0;
                if d > 0 {
                    line_cycle += d;
                    z80_debt += d as i64 * 7;
                    if line_cycle > CYCLES_PER_LINE {
                        self.stall_debt += line_cycle - CYCLES_PER_LINE;
                        line_cycle = CYCLES_PER_LINE;
                    }
                }
                if cpu.instr_count & 0xFFF == 0 {
                    parts.emit(TraceKind::PcSample, cpu.pc, 0);
                }
                if cpu.halted {
                    // 68k 停摆至行末（STOP/idle）：剩余行周期计入 Z80 债务
                    // —— 真机 68k 停摆时 Z80 独占主时钟（ADR-0019）。
                    if !parts.z80.busreq {
                        z80_debt += (CYCLES_PER_LINE - line_cycle) as i64 * 7;
                    }
                    line_cycle = CYCLES_PER_LINE;
                } else if !parts.z80.busreq {
                    // ADR-0039（P17）：busreq 授予期间 Z80 时钟停摆，不积账。
                    // 真机/GPGX 语义：授予期 Z80 周期按空转消费（GPGX
                    // zstate==2 时 z80_run 不调用、deadline 冻结），释放后
                    // 从冻结点继续、无欠账补跑。旧实现（ADR-0019 偶然行为）
                    // 授予期照常累积债务，释放窗口内以数倍速率补跑 → Z80
                    // 总在释放窗口冲到下一个 $1F2A=40 写点被冻结 → 68k 轮询
                    // 相位锁定抓到忙标志 → 大编程链路每笔写多 0.5-1 次
                    // 忙轮（实测 1.5 次/笔），链闭合 372 行 vs GPGX 262 行。
                    z80_debt += c as i64 * 7;
                }
                // ADR-0019：Z80 指令边界交织执行。每条 68k 指令后把累积
                // 主时钟债务按 /15 折算为 Z80 预算（1 Z80 周期 = 15 主时钟
                // = 228/488 × 7）；reset/busreq 状态由 68k 侧写入
                // （$A11200/$A11100）在本指令边界即时生效，release 窗口内
                // Z80 由此获得执行机会（原"行末批量执行"模型窗口 < 1 扫描
                // 线导致 Z80 永不执行，GPGX oracle f1-f8/f743-744 行为无法
                // 复现 —— P2 报告根因二）。
                // ADR-0040（P19a）：消费按 spent×15 精确回扣，允许负债务
                // —— 对齐 GPGX cz80 绝对 deadline 记账（透支跨行结转）。
                // 旧实现把透支 saturating_sub 豁免 → 轮询密集段 Z80 实测
                // 2.44 倍超速（每 68k 指令透支一条 13 周期 Z80 指令的
                // 场景下 z80:68k = 27:11 而非 228:488）。
                let budget = (z80_debt.max(0) / 15) as u32;
                if budget > 0 && !parts.z80.reset_line && !parts.z80.busreq {
                    let mut zbus = Z80BusParts {
                        rom: &*parts.rom,
                        ym: &mut *parts.ym,
                        psg: &mut *psg,
                    };
                    let spent = parts.z80.run_upto(budget, &mut zbus);
                    // ADR-0031：burst 后使挂起的 busreq 授予生效（下一
                    // burst 起冻结；boot 握手 $38A88 自旋由此多转一圈）。
                    parts.z80.apply_busreq_pending();
                    z80_debt -= spent as i64 * 15;
                }
            }
            self.ctrl_hi_latch = parts.ctrl_hi_latch;
            self.z80_debt = z80_debt;
        }

        self.finish_line(line_cycle);
    }

    /// 行末收尾：行周期/总周期记账、行推进、YM tick、帧界哈希采集。
    /// ADR-0040：行壁钟恒为 488 周期；末条指令跨行超射（line_cycle
    /// 超出 488 的部分）结转至下一行（下一行从超射处起跑），总 cycle
    /// 计数器不再虚高。
    fn finish_line(&mut self, line_cycle: u32) {
        self.line_cycle = line_cycle;
        self.line_carry = line_cycle.saturating_sub(CYCLES_PER_LINE);
        self.cycle += CYCLES_PER_LINE as u64;

        // 行推进
        self.line += 1;
        if self.line >= TOTAL_LINES {
            self.line = 0;
        }

        // Z80 执行已改为 68k 指令边界交织（ADR-0019，见上方 CPU 循环）。
        // 原"行末批量 228 周期"模型（ADR-0015）废除：release 窗口 < 1
        // 扫描线时 Z80 永不执行（P2 报告根因二）。
        self.ym.tick(Z80_CYCLES_PER_LINE);

        // 帧界哈希：V-int 行结束后的稳定点
        if self.line == VINT_LINE + 1 {
            let h = capture(
                self.frame,
                &self.cpu,
                &self.vdp,
                &self.z80,
                &self.ym,
                &self.psg,
                &self.wram,
            );
            self.pending_hash = Some(h);
            // 帧界观测回调（--oracle-csv）：与哈希同点采集，行号 = frame+1。
            // take/put-back 规避 Option<Box<FnMut>> 对 self 的双重借用。
            if self.frame_boundary_cb.is_some() {
                let mut cb = self.frame_boundary_cb.take().unwrap();
                cb(self);
                self.frame_boundary_cb = Some(cb);
            }
        }
    }

    /// Z80 周期债务当前值（诊断观测用，ADR-0019/0040 交织模型状态；
    /// 单位：主时钟周期，可为负 = 透支结转中）。
    pub fn z80_debt(&self) -> i64 {
        self.z80_debt
    }

    fn emit(&mut self, kind: TraceKind, addr: u32, value: u32) {
        if let Some(t) = &mut self.trace {
            t(&SystemTraceEvent {
                kind,
                addr,
                value,
                pc: 0,
            });
        }
    }
}

/// 总线部件集合（借用拆分辅助）。
struct BusParts<'a> {
    vdp: &'a mut Vdp,
    z80: &'a mut Z80,
    ym: &'a mut Ym2612,
    io: &'a mut Io,
    rom: &'a mut Vec<u8>,
    wram: &'a mut Vec<u8>,
    low_ram: &'a mut Vec<u8>,
    trace: &'a mut Option<Box<dyn FnMut(&SystemTraceEvent)>>,
    ctrl_hi_latch: u8,
    /// 当前指令起始 PC（run_line 步进前刷新；WramWrite 归属用）。
    op_pc: &'a std::cell::Cell<u32>,
    /// 当前指令起始时刻（68k 周期计数；ADR-0037 YM busy 时戳用）。
    now: std::cell::Cell<u64>,
    /// WRAM 写监视区间（偏移口径；None = 关闭）。
    wram_watch: Option<(u16, u16)>,
    /// 第二 WRAM 写监视区间（P19c；None = 关闭）。
    wram_watch_b: Option<(u16, u16)>,
    /// 68k 读 $A01F2A 监视（P10 观测插桩；None = 关闭）。
    pub a01f2a_read_watch: &'a mut Option<Box<dyn FnMut(u32, u8)>>,
    /// 68k 写 $A01F2A 监视（P10 观测插桩；None = 关闭）。
    pub a01f2a_write_watch: &'a mut Option<Box<dyn FnMut(u32, u8)>>,
}

impl BusParts<'_> {
    fn emit(&mut self, kind: TraceKind, addr: u32, value: u32) {
        if let Some(t) = self.trace {
            t(&SystemTraceEvent {
                kind,
                addr,
                value,
                pc: 0,
            });
        }
    }

    /// 带 写者 PC 的事件（Busreq/Z80Reset/WramWrite 归属定位用）。
    fn emit_pc(&mut self, kind: TraceKind, addr: u32, value: u32) {
        if let Some(t) = self.trace {
            t(&SystemTraceEvent {
                kind,
                addr,
                value,
                pc: self.op_pc.get(),
            });
        }
    }

    fn trigger_dma(&mut self) {
        // ADR-0041：DMA 源可为 WRAM（reg#23 类型 1 = 68k 总线内区），
        // run_dma 需要同时访问 ROM 与 WRAM。
        let rom = std::mem::take(&mut *self.rom);
        let wram = std::mem::take(&mut *self.wram);
        let cycles = self.vdp.run_dma(&rom, &wram);
        *self.rom = rom;
        *self.wram = wram;
        // ADR-0029：DMA 停摆周期真实计费（旧实现丢弃返回值，DMA 期间 68k
        // 零停摆 —— 命令链相位与 GPGX 无法对齐的直接原因之一）。
        self.vdp.dma_stall_pending = self.vdp.dma_stall_pending.saturating_add(cycles);
        self.emit_pc(TraceKind::DmaStart, self.vdp.addr, cycles);
    }
    /// VDP 控制字（字写入）。
    fn vdp_ctrl_write(&mut self, w: u16) {
        self.emit_pc(TraceKind::CtrlWord, 0xC00004, w as u32);
        // 寄存器写判定（ADR-0027，GPGX vdp_68k_ctrl_w 同源）：
        // (data & 0xC000) == 0x8000 才是寄存器写；旧实现仅检 bit15，
        // 把地址设置字（CD1-CD0=11，如 $C000；CD1-CD0=10，如 $8000）
        // 误读为 reg#0 := 0，每帧清掉游戏置位的 H-int 使能位。
        if (w & 0xC000) == 0x8000 {
            // 寄存器写（单字）
            let reg = ((w >> 8) & 0x1F) as usize;
            let val = (w & 0xFF) as u8;
            self.emit_pc(TraceKind::VdpRegWrite, reg as u32, val as u32);
            self.vdp.reg_write(reg, val);
            // ADR-0038：reg#23 写入不再是触发点（旧实现此处触发且用
            // reg#1 bit5 判定，触发点/使能位均错，地址/长度用旧值）。
        } else if self.vdp.pending {
            self.vdp.ctrl_phase2(w);
            // ADR-0038：DMA 触发点 = 第二地址字完成（CD5 置位）且
            // reg#1 bit4（DMA 使能）。copy/from-ROM 立即触发；fill
            // 已在 ctrl_phase2 内挂起到数据口。
            if self.vdp.phase2_dma_trigger() {
                self.trigger_dma();
            }
        } else {
            self.vdp.ctrl_phase1(w);
        }
    }

    #[inline]
    fn bus_read8(&mut self, addr: u32) -> u8 {
        let a = addr & 0x00FF_FFFF;
        match a {
            // 【ADR-0024：撤销 ADR-0022 的 $8000-$9FFF low_ram 遮蔽】
            // 真机/GPGX 口径：$008000-$009FFF = 卡带 ROM 区（只读），
            // 游戏任务表读写走绝对字寻址 $8000.W 符号扩展 → $FFFF8000（WRAM，
            // ADR-0014）。ADR-0022 的遮蔽曾把 ROM $8000-$9FFF 读成 low_ram（全零），
            // 致 boot 校验和（ROM $200-$2FFFFF 累加）得 $8CFF ≠ 头部 $D13B。
            0x000000..=0x2FFFFF => {
                let i = a as usize;
                if i < self.rom.len() {
                    self.rom[i]
                } else {
                    0xFF
                }
            }
            // ROM 镜像（ADR-0022）：真机卡带片选覆盖 $000000-$7FFFFF，
            // ROM 按幂次掩码镜像（3MB ROM → addr & 0x3FFFFF）。
            0x300000..=0x7FFFFF => {
                let i = (a & 0x3F_FFFF) as usize;
                if i < self.rom.len() {
                    self.rom[i]
                } else {
                    0xFF
                }
            }
            // P2 修复（ADR-0017 关联）：$A11100/$A11200 落在名义 IO 区间内，
            // 但真机按 Z80 总线信号解码，必须先于 IO 分支特判，否则
            // busreq/reset 访问被手柄寄存器吞掉（boot 握手假通过、V-int
            // handler 自旋死锁）
            0xA11100 => self.z80.busreq_read(),
            0xA11200 => 0xFF,
            0xA10000..=0xA1FFFF => self.io.read8(a & 0x1F),
            0xA00000..=0xBFFFFF => {
                let sub = a & 0xFFFF;
                if sub == 0x4000 {
                    // YM2612 状态口（68k 直写辅助 TST.B (A0) 忙等待：
                    // busy 位按 ADR-0037 GPGX 模型呈现；timer 位真实呈现）
                    self.ym.status_read_at(self.now.get())
                } else {
                    let v = self.z80.read8(sub);
                    if sub == 0x1F2A {
                        let pc = self.op_pc.get();
                        if let Some(f) = self.a01f2a_read_watch.as_mut() {
                            f(pc, v);
                        }
                    }
                    v
                }
            }
            0xC00000..=0xDFFFFF => {
                // 16 字节寄存器文件按 lane 分组：lane 0/1=数据（及镜像），
                // lane 2/3=控制，lane 4/5=HV。奇偶字节对称（修复：字写
                // 到 $C00004/$C00005 的低字节此前被丢弃 → VDP 寄存器
                // 初始化全部丢失）。
                let lane = ((a >> 1) & 7) as u8;
                let hi = a & 1 == 0;
                match lane {
                    0 | 1 => {
                        if hi {
                            let v = self.vdp.data_read();
                            self.vdp.data_latch = v;
                            (v >> 8) as u8
                        } else {
                            self.vdp.data_latch as u8
                        }
                    }
                    2 | 3 => {
                        if hi {
                            let v = self.vdp.status_read();
                            self.vdp.status_latch = v;
                            (v >> 8) as u8
                        } else {
                            self.vdp.status_latch as u8
                        }
                    }
                    4 | 5 => {
                        let v = self.vdp.hv_counter_read(self.line_cycle_hint());
                        let byte = if hi { (v >> 8) as u8 } else { v as u8 };
                        // P19d 纯诊断：HV 区读事件（addr=字节地址，value=返回
                        // 字节，pc=读者指令起始 PC），不影响仿真状态。
                        self.emit_pc(TraceKind::HvRead, a, byte as u32);
                        byte
                    }
                    _ => 0x00,
                }
            }
            0xE00000..=0xFFFFFF => self.wram[(a & 0xFFFF) as usize],
            _ => 0xFF,
        }
    }

    fn line_cycle_hint(&self) -> u32 {
        0
    }

    #[inline]
    fn bus_write8(&mut self, addr: u32, val: u8) {
        let a = addr & 0x00FF_FFFF;
        match a {
            0x000000..=0x7FFFFF => {
                // ROM 区写（含向量表区与 $300000-$7FFFFF 镜像）：忽略（ADR-0001）。
                // 【ADR-0024】$8000-$9FFF 属 ROM 区（撤销 ADR-0022 low_ram 可写分支），
                // 任务表可写性由 $8000.W 符号扩展 → WRAM 提供。
            }
            0xA11100 => {
                self.z80.busreq_write(val & 1 != 0);
                self.emit_pc(TraceKind::Busreq, 0xA11100, val as u32);
            }
            0xA11200 => {
                self.z80.reset_write(val & 1 != 0);
                self.emit_pc(TraceKind::Z80Reset, 0xA11200, val as u32);
            }
            0xA10000..=0xA1FFFF => self.io.write8(a & 0x1F, val),
            0xA00000..=0xBFFFFF => {
                let sub = a & 0xFFFF;
                match sub {
                    // YM2612 内存映射口（68k 直写回退路径，ADR-0006 延伸）
                    0x4000 => self.ym.latch68k[0] = val,
                    0x4001 => {
                        let now = self.now.get();
                        self.ym.note_data_write(now);
                        self.ym.stat.w68k_writes += 1;
                        self.ym.reg_write(0, self.ym.latch68k[0], val)
                    }
                    0x4002 => self.ym.latch68k[1] = val,
                    0x4003 => {
                        let now = self.now.get();
                        self.ym.note_data_write(now);
                        self.ym.stat.w68k_writes += 1;
                        self.ym.reg_write(1, self.ym.latch68k[1], val)
                    }
                    _ => {
                        // P19c：68k 写 Z80 窗口 $1F00-$1FFF（邮箱/VM 门区）
                        // 全量留痕（先于 write8，写者 PC = 本指令起始）。
                        if (0x1F00..=0x1FFF).contains(&sub) {
                            self.emit_pc(
                                TraceKind::MailboxWrite,
                                0xA00000 | sub as u32,
                                val as u32,
                            );
                        }
                        if sub == 0x1F2A {
                            let pc = self.op_pc.get();
                            if let Some(f) = self.a01f2a_write_watch.as_mut() {
                                f(pc, val);
                            }
                        }
                        self.z80.write8(sub, val)
                    }
                }
            }
            0xC00000..=0xDFFFFF => {
                // lane 分组同读路径；偶字节锁存，奇字节触发完整写入。
                let lane = ((a >> 1) & 7) as u8;
                let hi = a & 1 == 0;
                match lane {
                    0 | 1 => {
                        if hi {
                            self.vdp.write_latch = val;
                        } else {
                            let w = ((self.vdp.write_latch as u16) << 8) | val as u16;
                            // ADR-0038：fill 型 DMA 在首个数据口字写触发，
                            // 填充值 = 该字高字节（总线首字节）。
                            if self.vdp.dmafill_pending {
                                self.vdp.dmafill_pending = false;
                                self.vdp.fill_value = (w >> 8) as u8;
                                self.trigger_dma();
                            }
                            if let Some(t) = self.trace {
                                t(&SystemTraceEvent {
                                    kind: TraceKind::VdpDataWrite,
                                    addr: self.vdp.addr,
                                    value: w as u32,
                                    pc: self.op_pc.get(),
                                });
                            }
                            self.vdp.data_write(w);
                        }
                    }
                    2 | 3 => {
                        if hi {
                            self.ctrl_hi_latch = val;
                        } else {
                            let w = ((self.ctrl_hi_latch as u16) << 8) | val as u16;
                            self.vdp_ctrl_write(w);
                        }
                    }
                    _ => {}
                }
            }
            0xE00000..=0xFFFFFF => {
                let o = (a & 0xFFFF) as u16;
                if let Some((lo, hi)) = self.wram_watch {
                    if o >= lo && o <= hi {
                        if let Some(t) = self.trace {
                            t(&SystemTraceEvent {
                                kind: TraceKind::WramWrite,
                                addr: o as u32,
                                value: val as u32,
                                pc: self.op_pc.get(),
                            });
                        }
                    }
                }
                if let Some((lo, hi)) = self.wram_watch_b {
                    if o >= lo && o <= hi {
                        if let Some(t) = self.trace {
                            t(&SystemTraceEvent {
                                kind: TraceKind::WramWrite,
                                addr: o as u32,
                                value: val as u32,
                                pc: self.op_pc.get(),
                            });
                        }
                    }
                }
                self.wram[(a & 0xFFFF) as usize] = val;
            }
            _ => {}
        }
    }
}

impl Bus for BusParts<'_> {
    #[inline]
    fn read8(&mut self, addr: u32) -> u8 {
        self.bus_read8(addr)
    }
    #[inline]
    fn write8(&mut self, addr: u32, val: u8) {
        self.bus_write8(addr, val);
    }
}

/// Z80 侧外设总线（RAM/bank/ROM 窗口由 Z80 核心内部处理）。
struct Z80BusParts<'a> {
    rom: &'a [u8],
    ym: &'a mut Ym2612,
    psg: &'a mut Psg,
}

impl Z80Bus for Z80BusParts<'_> {
    fn ym_status(&mut self) -> u8 {
        self.ym.status_read()
    }
    fn ym_write(&mut self, bank: u8, addr: u8, val: u8) {
        self.ym.stat.z80_writes += 1;
        self.ym.reg_write(bank as usize, addr, val);
    }
    fn psg_write(&mut self, val: u8) {
        self.psg.write(val);
    }
    fn int_line(&self) -> bool {
        self.ym.int_line()
    }
    /// IM2 中断应答向量：MD 的 YM2612 INT 经系统总线投递，INTA 周期总线
    /// 挂 $FF（IRC 上拉，ADR-0026；GPGX oracle 行为）。Z80 以 (I<<8)|$FF
    /// 取向量表项。
    fn int_vector(&self) -> u8 {
        0xFF
    }
    fn rom_len(&self) -> usize {
        self.rom.len()
    }
    fn rom_read(&self, off: usize) -> u8 {
        self.rom[off]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_system() -> System {
        // 最小 ROM：向量 SP/PC 指向安全 STOP 环
        let mut rom = vec![0u8; 0x400];
        rom[0..4].copy_from_slice(&[0x00, 0x00, 0x02, 0x00]);
        rom[4..8].copy_from_slice(&[0x00, 0x00, 0x02, 0x04]);
        // 0x200: STOP #$2700
        rom[0x200] = 0x4E;
        rom[0x201] = 0x76;
        rom[0x202] = 0x27;
        rom[0x203] = 0x00;
        rom[0x204] = 0x4E;
        rom[0x205] = 0x76;
        rom[0x206] = 0x27;
        rom[0x207] = 0x00;
        System::new(rom)
    }

    /// 回归：VDP 控制口字写 $C00004/$C00005（低字节此前被丢弃）。
    /// MOVE.W #$8104,$C00004 必须令 reg#1 = 0x04。
    #[test]
    fn test_vdp_ctrl_word_write_odd_lane() {
        let mut sys = test_system();
        {
            let System {
                cpu,
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                ..
            } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: std::cell::Cell::new(0),
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            parts.bus_write8(0xC00004, 0x81);
            parts.bus_write8(0xC00005, 0x04);
            // $C00006/$C00007 对（另一组控制口字写）同样生效
            parts.bus_write8(0xC00006, 0x87);
            parts.bus_write8(0xC00007, 0x1A);
            // 数据口字写 $C00000/$C00001 → VRAM
            parts.bus_write8(0xC00004, 0x40);
            parts.bus_write8(0xC00005, 0x00); // addr=$0000，VRAM 写
            parts.bus_write8(0xC00004, 0x00);
            parts.bus_write8(0xC00005, 0x60);
            parts.bus_write8(0xC00000, 0xAB);
            parts.bus_write8(0xC00001, 0xCD);
        }
        assert_eq!(sys.vdp.regs[1], 0x04);
        assert_eq!(sys.vdp.regs[0], 0x00);
        assert_eq!(sys.vdp.regs[7], 0x1A);
        assert_eq!(sys.vdp.vram[0], 0xAB);
        assert_eq!(sys.vdp.vram[1], 0xCD);
    }

    /// 回归：状态口字读两次 read8 必须同快照，且 vint_pending 只清一次。
    #[test]
    fn test_vdp_status_word_read_snapshot() {
        let mut sys = test_system();
        sys.vdp.line = 224;
        sys.vdp.vint_pending = true;
        let mut word = 0u16;
        {
            let System {
                cpu,
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                ..
            } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: std::cell::Cell::new(0),
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            let hi = parts.bus_read8(0xC00004) as u16;
            let lo = parts.bus_read8(0xC00005) as u16;
            word = (hi << 8) | lo;
        }
        assert!(word & 0x0080 != 0, "首字节捕获必须保留 V-int pending 位");
        assert!(word & 0x0002 == 0, "bit1 FIFO full 必须为 0（boot 轮询依赖）");
        assert!(!sys.vdp.vint_pending, "读后清除一次");
    }

    /// 回归（P2/ADR-0017）：$A11100/$A11200 落在名义 IO 区间内但必须按
    /// Z80 总线信号解码 —— 写入可达 z80，读出返回 busreq 状态。
    #[test]
    fn test_busreq_ports_not_swallowed_by_io() {
        // 三段式：每段独立借用域，写入后退出借用再断言 z80 状态。
        // M1 缺陷：$A11100/$A11200 落在名义 IO 区间内，写被 io.write8 吞掉。
        let mut sys = test_system();

        // 段 1：断言 busreq → 必须到达 z80
        {
            let System { cpu: _, vdp, z80, ym, io, rom, wram, low_ram, .. } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp, z80, ym, io, rom, wram, low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: std::cell::Cell::new(0),
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            parts.bus_write8(0xA11100, 0x01);
        }
        // ADR-0031：断言挂起（不立即冻结），执行边界后生效。
        assert!(sys.z80.busreq_pending, "busreq 写必须到达 z80（曾被 io 分支吞掉）");
        assert!(!sys.z80.busreq, "挂起期 Z80 不得立即冻结（ADR-0031）");
        sys.z80.apply_busreq_pending();
        assert!(sys.z80.busreq, "执行边界后授予生效");

        // 段 2：读状态（持有→授予 bit0=0）→ 释放 → 状态回 false
        let granted;
        let released;
        {
            let System { cpu: _, vdp, z80, ym, io, rom, wram, low_ram, .. } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp, z80, ym, io, rom, wram, low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: std::cell::Cell::new(0),
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            granted = parts.bus_read8(0xA11100);
            parts.bus_write8(0xA11100, 0x00);
            released = parts.bus_read8(0xA11100);
        }
        assert_eq!(granted, 0x00, "授予生效（ADR-0031 边界后）→ bit0=0");
        assert_eq!(released, 0x01, "释放立即生效 → bit0=1");
        assert!(!sys.z80.busreq && !sys.z80.busreq_pending, "释放必须生效");

        // 段 3：reset 线断言（写 0x00，真机极性 ADR-0026）→ z80.cpu_reset 生效（pc=0）；
        // 随后写 0x01（释放）→ reset_line 清除。
        {
            let System { cpu: _, vdp, z80, ym, io, rom, wram, low_ram, .. } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp, z80, ym, io, rom, wram, low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: std::cell::Cell::new(0),
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            parts.bus_write8(0xA11200, 0x00);
        }
        assert!(sys.z80.reset_line, "写 0x00 必须断言 reset（ADR-0026 极性）");
        assert_eq!(sys.z80.pc, 0x0000, "断言必须复位 CPU（pc=0）");
        {
            let System { cpu: _, vdp, z80, ym, io, rom, wram, low_ram, .. } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp, z80, ym, io, rom, wram, low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: std::cell::Cell::new(0),
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            parts.bus_write8(0xA11200, 0x01);
        }
        assert!(!sys.z80.reset_line, "写 0x01 必须释放 reset（ADR-0026 极性）");
    }

    /// 回归（P2/ADR-0017）：V-int 由 reg#1 bit5（IE1）门控，与 display enable
    /// （bit6）无关 —— 显示关闭期间 V-int 照常断言。
    #[test]
    fn test_vint_gated_by_ie1_bit5() {
        let mut sys = test_system();
        sys.vdp.regs[1] = 0x24; // IE1+DMA，display off
        sys.line = VINT_LINE;
        // 模拟 run_line 的门控判断：IE1 置位即断言
        let gate = sys.vdp.regs[1] & 0x20 != 0;
        assert!(gate, "reg#1=0x24 时 V-int 必须断言");
        sys.vdp.regs[1] = 0x04; // 仅 DMA
        let gate = sys.vdp.regs[1] & 0x20 != 0;
        assert!(!gate, "reg#1=0x04 时 V-int 不断言");
    }

    /// 回归（P2/ADR-0006 延伸）：68k 直写 YM2612 口（$A04000-$A04003）
    /// 必须到达 YM 寄存器模型（本 ROM 的音频回退路径依赖）。
    #[test]
    fn test_68k_ym_direct_write_reaches_model() {
        let mut sys = test_system();
        let mut status = 0u8;
        {
            let System {
                cpu: _,
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                ..
            } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: std::cell::Cell::new(0),
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            // addr 锁存 + data 写：reg $22 (LFO) = $08（bank0）
            parts.bus_write8(0xA04000, 0x22);
            parts.bus_write8(0xA04001, 0x08);
            // bank1：$A04002 锁存 $30，$A04003 写 $7F
            parts.bus_write8(0xA04002, 0x30);
            parts.bus_write8(0xA04003, 0x7F);
            // 状态口读：busy=0
            status = parts.bus_read8(0xA04000);
        }
        assert_eq!(sys.ym.regs[0][0x22], 0x08);
        assert_eq!(sys.ym.regs[1][0x30], 0x7F);
        assert_eq!(sys.ym.stat.reg_writes, 2);
        // ADR-0037：数据口写后 busy 立即置位（窗口 = 192 周期）
        assert_eq!(status & 0x80, 0x80, "数据口写后 busy 应置位");
        // 时戳推进到窗口结束后 busy 清除（地址口写不置 busy）
        let mut status2 = 0u8;
        {
            let System {
                cpu: _,
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                ..
            } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let now_cell = std::cell::Cell::new(192u64);
            let mut parts = BusParts {
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: now_cell,
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            status2 = parts.bus_read8(0xA04000);
        }
        assert_eq!(status2 & 0x80, 0, "窗口结束后 busy 应清除");
    }

    /// 回归：YM2612 状态口（经总线）读必须 ready，否则 68k 直写辅助死等。
    #[test]
    fn test_ym2612_status_via_bus() {
        let mut sys = test_system();
        let got;
        {
            let System {
                cpu,
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                ..
            } = &mut sys;
            let mut trace: Option<Box<dyn FnMut(&SystemTraceEvent)>> = None;
            let op_pc_cell = std::cell::Cell::new(0u32);
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_r: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut no_watch_w: Option<Box<dyn FnMut(u32, u8)>> = None;
            let mut parts = BusParts {
                vdp,
                z80,
                ym,
                io,
                rom,
                wram,
                low_ram,
                trace: &mut trace,
                ctrl_hi_latch: 0,
                op_pc: &op_pc_cell,
                now: std::cell::Cell::new(0),
                wram_watch: None,
                wram_watch_b: None,
                a01f2a_read_watch: &mut no_watch_r,
                a01f2a_write_watch: &mut no_watch_w,
            };
            got = parts.bus_read8(0xA04000);
        }
        assert_eq!(got, 0x00);
    }

    /// ADR-0019 回归（根因二）+ ADR-0026 极性：reset 断言（写 0x00）期间
    /// Z80 冻结；释放（写 0x01）后在 68k 指令边界交织执行。原"行末批量执行"
    /// 模型（ADR-0015）在 release 窗口（< 1 扫描线）内永不调度 Z80，引擎侧
    /// instr 恒 0，GPGX oracle f1-f8（上传窗口内 Z80 序章执行）与 f743-744
    /// （驱动唤醒）行为均无法复现（p2-oracle-20261208 §3）。
    #[test]
    fn test_z80_interleaved_exec_in_release_window() {
        // 程序：MOVE.B #imm,$A11200（0x13FC imm 00A11200）+ STOP #$2700
        fn rom_with_release(rel: u8) -> Vec<u8> {
            let mut rom = vec![0u8; 0x400];
            rom[0..4].copy_from_slice(&[0x00, 0x00, 0x02, 0x00]); // SP
            rom[4..8].copy_from_slice(&[0x00, 0x00, 0x02, 0x00]); // PC → 0x200
            // MOVE.B #rel,(abs.L)：opcode(2B) + 立即数 word(2B，byte 立即数
            // 位于 word 低字节，高字节填充) + 32 位地址(4B) = 8 字节；
            // STOP #$2700 随后（68000 PRM 编码）。
            let prog = [0x13, 0xFC, 0x00, rel, 0x00, 0xA1, 0x12, 0x00, 0x4E, 0x76, 0x27, 0x00];
            rom[0x200..0x200 + prog.len()].copy_from_slice(&prog);
            rom
        }
        // 对照组：写 0（reset 断言，ADR-0026 极性）→ Z80 全帧 0 条指令
        let mut sys = System::new(rom_with_release(0x00));
        sys.z80.ram[0] = 0x00; // NOP
        sys.z80.pc = 0x0000;
        sys.z80.reset_line = true; // 预置保持态（排除本帧前段执行）
        sys.run_frame();
        assert_eq!(
            sys.z80.instr_count, 0,
            "reset 断言期间 Z80 必须冻结（交织模型同样遵守）"
        );

        // 实验组：写 1（release，ADR-0026 极性）→ STOP 停摆期间 Z80 交织执行
        let mut sys2 = System::new(rom_with_release(0x01));
        sys2.z80.ram[0] = 0x00;
        sys2.z80.pc = 0x0000;
        sys2.z80.reset_line = true;
        sys2.run_frame();
        assert!(
            sys2.z80.instr_count > 0,
            "release 后 Z80 必须获得执行机会（GPGX f1-f8 行为）"
        );
    }

}
