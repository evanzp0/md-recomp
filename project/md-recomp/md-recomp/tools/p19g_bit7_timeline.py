#!/usr/bin/env python3
"""p19g_bit7_timeline.py — P19g: $F50E bit7 (H-int#3 通道门) 全时间线对拍
+ $A01FFB 门字节全时间线对拍 + 分叉窗帧界精化。

输入（相对仓库根 md-recomp/）:
  ENG_CHAIN   = project/md-recomp/md-recomp/verification/p19f-f501-wramwatch-20261211/
                data/p19f_chain_1800_f500f5ff.csv   (引擎 F50E 写, f700-1799)
  ENG_FFB     = project/md-recomp/md-recomp/verification/p19c-vm-gate-20261211/
                data/p19c_vm_gate_1800_mailbox68.csv (引擎 $A01FFB 门字节写)
  ENG_F809    = project/md-recomp/md-recomp/verification/p19c-vm-gate-20261211/
                data/p19c_vm_gate_1800_f809.csv      (引擎 $F809 命令流)
  GPGX_EVENTS = dump/v18/md_diag_v18_events.csv        (GPGX 事件, 含 W_F50E/W_A01FFB)
  GPGX_FRAMES = dump/v18/md_diag_v18_frames.csv        (GPGX z1ffc/z1ffd 逐帧快照)

输出: project/md-recomp/md-recomp/verification/p19g-bit7-timeline-20261211/data/
  p19g_writer_census.csv          两侧 F50E+FFB 写点普查
  p19g_engine_bit7_frames.csv     引擎逐帧 bit7 时间线
  p19g_gpgx_bit7_frames.csv       GPGX 逐帧 bit7 时间线
  p19g_ffb_doorbyte_changes.csv   两侧门字节状态变化点与保持窗
  p19g_fork_window.csv            分叉窗关键事件对拍表
  p19g_latency_stats.csv          认领->释放时延分段统计
全程串行前台；纯分析，零引擎语义改动。
"""
import csv, os, statistics, collections

ROOT = os.path.normpath(os.path.join(os.path.dirname(__file__), '..', '..', '..', '..'))
ENG_CHAIN = os.path.join(ROOT, 'project/md-recomp/md-recomp/verification/p19f-f501-wramwatch-20261211/data/p19f_chain_1800_f500f5ff.csv')
ENG_FFB   = os.path.join(ROOT, 'project/md-recomp/md-recomp/verification/p19c-vm-gate-20261211/data/p19c_vm_gate_1800_mailbox68.csv')
ENG_F809  = os.path.join(ROOT, 'project/md-recomp/md-recomp/verification/p19c-vm-gate-20261211/data/p19c_vm_gate_1800_f809.csv')
GPGX_EV   = os.path.join(ROOT, 'dump/v18/md_diag_v18_events.csv')
GPGX_FR   = os.path.join(ROOT, 'dump/v18/md_diag_v18_frames.csv')
OUT       = os.path.join(ROOT, 'project/md-recomp/md-recomp/verification/p19g-bit7-timeline-20261211/data')
os.makedirs(OUT, exist_ok=True)

