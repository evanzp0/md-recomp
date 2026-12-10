#!/usr/bin/env python3
"""迷你 Z80 反汇编器（覆盖驱动代码用到的常见指令；P10 诊断用）。"""
import sys

R = {0:'B',1:'C',2:'D',3:'E',4:'H',5:'L',6:'(HL)',7:'A'}
CC = {0:'NZ',1:'Z',2:'NC',3:'C',4:'PO',5:'PE',6:'P',7:'M'}
ALU = {0:'ADD A,',1:'ADC A,',2:'SUB ',3:'SBC A,',4:'AND ',5:'XOR ',6:'OR ',7:'CP '}

def dis_one(b, pc):
    op = b[0]
    if op == 0x00: return ('NOP', 1)
    if op == 0x76: return ('HALT', 1)
    if op == 0x10: return (f'DJNZ ${pc+2+((b[1]^0x80)-0x80)&0xFFFF:04X}', 2)
    if op == 0x18: return (f'JR ${pc+2+((b[1]^0x80)-0x80)&0xFFFF:04X}', 2)
    if op in (0x20,0x28,0x30,0x38):
        cc = {0x20:0,0x28:1,0x30:2,0x38:3}[op]
        return (f'JR {CC[cc]},${pc+2+((b[1]^0x80)-0x80)&0xFFFF:04X}', 2)
    if op == 0x22:
        n = b[1] | (b[2] << 8); return (f'LD (${n:04X}),HL', 3)
    if op == 0x2A:
        n = b[1] | (b[2] << 8); return (f'LD HL,(${n:04X})', 3)
    if op == 0x32:
        n = b[1] | (b[2] << 8); return (f'LD (${n:04X}),A', 3)
    if op == 0x3A:
        n = b[1] | (b[2] << 8); return (f'LD A,(${n:04X})', 3)
    if op == 0x21:
        n = b[1] | (b[2] << 8); return (f'LD HL,${n:04X}', 3)
    if op == 0x01:
        n = b[1] | (b[2] << 8); return (f'LD BC,${n:04X}', 3)
    if op == 0x11:
        n = b[1] | (b[2] << 8); return (f'LD DE,${n:04X}', 3)
    if op == 0x31:
        n = b[1] | (b[2] << 8); return (f'LD SP,${n:04X}', 3)
    if op == 0xC3:
        n = b[1] | (b[2] << 8); return (f'JP ${n:04X}', 3)
    if op == 0xCD:
        n = b[1] | (b[2] << 8); return (f'CALL ${n:04X}', 3)
    if op == 0xC2:
        n = b[1] | (b[2] << 8); return (f'JP NZ,${n:04X}', 3)
    if op == 0xCA:
        n = b[1] | (b[2] << 8); return (f'JP Z,${n:04X}', 3)
    if op == 0xD2:
        n = b[1] | (b[2] << 8); return (f'JP NC,${n:04X}', 3)
    if op == 0xDA:
        n = b[1] | (b[2] << 8); return (f'JP C,${n:04X}', 3)
    if op == 0xE2:
        n = b[1] | (b[2] << 8); return (f'JP PE,${n:04X}', 3)
    if op == 0xEA:
        n = b[1] | (b[2] << 8); return (f'JP PO,${n:04X}', 3)
    if op == 0xF2:
        n = b[1] | (b[2] << 8); return (f'JP P,${n:04X}', 3)
    if op == 0xFA:
        n = b[1] | (b[2] << 8); return (f'JP M,${n:04X}', 3)
    if op == 0xC4:
        n = b[1] | (b[2] << 8); return (f'CALL NZ,${n:04X}', 3)
    if op == 0xCC:
        n = b[1] | (b[2] << 8); return (f'CALL Z,${n:04X}', 3)
    if op == 0xDC:
        n = b[1] | (b[2] << 8); return (f'CALL C,${n:04X}', 3)
    if op == 0xD4:
        n = b[1] | (b[2] << 8); return (f'CALL NC,${n:04X}', 3)
    if op == 0xC0: return ('RET NZ', 1)
    if op == 0xC8: return ('RET Z', 1)
    if op == 0xD0: return ('RET NC', 1)
    if op == 0xD8: return ('RET C', 1)
    if op == 0xC9: return ('RET', 1)
    if op == 0xD9: return ('EXX', 1)
    if op == 0x08: return ("EX AF,AF'", 1)
    if op == 0xE5: return ('PUSH HL', 1)
    if op == 0xE1: return ('POP HL', 1)
    if op == 0xC5: return ('PUSH BC', 1)
    if op == 0xC1: return ('POP BC', 1)
    if op == 0xD5: return ('PUSH DE', 1)
    if op == 0xD1: return ('POP DE', 1)
    if op == 0xF5: return ('PUSH AF', 1)
    if op == 0xF1: return ('POP AF', 1)
    if op == 0xE3: return ('EX (SP),HL', 1)
    if op == 0xEB: return ('EX DE,HL', 1)
    if op == 0xFB: return ('EI', 1)
    if op == 0xF3: return ('DI', 1)
    if op == 0x37: return ('SCF', 1)
    if op == 0xB7: return ('OR A', 1)
    if op == 0xAF: return ('XOR A', 1)
    if op == 0xA7: return ('AND A', 1)
    if op < 0x40 and (op & 0x38) < 0x40 and (op & 7) != 6:
        return (ALU[(op >> 3) & 7] + R[op & 7], 1)
    if 0x40 <= op <= 0x7F and op != 0x76:
        return (f'LD {R[(op>>3)&7]},{R[op&7]}', 1)
    if 0x80 <= op <= 0xBF and (op & 7) != 6:
        return (ALU[(op >> 3) & 7] + R[op & 7], 1)
    if op == 0x86: return ('ADD A,(HL)', 1)
    if op == 0x8E: return ('ADC A,(HL)', 1)
    if op == 0x96: return ('SUB (HL)', 1)
    if op == 0x9E: return ('SBC A,(HL)', 1)
    if op == 0xA6: return ('AND (HL)', 1)
    if op == 0xAE: return ('XOR (HL)', 1)
    if op == 0xB6: return ('OR (HL)', 1)
    if op == 0xBE: return ('CP (HL)', 1)
    if op == 0x06: return (f'LD B,${b[1]:02X}', 2)
    if op == 0x0E: return (f'LD C,${b[1]:02X}', 2)
    if op == 0x16: return (f'LD D,${b[1]:02X}', 2)
    if op == 0x1E: return (f'LD E,${b[1]:02X}', 2)
    if op == 0x26: return (f'LD H,${b[1]:02X}', 2)
    if op == 0x2E: return (f'LD L,${b[1]:02X}', 2)
    if op == 0x36: return (f'LD (HL),${b[1]:02X}', 2)
    if op == 0x3E: return (f'LD A,${b[1]:02X}', 2)
    if op == 0xFE: return (f'CP ${b[1]:02X}', 2)
    if op == 0xF6: return (f'OR ${b[1]:02X}', 2)
    if op == 0xE6: return (f'AND ${b[1]:02X}', 2)
    if op == 0xEE: return (f'XOR ${b[1]:02X}', 2)
    if op == 0xCE: return (f'ADC A,${b[1]:02X}', 2)
    if op == 0xDE: return (f'SBC A,${b[1]:02X}', 2)
    if op == 0xC6: return (f'ADD A,${b[1]:02X}', 2)
    if op == 0x03: return ('INC BC', 1)
    if op == 0x13: return ('INC DE', 1)
    if op == 0x23: return ('INC HL', 1)
    if op == 0x0B: return ('DEC BC', 1)
    if op == 0x1B: return ('DEC DE', 1)
    if op == 0x2B: return ('DEC HL', 1)
    if op == 0x34: return ('INC (HL)', 1)
    if op == 0x35: return ('DEC (HL)', 1)
    if op == 0x05: return ('DEC B', 1)
    if op == 0x0D: return ('DEC C', 1)
    if op == 0x15: return ('DEC D', 1)
    if op == 0x1D: return ('DEC E', 1)
    if op == 0x25: return ('DEC H', 1)
    if op == 0x2D: return ('DEC L', 1)
    if op == 0x3D: return ('DEC A', 1)
    if op == 0x04: return ('INC B', 1)
    if op == 0x0C: return ('INC C', 1)
    if op == 0x14: return ('INC D', 1)
    if op == 0x1C: return ('INC E', 1)
    if op == 0x24: return ('INC H', 1)
    if op == 0x2C: return ('INC L', 1)
    if op == 0x3C: return ('INC A', 1)
    if op == 0x07: return ('RLCA', 1)
    if op == 0x0F: return ('RRCA', 1)
    if op == 0x17: return ('RLA', 1)
    if op == 0x1F: return ('RRA', 1)
    if op == 0x27: return ('DAA', 1)
    if op == 0x2F: return ('CPL', 1)
    if op == 0x3F: return ('CCF', 1)
    if op == 0xCB:
        sub = b[1]
        names = {0x00:'RLC',0x01:'RRC',0x02:'RL',0x03:'RR',0x04:'SLA',0x05:'SRA',0x07:'SRL'}
        if sub < 0x40 and (sub & 7) != 6:
            return (f'{names[sub>>3]} {R[sub&7]}', 2)
        if sub in (0x06,0x0E,0x16,0x1E,0x26,0x2E,0x36,0x3E):
            return (f'{names[sub>>3]} (HL)', 2)
        if 0x40 <= sub <= 0x7F:
            return (f'BIT {(sub>>3)&7},{R[sub&7]}', 2)
        if 0x80 <= sub <= 0xBF:
            return (f'RES {(sub>>3)&7},{R[sub&7]}', 2)
        if sub >= 0xC0:
            return (f'SET {(sub>>3)&7},{R[sub&7]}', 2)
        return (f'CB {sub:02X}', 2)
    if op == 0xED:
        sub = b[1]
        ed = {0x44:'NEG',0x45:'RETN',0x46:'IM 0',0x47:'LD I,A',0x4D:'RETI',0x56:'IM 1',0x5E:'IM 2',
              0x57:'LD A,I',0x58:'IN E,(C)',0x50:'IN D,(C)',0x40:'IN B,(C)',0x48:'IN C,(C)',
              0x41:'OUT (C),B',0x49:'OUT (C),C',0x51:'OUT (C),D',0x59:'OUT (C),E',
              0xA0:'LDI',0xA1:'CPI',0xA2:'INI',0xA3:'OUTI',0xA8:'LDD',0xA9:'CPD',0xAA:'IND',0xAB:'OUTD',
              0xB0:'LDIR',0xB1:'CPIR',0xB2:'INIR',0xB3:'OTIR',0xB8:'LDDR',0xB9:'CPDR',0xBA:'INDR',0xBB:'OTDR'}
        if sub in ed: return (ed[sub], 2)
        if sub in (0x43,0x53,0x4B,0x5B):
            n = b[2] | (b[3] << 8)
            m = {0x43:'LD (nn),BC',0x53:'LD (nn),DE',0x4B:'LD BC,(nn)',0x5B:'LD DE,(nn)'}
            return (m[sub], 4)
        if sub in (0x42,0x52,0x4A,0x5A,0x44,0x4C,0x54,0x5C,0x45,0x4D,0x55,0x5D):
            m = {0x42:'SBC HL,BC',0x52:'SBC HL,DE',0x4A:'ADC HL,BC',0x5A:'ADC HL,DE',
                 0x44:'NEG',0x4C:'NEG',0x54:'NEG',0x5C:'NEG',0x45:'RETN',0x4D:'RETI',0x55:'RETN',0x5D:'RETI'}
            if sub in (0x42,0x52,0x4A,0x5A): return (m[sub], 2)
            return (m[sub], 2)
        if sub in (0x22,0x2A,0x32,0x3A):
            n = b[2] | (b[3] << 8)
            m = {0x22:'LD (nn),HL',0x2A:'LD HL,(nn)',0x32:'LD (nn),A',0x3A:'LD A,(nn)'}
            return (m[sub], 4)
        return (f'ED {sub:02X}', 2)
    if op == 0xDD:
        if b[1] == 0x21: n = b[2]|(b[3]<<8); return (f'LD IX,${n:04X}', 4)
        if b[1] == 0xE5: return ('PUSH IX', 2)
        if b[1] == 0xE1: return ('POP IX', 2)
        return (f'DD {b[1]:02X}', 2)
    if op == 0xFD:
        if b[1] == 0x21: n = b[2]|(b[3]<<8); return (f'LD IY,${n:04X}', 4)
        if b[1] == 0xE5: return ('PUSH IY', 2)
        if b[1] == 0xE1: return ('POP IY', 2)
        return (f'FD {b[1]:02X}', 2)
    return (f'DB {op:02X}', 1)

def main():
    path, start, end = sys.argv[1], int(sys.argv[2], 16), int(sys.argv[3], 16)
    b = open(path, 'rb').read()
    pc = start
    while pc < end:
        txt, ln = dis_one(b[pc:], pc)
        raw = ' '.join(f'{x:02X}' for x in b[pc:pc+ln])
        print(f'${pc:04X}: {raw:<20} {txt}')
        pc += ln if ln > 0 else 1

if __name__ == '__main__':
    main()
