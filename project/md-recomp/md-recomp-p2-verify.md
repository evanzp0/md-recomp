## 1. 这一步到底在验证什么

我们的所有行为定性（Z80 驱动从未启动、boot 链止步 $3398 之后、调度状态字节全 0、display-on 未达成）目前只有一个证据来源：**我们自己写的引擎**。静态证据链（全 ROM 仅 5 处 $A11200 引用、无第五个 release 点）虽然自洽，但为了排除最后一类风险——“结论是引擎自身缺陷造成的假象”——需要用一个**独立的、以硬件精度著称的第二引擎**（BizHawk + Genesis Plus GX）跑同一个 ROM，采同一组观测点，交叉对照。两边一致，定性结论就从“单引擎 + 静态证据”升级为“双引擎一致 + 静态证据”。

三个观测点各对应一条待定性的行为线：

| 观测点 | 实际位置 | 本实现当前值 | 要验证的假设 |
|---|---|---|---|
| `$A01F2A` | **Z80 RAM 域 `$1F2A`**（驱动就绪标志） | 恒 0（600 帧 Z80 instr=0） | 驱动上传后以 reset 保持态结束（ADR-0018），Z80 从未启动 → GPGX 里该标志也永不置位 |
| `$FFF807` | 68k WRAM 变量（ADR-0014 的 abs.W 落点） | 以 md-game dump 为准 | 我们修复后的 abs.W 符号扩展路径与 oracle 的读写落点一致 |
| `$FFF512` | 68k WRAM 帧任务分发状态（健康值应为 2） | 恒 0（写它的 0x4520 区例程从未执行） | “boot 尾段状态机装配未触发”是 ROM 固有行为，非引擎假象 |

**第一个易错点先说清**：`$A01F2A` 是 68k 总线视角的地址（Z80 RAM 映射在 68k 空间 `$A00000-$A01FFF`）。在 BizHawk 里读它要切到 **Z80 RAM 内存域**，用**域内地址 `$1F2A`**，不要在主 RAM 域里找 `$A01F2A`（那个地址不存在）。同理 `$FFF807/$FFF512` 在 **Main RAM 域**里直接用 `$FFF807/$FFF512`（该域按全长总线地址暴露，基址 `$FF0000`）。

建议顺手多盯两个上下文变量（runtime-verification-P2.md §3 已列为排查方向）：`$FFF510`（VBLANK 工作触发，健康值 4）和 `$FFF563`（声音命令计数，恒 0）。

---

## 2. 环境准备

1. **下载 BizHawk**：https://tasvideos.org/BizHawk 的最新稳定版（2.10 及以上），用官方完整包（自带 Genesis Plus GX 核心），Windows 版装好 .NET Desktop Runtime。沙盒里装不了，这步必须在你的本机做。
2. **ROM 来源**：用你手上原始的 `md_yuyusfws.BIN`（即当初上传的那份；交付包按约定不含 ROM）。
3. **加载**：File → Open ROM → 选 BIN → 弹出核心选择时**必须选 Genesis Plus GX**（另一个 PicoDrive 精度取向不同，不作 oracle）。
4. **核心设置**（在 Config → Settings 的核心区找 Genesis Plus GX 一节，不同版本位置略有差异）：
   - System：**Mega Drive**
   - Region：**强制 NTSC**（我们引擎按 NTSC 60Hz 建模；若留 Auto 被认成 PAL，所有帧级对照全部失准）
   - FM chip：**YM2612**（不是 YM3438）
5. 两条纪律：**全程不要按 Reset**（帧号从上电起算，重置会污染帧对齐）；**记录所用 BizHawk 版本与上述设置**（要写进报告的复现环境一节）。

---

## 3. 方法 A：RAM Watch 手工速查（先建立直觉，约 10 分钟）

1. Tools → RAM Watch，右键 → New Watch，逐条添加（**先在窗口的 Domain 下拉选好域再建表目**）：

| 地址 | Domain | Size | 显示进制 |
|---|---|---|---|
| `0xFFF807` | Main RAM | Word | Hex |
| `0xFFF512` | Main RAM | Word | Hex |
| `0xFFF510` | Main RAM | Word | Hex |
| `0x1F2A` | **Z80 RAM** | Word | Hex |