# ---------- 写点语义表（P19f §2.2 / P19c §2.4 口径） ----------
F50E_SEM = {
    ('ENG', 'FFFFF0AA'): 'H-int#3 蹦床 bootstrap（写 当前值|01，bit7=入口门态）',
    ('ENG', '003314'):   'idle 路径 bset#7 认领门（bit7 0→1）',
    ('ENG', '00331A'):   'idle 路径 bclr#6（bit6 清，VM 空闲标记）',
    ('ENG', '0032DC'):   'busy 路径 bset#6（bit6 置 1，保持 bit7）',
    ('ENG', '003308'):   'busy 路径 bclr#0（C1→C0）',
    ('ENG', '003354'):   'idle 路径 bclr#0（81→80）',
    ('ENG', '003390'):   'idle 路径 bclr#7 释放门（bit7 1→0；40=bit6 污染形态）',
    ('ENG', '002EE4'):   'V-int ISR 开门写 80（链前时代）',
    ('ENG', '002F6E'):   'V-int ISR 闭门写 00（链前时代）',
    ('GPGX', 'FFFFFFFFFFFFF0B0'): 'H-int#3 蹦床 bootstrap（同上，GPGX pc=指令后 +6）',
    ('GPGX', '00331A'):  'idle 路径 bset#7 认领门（=引擎 3314，+6）',
    ('GPGX', '003320'):  'idle 路径 bclr#6（=引擎 331A，+6）',
    ('GPGX', '0032E2'):  'busy 路径 bset#6（=引擎 32DC，+6）',
    ('GPGX', '00330E'):  'busy 路径 bclr#0（=引擎 3308，+6）',
    ('GPGX', '00335A'):  'idle 路径 bclr#0（=引擎 3354，+6）',
    ('GPGX', '003396'):  'idle 路径 bclr#7 释放门（=引擎 3390，+6）',
    ('GPGX', '002EEA'):  'V-int ISR 开门写 80（=引擎 2EE4，+6）',
    ('GPGX', '002F72'):  'V-int ISR 闭门写 00（=引擎 2F6E，+6）',
    ('GPGX', '00025E'):  'boot 写 00',
    ('GPGX', '0003C6'):  'boot 写 00',
}
FFB_SEM = {
    ('ENG', '038038'): '门字节写（move.b $5(a0),$A01FFB；$79→81 / $74·76·0F→01 / $7C→41）',
    ('ENG', '03770A'): '停止轮询写 00（move.b (a3)+,$A01FFB）',
    ('ENG', '037F88'): '门字节写 C1（$4C/$11 直写路径）',
    ('ENG', '000370'): 'boot 写 00',
    ('GPGX', '038040'): '门字节写（=引擎 038038，+8）',
    ('GPGX', '037710'): '停止轮询写 00（=引擎 03770A，+6）',
    ('GPGX', '037F90'): '门字节写（=引擎 037F88，+8）',
}

def load_engine_f50e():
    rows = []
    with open(ENG_CHAIN) as f:
        for r in csv.DictReader(f):
            if r['kind'] == 'WRAMW' and 'off=F50E ' in r['info']:
                val = r['info'].split('val=')[1].split(' ')[0]
                pc  = r['info'].split('pc=')[1]
                rows.append((int(r['frame']), int(r['line']), val, pc))
    rows.sort(key=lambda x: (x[0], x[1]))
    return rows

def load_gpgx(kind, addr=None):
    rows = []
    with open(GPGX_EV) as f:
        for r in csv.DictReader(f):
            if r['kind'] == kind and (addr is None or r['dom'] == addr):
                rows.append((int(r['frame']), -1, r['value'], r['pc']))
    rows.sort(key=lambda x: x[0])
    return rows

def census(rows, side, addr, semtab, out):
    agg = collections.OrderedDict()
    for fr, ln, val, pc in rows:
        k = (pc, val)
        if k not in agg: agg[k] = [0, fr, fr]
        agg[k][0] += 1; agg[k][1] = min(agg[k][1], fr); agg[k][2] = max(agg[k][2], fr)
    for (pc, val), (n, f0, f1) in sorted(agg.items(), key=lambda x: -x[1][0]):
        out.append({'side': side, 'addr': addr, 'pc': pc, 'val': val, 'n': n,
                    'fmin': f0, 'fmax': f1, 'semantic': semtab.get((side, pc), '?')})

