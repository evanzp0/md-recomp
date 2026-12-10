#!/usr/bin/env python3
"""P4 根因十验证：重建 f294 主任务窗口的栈区写布局与时间线。

输入: engine_exec11.csv (p4_exec_trace 全 WRAM watch, f0-f400)
列:   seq,f=N,WR,pc=XXXX,a=XXXX,v=XX   或   seq,f=N,EX,pc=XXXX,tag=...,a7=...
"""
import re
import sys

CSV = sys.argv[1] if len(sys.argv) > 1 else "/home/z/my-project/md_diag_tmp/engine_exec11.csv"
SEQ_LO = int(sys.argv[2]) if len(sys.argv) > 2 else 251765
SEQ_HI = int(sys.argv[3]) if len(sys.argv) > 3 else 251990
LO, HI = 0xFE1C, 0xFE70   # 关注栈窗

ex_re = re.compile(r"^(\d+),f=(\d+),EX,pc=([0-9A-F]+),tag=([A-Z_0-9]+),.*a7=([0-9A-F]+)")
wr_re = re.compile(r"^(\d+),f=(\d+),WR,pc=([0-9A-F]+),a=([0-9A-F]+),v=([0-9A-F]+)")

rows = []
with open(CSV) as fh:
    for line in fh:
        seq = int(line.split(",", 1)[0])
        if seq < SEQ_LO or seq > SEQ_HI:
            continue
        m = ex_re.match(line)
        if m:
            rows.append((int(m.group(1)), "EX", m.group(3), m.group(4), None, int(m.group(5), 16)))
            continue
        m = wr_re.match(line)
        if m:
            a = int(m.group(4), 16)
            if LO <= a <= HI:
                rows.append((int(m.group(1)), "WR", m.group(3), a, int(m.group(5), 16), None))

rows.sort(key=lambda r: r[0])

# 栈窗字节当前值（重建写后布局）
mem = {}
print("=== f294 主任务窗口时间线（EX 界标 + 栈写） ===")
for seq, kind, pc, info, val, a7 in rows:
    if kind == "EX":
        print(f"{seq:>7} EX  pc={pc} tag={info:<10} a7={a7:06X}")
    else:
        mem[info] = val
        note = ""
        # 返回地址槽完整长字（已写齐 4 字节时显示）
        base = info & ~3
        b = [mem.get(base + i) for i in range(4)]
        if all(x is not None for x in b):
            lw = (b[0] << 24) | (b[1] << 16) | (b[2] << 8) | b[3]
            note = f"  [{base:04X}]={lw:08X}"
        print(f"{seq:>7} WR  pc={pc} [{info:04X}]={val:02X}{note}")
