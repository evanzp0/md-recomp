use md_runtime::cpu::M68000;
use md_runtime::bus::{Bus, BusAccess};

struct TestMem { mem: Vec<u8> }
impl TestMem {
    fn new() -> Self { TestMem { mem: vec![0; 0x10000] } }
    fn load(&mut self, addr: u32, words: &[u16]) {
        for (i, w) in words.iter().enumerate() {
            let a = (addr + (i as u32) * 2) as usize;
            self.mem[a] = (w >> 8) as u8;
            self.mem[a + 1] = *w as u8;
        }
    }
}
impl Bus for TestMem {
    fn read8(&mut self, addr: u32) -> u8 { self.mem[(addr & 0xFFFF) as usize] }
    fn write8(&mut self, addr: u32, val: u8) { self.mem[(addr & 0xFFFF) as usize] = val; }
}
fn setup(words: &[u16]) -> (M68000, TestMem) {
    let mut bus = TestMem::new();
    bus.load(0, &[0x0000, 0x8000, 0x0000, 0x0400]);
    bus.load(0x400, words);
    let mut cpu = M68000::new();
    cpu.reset(&mut bus);
    cpu.d = [0x1111_2222, 0x3333_4444, 0, 0, 0, 0, 0, 0];
    cpu.a = [0x2000, 0x2002, 0x2004, 0x2006, 0x2008, 0x200A, 0x200C, 0x8000];
    (cpu, bus)
}
fn main() {
    // ROL.W #1,D1 = 0xE359?
    let (mut cpu, mut bus) = setup(&[0xE359]);
    cpu.d[1] = 0x8000;
    cpu.step(&mut bus);
    println!("rol d1={:08X} c={} vec={}", cpu.d[1], cpu.ccr.carry as u8, cpu.last_vector);
    // BSET #3,$2000.W = 0x08F8 0003 2000
    let (mut cpu, mut bus) = setup(&[0x08F8, 0x0003, 0x2000]);
    cpu.step(&mut bus);
    println!("bset mem2000={:02X} z={} pc={:X}", bus.mem[0x2000], cpu.ccr.zero as u8, cpu.pc);
    // MOVE.B $2000.W,D1 = 0x1138 2000
    let (mut cpu, mut bus) = setup(&[0x1138, 0x2000]);
    bus.mem[0x2000] = 0xAB;
    cpu.step(&mut bus);
    println!("moveb d1={:08X}", cpu.d[1]);
    // MOVEA.W #$FFFC,A0 = 0x307C FFFC
    let (mut cpu, mut bus) = setup(&[0x307C, 0xFFFC]);
    cpu.step(&mut bus);
    println!("movea a0={:08X}", cpu.a[0]);
    // LEA 4(A0),A1 = 0x43D0? -> 0x43E8 0004
    let (mut cpu, mut bus) = setup(&[0x43E8, 0x0004]);
    cpu.step(&mut bus);
    println!("lea a1={:08X} vec={}", cpu.a[1], cpu.last_vector);
    // MOVE.W D0,-(A0) = 0x3020
    let (mut cpu, mut bus) = setup(&[0x3020]);
    cpu.d[0] = 0xBEEF;
    cpu.step(&mut bus);
    println!("predec a0={:04X} mem1ffe={:02X} mem1fff={:02X}", cpu.a[0], bus.mem[0x1FFE], bus.mem[0x1FFF]);
}
