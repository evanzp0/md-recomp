#!/usr/bin/env python3
"""Recon follow-up: targeted dumps for ambiguous areas."""
import struct

ROM = "/home/z/my-project/upload/md_yuyusfws.BIN"
data = open(ROM, "rb").read()
n = len(data)

def words(off, cnt):
    return " ".join(f"{struct.unpack_from('>H', data, off + 2*i)[0]:04X}" for i in range(cnt))

print("== 0x2E0-0x300 (near V-int stub region) ==")
for o in range(0x2E0, 0x300, 16):
    print(f"  0x{o:04X}: {words(o, 8)}")

print("\n== 0x288-0x2E0 (entry stub continuation) ==")
for o in range(0x288, 0x2E0, 16):
    print(f"  0x{o:04X}: {words(o, 8)}")

print("\n== 0x3E0-0x420 (vector handlers) ==")
for o in range(0x3E0, 0x420, 16):
    print(f"  0x{o:04X}: {words(o, 8)}")

print("\n== 0x2E5E-0x2E8E (V-int handler head) ==")
for o in range(0x2E5E, 0x2E96, 16):
    print(f"  0x{o:04X}: {words(o, 8)}")

print("\n== TMSS / controller register byte patterns in ROM ==")
for sig, name in [(b"\xa1\x40", "$A140xx TMSS"), (b"\xa1\x00", "$A100xx ctrl"),
                  (b"\xa1\x11", "$A11100 busreq"), (b"\xa1\x12", "$A11200 z80reset"),
                  (b"\xc0\x00", "$C00004 VDP ctrl")]:
    cnt = 0; off = 0
    while True:
        i = data.find(sig, off)
        if i < 0: break
        cnt += 1; off = i + 1
    print(f"  {name}: {cnt} occurrences")

print("\n== checksum variants vs header 0xD13B ==")
half = n // 2
allw = struct.unpack_from(f">{half}H", data, 0)
s1 = sum(allw[:0x40000 // 2]) & 0xFFFF           # first 256KiB
s2 = sum(allw[:0x80000 // 2]) & 0xFFFF           # first 512KiB
s3 = sum(allw) & 0xFFFF                          # whole
s4 = sum(allw[0x100 // 2:]) & 0xFFFF             # from 0x100 to end
s5 = sum(allw[:0x18E // 2]) & 0xFFFF             # 0x000..0x18D
print(f"  sum(first 256KiB)=0x{s1:04X} sum(first 512KiB)=0x{s2:04X} whole=0x{s3:04X} from$100=0x{s4:04X} 0..0x18D=0x{s5:04X}")

print("\n== 0x190-0x1C0 header tail ==")
for o in range(0x190, 0x1C0, 16):
    print(f"  0x{o:04X}: {words(o, 8)}")

print("\n== ROM size fields ==")
rom_off = struct.unpack_from(">I", data, 0x1A4)[0]
rom_size = struct.unpack_from(">I", data, 0x1A8)[0]
ram_off = struct.unpack_from(">I", data, 0x1AC)[0]
ram_end = struct.unpack_from(">I", data, 0x1B0)[0]
sram_off = struct.unpack_from(">I", data, 0x1B4)[0]
sram_end = struct.unpack_from(">I", data, 0x1B8)[0]
mod_off = struct.unpack_from(">I", data, 0x1BC)[0]
print(f"  ROM start 0x{rom_off:08X} end 0x{rom_size:08X}")
print(f"  RAM start 0x{ram_off:08X} end 0x{ram_end:08X}")
print(f"  SRAM start 0x{sram_off:08X} end 0x{sram_end:08X} (marker at 0x1B0: {data[0x1B0:0x1B2].hex()})")
print(f"  modem start 0x{mod_off:08X}")

print("\n== word writes (move.w #,abs) targeted at ROM: refine SMC scan ==")
# MOVE.W Dn,abs.L = 0x33C0..0x33C7 ; MOVE.L = 0x23C0..0x23C7 (only exact forms)
hits = 0
off = 0x200
targets = []
while off < n - 6:
    w = struct.unpack_from(">H", data, off)[0]
    if 0x33C0 <= w <= 0x33C7 or 0x23C0 <= w <= 0x23C7:
        tgt = struct.unpack_from(">I", data, off + 2)[0]
        if tgt < n:
            targets.append((off, tgt)); hits += 1
        off += 6
    else:
        off += 2
print(f"  exact-form data-to-abs.L writes into ROM range: {hits}")
for o, t in targets[:20]:
    print(f"    @0x{o:06X} -> 0x{t:06X}")

print("\n== 'SEGA' string sites (TMSS write candidate) ==")
off = 0
cnt = 0
while True:
    i = data.find(b"SEGA", off)
    if i < 0: break
    if cnt < 15:
        print(f"  @0x{i:06X}: {data[i:i+8].hex()}")
    cnt += 1; off = i + 1
print(f"  total: {cnt}")
