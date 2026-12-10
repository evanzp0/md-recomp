#!/usr/bin/env python3
"""ROM 68000 反汇编小工具: 按总线地址(ROM 映射 0x000000-0x2FFFFF)反汇编."""
import sys
import capstone

import os
_DEFAULT_ROM = os.path.join(os.path.dirname(__file__), '..', '..', '..', '..', 'rom', 'md_yuyusfws.BIN')
ROM = sys.argv[3] if len(sys.argv) > 3 else os.path.normpath(_DEFAULT_ROM)
rom = open(ROM, 'rb').read()

def dis(start, end):
    md = capstone.Cs(capstone.CS_ARCH_M68K, capstone.CS_MODE_BIG_ENDIAN | capstone.CS_MODE_M68K_000)
    md.skipdata = True
    # MD ROM: 总线地址 = 文件偏移
    code = rom[start:end]
    for ins in md.disasm(code, start):
        print(f"{ins.address:06X}: {ins.bytes.hex():<12s} {ins.mnemonic} {ins.op_str}")

if __name__ == '__main__':
    a = int(sys.argv[1], 16)
    b = int(sys.argv[2], 16)
    dis(a, b)
