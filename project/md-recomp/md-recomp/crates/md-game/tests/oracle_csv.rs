//! --oracle-csv 端到端回归（P2 验证文档 §7.2）。
//!
//! 用合成 ROM 驱动整条链路：68k 直写四个 WRAM 观测点 + Z80 RAM $1F2A
//! ready 标志，校验 oracle CSV 的表头、行号约定、大端字读、z80ram_sum
//! 的 10 行重算规则，并与 --dump 的 JSONL 帧号交叉对齐。
//!
//! 合成 ROM 的写法约束（对应本引擎已建模的 68000 硬件语义）：
//!   - 奇地址字写在真机 68000 上触发 address error，本引擎按
//!     BusAccess::write16 的 a^1 泳道交换语义处理（低字节落 a-1）——
//!     与 BizHawk r16be 的自然布局 [a]/[a+1] 不同。因此奇地址观测点
//!     （$FFF807/$FFF563）一律用字节写布值，字节写任意地址均有效；
//!   - $FFF512/$FFF510 为偶地址，保留字写路径（MOVE.W #imm,(abs.W)）；
//!   - $FFF807 的字节写用 abs.W 形式，顺带覆盖 ADR-0014 符号扩展路径
//!     （($F807).W 符号扩展 → $FFF807）；
//!   - Z80 ready 标志走 abs.L 字节写（ADR-0006：68k 侧仅偶地址字节
//!     生效，$1F2B 的写被丢弃）。
//!
//! 合成 ROM 观测值：
//!   ram_fff807 = 0x1234 = 4660   （字节写 $12→$FFF807、$34→$FFF808）
//!   ram_fff512 = 0x5678 = 22136  （偶地址字写，高/低字节自然布局）
//!   ram_fff510 = 0x9ABC = 39612
//!   ram_fff563 = 0x4299 = 17049  （字节写 $42→$FFF563、$99→$FFF564，
//!                                 r16be 按 [563]=高、[564]=低拼字）
//!   ready_1f2a = 0x5500 = 21760  （仅 $1F2A=$55 生效；若误用单字节读
//!                                 会得到 85，本测试可捕获该回归）
//!   z80ram_sum = 0x55 = 85       （仅一个非零字节）

use std::process::Command;

/// 合成 ROM：
///   0x000: SSP=$00FFFFFF, PC=$00000200
///   0x200: move.b #$12,($F807).W
///          move.b #$34,($F808).W
///          move.w #$5678,($F512).W
///          move.w #$9ABC,($F510).W
///          move.b #$42,($00FFF563).L
///          move.b #$99,($00FFF564).L
///          move.b #$55,($00A01F2A).L
///          stop  #$2700
///
/// 注意：MOVE.B 的立即数在总线上仍是完整扩展字（低字节有效），
/// 11FC/13FC 各为 6/8 字节指令。
fn synth_rom() -> Vec<u8> {
    let mut rom = vec![0u8; 0x400];
    rom[0..4].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF]);
    rom[4..8].copy_from_slice(&[0x00, 0x00, 0x02, 0x00]);
    let code: [u8; 52] = [
        // MOVE.B #imm,(abs.W)：op=11FC，imm 为完整字；($F807).W 符号扩展
        // → $FFF807（ADR-0014）
        0x11, 0xFC, 0x00, 0x12, 0xF8, 0x07,
        0x11, 0xFC, 0x00, 0x34, 0xF8, 0x08,
        // MOVE.W #imm,(abs.W)：op=31FC；偶地址字写（自然布局高/低字节）
        0x31, 0xFC, 0x56, 0x78, 0xF5, 0x12,
        0x31, 0xFC, 0x9A, 0xBC, 0xF5, 0x10,
        // MOVE.B #imm,(abs.L)：op=13FC；$FFF563/$FFF564 两字节布值
        0x13, 0xFC, 0x00, 0x42, 0x00, 0xFF, 0xF5, 0x63,
        0x13, 0xFC, 0x00, 0x99, 0x00, 0xFF, 0xF5, 0x64,
        // Z80 ready 标志（偶地址字节生效，ADR-0006）
        0x13, 0xFC, 0x00, 0x55, 0x00, 0xA0, 0x1F, 0x2A,
        // STOP #$2700
        0x4E, 0x72, 0x27, 0x00,
    ];
    rom[0x200..0x200 + code.len()].copy_from_slice(&code);
    rom
}

