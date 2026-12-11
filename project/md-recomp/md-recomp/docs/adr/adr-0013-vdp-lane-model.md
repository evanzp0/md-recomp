# ADR-0013：VDP 寄存器文件 lane 模型与 YM2612 状态口 stub 语义

日期：2026-12-07 ｜ 状态：已采纳 ｜ 关联：ADR-0001/0004/0006 ｜ 证据：docs/runtime-verification-M1.md §2

## 背景

md_yuyusfws.BIN 运行时验证暴露三个总线级缺陷（互相掩盖）：

1. VDP 总线分支按子地址枚举偶 lane（0x00/0x02/0x04/0x06/0x08/0x0A），
   奇 lane（$C00001/$C00005/$C00007…）落入默认臂 → **字写低字节被丢弃**，
   VDP 寄存器/VRAM 初始化全部丢失。
2. `status_read()` 基值含 0x0002（FIFO full=1）→ boot 的 FIFO 空轮询（$314-$31E）
   在缺陷 1 修复后会死等。
3. YM2612 状态口 $A04000 读返回 0xFF → 68k 直写辅助（ROM 0x38B7E `TST.B (A0); BMI`）
   死等。游戏 boot 必经此路径。

## 决策

1. **lane 模型**：`lane = (addr >> 1) & 7`，lane 0/1 = 数据口（含 $C00002 镜像）、
   2/3 = 控制口（$C00004 与 $C00006 同权）、4/5 = HV 计数器。写：偶字节锁存、
   奇字节触发完整写入；读：偶字节执行并捕获 16 位快照（data_latch/status_latch/hv_latch）、
   奇字节回放快照。
2. **快照语义**：一次 16 位访问的两次 read8 看到同一快照；vint_pending、read_buf
   推进、HV 采样只在偶字节（首字节）发生一次。奇字节单读回放最近快照
   （近似，见影响）。
3. **状态位图**：bit0=1、bit1=FIFO full **恒 0**（M1 无 FIFO 模型）、bit2=FIFO empty=1、
   bit3=VBLANK、bit5/6=精灵标志、bit7=V-int pending（读后清一次）、bit9/10=1。
4. **YM2612 状态口**（stub 阶段，Phase 2 前有效）：返回 0x00（ready）。
   bit7=忙 在真实硬件上仅在地址/数据写后短暂窗口置位；M1 无 Z80/YM 时序模型，
   恒 ready 是安全近似。计时器 A/B 溢出位（bit0-2）清零。
   > **更新（2026-12-11，ADR-0037）**：本项的 busy=0 政策已被 ADR-0037 取代：
   > 数据口写后 busy 保持 32 个 YM 采样周期 = 192 个 68k 周期（GPGX MAME
   > OPN2 口径）；计时器溢出位仍真实呈现。地址口写不置 busy。

## 备选与取舍

- 逐字节 FIFO/忙时序模型：精度更高，但依赖 Phase 2 的 Z80/YM 时钟模型，M1 无依据。
  选择 stub 近似并留 ADR 回归关注点。
- 奇字节单读返回 0：会破坏 `MOVE.B $C00005,D0` 类读（罕见），快照回放更接近硬件。

## 影响

- 帧哈希与黄金比对须以本 ADR 语义为基线；V-int pending 清除点变化会影响任何
  依赖"读状态即清"轮询的游戏——已由 boot FIFO 轮询实测覆盖。
- Phase 2 引入 FIFO 模型时撤销 bit1 恒 0 近似，并重新回归全部黄金序列。

## 回归测试

- `system::tests::test_vdp_ctrl_word_write_odd_lane`
- `system::tests::test_vdp_status_word_read_snapshot`
- `system::tests::test_ym2612_status_via_bus`
- `z80::tests::test_ym2612_status_ready` / `test_busreq_grant`