2. 若你的 BizHawk 版本所有表目共用一个域下拉（老版本行为），就分两批看：先 Main RAM 三项，再切 Z80 RAM 看 `$1F2A`。或者直接跳到方法 B，绕开 UI 差异。
3. Config → Hotkeys 里确认 Frame Advance 快捷键，然后一帧一帧推进：前 100 帧逐帧看，之后每 10-50 帧跳看一次，跑到 600 帧、1800 帧各记录一次终值。
4. 保存 .wch 观察表文件留证。

**判读**：三个值（外加 $FFF510/$FFF563）是否从头到尾不动。

---

## 4. 方法 B：Lua 脚本逐帧 dump CSV（主推，产出可直接 diff）

Tools → Lua Console → 新建脚本 → 粘贴 → Run，让 ROM 自然跑满 1800 帧：

```lua
-- bizhawk_oracle_dump.lua (Linux / Genesis Plus GX 适配版，1800 帧自动停止)
-- 逐帧 dump: $1F2A(Z80 ready) / $FFF807 / $FFF512 / $FFF510 / $FFF563 + Z80RAM 校验和
--
-- 用法：BizHawk Lua Console -> Open Script -> 选本文件 -> Run
-- 或命令行：./EmuHawkMono.sh --lua=/绝对路径/bizhawk_oracle_dump.lua /绝对路径/md_yuyusfws.BIN

local OUT_PATH = "/home/evan/Documents/md-recomp-p2-oracle-csv/md-recomp-p2/bizhawk_oracle_dump.csv"
local OUT = io.open(OUT_PATH, "w")
if not OUT then
    console.log("无法打开输出文件: " .. OUT_PATH .. "（检查目录是否存在、是否有写权限）")
    return
end
OUT:write("frame,ready_1f2a,ram_fff807,ram_fff512,ram_fff510,ram_fff563,z80ram_sum,z80_dirty\n")

-- GPGX 域名：M68K BUS 是 68k 全长总线视角（16MB），Z80 RAM 是 Z80 域内地址
local MAIN = "M68K BUS"
local Z80  = "Z80 RAM"

-- 域名自检
local domains = memory.getmemorydomainlist()
local function hasDomain(name)
    for _, d in ipairs(domains) do
        if d == name then return true end
    end
    return false
end

if not hasDomain(MAIN) then
    console.log("错误：找不到域名 '" .. MAIN .. "'，可用域名如下：")
    for _, d in ipairs(domains) do console.log("  " .. d) end
    OUT:close()
    return
end
if not hasDomain(Z80) then
    console.log("错误：找不到域名 '" .. Z80 .. "'，可用域名如下：")
    for _, d in ipairs(domains) do console.log("  " .. d) end
    OUT:close()
    return
end

console.log(string.format("M68K BUS size = 0x%X", memory.getmemorydomainsize(MAIN)))

local function r16be(a, dom)          -- 68k 是大端，手工拼字节
    local hi = memory.read_u8(a, dom)
    local lo = memory.read_u8(a + 1, dom)
    return hi * 256 + lo
end

-- M68K BUS 是 16MB 全长总线，直接用全长地址
local ADDR_807 = 0xFFF807
local ADDR_512 = 0xFFF512
local ADDR_510 = 0xFFF510
local ADDR_563 = 0xFFF563

local STOP_FRAME = 1799               -- 跑到 frame == 1799 即第 1800 帧后停止
local zsum_prev = nil

while true do
    local f  = emu.framecount()
    local ready = r16be(0x1F2A, Z80)
    local v807  = r16be(ADDR_807, MAIN)
    local v512  = r16be(ADDR_512, MAIN)
    local v510  = r16be(ADDR_510, MAIN)
    local v563  = r16be(ADDR_563, MAIN)

    -- Z80 RAM 8KB 校验和：每 10 帧算一次
    local zsum = zsum_prev
    if f % 10 == 0 then
        local s = 0
        for i = 0, 0x1FFF do s = s + memory.read_u8(i, Z80) end
        if s ~= zsum_prev then
            console.log("frame " .. f .. " Z80RAM sum changed: " .. tostring(zsum_prev) .. " -> " .. s)
        end
        zsum_prev = s
        zsum = s
    end

    OUT:write(string.format("%d,%d,%d,%d,%d,%d,%s,\n", f, ready, v807, v512, v510, v563, tostring(zsum)))
    OUT:flush()

    if f % 300 == 0 then
        console.log(string.format("f=%d ready=%04X 807=%04X 512=%04X 510=%04X 563=%04X",
            f, ready, v807, v512, v510, v563))
    end

    -- 跑满 1800 帧（frame 0..1799）自动收尾退出
    if f >= STOP_FRAME then
        OUT:close()
        console.log(string.format("已到 frame %d（共 %d 帧），脚本结束，CSV 已关闭: %s",
            f, STOP_FRAME + 1, OUT_PATH))
        return
    end

    emu.frameadvance()
end
```