#[test]
fn oracle_csv_end_to_end_matches_lua_format() {
    let dir = std::env::temp_dir();
    let tag = format!("md-game-oracle-test-{}", std::process::id());
    let rom_path = dir.join(format!("{tag}.bin"));
    let csv_path = dir.join(format!("{tag}.csv"));
    let jsonl_path = dir.join(format!("{tag}.jsonl"));
    std::fs::write(&rom_path, synth_rom()).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_md-game"))
        .args([
            "--headless",
            "25",
            "--rom",
            rom_path.to_str().unwrap(),
            "--dump",
            jsonl_path.to_str().unwrap(),
            "--oracle-csv",
            csv_path.to_str().unwrap(),
        ])
        .output()
        .expect("运行 md-game 失败");
    assert!(
        out.status.success(),
        "exit={:?} stderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );

    let csv = std::fs::read_to_string(&csv_path).unwrap();
    let mut lines = csv.lines();

    // 表头与 bizhawk_oracle_dump.lua 逐字一致
    assert_eq!(
        lines.next().unwrap(),
        "frame,ready_1f2a,ram_fff807,ram_fff512,ram_fff510,ram_fff563,z80ram_sum,z80_dirty"
    );
    let rows: Vec<&str> = lines.collect();

    // 行 0（上电快照）+ 每帧一行 → 25 帧 = 26 行
    assert_eq!(rows.len(), 26, "行数 = 上电快照 + 帧数");

    // 第 0 行：上电全零（两侧 RAM 上电内容均为全零，verify 文档 §9）
    assert_eq!(rows[0], "0,0,0,0,0,0,0,");

    // 第 1 行：写入已生效；大端字读（ready=0x5500 而非单字节 0x55）
    assert_eq!(rows[1], "1,21760,4660,22136,39612,17049,0,");

    // z80ram_sum 重算规则（脚本 zsum_prev）：行 2-9 沿用行 0 的 0；
    // 行 10 首次重算反映 $1F2A=$55 → 85；行 11-19 沿用 85
    for f in 2..10 {
        assert!(
            rows[f]
                .starts_with(&format!("{f},21760,4660,22136,39612,17049,0,")),
            "row {f}: {}",
            rows[f]
        );
    }
    assert_eq!(rows[10], "10,21760,4660,22136,39612,17049,85,");
    for f in 11..20 {
        assert!(
            rows[f]
                .starts_with(&format!("{f},21760,4660,22136,39612,17049,85,")),
            "row {f}: {}",
            rows[f]
        );
    }

    // 每行 8 列、末列 z80_dirty 为空占位（trailing comma，与脚本一致）
    for r in &rows {
        assert!(r.ends_with(','), "缺空末列: {r}");
        assert_eq!(r.split(',').count(), 8, "列数: {r}");
    }

    // 与 --dump JSONL 帧号交叉对齐：CSV 行 f ↔ JSONL frame f-1
    let jsonl = std::fs::read_to_string(&jsonl_path).unwrap();
    let jlines: Vec<&str> = jsonl.lines().collect();
    assert_eq!(jlines.len(), 25, "JSONL 每帧一行");
    assert!(jlines[0].contains("\"frame\":0"), "{}", jlines[0]);
    assert!(jlines[24].contains("\"frame\":24"), "{}", jlines[24]);

    let _ = std::fs::remove_file(&rom_path);
    let _ = std::fs::remove_file(&csv_path);
    let _ = std::fs::remove_file(&jsonl_path);
}
