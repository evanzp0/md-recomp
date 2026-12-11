#!/usr/bin/env python3
"""P17-a: 从 v12 events.csv 提取 GPGX 大编程链基准（f743-f746）。

输出：
1. f744/f745 全事件按序时间线（BizHawk 帧 = screen N l224-261 + screen N+1 l0-223）
2. W_F50E 逐笔（GPGX bit7/bit6 状态转换锚点）
3. YM 写对节奏（YM0W/YM1W 序列 + 相对 H-int 锚点的密度分布）
4. R_A01F2A 轮询对（40→00）与 YM 写的交错关系
"""
import csv, sys
from collections import Counter

EV = "/home/z/my-project/md-recomp/dump/v12/md_diag_v12_events.csv"

rows = []
with open(EV) as f:
    for r in csv.DictReader(f):
        try:
            fr = int(r["frame"])
        except ValueError:
            continue
        if 742 <= fr <= 747:
            rows.append((fr, r["kind"], r["dom"], r["addr"], r["value"], r["pc"]))

print(f"窗口 f742-f747 事件总数: {len(rows)}")

# 1. f50e 转换锚点
print("\n== W_F50E 时间线（f742-f747）==")
for fr, k, dom, a, v, pc in rows:
    if k == "W_F50E":
        print(f"  f{fr} pc={pc} F50E={v}")

# 2. H-int 锚点（W_F516W 状态机写入）
print("\n== W_F516W（H-int 状态机 $F516 写）==")
for fr, k, dom, a, v, pc in rows:
    if k == "W_F516W":
        print(f"  f{fr} pc={pc} F516={v}")

# 3. f744 内 YM 写与轮询的交错序列（前 80 笔 + 计数）
f744 = [r for r in rows if r[0] == 744]
f745 = [r for r in rows if r[0] == 745]
f746 = [r for r in rows if r[0] == 746]
for name, blk in (("f744", f744), ("f745", f745), ("f746", f746)):
    ym = [r for r in blk if r[1] in ("YM0W", "YM1W")]
    poll = [r for r in blk if r[1] == "R_A01F2A"]
    vals = Counter(r[4] for r in poll)
    print(f"\n== {name}: YM写={len(ym)} (YM0W={sum(1 for r in ym if r[1]=='YM0W')},"
          f" YM1W={sum(1 for r in ym if r[1]=='YM1W')}) R_A01F2A={len(poll)} 读值分布={dict(vals)}")
    pcs_ym = Counter(r[5] for r in ym)
    pcs_poll = Counter(r[5] for r in poll)
    print(f"  YM写 PC 分布: {dict(pcs_ym)}")
    print(f"  轮询 PC 分布: {dict(pcs_poll)}")

# 4. f744 前 120 事件的交错序列
print("\n== f744 交错序列（前 120 笔 YM/轮询/mailbox 事件）==")
n = 0
for fr, k, dom, a, v, pc in f744:
    if k in ("YM0W", "YM1W", "R_A01F2A", "W_A01FFD", "W_A01FFE", "W_A01FFB", "W_A01FFF", "W_F50E", "W_F516W", "W_F564", "W_F80A", "W_F809"):
        print(f"  [{n:3d}] f744 {k:9s} addr={a} val={v} pc={pc}")
        n += 1
        if n >= 120:
            break

# 5. YM 写地址/值序（f744 链内大编程前 40 笔：地址对→数据对结构）
print("\n== f744 YM 写序列（前 40 笔：kind addr val pc）==")
for i, (fr, k, dom, a, v, pc) in enumerate([r for r in f744 if r[1] in ("YM0W", "YM1W")][:40]):
    print(f"  [{i:3d}] {k} {a} {v} pc={pc}")

# 6. 轮询序列（f744 前 40 笔）
print("\n== f744 R_A01F2A 序列（前 40 笔）==")
for i, (fr, k, dom, a, v, pc) in enumerate([r for r in f744 if r[1] == "R_A01F2A"][:40]):
    print(f"  [{i:3d}] val={v} pc={pc}")
