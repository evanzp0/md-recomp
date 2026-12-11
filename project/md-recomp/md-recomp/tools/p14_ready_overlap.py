#!/usr/bin/env python3
"""P14：引擎 ready 脉冲 vs GPGX v9/v10 dump 重合率（lag 搜索）。

口径与 tools/p12_v9_compare.py 的 A 部分一致：ready 非零帧集合，lag
-30..30 搜索最优重合率。用于 ADR-0037 YM busy 模型前后对比。
"""
import csv
import sys
from collections import defaultdict

BASE = '/home/z/my-project/md-recomp'
ENG_F = sys.argv[1] if len(sys.argv) > 1 else '/tmp/p11_busy/p11_frames.csv'
V9_F = f'{BASE}/dump/v9/md_diag_v9_frames.csv'
V10_F = f'{BASE}/dump/v10/md_diag_v10_frames.csv'


def load_eng(path):
    rows = {}
    with open(path) as f:
        for r in csv.DictReader(f):
            try:
                rows[int(r['frame'])] = int(r['ready'], 16)
            except (ValueError, KeyError):
                pass
    return rows


def load_v(path):
    rows = defaultdict(dict)
    with open(path) as f:
        for r in csv.DictReader(f):
            try:
                rows[int(r['frame'])][r['phase']] = int(r['ready_1f2a'], 16)
            except (ValueError, KeyError):
                pass
    return rows


def best_overlap(ep, gp):
    best = (0.0, 0)
    for lag in range(-30, 31):
        hit = sum(1 for f in ep if (f + lag) in gp)
        rate = hit / len(ep) if ep else 0.0
        if rate > best[0]:
            best = (rate, lag)
    return best


eng = load_eng(ENG_F)
ep = {f for f, v in eng.items() if v and f > 100}
for name, path in (('v9', V9_F), ('v10', V10_F)):
    vf = load_v(path)
    gp = {f for f, r in vf.items() if any(r.values())}
    rate, lag = best_overlap(ep, gp)
    print(f'{name}: E={len(ep)} G={len(gp)} best={rate*100:.1f}% lag={lag}')
