# ADR-0028：`<ea>,Dn` 源 EA 全接受（含 7.4 立即数与 mode=1）

| 字段 | 内容 |
|---|---|
| 状态 | 已接受（P6 运行时验证） |
| 日期 | 2026-12-09 |
| 关联 | ADR-0025（目的 EA 含 (An)）、P6 报告 §2.4 |

## 背景

H-int 链激活后，声音任务 VM 首次执行到 `$1BE38: ADD.W #$20,D0（$D07C，
立即数源 7.4）`——exec_dataop 的 `(_, false)`（`<ea>,Dn` 源）分支误用
ADR-0025 的 `valid_data_ea`（**目的** EA 规则，拒绝 7.4）→ illegal →
vec4 → $3FA STOP #$2700（f1523 实测）。

同时该分支若按 68000 PRM 严格口径拒绝 mode=1（An 直接源），会重新炸掉
ADR-0025 以 GPGX 1800 帧对拍验证过的 `$38500: ADD.L A4,D0（$D08C，mode=1）`
——GPGX/Musashi 对该形式宽容接受。

## 决策

`<ea>,Dn` 源分支不做任何 EA 拒绝（接受 mode 0-7.4 全部编码）。PRM 严格口径
（源应为数据寻址、拒绝 mode=1）与 Musashi 宽松口径（接受 mode=1）冲突时，
按项目约定采信 GPGX oracle。

## 后果

- `ADD/SUB/AND/OR #imm,Dn` 与 `ADD.L A4,D0` 两族均正确执行；
- 若未来接入标准工具链 ROM，需重审该宽容口径（与 ADR-0012 同类 per-ROM 开关）。
