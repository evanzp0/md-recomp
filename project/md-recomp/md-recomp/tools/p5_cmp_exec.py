#!/usr/bin/env python3
"""P5 根因十分析·第 3 步：GPGX EXEC 命中集合 vs 引擎 EX 命中集合 逐帧对比（交集 PC 口径）。
输出 /tmp/p4/cmp_f0-<hi>.txt。串行执行。
"""
import gzip, sys, os

OUT = "/tmp/p4"
# 两边都覆盖的 PC（GPGX EXEC_ADDRS ∩ engine WATCH_PCS，加上双方各自关键点单独标注）
COMMON = {
    0x0800, 0x080C, 0x0814, 0x081C, 0x0846, 0x0868, 0x086E, 0x087C,
    0x0876, 0x08A2, 0x08C8,
    0x4140, 0x415E, 0x4196, 0x41A4, 0x41B6, 0x41BC,
    0x4302, 0x4312,
    0x219AC, 0x375A6, 0x37658, 0x377EC,
    0x2514, 0x25D4, 0x2C1E,
    0x3A2E, 0x2C9E, 0x2D20,
    0x2E5E, 0x3054, 0x3084, 0x30BA, 0x30D4, 0x2FF4,
}
ONLY_GPGX = {0x34DC, 0x34FE, 0x3510, 0x3522, 0x219EA, 0x4330, 0x4358, 0x4374,
             0x43AE, 0x43E6, 0x43FC, 0x442A, 0x4440, 0x446E, 0x4318, 0x0740, 0x0750}
ONLY_ENGINE = {0x3592, 0x3596, 0x35A4, 0x35AE, 0x35B6, 0x40D0, 0x40FA, 0x4120,
               0x4136, 0x419A, 0x41C8, 0x41D2, 0x0804, 0x082C, 0x0838, 0x0850,
               0x219D6, 0x219E8, 0x2E9A, 0x2E9E, 0x2EDE, 0x307C, 0x431E, 0x4320}

def hx(v):
    return f"{v:X}"

def load_gpgx(hi):
    """frame -> {pc: count}（来自第一步输出的全量 seq 文件不含未命中 pc，这里直接重新扫 events.csv 太慢，
    复用 gpgx_exec_seq_f0-30.txt 但它只含 EXEC_INTEREST；够用）"""
    path = os.path.join(OUT, "gpgx_exec_seq_f0-30.txt")
    per = {}
    with open(path) as fh:
        for line in fh:
            if line.startswith("#"):
                continue
            parts = line.split()
            f = int(parts[0][1:])
            if f > hi:
                continue
            a = int(parts[2], 16)
            per.setdefault(f, {})
            per[f][a] = per[f].get(a, 0) + 1
    return per

def load_engine(hi):
    src = "/home/z/my-project/work/md-recomp/project/md-recomp/md-recomp/verification/p4-stack-20261209/data/engine_exec13.csv.gz"
    per = {}
    with gzip.open(src, "rt") as fh:
        for line in fh:
            parts = line.rstrip("\n").split(",")
            if len(parts) < 4 or not parts[1].startswith("f="):
                continue
            try:
                f = int(parts[1][2:])
            except ValueError:
                continue
            if f > hi or parts[2] != "EX":
                continue
            kv = dict(p.split("=", 1) for p in parts[3:] if "=" in p)
            pc = int(kv.get("pc", "0"), 16)
            per.setdefault(f, {})
            per[f][pc] = per[f].get(pc, 0) + 1
    return per

def main():
    hi = int(sys.argv[1]) if len(sys.argv) > 1 else 30
    g = load_gpgx(hi)
    e = load_engine(hi)
    out = os.path.join(OUT, f"cmp_f0-{hi}.txt")
    with open(out, "w") as w:
        w.write("frame | 共同PC: gpgx次/engine次 | 仅GPGX | 仅引擎\n")
        for f in range(0, hi + 1):
            gg = g.get(f, {})
            ee = e.get(f, {})
            cm = []
            for pc in sorted(COMMON):
                x, y = gg.get(pc, 0), ee.get(pc, 0)
                if x or y:
                    mark = " " if x == y else "!"
                    cm.append(f"{hx(pc)}{mark}{x}/{y}")
            og = [f"{hx(pc)}x{gg[pc]}" for pc in sorted(ONLY_GPGX) if pc in gg]
            oe = [f"{hx(pc)}x{ee[pc]}" for pc in sorted(ONLY_ENGINE) if pc in ee]
            w.write(f"f{f:<4d} | {' '.join(cm) if cm else '-'}\n")
            if og:
                w.write(f"      仅GPGX: {' '.join(og)}\n")
            if oe:
                w.write(f"      仅引擎: {' '.join(oe)}\n")
    print(f"-> {out}")

if __name__ == "__main__":
    main()
