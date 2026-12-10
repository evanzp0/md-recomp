# oracle 工具速查（oracle-tools）

oracle 的角色：为自研后端提供**客观基准**。AI 负责自动化比对（哈希/字节级），人只做最终目视/听觉确认。本文件按工具组织，给出"什么时候用、怎么用、产出什么 dump"。

## 1. BizHawk（图形 oracle 主力）

- 核心：Genesis Plus GX；带 Lua 脚本、savestate、Hex Editor、调试器。
- 用途：
  - **VRAM/CRAM/VSRAM dump**：Lua 脚本遍历内存域（VRAM/CRAM/VSRAM 域）按字节导出；与自研后端 dump 逐字节比对。
  - **帧截图**：跑到指定帧 savestate 固定 → 截图，作为逐像素比对参考。
  - **CRAM 抽查**：Hex Editor 直接读调色板，人工关卡抽查用。
- 脚本要点：用 savestate 固定状态后再导出，保证可重跑；导出文件带帧号命名（`vram_00061.bin`）。
- 若 Lua 内存域不可用，退路：savestate + 手动导出，或换用可脚本化的对照模拟器。

## 2. BlastEm（高精度对照）

- 用途：疑难分歧帧的第三方对照（BizHawk 与自研后端不一致时，看 BlastEm 站哪边）；自带调试器可查看 68000/Z80 状态。
- 定位：裁判之一，不是依赖——语义结论最终以自研解释器 + 测试 ROM 为准，工具层隔离使用。

## 3. VGM 工具链（音频 oracle）

- **录制**：用支持 VGM 录制的模拟器（如 Gens KMod 等带 VGM 日志功能的模拟器）录下目标游戏的 BGM/音效段落。
- **回放/导出**：VGMPlay（或 vgm2wav 类工具）把 VGM 导出 WAV，作为参考波形。
- **为什么 VGM 是正确载体**：VGM 无损记录 YM2612/PSG 的命令流（寄存器写入 + 等待时长），可以先做寄存器级比对（定位到命令），再导出 WAV 做波形/听感比对。
- **SMPSPlay**：若目标游戏用 SMPS 系驱动，SMPSPlay 可直接播放游戏音乐数据，用于人工 A/B。

## 4. tile 交叉验证

- **YY-CHR / Tile Layer Pro**：以 4bpp planar（MD tile 为 8×8、32 字节）打开 ROM 指定偏移，交叉确认自研 tile 解码器的顺序、翻转位。
- 使用要点：先从 VRAM dump 里拿到 tile 原始字节（比直接开 ROM 更贴近运行时状态）。

## 5. Musashi / 68000 差分对拍

- 用途：随机指令流 + 随机内存映像，逐指令对拍全部寄存器与 CCR。
- harness 思路（自研，约百行）：
  1. 生成随机指令流（按解码器合法位模式生成，避免非法指令噪音）；
  2. 初始化相同内存映像与初始状态；
  3. 各执行 N 条指令，逐步或终态对拍；
  4. 分歧时 dump 该指令前后的状态对。
- **许可证先审后用**（见 license-compliance.md）；Musashi 核以工具层/独立进程隔离。

## 6. Gens KMod（调试）

- RAM watch、断点、调试器；用于排查分歧帧（观察游戏在哪个内存值上分道扬镳）。
- 定位：排查辅助工具，不参与自动比对。

## 7. 社区测试 ROM

- Charles MacDonald 等人的 MD 硬件测试 ROM 套件（VDP 行为、中断、边界语义）。
- 用途：1.2 语义边角验证、2.1 VDP 行为验证；比只用目标游戏 ROM 的覆盖面广得多。
- 管理：测试 ROM 同样不入仓库，记录来源与哈希到 `docs/formats/oracle-assets.md`。

## dump 格式约定（冻结后不改）

| dump | 命名 | 内容 |
|---|---|---|
| VRAM | `vram_<帧号>.bin` | 64KiB 原始字节 |
| CRAM | `cram_<帧号>.bin` | 64 项 × 2 字节原始字 |
| VSRAM | `vsram_<帧号>.bin` | 原始字表 |
| YM2612/PSG | `regs_<帧号>.json` | 全寄存器键值 + 写入序号 |
| 帧哈希 | `framehash_<序列名>.json` | 逐帧哈希表（格式见 `docs/formats/frame-hash.md`） |
| 状态快照 | `state_<帧号>.bin` | 全量子系统状态（首分歧 dump 用） |

所有比对脚本（`tools/`）读写以上格式；oracle 导出脚本同样输出此格式，保证两侧可直接 diff。
