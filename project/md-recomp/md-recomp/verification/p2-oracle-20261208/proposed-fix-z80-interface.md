# 修复提案：68k→Z80 RAM 接口全字节读写（推翻 ADR-0006"仅偶地址生效"）

> 状态：**已实验验证**（与 GPGX oracle 字节级对拍通过），待人工关卡确认后合入。
> 涉及文件：`crates/md-runtime/src/z80.rs`（68k 侧接口 read8/write8）
> 归属 ADR：废除 ADR-0006 相关条款；新增 ADR 建议编号 ADR-0019（68k-Z80 全字节接口）。
> 回归基线：`cargo test --workspace` 87 项全过（82 基线 + 4 oracle_csv + 1）。
> ⚠️ 本提案合入后，`tests/golden/` 的帧哈希基线与 `verification/m1/frames-600.jsonl`
> 会全部失效（Z80 RAM 上传内容变化 → 帧哈希变化），需按 CI 纪律重新固化基线。

## 一、真机依据

busreq 授权期间，68k 对 Z80 RAM（$A00000-$A01FFF，镜像至 $BFFFFF）拥有完整字节级读写能力。
Charles MacDonald genhw 及主流实现（GPGX/blastem）均为逐字节语义。本 ROM 的驱动上传例程
（$38A7A）为 `move.b (a0)+,(a1)+` 逐字节拷贝 3072 字节，奇地址字节全部落在奇地址上。
GPGX oracle 快照（verification/p2-oracle-20261208/data/md_diag_z80_f0010.bin）与
ROM `$393FE..+0xC00` 驱动本体 0 失配；原引擎快照奇地址全 0（1175 非零 ≈ 2363/2）。

另：68k 每帧 V-int 写 `$A01FFF`（ISR $2E6C 帧同步字节），原 write8 因 `a==0x1FFF`
不落入任何分支而被静默丢弃——同属本修复范围（按普通 RAM 字节处理；
ADR-0016 的 Z80 侧 bank 语义（wr_mem 路径）不受影响，另行复核）。

## 二、修复 diff

```diff
--- a/crates/md-runtime/src/z80.rs
+++ b/crates/md-runtime/src/z80.rs
@@ // 68k 侧接口（$A00000-$A0FFFF）
 pub fn read8(&self, addr: u32) -> u8 {
     let a = addr & 0xFFFF;
     if a == 0x1FFF {
         // $1FFF 读返回 RAM 字节（bank 寄存器仅写副作用，ADR-0016）
         self.ram[0x1FFF]
     } else if a < 0x2000 {
-        let idx = (a & 0xFFFE) as usize;
-        self.ram[idx]
+        // 真机：68k 可按字节读 Z80 RAM 任意地址（含奇地址）
+        self.ram[a as usize]
     } else if a == 0x4000 {
         ...
 }
 pub fn write8(&mut self, addr: u32, val: u8) {
     let a = addr & 0xFFFF;
-    if a < 0x1FFF {
-        if a & 1 == 0 {
-            self.ram[a as usize] = val;
-        }
-    } else if a == 0x1FFE {
-        self.ram[0x1FFE] = val;
-    }
-    // $1FFF（奇地址）写：68k 奇字节写丢弃（真机行为）
+    // 真机：68k 可按字节写 Z80 RAM 任意地址（含 $1FFF/$1FFE，均为普通 RAM 字节）
+    if a < 0x2000 {
+        self.ram[a as usize] = val;
+    }
 }
```

## 三、实验数据（补丁后 `--headless 1800`）

| 观测项 | 补丁前 | 补丁后 | GPGX oracle |
|---|---|---|---|
| Z80 RAM 非零字节 | 1175 | **2363** | 2363 |
| f10 z80ram_sum | 143055 | 293895 | 293894 |
| 驱动区 vs ROM 对拍 | 奇地址全 0 | 与 GPGX 同帧快照非零字节全一致 | 0 失配 |
| ready_1f2a / FFF512 / FFF510 | 0 | 0（不变） | 见报告 §4（根因二/三独立存在） |

残差 1 字节来源：GPGX 侧 Z80 在上传 release 窗口执行了驱动序章 `LD ($1F2A),A`
（详见 oracle-verification-report.md §7 遗留项 3）。

## 四、合入步骤（按项目纪律）

1. 人工确认本提案 + 报告 §6（ADR 修订建议）。
2. 应用 diff，跑 `cargo test --workspace`（预期 87 过；如 Z80 单测中含"仅偶地址"断言，
   同步改写为全字节语义用例，并补奇地址读写单元测试）。
3. 重跑 `--headless 600/1800 --dump`，按新基线固化 `tests/golden/` 与 `verification/m1/`。
4. 在 ADR 目录新增 ADR-0019 记录真机依据 + oracle 证据链接，并修订 ADR-0006/0018。
