// decode probe for 0xD380 and 0xB881
fn main() {
    for op in [0xD380u16, 0xB881] {
        let o = op >> 12;
        let om = (op >> 9) & 7;
        let b8 = op & 0x100 != 0;
        let sz = (op >> 6) & 3;
        let bits5_3 = (op >> 3) & 7;
        println!("op={:04X} o={:X} om={} b8={} sz={} bits5-3={}", op, o, om, b8, sz, bits5_3);
    }
}