三个陷阱都在脚本里处理了，但你要知道为什么：

- **大端陷阱**：BizHawk 的 `memory.read_u16` 是小端读法，Genesis 是大端机。脚本读两个字节自己拼高低位，任何 BizHawk 版本都能跑。直接用 `read_u16` 对出来的值会高低字节颠倒，别踩。
- **Z80 RAM 校验和的正确预期**：**不是**“恒 0”。按 ADR-0018，上传例程会把 6144 字节驱动拷进 Z80 RAM，所以正确形态是“上电初期为 0 → boot 某帧一次性跳变（上传）→ 之后恒定不变”。“恒定不变”才是驱动从未启动的证据；如果校验和**持续变化**，说明 Z80 里有东西在跑（与结论冲突，进入第 8 节 Case B）。
- 8192 字节 × 每 10 帧一次 ≈ 1800 帧内约 150 万次 Lua 读，几秒到几十秒，可接受。

---

## 5. 方法 C：Debugger 断点（把“从未发生”变成动态事实）

静态分析说“这些写入/执行从未发生”，用断点把它们变成可截图的动态事实。Tools → Debugger → Breakpoints 面板逐条添加（地址按 68k 总线视角填，类型 R=读 / W=写 / E=执行）：

| 类型 | 地址 | 预期 | 对应结论 |
|---|---|---|---|
| W | `A11200` | **永不触发** | ADR-0018“无第五个 release 点"的动态复核 |
| E | `38AA6` / `38AC2` | 触发一次（上传例程） | 确认上传例程确实跑到，且止于 reset 保持 |
| W | `FFF510` / `FFF512` | 永不触发 | 0x30BA / 0x4520 区两个装配例程未执行 |
| E | `219EA` | 永不触发 | 主任务被 `$FFF563` 恒 0 门控 |
| R | `FFF563` | 反复触发 | 68k 活着但卡在门上（轮询持续） |
| E | `3398` | 触发若干次后停止 | boot 链止步位置复核 |

跑 1800 帧后核对触发记录：只有预期条目出现过即为一致。断点命中时 Debugger 会停住，记录当时的 68k PC/寄存器并截图；按 Run 继续观察是“卡死在某个循环”还是“继续走”（本 ROM 预期是前者）。

---

## 6. 两个免费加餐

- **VGM 录制（音频路径 oracle）**：Tools → Recording → Record VGM（GPGX 支持）。它逐帧记录 YM2612/PSG 寄存器写入。导出后与我们 md-game 摘要里的 YM 写日志对照（当前 600 帧 68k 直写 62 次、寄存器序列）。若逐寄存器序列一致 → “68k 直写 YM2612 回退路径是本 ROM 设计内行为”（ADR-0018 决策 2）在第二引擎下复现。
- **屏幕观察（display-on 直观证据）**：什么都不用配——若 1800 帧后画面始终只有背景色，即 reg#1 bit6 从未置位的直观确认（与我们 reg#1=0x24 的读数互证）。截图留证。

---

## 7. 与本实现对照

1. **本实现侧产出**：重跑 `cargo run -p md-game -- --headless 1800 --rom upload/md_yuyusfws.BIN --dump frames.jsonl`，摘要输出已含 Z80 instr/就绪标志 `$1F2A`/YM·PSG 写计数；`--dump` 的帧哈希 v2 JSONL 可做哈希级对照。
2. **本实现侧已支持**：`--oracle-csv` 逐帧导出与脚本同列的观测 CSV（列名/顺序/十进制格式逐字对齐，末列 `z80_dirty` 同样为空占位），命令：
   ```
   cargo run -p md-game -- --headless 1800 --rom upload/md_yuyusfws.BIN --dump frames.jsonl --oracle-csv md_oracle.csv
   ```
   行号约定：第 0 行 = 上电初始快照（两侧 RAM 上电全零，恒为 `0,0,0,0,0,0,0,`）；第 f 行 = 第 f 帧帧界（V-int 行末，与帧哈希同点）快照，对应 BizHawk `framecount=f` 的行。`z80ram_sum` 复刻脚本的“f%10==0 重算、其余沿用 zsum_prev”规则，两侧可直接逐行 diff。
   注意两点：① BizHawk 侧脚本需从 framecount=0 起跑（加载 ROM 后尽快 Run，勿中途 Reset），行号才能逐行对齐；Windows 版若输出 CRLF，diff 加 `--strip-trailing-cr`。② 本引擎对**奇地址字写**按 `BusAccess::write16` 的 `a^1` 泳道交换语义处理（低字节落 a-1），与 BizHawk 域读的自然布局 [a]/[a+1] 不同（真机奇地址字写本就触发 address error，正常 ROM 不会走到）——若首个分歧帧恰好涉及奇地址字写，先按 §7.3 回溯核对本点。