# ---------- 逐帧 bit7 时间线（引擎/GPGX 共用） ----------
def bit7_frames(rows, side, tramp, claim, busy, release):
    """重建逐帧 H-int#3 门态。返回 (per_frame list, pairing list)。
    per_frame: frame,tramp_val,entry_bit7,path,tramp_line,claim_line
    pairing:   claim(frame,line) -> release(frame,line,val), latency_lines(262/帧近似)
    """
    per = []
    pend = None          # (frame, line) 未释放认领
    pair = []
    cur = collections.OrderedDict()
    def flush(fr):
        nonlocal pend
        t = cur.get('tramp'); b = cur.get('busy'); c = cur.get('claim'); r = cur.get('rel')
        path = '-'
        if b: path = 'busy'
        elif c: path = 'idle'
        eb = (int(t[1], 16) & 0x80) >> 7 if t else ''
        per.append({'frame': fr, 'tramp_val': t[1] if t else '',
                    'entry_bit7': eb, 'path': path,
                    'tramp_line': t[0] if t else '',
                    'claim_line': c[0] if c else '',
                    'release_line': r[0] if r else '',
                    'release_val': r[1] if r else '',
                    'pending_at_tramp': cur.get('pending_at_tramp', '')})
        cur.clear()
    for fr, ln, val, pc in rows:
        if fr not in cur and cur: flush(fr0)
        fr0 = fr
        if fr not in cur: cur[fr] = True
        v = int(val, 16)
        if pc == tramp:
            # 认领未释放态在蹦床时刻仍未闭合 -> 记录碰撞
            cur['tramp'] = (ln, val)
            cur['pending_at_tramp'] = 1 if pend is not None else 0
        elif pc == busy:
            cur['busy'] = (ln, val)
        elif pc == claim:
            cur['claim'] = (ln, val)
            pend = (fr, ln)
        elif pc == release:
            cur['rel'] = (ln, val)
            if pend is not None:
                cf, cl = pend
                pair.append({'claim_frame': cf, 'claim_line': cl,
                             'release_frame': fr, 'release_line': ln,
                             'release_val': val, 'contaminated': 1 if v & 0x40 else 0,
                             'latency_lines': (fr - cf) * 262 + (ln - cl)})
                pend = None
    if cur: flush(fr0)
    return per, pair

