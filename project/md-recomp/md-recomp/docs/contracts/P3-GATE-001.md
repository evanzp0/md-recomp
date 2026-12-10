# 任务契约 P3-GATE-001：装配触发链定位与 boot 链走通

- 日期：2026-12-08（本轮）｜ 状态：**部分闭环**（根因九修复 ✓ / 根因十待 v4 dump）
- 上游：P2-ORACLE-FIX-001（ADR-0019）、oracle-verification-report.md §10 根因八

## 1. 任务目标

在解释器路径下让 ROM boot 链走通到标题画面：f744 装配触发（$FFF512=2 →
$30BA → $FFF510=4）达成、VRAM 首写、ready_1f2a=0x4000、1800 帧六列对拍
与 GPGX oracle 全对齐。

## 2. 输入

- 用户 v3 dump：`md_diag_dump_11081438.tar.xz`（已回传 ✓）
- ROM：`rom/md_yuyusfws.BIN`（不进包）
- 上一轮基线：`verification/p2-oracle-20261208/`（f30-f743 六列对齐）

## 3. 本轮输出（已完成部分）

| 输出 | 状态 |
|---|---|
| 根因九定位（$2514 垫轮询 / $2C1E 分类器 / $257E 跳表） | ✓ |
| ADR-0020 手柄协议修复（io.rs：$7F/$33 + 数据寄存器直写 TH） | ✓ 已合入 |
| $F7xx 结构区对齐（$F700/$F728/$F7D0 与 GPGX 逐字节一致） | ✓ |
| $FF0000/$FF0800 早期写"非分歧"排除（GPGX f100+ 同区一致） | ✓ |
| 根因十定位（分支状态机 $080C 提前运行 → $0846 拷贝 → $F512=$80D6 → 野跳转） | ✓ 定位 |
| bizhawk_p4_branch_trace_v4.lua（下一轮 dump 脚本） | ✓ 已备 |
| 根因十修复 | ✗ 待 v4 dump |
| f744 装配触发达成 | ✗ 待根因十修复 |

## 4. 验收命令（当前基线）

```bash
cargo test --workspace          # 90 项全过
cargo run -p md-game -- --headless 1800 --rom rom/md_yuyusfws.BIN --oracle-csv out.csv
# out.csv vs bizhawk md_diag_oracle.csv：行 0-7 一致；行 8 起 ready_1f2a 瞬态
# 分歧；行 30 起 f512=$80D6 为根因十崩溃残留（非最终基线）
cargo run -p md-runtime --example p3_probe -- rom/md_yuyusfws.BIN 1800 out_dir
# 快照对拍：$F700/$F728/$F7D0 与 GPGX f8 快照逐字节一致（根因九闭环证据）
```

## 5. 下一轮（v4 dump 回来后）

1. 任务区快照（$F500-$FA50，f0-f30 逐帧）反推脚本任务块 a5 基址与脚本 PC
   字段（$6(a5)），确认 h04（$43AE）是否执行、$F566=$80 何时写入。
2. 用 EXEC 事件（$0800/$080C/$0846/$3522/$3510/$415E）回填分支状态机的步
   列表装载次序。
3. 修复引擎侧脚本/分支机器的等待逻辑 → 复跑 1800 帧对拍 → 预期 f744 起
   FFF512=2、FFF510=4、ready_1f2a=0x4000、VRAM 写入对齐 → display-on 达成。
4. 达成后关闭 ADR-0018 遗留与根因十，进入 2.3 音频后端验证。

## 6. 纪律

- 任何修复跑 `cargo test --workspace` 全量 + 1800 帧对拍；基线变化时重固化
  `verification/m1/frames-600.jsonl`。
- 新决策出 ADR-0020+（本轮已出 ADR-0020）。
- 崩溃/分歧取证一律落 `verification/p3-gate-*/`。
