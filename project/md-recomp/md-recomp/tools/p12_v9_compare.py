#!/usr/bin/env python3
"""P12 对拍：引擎 p11 探针 vs GPGX v9 dump。

A. 逐帧 ffd/ffe/ready（lag 搜索 + lag=11 明细）
B. $1FFF 窗口：引擎写事件（含行号）vs v9 W_A01FFF 事件（帧级）+ VS/VE 采样
C. $1FFB/$1FFC/$1FFD/$1FFE 写值序列对照
"""
import csv
from collections import defaultdict, Counter

BASE = '/home/z/my-project/md-recomp'
DAT = f'{BASE}/project/md-recomp/md-recomp/verification/p11-mailbox-release-20261210/data'
ENG_F = f'{DAT}/p11_frames.csv'
ENG_W = f'{DAT}/p11_mailbox_writes.csv'
V9_F = f'{BASE}/dump/v9/md_diag_v9_frames.csv'
V9_E = f'{BASE}/dump/v9/md_diag_v9_events.csv'


def load_eng_frames():
    rows = {}
    with open(ENG_F) as f:
        for r in csv.DictReader(f):
            rows[int(r['frame'])] = {
                'bank': r['bank'], 'pc': r['pc'],
                'ffd': int(r['ffd'], 16), 'ffe': int(r['ffe'], 16),
                'fff': int(r['fff'], 16), 'ready': int(r['ready'], 16),
                'c0': [int(r[f'c00{i}'], 16) for i in range(8)],
                'ch': r['ch'],
            }
    return rows


def load_v9_frames():
    rows = defaultdict(dict)
    with open(V9_F) as f:
        for r in csv.DictReader(f):
            rows[int(r['frame'])][r['phase']] = {
                'ready': int(r['ready_1f2a'], 16),
                'ffe': int(r['z1ffe'], 16), 'ffb': int(r['z1ffb'], 16),
                'ffc': int(r['z1ffc'], 16), 'ffd': int(r['z1ffd'], 16),
                'fff1': int(r['fff1_lines']), 'bank': r['bank_peek'],
            }
    return rows


def load_eng_writes():
    per = defaultdict(list)
    with open(ENG_W) as f:
        for r in csv.DictReader(f):
            per[int(r['frame'])].append((int(r['line']), r['addr'], int(r['val'], 16), r['pc']))
    return per


def load_v9_events():
    per = defaultdict(list)
    with open(V9_E) as f:
        for r in csv.DictReader(f):
            if r['kind'] == 'INFO':
                continue
            try:
                val = int(r['value'], 16)
            except ValueError:
                continue
            per[int(r['frame'])].append((r['kind'], r['addr'], val, r['pc']))
    return per


def main():
    ef = load_eng_frames()
    vf = load_v9_frames()
    ew = load_eng_writes()
    v9ev = load_v9_events()
    print(f'engine frames={len(ef)} (0..{max(ef)}) v9 frames={len(vf)}')

    # ---------- A. lag 搜索：ready 脉冲 ----------
    ep = {f for f, r in ef.items() if r['ready']}
    gp = {f for f, r in vf.items() if any(p.get('ready') for p in r.values() if p)}
    best = (0.0, None)
    for lag in range(-30, 31):
        hit = sum(1 for f in ep if (f + lag) in gp)
        rate = hit / len(ep) if ep else 0.0
        if rate > best[0]:
            best = (rate, lag)
    print(f'\n[A] ready pulses: E={len(ep)} G={len(gp)} best={best[0]*100:.1f}% lag={best[1]}')

    # ---------- A2. lag=11 逐帧对照（前 60 个变化帧）----------
    print('\n[A2] lag=11 逐帧 (E ffd/ffe/ready | G VS ... | G VE ...)')
    shown = 0
    for e in range(0, min(len(ef), max(vf) - 11)):
        f = e + 11
        vs, ve = vf[f].get('VS'), vf[f].get('VE')
        if not vs or not ve:
            continue
        if shown < 60 and (e < 20 or (ef[e]['ffd'], ef[e]['ffe'], vs['ffd'], vs['ffe']) != (0, 0, 0, 0)):
            print(f"e{e:04d} {ef[e]['ffd']:02X}/{ef[e]['ffe']:02X}/{ef[e]['ready']:02X} | "
                  f"f{f:04d}VS {vs['ffd']:02X}/{vs['ffe']:02X}/{vs['ready']:02X} "
                  f"VE {ve['ffd']:02X}/{ve['ffe']:02X}/{ve['ready']:02X}")
            shown += 1

    # ---------- B. $1FFF 窗口 ----------
    print('\n[B] $1FFF 窗口')
    # 引擎：每帧写 1/0 的行号
    eopen = defaultdict(list)
    for f, evs in ew.items():
        for line, addr, val, pc in evs:
            if addr == '1FFF':
                eopen[f].append((line, val))
    # v9：每帧 W_A01FFF 值序列
    gopen = defaultdict(list)
    for f, evs in v9ev.items():
        for kind, addr, val, pc in evs:
            if kind == 'W_A01FFF':
                gopen[f].append(val)
    print('frame | engine writes(line,val) | v9 writes(val) | v9 VS/VE fff1')
    shown = 0
    for e in range(0, min(len(ef), max(vf) - 11)):
        f = e + 11
        evs = eopen.get(e, [])
        gvs = gopen.get(f, [])
        if (evs or gvs) and shown < 30:
            vs, ve = vf[f].get('VS', {}), vf[f].get('VE', {})
            print(f'e{e:04d}/f{f:04d} E={evs} G={gvs} VS={vs.get("fff1")} VE={ve.get("fff1")}')
            shown += 1
    # 每帧窗口长度统计（引擎：1..0 行跨度；v9：写 1 次数）
    ewin = {f: sum(1 for _, v in evs if v == 1) for f, evs in eopen.items()}
    gwin = {f: sum(1 for v in gvs if v == 1) for f, gvs in gopen.items()}
    print(f'engine frames with >=1 write1: {sum(1 for v in ewin.values() if v)}/{len(ewin)}; '
          f'v9 frames with >=1 write1: {sum(1 for v in gwin.values() if v)}/{len(gwin)}')
    print('engine write1/frame histogram:', Counter(ewin.values()))
    print('v9     write1/frame histogram:', Counter(gwin.values()))

    # ---------- C. $1FFB/$1FFC/$1FFD/$1FFE 写值序列 ----------
    print('\n[C] mailbox 写值序列（按帧）')
    for addr in ('1FFB', '1FFC', '1FFD', '1FFE'):
        eseq = [(f, val) for f, evs in ew.items() for _, a, val, _ in evs if a == addr]
        gseq = [(f, val) for f, evs in v9ev.items() for k, a, val, _ in evs if k == f'W_A0{addr}']
        eseq.sort()
        gseq.sort()
        print(f'-- ${addr}: E {len(eseq)} writes, G {len(gseq)} writes')
        print('   E first 12:', eseq[:12])
        print('   G first 12:', gseq[:12])
        # 值分布
        print('   E vals:', Counter(v for _, v in eseq))
        print('   G vals:', Counter(v for _, v in gseq))


if __name__ == '__main__':
    main()
