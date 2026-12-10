# 任务契约 M1-CORE

| 字段 | 内容 |
|---|---|
| 任务 ID | M1-CORE（对应 plan-v2 第一阶段 1.1/1.2/1.3/1.4） |
| 模块 | crates/md-runtime（cpu/bus/scheduler/vdp/z80/frame）+ crates/md-game（headless CLI） |
| 输入 | ROM 路径（CLI 参数，不入库）；docs/recon-report.md；references/tech-pitfalls.md §1/§2 |
| 输出 | ① M68000 完整指令集解释器（含异常/中断/STOP/特权）② 总线骨架（ROM/WRAM/Z80窗/VDP/IO 映射）③ 事件调度器（扫描线级，V-int@224）④ VDP 寄存器/VRAM/CRAM/VSRAM + 控制字解码 + DMA fill/copy/from-ROM ⑤ Z80 busreq/reset/bank/RAM stub ⑥ 逐帧状态哈希 dump ⑦ headless 运行器 |
| 验收命令 | `cargo test --workspace`（指令级单元测试全过）且 `cargo run -p md-game -- --headless 600 --rom <path> --dump frames.json` 正常退出，帧哈希非空，无异常风暴（STOP/地址错误） |
| 回归范围 | `cargo test --workspace` |
| 许可证 | 无新第三方依赖（纯 std），MIT/Apache-2.0 |
| 粒度 ADR | ADR-0001..0007 见 docs/recon-report.md §7 |