3. **首个分歧帧定位法**（发现不一致时）：找到第一处值不同的帧 N → 两边都在 N-1 附近开 trace → 定位到具体指令/总线事件 → 按 skill §2.3 的分歧流程走：先怀疑自己，再怀疑 oracle，最后查双方对硬件细节建模的差异。

---

## 8. 结果判读（决策树）

**Case A（预期）：oracle 通过。**
GPGX 里 `$1F2A` 恒 0、Z80 RAM 校验和呈"上传一次性跳变后恒定"、`$FFF512/$FFF510` 写断点与 `A11200` 写断点从不命中、画面全程背景色、三地址逐帧值与我们一致。
→ 行为定性关闭：**"ROM 固有卡死，双引擎一致 + 静态证据支持"**。写回 runtime-verification-P2.md §5：注明 BizHawk 版本、核心版本、核心设置、帧数、CSV 附件；ADR-0018 的“若用户提供 oracle dump 可最终确认"一条改为“已确认"。

**Case B：GPGX 里 `$1F2A` 非零或 Z80 RAM 校验和持续变化。**
说明第二引擎认为驱动启动了。**不要急着改我们的引擎**——"全 ROM 无第五个 release 点”是二进制扫描结论，与仿真器无关，所以分歧只可能出在**时序假设**上：ADR-0015 的"busreq 即刻授予、周期近似”和“各 release 窗口 < 1 扫描线预算”是估算。处置：用方法 C 的 `38AA6/38AC2` 执行断点框定窗口内的精确行为，对照 GPGX 源码的 Z80 reset/busreq 处理与 Charles MacDonald 的 genhw.txt 硬件文档，三方对质后按证据修订 ADR-0015/0018。若此分支成立，它恰恰是 oracle 的价值所在——抓住了从 ROM 静态推不出的硬件上电/时序语义。

**Case C：Z80 线一致，但 `$FFF807/$FFF512` 数值分歧。**
boot 链时序分歧。按第 7.3 节首个分歧帧法回溯；优先复查本阶段刚修过的四处语义（abs.W 符号扩展、V-int IE1 门控、`$A11100/$A11200` 总线特判、imm-SR 16 位立即数）是否有回归——若分歧恰好落在这几处附近，先跑 `cargo test --workspace`（82 项基线）再定位。

---

## 9. 边界与如实声明（写回报告时照录）

- GPGX 是"第二独立实现”，oracle 的严格含义是"硬件精度仿真共识”，**不是物理真机**。触达真机需 flash 卡烧录 + 硬件级调试（如 MegaSD 调试功能），成本高且本阶段不要求——报告里把“真实硬件”表述为“真实硬件语义的第二实现交叉验证"即可。
- 仿真的 RAM 上电内容为全零，真机 SRAM 上电不定；但本 ROM 的行为线不依赖上电残留（就绪标志由驱动写入、卡死点在读侧），对照不受影响，照实写一句。
- 可选第三实现抽查：BlastEm（周期精确取向，自带调试器），`break` 写断点 `$A11200` 与方法 C 同口径。非必需。

**一句话版**：BizHawk + Genesis Plus GX 打开 ROM（Mega Drive / NTSC / YM2612）→ 方法 B 脚本跑 1800 帧出 CSV（盯 `$1F2A` 恒 0、Z80 RAM 校验和“跳变一次后恒定"、`$FFF512/$FFF510/$FFF563` 恒 0）→ 方法 C 下 `A11200` 写断点确认永不触发 → 与 md-game dump 对照。全一致即 oracle 通过，写回 runtime-verification-P2.md §5 并关闭 ADR-0018 的遗留项；任何分歧按首个分歧帧回溯，Case B 时三方对质时序假设。

