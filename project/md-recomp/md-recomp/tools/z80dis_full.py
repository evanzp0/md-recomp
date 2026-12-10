#!/usr/bin/env python3
"""完整 Z80 反汇编器（P12 分析用）。

用法: python3 z80dis_full.py <bin> <start_hex> <end_hex> [base_hex]
输出: $ADDR: raw  MNEMONIC
"""
import sys

R = ['B', 'C', 'D', 'E', 'H', 'L', '(HL)', 'A']
RP = ['BC', 'DE', 'HL', 'SP']
RP2 = ['BC', 'DE', 'HL', 'AF']
CC = ['NZ', 'Z', 'NC', 'C', 'PO', 'PE', 'P', 'M']
ALU = ['ADD A,', 'ADC A,', 'SUB ', 'SBC A,', 'AND ', 'XOR ', 'OR ', 'CP ']
ROT = ['RLC', 'RRC', 'RL', 'RR', 'SLA', 'SRA', 'SLL', 'SRL']


def s8(v):
    return v - 256 if v & 0x80 else v


def hx(v):
    return f'${v & 0xFFFF:04X}'


def dis(b, pc):
    """返回 (text, length)。b 为从 pc 开始的字节串。"""
    op = b[0]

    # ---- DD / FD 前缀（含 DD CB / FD CB）----
    if op in (0xDD, 0xFD):
        idx = 'IX' if op == 0xDD else 'IY'
        sub = b[1]
        if sub == 0xCB:
            d = s8(b[2])
            cbop = b[3]
            if cbop < 0x40:
                return (f'{ROT[cbop >> 3]} ({idx}{d:+d})', 4)
            bit = (cbop >> 3) & 7
            kind = ['BIT', 'RES', 'SET'][(cbop >> 6) - 1]
            return (f'{kind} {bit},({idx}{d:+d})', 4)
        # 与主表同构，HL->IX/IY，(HL)->(idx+d)，H/L->IXH/IXL
        x, y, z = sub >> 6, (sub >> 3) & 7, sub & 7
        if sub == 0x21:
            return (f'LD {idx},${b[2] | b[3] << 8:04X}', 4)
        if sub == 0x2A:
            return (f'LD {idx},(${b[2] | b[3] << 8:04X})', 4)
        if sub == 0x22:
            return (f'LD (${b[2] | b[3] << 8:04X}),{idx}', 4)
        if sub == 0xE5:
            return (f'PUSH {idx}', 2)
        if sub == 0xE1:
            return (f'POP {idx}', 2)
        if sub == 0xE9:
            return (f'JP ({idx})', 2)
        if sub == 0xF9:
            return (f'LD SP,{idx}', 2)
        if sub == 0xE3:
            return (f'EX (SP),{idx}', 2)
        if x == 1:
            # LD r,r'，H/L 换成 IXH/IXL，(HL)->(IX+d)
            dst = ['B', 'C', 'D', 'E', f'{idx}H', f'{idx}L', '(HL)', 'A'][y]
            src = ['B', 'C', 'D', 'E', f'{idx}H', f'{idx}L', '(HL)', 'A'][z]
            d = s8(b[2]) if (y == 6 or z == 6) else 0
            dst = dst.replace('(HL)', f'({idx}{d:+d})') if y == 6 else dst
            src = src.replace('(HL)', f'({idx}{d:+d})') if z == 6 else src
            if sub == 0x76:
                return ('HALT', 2)
            return (f'LD {dst},{src}', 3 if (y == 6 or z == 6) else 2)
        if x == 2:
            src = ['B', 'C', 'D', 'E', f'{idx}H', f'{idx}L', '(HL)', 'A'][z]
            d = s8(b[2]) if z == 6 else 0
            if z == 6:
                src = f'({idx}{d:+d})'
            return (f'{ALU[y]}{src}', 3 if z == 6 else 2)
        if x == 0 and z == 4:
            dst = ['B', 'C', 'D', 'E', f'{idx}H', f'{idx}L', '(HL)', 'A'][y]
            d = s8(b[2]) if y == 6 else 0
            if y == 6:
                dst = f'({idx}{d:+d})'
            return (f'INC {dst}', 3 if y == 6 else 2)
        if x == 0 and z == 5:
            dst = ['B', 'C', 'D', 'E', f'{idx}H', f'{idx}L', '(HL)', 'A'][y]
            d = s8(b[2]) if y == 6 else 0
            if y == 6:
                dst = f'({idx}{d:+d})'
            return (f'DEC {dst}', 3 if y == 6 else 2)
        if x == 0 and z == 6:
            d = s8(b[2]) if y == 6 else 0
            return (f'LD ({idx}{d:+d}),{b[3] if y == 6 else b[2]:02X}', 4 if y == 6 else 3)
        # 其余 DD/FD 前缀指令（多寄存器）按无前缀含义打印
        t, ln = dis(b[1:], pc + 1)
        return (f'{idx}: {t}', ln + 1)

    # ---- CB 前缀 ----
    if op == 0xCB:
        sub = b[1]
        if sub < 0x40:
            return (f'{ROT[sub >> 3]} {R[sub & 7]}', 2)
        bit = (sub >> 3) & 7
        kind = ['BIT', 'RES', 'SET'][(sub >> 6) - 1]
        return (f'{kind} {bit},{R[sub & 7]}', 2)

    # ---- ED 前缀 ----
    if op == 0xED:
        sub = b[1]
        if sub in (0x40, 0x48, 0x50, 0x58, 0x60, 0x68, 0x70, 0x78):
            return (f'IN {R[(sub >> 3) & 7]},(C)', 2)
        if sub in (0x41, 0x49, 0x51, 0x59, 0x61, 0x69, 0x71, 0x79):
            return (f'OUT (C),{R[(sub >> 3) & 7]}', 2)
        if sub in (0x42, 0x52, 0x4A, 0x5A):
            m = {0x42: 'SBC HL,BC', 0x52: 'SBC HL,DE', 0x4A: 'ADC HL,BC', 0x5A: 'ADC HL,DE'}
            return (m[sub], 2)
        if sub in (0x43, 0x53, 0x4B, 0x5B):
            n = b[2] | b[3] << 8
            m = {0x43: f'LD ({n:04X}),BC', 0x53: f'LD ({n:04X}),DE',
                 0x4B: f'LD BC,({n:04X})', 0x5B: f'LD DE,({n:04X})'}
            return (m[sub], 4)
        if sub in (0x44, 0x4C, 0x54, 0x5C, 0x64, 0x6C, 0x74, 0x7C):
            return ('NEG', 2)
        if sub in (0x45, 0x55, 0x5D):
            return ('RETN', 2)
        if sub == 0x4D:
            return ('RETI', 2)
        if sub in (0x46, 0x56, 0x5E):
            return (f'IM {0 if sub == 0x46 else 1 if sub == 0x56 else 2}', 2)
        if sub == 0x47:
            return ('LD I,A', 2)
        if sub == 0x4F:
            return ('LD R,A', 2)
        if sub == 0x57:
            return ('LD A,I', 2)
        if sub == 0x5F:
            return ('LD A,R', 2)
        if sub == 0x67:
            return ('RRD (HL)', 2)
        if sub == 0x6F:
            return ('RLD (HL)', 2)
        if sub in (0xA0, 0xA1, 0xA2, 0xA3, 0xA8, 0xA9, 0xAA, 0xAB,
                   0xB0, 0xB1, 0xB2, 0xB3, 0xB8, 0xB9, 0xBA, 0xBB):
            m = {0xA0: 'LDI', 0xA1: 'CPI', 0xA2: 'INI', 0xA3: 'OUTI',
                 0xA8: 'LDD', 0xA9: 'CPD', 0xAA: 'IND', 0xAB: 'OUTD',
                 0xB0: 'LDIR', 0xB1: 'CPIR', 0xB2: 'INIR', 0xB3: 'OTIR',
                 0xB8: 'LDDR', 0xB9: 'CPDR', 0xBA: 'INDR', 0xBB: 'OTDR'}
            return (m[sub], 2)
        return (f'DB ED {sub:02X}', 2)

    x, y, z = op >> 6, (op >> 3) & 7, op & 7

    # ---- x=0 ----
    if x == 0:
        if z == 0:
            if y == 0:
                return ('NOP', 1)
            if y == 1:
                return ("EX AF,AF'", 1)
            if y == 2:
                return (f'DJNZ {hx(pc + 2 + s8(b[1]))}', 2)
            if y == 3:
                return (f'JR {hx(pc + 2 + s8(b[1]))}', 2)
            return (f'JR {CC[y - 2]},{hx(pc + 2 + s8(b[1]))}', 2)
        if z == 1:
            return (f'LD {RP[y >> 1]},${b[1] | b[2] << 8:04X}', 3)
        if z == 2:
            if y == 0:
                return ('LD (BC),A', 1)
            if y == 1:
                return ('LD (DE),A', 1)
            if y == 4:
                n = b[1] | b[2] << 8
                return (f'LD ({n:04X}),HL', 3)
            if y == 5:
                n = b[1] | b[2] << 8
                return (f'LD HL,({n:04X})', 3)
            if y == 6:
                n = b[1] | b[2] << 8
                return (f'LD ({n:04X}),A', 3)
            if y == 7:
                n = b[1] | b[2] << 8
                return (f'LD A,({n:04X})', 3)
            return (f'DB {op:02X}', 1)
        if z == 3:
            return (f'INC {RP[y >> 1]}', 1)
        if z == 4:
            return (f'INC {R[y]}', 1)
        if z == 5:
            return (f'DEC {R[y]}', 1)
        if z == 6:
            return (f'LD {R[y]},{b[1]:02X}', 2)
        if z == 7:
            m = {0: 'RLCA', 1: 'RRCA', 2: 'RLA', 3: 'RRA',
                 4: 'DAA', 5: 'CPL', 6: 'SCF', 7: 'CCF'}
            return (m[y], 1)

    # ---- x=1 ----
    if x == 1:
        if op == 0x76:
            return ('HALT', 1)
        return (f'LD {R[y]},{R[z]}', 1)

    # ---- x=2 ----
    if x == 2:
        return (f'{ALU[y]}{R[z]}', 1)

    # ---- x=3 ----
    if z == 0:
        return (f'RET {CC[y]}', 1)
    if z == 1:
        if y == 0:
            return ('POP BC', 1)
        if y == 2:
            return ('POP DE', 1)
        if y == 4:
            return ('POP HL', 1)
        if y == 6:
            return ('POP AF', 1)
        if y == 1:
            return ('RET', 1)
        if y == 3:
            return ('EXX', 1)
        if y == 5:
            return ('JP (HL)', 1)
        if y == 7:
            return ('LD SP,HL', 1)
    if z == 2:
        return (f'JP {CC[y]},{hx(b[1] | b[2] << 8)}', 3)
    if z == 3:
        if y == 0:
            return (f'JP {hx(b[1] | b[2] << 8)}', 3)
        if y == 1:
            return ('DB CB', 1)
        if y == 2:
            return (f'OUT ({b[1]:02X}),A', 2)
        if y == 3:
            return (f'IN A,({b[1]:02X})', 2)
        if y == 4:
            return ('EX (SP),HL', 1)
        if y == 5:
            return ('EX DE,HL', 1)
        if y == 6:
            return ('DI', 1)
        if y == 7:
            return ('EI', 1)
    if z == 4:
        return (f'CALL {CC[y]},{hx(b[1] | b[2] << 8)}', 3)
    if z == 5:
        if y in (0, 2, 4, 6):
            return (f'PUSH {RP2[y >> 1]}', 1)
        if y == 3:
            return (f'CALL {hx(b[1] | b[2] << 8)}', 3)
        return (f'DB {op:02X}', 1)
    if z == 6:
        return (f'{ALU[y]}{b[1]:02X}', 2)
    if z == 7:
        return (f'RST {y * 8:02X}', 1)

    return (f'DB {op:02X}', 1)


def main():
    path, start, end = sys.argv[1], int(sys.argv[2], 16), int(sys.argv[3], 16)
    base = int(sys.argv[4], 16) if len(sys.argv) > 4 else 0
    data = open(path, 'rb').read()
    pc = start
    while pc < end:
        try:
            txt, ln = dis(data[pc - base:], pc)
        except IndexError:
            txt, ln = 'DB ??', 1
        raw = ' '.join(f'{x:02X}' for x in data[pc - base:pc - base + ln])
        print(f'${pc:04X}: {raw:<12} {txt}')
        pc += ln


if __name__ == '__main__':
    main()