# ---------- 主流程 ----------
def main():
    eng = load_engine_f50e()
    gpx = load_gpgx('W_F50E')
    cens = []
    census(eng, 'ENG', 'F50E', F50E_SEM, cens)
    census(gpx, 'GPGX', 'F50E', F50E_SEM, cens)
    eng_ffb = [(int(r['frame']), -1, r['value'], r['pc'])
               for r in csv.DictReader(open(ENG_FFB)) if r['addr'].upper() == '1FFB']
    gpx_ffb = load_gpgx('W_A01FFB')
    census(eng_ffb, 'ENG', 'A01FFB', FFB_SEM, cens)
    census(gpx_ffb, 'GPGX', 'A01FFB', FFB_SEM, cens)
    with open(os.path.join(OUT, 'p19g_writer_census.csv'), 'w', newline='') as f:
        w = csv.DictWriter(f, fieldnames=['side', 'addr', 'pc', 'val', 'n', 'fmin', 'fmax', 'semantic'])
        w.writeheader(); w.writerows(cens)

    eng_per, eng_pair = bit7_frames(eng, 'ENG', 'FFFFF0AA', '003314', '0032DC', '003390')
    gpx_per, gpx_pair = bit7_frames(gpx, 'GPGX', 'FFFFFFFFFFFFF0B0', '00331A', '0032E2', '003396')

    # 引擎 $A01FFB 门字节逐帧值（前向填充）+ $79 命令标记
    ffb_val = {}
    cur = ''
    fr_cursor = 0
    ffb_rows = sorted(eng_ffb, key=lambda x: x[0])
    idx = 0
    for fr in range(0, 1800):
        while idx < len(ffb_rows) and ffb_rows[idx][0] <= fr:
            cur = ffb_rows[idx][2]; idx += 1
        ffb_val[fr] = cur
    f79 = set()
    for r in csv.DictReader(open(ENG_F809)):
        if r['value'].upper() == '79': f79.add(int(r['frame']))
    epath = {p['frame']: p for p in eng_per}
    with open(os.path.join(OUT, 'p19g_engine_bit7_frames.csv'), 'w', newline='') as f:
        w = csv.writer(f)
        w.writerow(['frame', 'tramp_val', 'entry_bit7', 'path', 'tramp_line', 'claim_line',
                    'release_line', 'release_val', 'pending_at_tramp', 'ffb_val', 'is_f79'])
        for p in eng_per:
            fr = p['frame']
            w.writerow([fr, p['tramp_val'], p['entry_bit7'], p['path'], p['tramp_line'],
                        p['claim_line'], p['release_line'], p['release_val'],
                        p.get('pending_at_tramp', ''), ffb_val.get(fr, ''), 1 if fr in f79 else 0])
    with open(os.path.join(OUT, 'p19g_gpgx_bit7_frames.csv'), 'w', newline='') as f:
        w = csv.writer(f)
        w.writerow(['frame', 'tramp_val', 'entry_bit7', 'path', 'tramp_line', 'claim_line',
                    'release_line', 'release_val', 'pending_at_tramp'])
        for p in gpx_per:
            w.writerow([p['frame'], p['tramp_val'], p['entry_bit7'], p['path'], p['tramp_line'],
                        p['claim_line'], p['release_line'], p['release_val'], p.get('pending_at_tramp', '')])

    # 认领->释放配对表 + 分段时延统计
    with open(os.path.join(OUT, 'p19g_claim_release_pairs.csv'), 'w', newline='') as f:
        w = csv.DictWriter(f, fieldnames=['side', 'claim_frame', 'claim_line', 'release_frame',
                                          'release_line', 'release_val', 'contaminated', 'latency_lines'])
        w.writeheader()
        for p in eng_pair: p2 = dict(p); p2['side'] = 'ENG'; w.writerow(p2)
        for p in gpx_pair: p2 = dict(p); p2['side'] = 'GPGX'; w.writerow(p2)

    def era_of(fr):
        if fr < 800: return 'A_chain-start(f738-799)'
        if fr < 846: return 'B_steady-pre(f800-845)'
        if fr <= 1196: return 'C_collision(f846-1196)'
        return 'D_post(f1197-1799)'
    stats = []
    for side, pair, eframes in (('ENG', eng_pair, set(p['frame'] for p in eng_per)),
                                ('GPGX', gpx_pair, set(p['frame'] for p in gpx_per))):
        by_era = collections.defaultdict(list)
        for p in pair:
            if p['claim_frame'] in eframes:
                by_era[era_of(p['claim_frame'])].append(p)
        for era, ps in sorted(by_era.items()):
            lat = [p['latency_lines'] for p in ps]
            stats.append({'side': side, 'era': era, 'pairs': len(ps),
                          'lat_min': min(lat), 'lat_med': int(statistics.median(lat)),
                          'lat_mean': round(statistics.mean(lat), 1), 'lat_max': max(lat),
                          'cross_frame': sum(1 for p in ps if p['release_frame'] > p['claim_frame']),
                          'contaminated40': sum(1 for p in ps if p['contaminated'])})
    with open(os.path.join(OUT, 'p19g_latency_stats.csv'), 'w', newline='') as f:
        w = csv.DictWriter(f, fieldnames=['side', 'era', 'pairs', 'lat_min', 'lat_med',
                                          'lat_mean', 'lat_max', 'cross_frame', 'contaminated40'])
        w.writeheader(); w.writerows(stats)

    # 门字节状态变化点（两侧，前向填充）
    def ffb_changes(rows, fmax=1799):
        rows = sorted(rows, key=lambda x: x[0])
        ch = []; prev = ''; idx = 0
        for fr in range(0, fmax + 1):
            while idx < len(rows) and rows[idx][0] <= fr:
                v = rows[idx][2]
                if v != prev: ch.append((fr, prev, v)); prev = v
                idx += 1
        return ch
    eng_ch = ffb_changes(eng_ffb); gpx_ch = ffb_changes(gpx_ffb)
    # GPGX z1ffc/z1ffd 变化点（完成帧判别）
    g1 = []
    prev = None
    for r in csv.DictReader(open(GPGX_FR)):
        v = (r['z1ffc'], r['z1ffd'])
        if v != prev: g1.append((int(r['frame']), v[0], v[1])); prev = v
    completes = [fr for fr, a, b in g1 if a == '00' and b == '00' and fr > 800]
    with open(os.path.join(OUT, 'p19g_ffb_doorbyte_changes.csv'), 'w', newline='') as f:
        w = csv.writer(f)
        w.writerow(['side', 'frame', 'prev', 'new', 'note'])
        for fr, a, b in eng_ch: w.writerow(['ENG', fr, a, b, ''])
        for fr, a, b in gpx_ch: w.writerow(['GPGX', fr, a, b, ''])
        for fr in completes: w.writerow(['GPGX', fr, '-', '-', 'z1ffc&z1ffd=00 通道完成帧(06F5)'])
    with open(os.path.join(OUT, 'p19g_gpgx_z1ffc_changes.csv'), 'w', newline='') as f:
        w = csv.writer(f); w.writerow(['frame', 'z1ffc', 'z1ffd'])
        for fr, a, b in g1: w.writerow([fr, a, b])

    # 分叉窗关键事件对拍表（era 偏移锚：-10(f733/743) -5(f761/766) -4(f801/805) +194(相位D/E)）
    fork = [
        ('GPGX busy 唯一帧(链首轮)', 'ENG f738', 'GPGX f744', -6),
        ('门字节 01（$74 受理）', 'ENG f794', 'GPGX f799', -5),
        ('门字节 81 首写（$79 #1，占位开始）', 'ENG f801', 'GPGX f805 $77#1→01（无 81）', -4),
        ('首个隔帧碰撞 busy 帧', 'ENG f846', 'GPGX f850-851 无 busy（全程 idle）', -4),
        ('$77 压制窗', 'ENG f847-f1196（引擎侧 $77 被压制）', 'GPGX f805/f841/f1748 仅 3 笔', -4),
        ('隔帧碰撞段', 'ENG f846-f1196（176 busy 全偶帧）', 'GPGX 无', -4),
        ('$79 重派发末笔', 'ENG f1193', 'GPGX -', -4),
        ('末碰撞帧', 'ENG f1196', 'GPGX -', -4),
        ('门字节 81 保持窗结束（下一位写 =C1）', 'ENG f1457（末帧 81）', 'GPGX f1264 C1（037F90 $4C）', +194),
        ('相位 D/E 门字节 C1 锚', 'ENG f1458', 'GPGX f1264', +194),
    ]
    with open(os.path.join(OUT, 'p19g_fork_window.csv'), 'w', newline='') as f:
        w = csv.writer(f); w.writerow(['item', 'engine', 'gpgx', 'era_offset(eng-gpg)'])
        for row in fork: w.writerow(row)

    # ---------- 摘要 ----------
    print('== 引擎 bit7 逐帧 ==')
    paths = collections.Counter(p['path'] for p in eng_per)
    print('path 分布:', dict(paths))
    busy_frames = [p['frame'] for p in eng_per if p['path'] == 'busy']
    segs = []; s = busy_frames[0]; pv = s
    for x in busy_frames[1:]:
        if x == pv + 1: pv = x
        else: segs.append((s, pv)); s = x; pv = x
    segs.append((s, pv))
    contig = [x for x in segs if x[1] - x[0] >= 2]
    print('busy 段总数:', len(segs), ' 连续(≥3帧)段:', contig if contig else '无（全部为 1-2 帧短段/隔帧交替）')
    alt = [x for x in busy_frames if 846 <= x <= 1196]
    print('隔帧碰撞段 f846-f1196 busy 帧数:', len(alt), '全部偶数帧:', all(x % 2 == 0 for x in alt))
    pend_hit = sum(1 for p in eng_per if p['path'] == 'busy' and p.get('pending_at_tramp'))
    print('busy 帧中蹦床时刻有未释放认领（in-flight 碰撞）:', pend_hit, '/', len(busy_frames))
    print('== 引擎认领->释放配对 ==', len(eng_pair), '笔; 污染(40):',
          sum(1 for p in eng_pair if p['contaminated']))
    print('== GPGX bit7 逐帧 ==')
    gpaths = collections.Counter(p['path'] for p in gpx_per)
    print('path 分布:', dict(gpaths))
    gbusy = [p['frame'] for p in gpx_per if p['path'] == 'busy']
    print('GPGX busy 帧:', gbusy)
    print('GPGX 认领->释放配对:', len(gpx_pair), '笔; 污染(40):',
          sum(1 for p in gpx_pair if p['contaminated']))
    print('== 时延分段统计 ==')
    for s in stats: print(s)
    print('== 门字节变化点 ==')
    print('ENG:', eng_ch)
    print('GPGX:', gpx_ch)
    print('GPGX 通道完成帧(z1ffc&d=00, f800+):', completes)
    print('OUT =', OUT)

if __name__ == '__main__':
    main()
