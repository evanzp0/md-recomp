#!/usr/bin/env python3
"""P5 根因十分析·第 1 步：从 GPGX v4 dump events.csv 提取脚本 VM / 分支状态机执行序列与关键地址写事件。
输出到 /tmp/p4/（诊断临时区，不进交付包）。串行执行。
"""
import csv, sys, os

DUMP = "/home/z/my-project/work/md-recomp/dump"
OUT = "/tmp/p4"
os.makedirs(OUT, exist_ok=True)

EXEC_INTEREST = {
    0x0800: "L0800_步列表装载",
    0x080C: "L080C_步进器",
    0x0814: "L0814_bclr",
    0x081C: "L081C_读步值",
    0x0846: "L0846_拷贝步★",
    0x0868: "L0868_拷贝循环",
    0x086E: "L086E_bset",
    0x087C: "L087C_下一handler",
    0x0740: "L0740_DMA构造",
    0x0750: "L0750_movel",
    0x4330: "H4330_分发器",
    0x4358: "H4358_跳表",
    0x4374: "h00",
    0x43AE: "h04★",
    0x43E6: "h06★",
    0x43FC: "h08★",
    0x442A: "h0A★",
    0x4440: "h0C",
    0x446E: "h0E",
    0x3510: "L3510_DMA列表★",
    0x3522: "L3522_分支装载★",
    0x34FE: "L34FE_模板清零",
    0x34DC: "L34DC_游标复位",
    0x4140: "S4140_jsr_d50",
    0x415E: "S415E_校验和步★",
    0x4196: "S4196_校验和尾",
    0x41A4: "S41A4_调用窗",
    0x41B6: "S41B6_bsr_4302",
    0x41BC: "S41BC_Vint断点",
    0x4302: "S4302_校验和入口",
    0x4312: "S4312_校验和循环",
    0x219AC: "MT_219AC",
    0x219EA: "MT_219EA",
    0x375A6: "CHVM_375A6",
    0x37658: "CHVM_37658",
    0x377EC: "CHVM_377EC",
    0x2514: "PAD_2514",
    0x25D4: "PAD_25D4",
    0x2C1E: "PAD_2C1E",
    0x3A2E: "SND_3A2E",
    0x2C9E: "INTRO_2C9E",
    0x2D20: "SEQ_2D20",
    0x2E5E: "ISR_2E5E",
    0x3054: "SM_3054",
    0x3084: "SM_3084",
    0x30BA: "ASM_30BA",
    0x30D4: "ASM_30D4",
    0x2FF4: "SM_2FF4",
}
WRITE_WATCH = {0xFFF504, 0xFFF566, 0xFFF54E, 0xFFF530, 0xFFF540, 0xFFF582,
               0xFFF510, 0xFFF512, 0xFFF563}

def hx(v):
    return format(v, "X")

def main():
    frame_lo = int(sys.argv[1]) if len(sys.argv) > 1 else 0
    frame_hi = int(sys.argv[2]) if len(sys.argv) > 2 else 30
    seq_path = os.path.join(OUT, f"gpgx_exec_seq_f{frame_lo}-{frame_hi}.txt")
    wr_path = os.path.join(OUT, f"gpgx_writes_f{frame_lo}-{frame_hi}.txt")
    n_exec = n_wr = 0
    with open(os.path.join(DUMP, "md_diag_events.csv"), newline="") as fh, \
         open(seq_path, "w") as seq_f, open(wr_path, "w") as wr_f:
        rdr = csv.reader(fh)
        next(rdr)
        seq_f.write(f"# GPGX EXEC seq frames {frame_lo}..{frame_hi} (addr=命中地址 arg1=操作码 pc68/z80pc=帧界PC)\n")
        wr_f.write(f"# GPGX writes frames {frame_lo}..{frame_hi} watch={','.join(hx(a) for a in sorted(WRITE_WATCH))} (arg1=写入值 cur=写后读回)\n")
        for row in rdr:
            try:
                frame = int(row[0])
            except ValueError:
                continue  # INFO 行
            if frame < frame_lo or frame > frame_hi:
                continue
            kind, addr_s, arg1 = row[1], row[3], row[4]
            if kind == "EXEC":
                try:
                    a = int(addr_s, 16)
                except ValueError:
                    continue
                if a in EXEC_INTEREST:
                    seq_f.write(f"f{frame:<5d} EXEC {hx(a):<6s} {EXEC_INTEREST[a]:<14s} op={arg1:<6s} pc68={row[8]} z80pc={row[9]}\n")
                    n_exec += 1
            elif kind in ("W_STRUCT", "W_51x", "W_BREQ", "W_ZRES", "W_MBOX", "W_A000"):
                try:
                    a = int(addr_s, 16)
                except ValueError:
                    continue
                if a in WRITE_WATCH:
                    wr_f.write(f"f{frame:<5d} {kind:<9s} [{hx(a):<6s}] = {arg1:<6s} cur={row[7]:<6s} pc68={row[8]}\n")
                    n_wr += 1
    print(f"exec_seq lines={n_exec} -> {seq_path}")
    print(f"watched_writes lines={n_wr} -> {wr_path}")

if __name__ == "__main__":
    main()