本实现侧的 `--oracle-csv` 逐帧导出已加上（与脚本列名对齐，见 §7.2；含端到端回归测试 `crates/md-game/tests/oracle_csv.rs`），拿 CSV 回来即可直接 diff。

### 附录1

```
cargo run -p md-game -- --headless 1800 --rom /home/evan/Documents/md-recomp/rom/md_yuyusfws.BIN --dump frames.jsonl --oracle-csv md_oracle_dump.csv

```
### 这条命令在干什么

逐段拆开：

| 片段 | 含义 |
|---|---|
| `cargo run` | Rust 构建工具：先编译、再运行编译出的可执行文件 |
| `-p md-game` | 这个项目是含 3 个 crate 的 workspace（md-runtime / md-game / md-recompiler），`-p` 指定只运行其中的 **md-game** 包——它是“平台壳”，一个命令行程序 |
| `--` | 分隔符：之后的所有参数不再给 cargo，而是原样传给 md-game 程序本身的 `main()` |
| `--headless 1800` | **无头模式跑 1800 帧**。headless = 不开窗口、无画面、无声音、无手柄输入，纯粹让模拟核心（68000 CPU + VDP + Z80 + YM2612/PSG）把 ROM 代码真实执行 1800 帧（60fps 下 ≈ 30 秒的游戏时间） |
| `--rom upload/md_yuyusfws.BIN` | 要加载的 MD 卡带 ROM 路径（相对运行目录）。注意：这个 .BIN **不在压缩包里**，P2 文档明确写了“ROM 不入库”，所以只拿到 tar 包的话这条命令跑不起来 |
| `--dump` | 把每帧一行的“帧哈希 JSONL”写到文件（就是 `verification/m1/frames-600.jsonl` 那种格式），用于逐帧回归比对 |
| `--oracle-csv` | 把每帧一行的数据导出成 csv 格式可以直接和 bizhawk_oracle_dump.lua 脚本 diff 比较 |

跑完后它会在终端打印一段诊断摘要（main.rs 第 137-190 行）：CPU 最终寄存器/指令数/异常数、VDP 写入与 DMA 统计、Z80 状态与驱动上传量、声音握手（`$1F2A` 就绪标志、YM/PSG 寄存器写次数）、最后一帧哈希、模拟速率。

### 两个值得注意的点

1. **`--dump` 在这条命令里其实不会生效。** 我查了 main.rs 的参数解析：`--dump` 后面必须跟一个路径（如 `--dump frames.jsonl`），而你这条命令 `--dump` 处于末尾、没有参数，解析结果是 `dump_path = None`，会**静默跳过**写文件。M1 文档里的标准验收命令是带路径的：`--dump frames.jsonl`。
2. **“能运行游戏了吗”——要分两层说：**
   - **技术上是的**：`cargo run -p md-game` 会编译并启动一个 MD 主机模拟器的 CLI 入口，ROM 里的代码真的在跑（P2 报告实测约 813 fps，1800 帧只要 2 秒多）。
   - **但它不是“玩游戏的模拟器”**：headless 模式没有画面、声音和操作，它的定位是**验证工具**——看游戏 boot 走到哪一步、有没有异常风暴、Z80 驱动有没有上传、声音握手通没通，并产出帧哈希做回归比对。
   - 而且就这个 ROM 而言，P2 验证报告（`docs/runtime-verification-P2.md`）写得很清楚：boot 链已完整走通到 $3398 全量初始化，但 boot 尾段两个状态机装配例程没执行（$FFF512/$FFF510 恒 0），display-on 未达成，**600/1800 帧内到不了标题画面**。这正是下一阶段（Phase 3）要排查的入口。

另外提醒一下：想在当前环境实际复跑这条命令，需要两样东西——Rust 工具链（这个沙盒里目前没有 cargo）和 `md_yuyusfws.BIN` 这个 ROM 文件（本次上传的 tar 包里不含它）。如果你把 ROM 传上来，我可以装个 Rust 工具链帮你实际跑一遍看看输出。

## 附录2

**必须在 BizHawk 已经加载并运行 ROM 的环境里**，才能让 Lua 脚本去访问内存、逐帧推进。但“在命令行中运行 `.lua`”这个说法需要精确一下——不是用系统的 `lua` 解释器去跑它，而是让 BizHawk 在启动时**把脚本作为参数加载进去**，或者在 GUI 里打开它。

