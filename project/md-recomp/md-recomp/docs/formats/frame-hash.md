# 帧哈希格式 v2（docs/formats/frame-hash.md）

> 冻结定义。v1 见 git 历史（M1 交付）；v2 自 P2-Z80 起生效。
> JSONL 每帧一行；键顺序固定；旧键保留、新键追加。

## 键定义

| 键 | 内容 | 哈希输入 |
|---|---|---|
| frame | 帧号（V-int 帧界计数） | — |
| pc | 帧界处 68000 PC（诊断） | — |
| hash_cpu | 68000 全状态 | D0-D7/A0-A7/PC/SR/USP/SSP（大端 u32 序列） |
| hash_wram | 64KB Work RAM | 全 65536 字节 |
| hash_vdp | VDP 状态 | regs[32] + VRAM 64KB + CRAM + VSRAM |
| hash_z80 | Z80 综合 | RAM 8KB + bank + **v2：全寄存器** |
| hash_z80_regs | （v2 新增）仅 Z80 寄存器 | 不含 RAM |
| hash_ym | （v2 新增）YM2612 | regs[0][256] + regs[1][256] |
| hash_psg | （v2 新增）PSG | tone[3] + vol[4] + noise_ctrl + noise_vol |
| hash_full | 综合哈希 | 上述全部哈希的 u64 BE 级联 |
| instr_count | 帧内 68000 指令数（诊断） | — |

## 算法

FNV-1a 64（offset `0xcbf29ce484222325`，prime `0x100000001b3`），
输出 16 位小写十六进制。无外部依赖。

## 与 v1 的差异

- `hash_z80`：v1 仅 RAM+bank；v2 加入全寄存器 → **值与 v1 不兼容**（预期）。
- 新增 `hash_z80_regs`/`hash_ym`/`hash_psg` 三键（追加在 `hash_z80` 之后、
  `hash_full` 之前）。
- 用途：逐帧比对（Phase 4 双路径验证）的首分歧定位器输入。
