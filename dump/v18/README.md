本目录是存放dump 文件的，这些文件都是存放在`vxxx` 命名的目录下，`xxx`代表的是具体的dump脚本的版本号。

当前状态（2026-12-11 第三十轮更新）：
- `v18/` = v18 脚本产物（用户 2026-12-11 回传）。**验收 15/15 通过（P19e 报告 §1）**：钩子成功=57 失败=0；hvcb_first val=9；hvcb_final=Y cbseen=Y hvlast=V206；mirrors C00008=142742（奇槽全 0）；minmax=C00008=09-CE；events/frames hv 列 = Vxxx（十进制）随事件推进；hv.csv 9,230 行。**可消费**（P19e 已消费：行位实测 + $1FFC 定谳 + $77 分叉 + 大编程对照；P19f 二次消费：F501/F50E 全量 era 对拍 + H-int#3 分支定谳；P19g 三次消费：W_F50E/W_A01FFB 全时间线逐帧对拍 + $1FFC 完成帧扩至 ×8）。
- 注意：链首轮（f744/f745）hv 列恒 "-" 属**结构性缺口**（游戏首笔 HV 读在 f766，链首轮之后），非脚本缺陷。
- 下一轮如需重捕获（仅当脚本再次变更时），先删旧 `md_diag_v18_*` 再跑 `project/md-recomp/bizhawk_p17_z80rhythm_v18.lua`，产出 `v18/md_diag_v18_*` 放入本目录。
