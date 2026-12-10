#!/usr/bin/env python3
"""P5 根因十分析·第 2 步：从引擎 trace (engine_exec13.csv.gz) 提取 f0-f30 的 EX 序列与 WRAM 关键写事件，
与 GPGX 侧同域对比。输出 /tmp/p4/。串行执行。
"""
import gzip, sys, os

SRC = "/home/z/my-project/work/md-recomp/project/md-recomp/md-recomp/verification/p4-stack-20261209/data/engine_exec13.csv.gz"
OUT = "/tmp/p4"

WATCH = {"F504", "F566", "F54E", "F530", "F540", "F582", "F510", "F512", "F563"}

def main():
    frame_hi = int(sys.argv[1]) if len(sys.argv) > 1 else 30
    seq_path = os.path.join(OUT, f"engine_exec_seq_f0-{frame_hi}.txt")
    wr_path = os.path.join(OUT, f"engine_writes_f0-{frame_hi}.txt")
    n_ex = n_wr = 0
    with gzip.open(SRC, "rt") as fh, open(seq_path, "w") as seq_f, open(wr_path, "w") as wr_f:
        seq_f.write(f"# ENGINE EX seq frames 0..{frame_hi} (pc=命中地址 tag=界标 d*=执行后快照)\n")
        wr_f.write(f"# ENGINE WR writes 0..{frame_hi} a=WRAM偏移 v=写入值 pc=写者PC\n")
        for line in fh:
            parts = line.rstrip("\n").split(",")
            # n,f=<frame>,EX,pc=XXXX,tag=NAME,... 或 n,f=<frame>,WR,pc=XXXX,a=XXXX,v=XX
            if len(parts) < 4:
                continue
            f_part = parts[1]
            if not f_part.startswith("f="):
                continue
            try:
                frame = int(f_part[2:])
            except ValueError:
                continue
            if frame > frame_hi:
                continue
            if parts[2] == "EX":
                kv = dict(p.split("=", 1) for p in parts[3:] if "=" in p)
                seq_f.write(f"f{frame:<5d} EX  pc={kv.get('pc','-'):<6s} tag={kv.get('tag','-'):<14s} d0={kv.get('d0','-')} d1={kv.get('d1','-')} a1={kv.get('a1','-')} a5={kv.get('a5','-')}\n")
                n_ex += 1
            elif parts[2] == "WR":
                kv = dict(p.split("=", 1) for p in parts[3:] if "=" in p)
                a = kv.get("a", "-")
                if a.upper() in WATCH:
                    wr_f.write(f"f{frame:<5d} WR  [{a:<6s}] = {kv.get('v','-'):<4s} pc={kv.get('pc','-')}\n")
                    n_wr += 1
    print(f"engine EX lines={n_ex} -> {seq_path}")
    print(f"engine WR watch lines={n_wr} -> {wr_path}")

if __name__ == "__main__":
    main()
