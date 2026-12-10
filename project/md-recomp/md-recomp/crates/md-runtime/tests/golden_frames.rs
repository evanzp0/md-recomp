//! 黄金对拍自动化（P8 轮落地，堵死"593/600 帧哈希变了但 cargo test 全绿"
//! 的流程缺口 —— P7 报告 §5）。
//!
//! 规则：
//! - 无 ROM 时跳过（CI 只跑不含 ROM 的测试，README §九纪律）：
//!   ROM 查找顺序 = 环境变量 MD_RECOMP_ROM → 工作区约定路径
//!   `crates/md-runtime/../../../rom/md_yuyusfws.BIN`。
//! - 有 ROM 时逐帧 diff `verification/m1/frames-600.jsonl` 基线，
//!   失败输出「帧号 + 子系统 + 字段」三元组（P7 §4 比对纪律）。
//! - 重固化：环境变量 MD_RECOMP_REGEN=1 时改写基线文件，
//!   仅限人工决策后使用（回归纪律 §5：哈希变化 = 冻结合并、先定位后修复）。
//!
//! 基线现状：第四次重固化（P7 / ADR-0029 后）。

use md_runtime::system::System;
use std::fs;
use std::path::PathBuf;

const BASELINE_REL: &str = "../../verification/m1/frames-600.jsonl";
/// 相对 CARGO_MANIFEST_DIR（crates/md-runtime）上溯 5 级到 md-recomp 根
/// 再进 rom/。与既有约定（工作区根视角 ../../../rom）等价。
const ROM_REL: &str = "../../../../../rom/md_yuyusfws.BIN";
const GOLDEN_FRAMES: u64 = 600;

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":\"");
    let i = line.find(&pat)? + pat.len();
    let rest = &line[i..];
    let j = rest.find('"')?;
    Some(&rest[..j])
}

fn field_num(line: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\":");
    let i = line.find(&pat)? + pat.len();
    let rest = &line[i..];
    let j = rest.find(|c: char| !c.is_ascii_digit())?;
    rest[..j].parse().ok()
}

fn find_rom() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("MD_RECOMP_ROM") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    let pb = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(ROM_REL);
    if pb.exists() {
        return Some(pb);
    }
    None
}

fn baseline_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(BASELINE_REL)
}

#[test]
fn golden_frames_600() {
    let rom = match find_rom() {
        Some(p) => p,
        None => {
            eprintln!(
                "[golden] 跳过：未找到 ROM（设 MD_RECOMP_ROM 或放置 {}）",
                ROM_REL
            );
            return;
        }
    };
    let baseline_file = baseline_path();
    let baseline_raw = match fs::read_to_string(&baseline_file) {
        Ok(s) => s,
        Err(e) => {
            panic!(
                "[golden] 有 ROM 但基线缺失（{}: {}）。基线属 verification/ 交付物，\
                 不应缺失；如首次生成请用 headless 导出并人工确认后提交。",
                baseline_file.display(),
                e
            );
        }
    };

    let rom_bytes = fs::read(&rom).expect("读 ROM 失败");
    let mut sys = System::new(rom_bytes);
    let hashes = sys.run_frames(GOLDEN_FRAMES);
    assert_eq!(hashes.len() as u64, GOLDEN_FRAMES, "run_frames 返回帧数不足");

    let regen = std::env::var("MD_RECOMP_REGEN").ok().as_deref() == Some("1");
    if regen {
        let mut out = String::new();
        for h in &hashes {
            out.push_str(&format!(
                "{{\"frame\":{},\"pc\":{},\"hash_cpu\":\"{}\",\"hash_wram\":\"{}\",\"hash_vdp\":\"{}\",\"hash_z80\":\"{}\",\"hash_z80_regs\":\"{}\",\"hash_ym\":\"{}\",\"hash_psg\":\"{}\",\"hash_full\":\"{}\",\"instr_count\":{}}}\n",
                h.frame, h.pc, h.hash_cpu, h.hash_wram, h.hash_vdp, h.hash_z80,
                h.hash_z80_regs, h.hash_ym, h.hash_psg, h.hash_full, h.instr_count
            ));
        }
        fs::write(&baseline_file, out).expect("写基线失败");
        eprintln!("[golden] 基线已重固化 -> {}", baseline_file.display());
        return;
    }

    // 逐帧 diff：hash_full 粗筛 → 子字段定位（帧号 + 子系统 + 字段三元组）
    let mut first_mismatch: Option<(u64, Vec<String>)> = None;
    let mut mismatch_frames = 0u64;
    let mut baseline_lines = baseline_raw.lines().filter(|l| !l.trim_start().starts_with("//"));
    for h in &hashes {
        let line = match baseline_lines.next() {
            Some(l) => l,
            None => panic!("[golden] 基线行数不足（frame={}）", h.frame),
        };
        let mut bad: Vec<String> = Vec::new();
        macro_rules! cmp {
            ($k:literal, $a:expr) => {
                if $a != field(line, $k).unwrap_or("<缺>") {
                    bad.push(format!(
                        "帧{} 子系统{} {}=引擎{} 基线{}",
                        h.frame,
                        $k.trim_start_matches("hash_").to_uppercase(),
                        $k,
                        $a,
                        field(line, $k).unwrap_or("<缺>")
                    ));
                }
            };
        }
        cmp!("hash_cpu", h.hash_cpu.as_str());
        cmp!("hash_wram", h.hash_wram.as_str());
        cmp!("hash_vdp", h.hash_vdp.as_str());
        cmp!("hash_z80", h.hash_z80.as_str());
        cmp!("hash_z80_regs", h.hash_z80_regs.as_str());
        cmp!("hash_ym", h.hash_ym.as_str());
        cmp!("hash_psg", h.hash_psg.as_str());
        cmp!("hash_full", h.hash_full.as_str());
        if h.pc != field_num(line, "pc").unwrap_or(u64::MAX) as u32 {
            bad.push(format!("帧{} pc=引擎{:06X} 基线{:?}", h.pc, h.pc, field_num(line, "pc")));
        }
        if h.instr_count != field_num(line, "instr_count").unwrap_or(u64::MAX) {
            bad.push(format!(
                "帧{} instr_count=引擎{} 基线{:?}",
                h.instr_count,
                h.instr_count,
                field_num(line, "instr_count")
            ));
        }
        if !bad.is_empty() {
            mismatch_frames += 1;
            if first_mismatch.is_none() {
                first_mismatch = Some((h.frame, bad));
            }
        }
    }

    if let Some((frame, bad)) = first_mismatch {
        panic!(
            "[golden] 逐帧对拍失败：{}/{} 帧漂移；首个分歧 = 帧{}：{}；\
             若为已决策的语义修复，按回归纪律用 MD_RECOMP_REGEN=1 重固化并在 ADR 记录",
            mismatch_frames,
            GOLDEN_FRAMES,
            frame,
            bad.join("；")
        );
    }
    eprintln!(
        "[golden] {} 帧逐帧对拍通过（基线 {}）",
        GOLDEN_FRAMES,
        baseline_file.display()
    );
}
