#!/usr/bin/env python3
"""Phase-0 recon scanner for Mega Drive ROM (md_yuyusfws.BIN).

Produces raw facts for docs/recon-report.md:
  - header fields / checksum verify
  - vector table census
  - code density guess (68k-plausibility per 32KiB block)
  - code-region write scan (SMC probability)
  - special hardware markers ($A130xx, SVP, SSF)
  - pointer-table pattern scan
  - Z80 driver fingerprint scan
  - entry code raw words
"""
import struct, hashlib, collections

ROM = "/home/z/my-project/upload/md_yuyusfws.BIN"

def main():
    data = open(ROM, "rb").read()
    n = len(data)
    print("== ROM basics ==")
    print(f"size: {n} bytes = {n/1024:.1f} KiB = {n/131072:.0f} Mbit")
    print(f"md5: {hashlib.md5(data).hexdigest()}")
    print(f"sha256: {hashlib.sha256(data).hexdigest()}")

    sp, entry = struct.unpack(">II", data[0:8])
    print(f"initial SP: 0x{sp:08X}  entry: 0x{entry:08X}")

    hdr_ck = struct.unpack(">H", data[0x18E:0x190])[0]
    print(f"header checksum: 0x{hdr_ck:04X}")
    half = n // 2
    c_full = sum(struct.unpack_from(f">{half}H", data, 0)) & 0xFFFF
    c_head = sum(struct.unpack_from(">98H", data, 0x100)) & 0xFFFF
    print(f"sum(whole rom words)&FFFF: 0x{c_full:04X}")
    print(f"sum(header $100-$18D)&FFFF: 0x{c_head:04X}")

    vec_names = {
        2: "buserr", 3: "addrerr", 4: "illegal", 5: "zerodiv", 6: "chk",
        7: "trapv", 8: "privilege", 9: "trace", 24: "spurious",
        25: "level1", 26: "level2", 27: "level3(H-int)", 28: "level4",
        29: "level5", 30: "level6", 31: "level7(V-int/NMI)",
        32: "trap0", 33: "trap1", 34: "trap2",
    }
    print("\n== vector table (non-zero) ==")
    seen = collections.defaultdict(list)
    for i in range(2, 64):
        v = struct.unpack_from(">I", data, i * 4)[0]
        if v and v != 0xFFFFFFFF:
            seen[v].append(i)
    for v, idxs in sorted(seen.items()):
        names = ",".join(vec_names.get(i, str(i)) for i in idxs)
        print(f"  0x{v:08X} <- [{names}]")
    for off, name in ((0x6C, "level3(H-int)"), (0x78, "level6"), (0x7C, "level7(NMI/V-int)")):
        v = struct.unpack_from(">I", data, off)[0]
        print(f"  {name}: 0x{v:08X}")

    print("\n== special hardware scan ==")
    if b"SEGA SSF" in data[:0x200]:
        print("  SEGA SSF signature found (bank-switch cart)")
    if b"SVP" in data[:0x200]:
        print("  SVP signature found")
    cnt = 0; off = 0
    while True:
        i = data.find(b"\xa1\x30", off)
        if i < 0: break
        cnt += 1; off = i + 1
    print(f"  occurrences of bytes 'A130' in ROM: {cnt}")

    print("\n== code density guess (per 32KiB block, >=90% plausible) ==")
    def plausible(w):
        return (w >> 12) in (0x0, 0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x7, 0xB, 0xC, 0xD, 0xE)
    blocks = []
    for b in range(0, n, 32768):
        seg = data[b:b + 32768]
        if len(seg) < 2: break
        tot = len(seg) // 2
        good = sum(1 for o in range(0, len(seg) - 1, 2)
                   if plausible(struct.unpack_from(">H", seg, o)[0]))
        blocks.append((b, good / tot))
    runs = []; cur = None
    for b, r in blocks:
        ok = r > 0.90
        if ok and cur is None: cur = b
        if not ok and cur is not None:
            runs.append((cur, b)); cur = None
    if cur is not None: runs.append((cur, n))
    print("  contiguous plausible-code regions:")
    for lo, hi in runs:
        print(f"    0x{lo:06X}-0x{hi:06X} ({(hi-lo)/1024:.0f} KiB)")

    print("\n== approximate ROM-write scan (SMC probability) ==")
    smc_hits = collections.Counter()
    off = 0x200
    while off < n - 8:
        w = struct.unpack_from(">H", data, off)[0]
        if 0x21C0 <= w <= 0x21FF or 0x31C0 <= w <= 0x31FF:
            tgt = struct.unpack_from(">I", data, off + 2)[0]
            if tgt < n:
                smc_hits[tgt >> 16] += 1
            off += 6
        else:
            off += 2
    if smc_hits:
        for k, v in sorted(smc_hits.items()):
            print(f"  abs-long data writes into bank 0x{k:04X}0000: {v}")
    else:
        print("  no direct MOVE.* Dn,abs.L into ROM range found (low SMC risk)")

    print("\n== pointer-table scan (>=5 consecutive longs into 0x200..0x300000) ==")
    ptr_runs = []; run_start = None; prev = None
    for o in range(0x200, n - 4, 4):
        v = struct.unpack_from(">I", data, o)[0]
        if 0x200 <= v < 0x300000 and v % 2 == 0:
            if run_start is None:
                run_start = o
            elif prev is not None and o - prev > 4:
                if prev - run_start >= 16: ptr_runs.append((run_start, prev))
                run_start = o
            prev = o
        else:
            if run_start is not None and prev is not None and prev - run_start >= 16:
                ptr_runs.append((run_start, prev))
            run_start = None; prev = None
    if run_start is not None and prev is not None and prev - run_start >= 16:
        ptr_runs.append((run_start, prev))
    print(f"  runs found: {len(ptr_runs)}")
    for lo, hi in ptr_runs[:25]:
        print(f"    0x{lo:06X}-0x{hi:06X} ({(hi-lo)//4+1} ptrs)")

    print("\n== Z80 driver fingerprint ==")
    for name, sig in [
        ("'DO NOT MODIFY' banner", b"DO NOT MODIFY"),
        ("'Z80' text", b"Z80"),
        ("SMPS common 'RiP' cmd", b"\xd9\x2a"),
    ]:
        i = data.find(sig)
        print(f"  {name}: {'@0x%06X' % i if i >= 0 else 'not found'}")

    print("\n== entry code (0x200..0x280) raw words ==")
    for o in range(0x200, 0x280, 2):
        w = struct.unpack_from(">H", data, o)[0]
        print(f"  0x{o:06X}: {w:04X}")

if __name__ == "__main__":
    main()