Linux 下有两种等效的方式，选一种即可。

---

### 方式一：命令行直接带 `--lua`（最快，一步到位）

BizHawk 在 Linux 下通过 `EmuHawkMono.sh` 启动，它支持把参数原样转发给模拟器核心。你可以直接把 ROM 和 Lua 脚本一起传进去：

```bash
cd /path/to/BizHawk/output   # 进入 EmuHawkMono.sh 所在目录，或直接用绝对路径

# ./EmuHawkMono.sh --lua=/绝对路径/bizhawk_oracle_dump.lua /绝对路径/md_yuyusfws.BIN
./EmuHawkMono.sh --lua=/home/evan/Documents/md-recomp/project/md-recomp/bizhawk_oracle_dump.lua /home/evan/Documents/md-recomp/rom/md_yuyusfws.BIN
```

官方文档明确写了 `--lua=/path/to/script.lua /path/to/rom.n64` 这种形式在 Linux 下是可行的，**文件路径必须用绝对路径**，或者相对于 BizHawk 安装目录。

启动后，ROM 会被加载，脚本会立即开始运行，并按照脚本里的 `while true do ... emu.frameadvance()` 循环逐帧 dump 数据。你只需要等它跑满 1800 帧，脚本会自己在 `C:/tmp/bizhawk_oracle_dump.csv` 生成 CSV。

⚠️ **注意脚本里的输出路径**：`local OUT = io.open("C:/tmp/bizhawk_oracle_dump.csv", "w")` 是 Windows 路径，在 Linux 下需要改成绝对路径，比如 `/home/evan/bizhawk_oracle_dump.csv`，并确保该目录存在且有写权限。

---

### 方式二：GUI 里通过 Lua Console 打开（更直观，便于调试）

如果你想先确认 ROM 和核心设置正确，再手动挂脚本，可以分两步：

1. **启动 BizHawk 并加载 ROM**：
   ```bash
   ./EmuHawkMono.sh /绝对路径/md_yuyusfws.BIN
   ```
   弹出核心选择时，选 **Genesis Plus GX**；在 `Config > Cores` 或核心设置里确认 Region 为 **NTSC**、FM chip 为 **YM2612**。

2. **打开 Lua Console 加载脚本**：
   - 菜单栏 `Tools` → `Lua Console`；
   - 点击 **Open Script**（文件夹图标或 `Ctrl+O`），选择你的 `bizhawk_oracle_dump.lua`；
   - 脚本会立即开始运行，Console 窗口会显示输出，状态栏或脚本列表里会有一个 ▶️ 表示正在跑。

这种方式的好处是，如果脚本报错（比如域名字不对、输出路径不可写），Console 里能直接看到错误信息，方便当场修。

---

### 两个在 Linux 下特别容易踩的坑

**1. 输出路径必须是 Linux 绝对路径。**
文档里的 Lua 脚本写的是 `C:/tmp/...`，这是 Windows 风格，在 Linux 下 `io.open` 会直接失败。把那一行改成类似：

```lua
local OUT = io.open("/home/evan/bizhawk_oracle_dump.csv", "w")
```

并确保 `/home/evan` 存在、可写。

**2. 域名字可能和脚本假设的不同。**
脚本里写的是 `local MAIN, Z80 = "Main RAM", "Z80 RAM"`。如果 BizHawk 2.10+ 在 Linux 下报“域名无效”，可以按脚本注释里给的方法，先在 Lua Console 执行：

```lua
for _, d in ipairs(memory.getmemorydomainlist()) do console.log(d) end
```

把打印出来的**精确字符串**（大小写敏感）填回 `MAIN` 和 `Z80` 变量，再重新 Run。

---

### 所以流程就是

**跑 ROM → 加载 Lua 脚本（命令行 `--lua` 或 GUI 的 Lua Console）→ 脚本自动逐帧 dump 到 CSV**。
不是“先跑 ROM，再在系统 shell 里执行 `.lua`”；Lua 必须在 BizHawk 的模拟上下文中运行。

如果你用方式一，记得先改脚本里的输出路径；用方式二，可以先加载 ROM 确认核心和 NTSC 设置，再挂脚本。两种方式跑出来的 CSV 列名和格式是一样的，直接拿去和 `md-game` 的 `--oracle-csv` 产物 diff 即可。
