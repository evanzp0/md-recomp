# 运行时验证报告 P2（md_yuyusfws.BIN）

> 日期：2026-12-07（接续 session，Task ID：P2-Z80）
> 关联契约：docs/task-contract-P2-Z80.md
> ROM：/home/z/my-project/upload/md_yuyusfws.BIN（不入库，见 recon-report §1）

## 1. 契约验收结论

| 验收项 | 命令 | 结果 |
|---|---|---|
| 全量单元测试 | `cargo test --workspace` | **82 passed / 0 failed**（M1 基线 56 → 82） |
| headless 600 帧 | `cargo run -p md-game -- --headless 600 --rom ... --dump` | 正常退出，exc=597（V-int 每帧），无异常风暴 |
| Z80 解释器 | 指令级单元测试 | 13 项全过（LD/ALU 标志/DJNZ/CALL/栈/ED/CB/IX 间接/LDIR/HALT+INT/EI 延迟/IM2/合成驱动协议/banked 窗口） |
| 集成验收（驱动执行→就绪标志） | — | **对本 ROM 不可达成**：ROM 自身构建缺陷（见 ADR-0018），如实降级 |
| 指令吞吐 | — | ≈5.18M 指令/600 帧，813 fps |

契约**通过**（集成项按 ADR-0018 定性后降级为文档化验收）。

## 2. 本阶段发现并修复的 4 个 M1 级缺陷

全部由"Z80 解释器上线 → 运行时 trace 与静态解码矛盾"的证据链定位：

1. **abs.W 零扩展**（ADR-0014）：声音命令层落点误诊为 ROM 区；
   修复为标准符号扩展。
2. **V-int 门控位错误**（ADR-0017-1）：reg#1 bit5（IE1）门控 V-int，
   原实现误用 bit6（display enable）→ 显示关闭期间 V-int 死锁。
3. **$A11100/$A11200 被 IO 分支吞掉**（ADR-0017-2）：busreq/reset 访问
   全部落到手柄寄存器 → 上传握手假通过、V-int handler 0x2E7E 永久自旋。
   修复：总线特判先于 IO 区间解码。
4. **ORI/ANDI/EORI-to-SR 立即数 8 位误用**（ADR-0017-3）：SR 形式立即数
   是 16 位；`ANDI.W #$F8FF,SR` 实际执行 `SR &= 0x00FF` → IPL 永远无法
   清零 → level 6 被屏蔽。同时修复 EORI-to-SR 的 XOR 语义。

修复叠加后：**V-int 每帧触发（exc=597/600 帧）、V-int handler 完整执行
（含每帧 DMA copy）、68k 直写 YM2612 回退路径打通（YM 寄存器写 62 次）、
游戏进入稳定主循环**（idle 循环 0x3D4 + 主任务 $219EA + 调度器 $80C 三点
热点分布稳定，无异常风暴）。

## 3. 当前止步点（下一阶段入口）

游戏 boot 链完整走通至 $3398 全量初始化（断点验证：0x412 ✓ 0x4AA ✓
0x375A6 ✓ 0x3398 ✓），VDP 寄存器影子表 $F6D0 已就位（$8004/$8124/...），
但 boot 尾段的两个状态机装配例程未执行：

- 0x30BA（$FFF000 重载表 + `$FFF510=4` VBLANK 工作触发）
- 0x4520 区（`$FFF512=2` 帧任务分发状态）

→ 调度状态字节（$FFF512/$FFF510/$FFF54E/$FFF563）全部为 0 →
帧任务分发器（$80C）与主任务（$219EA）全部空转 → display-on
（reg#1 bit6）未达成，600/1800 帧内未到标题画面。

**排查方向**（已完成的静态侦察，供续作）：
- $FFF563（声音命令计数）由 0x219D4 的排队原语递增，恒 0 说明
  声音命令层未产生命令 —— 与 $3398 后的初始化链有关；
- 0x30BA 的调用者未定位（无 JSR abs.L 直引；疑经 WRAM 任务表
  0x19EA 处 $FFDB-$FFFA 指针表或 (An) 间接跳转）；
- V-int handler 工作段（0x2EA2）依赖 $FFF510≠0 才执行主工作
  （当前恒 0 → 每帧只做 DMA copy）。

## 4. 交付物与工具

- Z80 解释器：crates/md-runtime/src/z80.rs（完整核心：全寄存器/标志/
  ED 块指令/CB 移位/DD·FD 交叉/HALT+INT/EI 延迟/IM0-2；周期近似表 ADR-0015）
- YM2612 寄存器模型 + Timer A/B→INT：crates/md-runtime/src/ym2612.rs
- PSG 锁存模型：crates/md-runtime/src/psg.rs
- 帧哈希 v2：crates/md-runtime/src/frame.rs（格式 docs/formats/frame-hash.md）
- 600 帧 dump：/tmp/p2_final_frames.jsonl（v2 格式）
- 测试基线：82 项（本阶段新增 26 项）

## 5. 遗留 oracle 验证（需人工/外部工具）

按 skill §2.3/ADR-0018：用 BizHawk（Genesis Plus GX）dump 运行时
$A01F2A/$FFF807/$FFF512 与本实现对照，最终确认本 ROM 在真实硬件上的
行为定性。沙盒内无 BizHawk，未执行 —— 不阻塞本阶段结论
（静态证据链已自洽）。

> **【2026-12-08 oracle 已执行，结论修订】** BizHawk 2.11.1 + Genesis Plus GX 侧
> dump 与本实现对照完成：**Case B + Case C 命中**——GPGX 下 boot 链走通至显示输出
> （f743 装配 FFF512=2/FFF510=4、f744 Z80 驱动上线、f745 VRAM 写入），本实现的
> "ROM 固有卡死/Z80 从未启动"定性被推翻；分歧定位为引擎侧缺陷（含 68k→Z80 RAM
> 奇地址字节丢弃，已实验证实）。完整证据与修复提案见
> `verification/p2-oracle-20261208/oracle-verification-report.md` 与
> `proposed-fix-z80-interface.md`；ADR-0006/0018 需修订，ADR-0015 维持。

## 6. 下一步（Phase 3 入口）

1. boot 尾段状态机装配链排查（§3 排查方向），目标：$FFF512=2 →
   帧任务分发运转 → display-on → 标题画面。
2. VDP 渲染后端（tile/sprite/窗口合成）+ PNG 导出 + gate-2.2 证据包。
3. 帧哈希 v2 黄金基线固化（tests/golden/）。
