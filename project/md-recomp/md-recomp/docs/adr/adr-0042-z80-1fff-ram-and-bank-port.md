# ADR-0042: Z80 空间 $1FFF 普通 RAM 化（废除 bank 副作用）+ bank 写入口径收紧至 $6000-$60FF

日期：2026-12-11（第二十六轮 / P19c 引擎侧）｜ 状态：**accepted**
（golden 第十二次基线全绿且哈希不变；p19c 探针 1800 帧输出逐字节一致
= 零行为影响；单元测试 test_ed_ld_hl_nn_and_bank 按 ADR-0042 语义更新）

## 一、背景

P19c 任务 2（VM 门参数分歧定位）引擎侧取证时，对拍 GPGX v16 dump 的
Z80 RAM 快照（md_diag_v16_z80_f*.bin，44 帧）发现 f737 首个字节分歧 =
`$1FFF`（引擎 01 / GPGX 00）。追踪后确认：

1. 该字节分歧本身 = **-6 帧相位漂移 + 帧末采样伪象**（引擎 f737 ≈
   GPGX f743：新写者 0006B6/0006F4 ↔ 0006BE/0006FC 逐一对应，值序列
   完全同构；两侧均为 68k $A01FFF 周期性 01/00 翻转写，写者/值/时序
   同构）。Z80 驱动代码无任何 $1FFF 直接读（ROM 首 8KB 无 3A FF 1F /
   32 FF 1F / 2A FF 1F / 22 FF 1F 模式）→ 该字节差异不影响仿真行为。
2. 但它暴露了引擎 ADR-0016 的一个**模型错误**：引擎在 Z80 自写路径
   （wr_mem）对 $1FFF 施加 `bank := val` 副作用；GPGX 源码（本轮经
   jsdelivr CDN 取 ekeeke/Genesis-Plus-GX master 逐行核实）无此语义。

## 二、GPGX 源码证据（ekeeke/Genesis-Plus-GX @ master）

### 2.1 Z80 侧总线写（core/memz80.c z80_memory_w）

```c
case 0: /* $0000-$3FFF: Z80 RAM (8K mirrored) */
case 1:
{
  zram[address & 0x1FFF] = data;   /* $1FFF 写 = 普通 RAM 字节，无 bank 副作用 */
  return;
}
case 3: /* Bank register and VDP */
{
  switch (address >> 8)
  {
    case 0x60: /* $6000-$60FF: Bank register */
      gen_zbank_w(data & 1);       /* 唯一 bank 写入口 */
      return;
    case 0x7F: /* $7F00-$7FFF: VDP */ ... return;
    default:   z80_unused_w(address, data); return;  /* $6100-$7F0F 被忽略 */
  }
}
```

### 2.2 68k→Z80 窗口（core/mem68k.c z80_write_byte）

`(address >> 13) & 3` 解码：$A00000-$A01FFF（case 0/1）→
`zram[address & 0x1FFF]`。**$A01FFF 字节写正常落 zram[$1FFF]**（引擎
write8 路径已同构 ✓，本轮 5132 笔翻转写两侧落地口径一致）。

### 2.3 bank 串行模型（core/genesis.c gen_zbank_w）

```c
zbank = ((zbank >> 1) | ((data & 1) << 23)) & 0xFF8000;   /* 23 位 ROM 地址 */
/* 窗口: address = zbank | (address & 0x7FFF)  →  32K 粒度 */
```

与引擎 ADR-0034 的 9-bit 移位模型（`bank = ((bank>>1) | ((val&1)<<8))
& 0x1FF`，窗口 = `bank<<15 | (a-0x8000)`）在算术上**等价**
（bank = zbank >> 15）→ ADR-0034 主体保持有效，**无需改动**。

## 三、修复内容（引擎侧）

1. **`crates/md-runtime/src/z80.rs` wr_mem $1FFF 分支**：删除
   `self.bank = val as u16`，保留 `ram[0x1FFF] = val`（ADR-0042 注释
   替换 ADR-0016 注释）。
2. **bank 写入范围收紧**：`(0x6000..0x7F11)` → `(0x6000..=0x60FF)`
   （GPGX 口径；旧范围把 $6100-$7F10 的写也当 bank 移位，GPGX 忽略之；
   本 ROM 驱动仅写 $6000，行为不变）。
3. **单元测试**：`test_ed_ld_hl_nn_and_bank` 更新为 ADR-0042 语义
   （$1FFF 写 → bank 恒 0、RAM 字节 = 写值）。

## 四、影响评估

- 本 ROM：Z80 自写 $1FFF 仅引导期 1 笔（值 0，bank 本就为 0）→
  仿真行为零变化；golden（第十二次基线）哈希逐字节不变；p19c 探针
  1800 帧 4 个 CSV 输出 md5 逐字节一致。
- 通用正确性：消除对未来 ROM 的潜在陷阱（驱动若把数据写 $1FFF，
  旧引擎会错误切 bank → banked 窗口读全偏）。$6100-$7F10 写不再
  误触发移位（GPGX 忽略口径）。
- 遗留（记录不改）：GPGX $7F00-$7FFF 为 Z80 侧 VDP 请求路径
  （z80_request_68k_bus_access + vdp_z80_w），引擎 $7F00-$7F10 写忽略、
  $7F11-$7F1F 直通 PSG —— 本 ROM 不用 Z80 直写 VDP，功能等价；
  若未来 ROM 使用则需按 GPGX vdp_z80_w 口径补齐（新 ADR）。

## 五、验证

| 项 | 结果 |
|---|---|
| cargo test --workspace | 91+1+4+1 全绿（golden 第十二次哈希不变） |
| p19c_vm_gate 探针 1800 帧（修复前后） | 4 CSV md5 逐字节一致 |
| GPGX 源码核对 | memz80.c / mem68k.c / genesis.c 逐行 |
| Z80 RAM 对拍（44 帧 × 8KB） | f720-f736 逐字节一致；f737+ 差异 = 相位伪象 + 内容差（见 P19c 报告 §4） |
