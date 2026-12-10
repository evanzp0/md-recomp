# AI 任务契约模板（task-contract）

> 用法：每个编码任务开工前复制本模板填一份，放 `docs/contracts/<任务ID>.md`。
> 原则 2（契约化任务）的落地物：验收命令跑不过 = 任务没完成，不允许口头收尾。

```markdown
# 任务 ID：<P<阶段>-<模块>-<序号>>，例：P2-VDP-007

## 一句话目标
<本任务只做一件事，写清楚>

## 输入
- 数据：<savestate / dump / 格式文档路径>
- 规格：<references/tech-pitfalls.md §N 第 M 条 / plan-v2.md §X.Y>
- 依赖任务：<任务 ID 或"无">

## 输出
- 代码：<crate::模块，新增/修改的公开接口>
- 测试：<新增的测试文件与用例名>
- 文档：<需要更新的 docs/ 文件>

## 验收命令（可运行，逐条）
```bash
cargo test -p <crate> <test_name>
tools/<比对脚本>.py --input <golden 数据> --expect <判定值>
```
验收标准：<如"全部通过" / "diff 比例 0.00%" / "哈希序列一致">

## 回归范围
- [ ] cargo test --workspace
- [ ] tools/frame_hash.py --input <受影响的黄金序列>
- [ ] <其他受影响回归>

## 许可证
- 新依赖：<crate 名@版本 / "无">；许可证：<..>；判定位置：<核心/工具层>

## 完成定义（DoD）
- [ ] 验收命令全部通过
- [ ] 全量回归通过
- [ ] 契约文件与代码一起提交
- [ ] 若触及精度取舍：ADR 已写
```

**填写示例**（P2 阶段精灵解析任务）：

```markdown
# 任务 ID：P2-VDP-007
一句话目标：实现精灵属性表解析（link 字段串链 + H40 每行 20 个上限 + 溢出标志）
输入：titlescreen savestate 的 VRAM dump（tests/golden/titlescreen/）；tech-pitfalls §3.4
输出：md-runtime::vdp::sprite 公开接口 parse_sat()；tests/vdp_sprite.rs
验收命令：cargo test -p md-runtime vdp::sprite::tests
回归：cargo test --workspace；tools/frame_hash.py --input golden/boot-title.json
许可证：无新依赖
```
