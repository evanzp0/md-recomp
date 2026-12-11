#!/usr/bin/env python3
"""P17: 引擎 ready（Z80 RAM $1F2A）vs GPGX v12 dump 重合率（lag 搜索）。

口径：ready 非零帧集合；剔除 f8 瞬态（0x0100，P16 结论）；有效心跳
= 0xFA0 系。lag 对齐基准 = 游戏时钟 -5 帧（handoff §5 第 2 条）。
"""
import csv, sys
from collections import defaultdict

ENG = sys.argv[1] if len(sys.argv) > 1 else '/tmp/p17_ready.csv'
V12 = '/home/z/my-project/md-recomp/dump/v12/md_diag_v12_frames.csv'
LIM = int(sys.argv[2]) if len(sys.argv) > 2 else 900

def load_eng(path):
    rows = {}
    with open(path) as f:
        for r in csv.DictReader(f):
            if r.get('kind') != 'FRAME':
                continue
            try:
                fr = int(r['frame'])
                ready = int(r.get('ready', '0'), 16)
            except (ValueError, KeyError, TypeError):
                continue
            if fr < LIM:
                rows[fr] = ready
    return rows

def load_v12(path, lim):
    rows = {}
    with open(path) as f:
        for r in csv.DictReader(f):
            try:
                fr = int(r['frame'])
                ready = int(r['ready_1f2a'], 16)
            except (ValueError, KeyError):
                continue
            if fr < lim and fr not in rows and r['phase'] == 'VE':
                rows[fr] = ready
    return rows

eng = load_eng(ENG)
gp = load_v12(V12, 1800)

# 剔除 f8 瞬态
eng.pop(8, None)
gp.pop(8, None)

eng_nz = {f for f, v in eng.items() if v != 0}
gp_nz = {f for f, v in gp.items() if v != 0}
print(f"引擎 ready 非零帧: {len(eng_nz)} (0-{LIM})")
print(f"v12   ready 非零帧: {len(gp_nz)} (0-1800)")

best = (0.0, None)
for lag in range(-30, 31):
    inter = sum(1 for f in eng_nz if (f + lag) in gp_nz)
    denom = max(1, min(len(eng_nz), sum(1 for f in gp_nz if 0 <= f - lag < LIM)))
    rate = inter / denom
    if rate > best[0]:
        best = (rate, lag)
    if abs(lag) <= 8:
        print(f"  lag={lag:+d}: 交集={inter} 重合率={rate:.1%}")
print(f"\n最优: lag={best[1]:+d} 重合率={best[0]:.1%}（P14 基线 21.7% @ lag=-19；P17 目标 ≥90%）")

# 有效心跳（0xFA0 系）重合
eng_fa0 = {f for f, v in eng.items() if v != 0 and (v & 0xFA0) == 0xFA0 or v == 0xFA0}
eng_fa0 = {f for f, v in eng.items() if v == 0x0FA0}
gp_fa0 = {f for f, v in gp.items() if v == 0x0FA0}
rate, lag = best
inter = sum(1 for f in eng_fa0 if (f + lag) in gp_fa0)
print(f"0xFA0 心跳: 引擎={len(eng_fa0)} v12={len(gp_fa0)} 交集@lag={lag:+d} = {inter} ({inter/max(1,len(eng_fa0)):.1%})")
