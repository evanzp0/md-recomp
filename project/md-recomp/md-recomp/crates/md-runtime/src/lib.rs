//! md-runtime: Mega Drive 运行时 — 总线、事件调度器、68000 解释器、VDP/Z80/音频后端。
//!
//! 架构（plan-v2 第二章）：
//! ```text
//! 事件调度器（以 68000 时钟为主轴，扫描线级粒度，ADR-0003）
//!    ├─ 68000 解释器（指令级周期表，确定性一致，ADR-0002）
//!    ├─ VDP（扫描线推进、V-int/H-int、DMA 折算，ADR-0004）
//!    ├─ Z80（stub：busreq/reset/bank/RAM，Phase 2 补解释器）
//!    └─ 比对探针（每个 V 中断帧界 dump 全量状态哈希）
//! ```
//! 参考: docs/recon-report.md, docs/task-contract-M1-CORE.md

pub mod bus;
pub mod cpu;
pub mod frame;
pub mod io;
pub mod psg;
pub mod system;
pub mod vdp;
pub mod ym2612;
pub mod z80;

pub use bus::{Bus, BusAccess};
pub use cpu::{Ccr, M68000};
pub use frame::FrameHash;
pub use psg::Psg;
pub use system::{System, SystemTraceEvent, TraceKind};
pub use vdp::{Target, Vdp, VdpStat};
pub use ym2612::Ym2612;
pub use z80::Z80;
