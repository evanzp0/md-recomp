本目录是存放dump 文件的，这些文件都是存放在`vxxx` 命名的目录下，`xxx`代表的是具体的dump脚本的版本号。

当前状态（2026-12-11 第二十七轮）：
- `v17/` = v17 脚本产物。events/frames 有效列与 z80 快照**有效**（P19d 已消费）；**hv 列恒 "-"、hv.csv 零行，不可消费**（根因见 P19d 报告 §1）。
- 下一轮请运行 `project/md-recomp/bizhawk_p17_z80rhythm_v18.lua` 重捕获（先删旧版本遗留文件），产出 `v18/md_diag_v18_*` 放入本目录。
