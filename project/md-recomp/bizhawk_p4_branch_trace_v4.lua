-- ============================================================================
-- bizhawk_p4_branch_trace_v4.lua  (P3-GATE-001 · 分支状态机/脚本任务对拍版 v4)
-- 适用环境: BizHawk 2.11.1 (NLua) + Genesis Plus GX (gpgx64) 核心
--           YM2612 = MAME_YM2612, REGION = japan_NTSC
-- ROM     : md_yuyusfws.BIN
-- 前序    : 引擎侧已完成 ADR-0020 手柄协议修复（3 键垫 TH=1->$7F/TH=0->$33
--           + 数据寄存器直写 TH），$F700/F728/F7D0 垫结构初始化已与 GPGX
--           对齐。剩余唯一分歧链 = 分支状态机提前运行：
--             · GPGX:  $F54E = $1(f11-12) -> $0(f13..f743) -> $1(f744)
--             · 引擎:  $F54E = $3 于 f6-f9 即出现（h0A/$3522/$0800 提前），
--                      $0846 拷贝步骤于 f10 把 VDP 命令数据写入 $FFFFF512
--                      ($F512=$80D6) -> $3054/$3084 野跳转 -> f~11 STOP $3FA。
-- 目标 (全部要):
--   Q1  脚本任务块定位: 主任务 $219AC/$219EA -> $375A6 通道 VM 的任务块
--       ($F840+0x30*i) 与脚本 PC 字段 ($6(a5)) 的逐帧演化 —— 引擎侧
--       h04($F566=$80 等待初始化)疑似从未执行，需要 GPGX 侧任务块反证。
--   Q2  分支状态机: $F530(步列表指针,LONG)/$F540(步值)/$F542/$F54E/$F582
--       (分支号)/$F566/$F568/$F578/$F57A/$F57C/$F57E/$F584/$F586/$F588
--       逐帧演化 + $080C/$0846 步执行的先后次序（EXEC 钩子）。
--   Q3  步列表/模板内容: $E200-$E2FF($30BA 汇编清单)/$E100-$E1FF(DMA 模板)/
--       $D400-$D5FF(DMA 队列全量)/$F300-$F3FF(命令表) 写事件全量记录。
--   Q4  通道 VM: $F840-$FA50 任务块(11 块 × $30)的 (a5)/$4(a5)/$9/$E/$F/$10
--       字段演化 —— $375A6/$219EA 链的每帧通道步进对拍。
-- 事件行格式与 v3 兼容 (md_diag_events.csv)，frames.csv 扩列见下方表头。
--
-- 用法 (与 v3 相同):
--   1) 只挂这一个 Lua 脚本; 运行中不要暂停/帧步进/拖动进度条
--   2) BizHawk 打开 ROM (gpgx64 核心, NTSC, MAME_YM2612) → Lua Console → Open Script
--   3) 若 framecount 已非 0, 脚本自动 client.reboot_core() 对齐 frame 0
--   4) 跑满 1801 行 (f=0..1800) 自动停止, 约 3-5 分钟
--   5) 结束后把输出目录里所有 md_diag_* 文件打包发回
--
-- 已知局限 (与 v3 相同): pc68 是帧界 PC 非写入者 PC; GPGX 奇地址写事件的
--   addr 列会缺字/错位(已实测, 分析时以快照为准); YM/PSG 内部状态无 Lua API。
-- ============================================================================

-- ------------------------------- 配置区 ------------------------------------
-- ★ 输出目录: 改成固定目标路径; 若目录不存在, 脚本会尝试 mkdir -p 自动创建
local OUT_DIR_OVERRIDE = "/home/evan/Documents/md-recomp/dump"
local STOP_FRAME       = 1800      -- 写完行 1800 后停止 (行 0..1800 共 1801 行)
local BOOT_LOG_END     = 12        -- f<=12: 68K 对 0xA00000-0xA01FFF 的写逐条记录
local REG_EVERY        = 100       -- 每 100 帧记录一次 68K+Z80 全寄存器快照
-- ★ Console 输出节流 (避免 BizHawk "Flood warning! Message cap reached")
local LOG_SNAPSHOT_OK  = false     -- true=每个关键帧快照成功都打印 (会触发 flood); false=静默
local STATUS_EVERY     = 600       -- 状态报告间隔帧 (原 300, 降到 600 以降低 Console 消息数)
-- 任务区快照帧: f0-f30 逐帧 + 分支/校验和/装配窗口
local TASK_DUMP_FRAMES = {
    [0]=1,[1]=1,[2]=1,[3]=1,[4]=1,[5]=1,[6]=1,[7]=1,[8]=1,[9]=1,
    [10]=1,[11]=1,[12]=1,[13]=1,[14]=1,[15]=1,[16]=1,[17]=1,[18]=1,
    [19]=1,[20]=1,[25]=1,[30]=1,[35]=1,[40]=1,[50]=1,[100]=1,
    [140]=1,[145]=1,[150]=1,[155]=1,[160]=1,[170]=1,[200]=1,
    [290]=1,[300]=1,[310]=1,[320]=1,[328]=1,[329]=1,[330]=1,[340]=1,
    [500]=1,[700]=1,[735]=1,[740]=1,[743]=1,[744]=1,[745]=1,[750]=1,
    [1799]=1,[1800]=1,
}
-- 全量 WRAM 快照帧 (64KB, 关键决策点)
local WRAM_DUMP_FRAMES = {
    [10]=1,[30]=1,[100]=1,[150]=1,[160]=1,[300]=1,[330]=1,
    [743]=1,[744]=1,[745]=1,[750]=1,[1799]=1,[1800]=1,
}
-- Q2/Q3/Q4: 分支状态机 + 脚本 handler + 通道 VM + 垫状态机 EXEC 断点
local EXEC_ADDRS = {
    -- 分支状态机 ($080C 每帧步进器 + handler)
    0x0800,   -- 步列表装载 ($F530/$F54E=$3)
    0x080C,   -- 每帧步进器入口
    0x0814,   -- bclr #1,$F54E 分支
    0x081C,   -- 读步值 ($F530 列表)
    0x0846,   -- ★ 拷贝步 handler (f10 崩溃源)
    0x0868,   -- ★ 拷贝循环体 (字节尾拷)
    0x086E,   -- bset #1,$F54E (步完成)
    0x087C,   -- 下一 handler 疑似
    0x0740,   -- DMA 目标地址字构造
    0x0750,   -- move.l d0,(a0)+
    -- 脚本 VM 分发器与 handler
    0x4330,   -- 脚本分发器 (通道就绪检查)
    0x4358,   -- 脚本分发器 (跳表)
    0x4374,   -- h00
    0x43AE,   -- h04 ★ 倒计时初始化 ($F504=$200/$F566=$80)
    0x43E6,   -- h06 ★ 128 帧等待 (引擎疑似跳过)
    0x43FC,   -- h08 ★ DMA 列表构建 ($3510)
    0x442A,   -- h0A ★ $F582=2 + jmp $3522
    0x4440,   -- h0C
    0x446E,   -- h0E
    0x3510,   -- ★ DMA 列表构建器
    0x3522,   -- ★ 分支装载器
    0x34FE,   -- 模板清零 ($E000/$E100)
    0x34DC,   -- DMA 队列游标复位
    0x4140,   -- 脚本步 h?(jsr $d50)
    0x415E,   -- ★ 校验和步 ($F504=$100!) 引擎 f9 执行
    0x4196,   -- 校验和步尾
    0x41A4,   -- 校验和调用窗
    0x41B6,   -- bsr $4302 (校验和, IPL7)
    0x41BC,   -- V-int 打断点
    0x4302,   -- 校验和入口
    0x4312,   -- 校验和循环体 (PC 钉点)
    -- 主任务/通道 VM
    0x219AC,  -- 主任务
    0x219EA,  -- ★ $F563 循环 ($375A6 调用方)
    0x375A6,  -- ★ 通道 VM trampoline
    0x37658,  -- ★ 通道步进 ($E(a5) 等待)
    0x377EC,  -- 通道 handler
    -- 垫状态机 (Q: ADR-0020 验证)
    0x2514,   -- ★ 垫轮询 (ISR 每帧)
    0x25D4,   -- ★ 垫初始化分支 (d2=$D)
    0x2C1E,   -- ★ 垫分类器
    -- 声音/序章
    0x3A2E,   -- 声音任务
    0x2C9E,   -- intro 序列器
    0x2D20,   -- 序列 handler1 (写 $F7D0)
    0x2E5E,   -- V-int ISR 入口
    0x3054,   -- 状态机 ($F512 watch)
    0x3084,   -- 变化检测分支
    0x30BA,   -- 装配例程
    0x30D4,   -- MOVE.W #$0004,($FFF510)
    0x2FF4,   -- 状态机分发 v2
}

local MAIN = "M68K BUS"            -- 68k 全长总线视角 (16MB), WRAM 位于 0xFF0000+
local Z80  = "Z80 RAM"             -- Z80 域内 8KB RAM, 邮箱 $1F2A 即 68K 视角 $A01F2A

-- 事件行数上限 (防失控)
local CAP_DIFF_BOOT = 1024         -- f<=12 每帧 DIFF_Z80 行数上限
local CAP_DIFF_LATE = 64           -- f>100  每帧 DIFF_Z80 行数上限
local CAP_READ      = 16           -- 每帧每个"读"类钩子的落盘行数上限
local CAP_STRUCT    = 128          -- 每帧结构区写事件上限 (v4 扩区, 加大)

-- ------------------------------- 工具函数 ----------------------------------
local function try1(fn, ...)
    local ok, v = pcall(fn, ...)
    if ok then return v end
    return nil
end

local function getenv_s(k)
    local v = try1(os.getenv, k)
    if type(v) == "string" and v ~= "" then return v end
    return nil
end

local function hx(v)
    if v == nil then return "?" end
    local n = tonumber(v)
    if n == nil and type(v) == "string" then n = tonumber(v) end
    if n == nil then return tostring(v) end
    return string.format("%X", math.floor(n))
end

local function sv(v)
    if v == nil then return "-" end
    return tostring(v)
end

local function trim_slash(s)
    return (s:gsub("[/\\]+$", ""))
end

local in_peek = false
local function peekb(addr, dom)
    in_peek = true
    local ok, v = pcall(memory.read_u8, addr, dom)
    in_peek = false
    if ok then return v end
    return nil
end

local function r16be(a, dom)
    local hi = peekb(a, dom)
    local lo = peekb(a + 1, dom)
    if hi == nil or lo == nil then return nil end
    return hi * 256 + lo
end

local function bulk_read(addr, len, dom)
    local ok, s = pcall(memory.read_bytes_as_binary_string, addr, len, dom)
    if ok and s ~= nil and type(s) == "string" then return s end
    local ok2, t = pcall(memory.read_bytes_as_array, addr, len, dom)
    if ok2 and type(t) == "table" then return t end
    if ok and s ~= nil and type(s) == "table" then return s end
    return nil
end

local function bulk_len(b)
    if b == nil then return 0 end
    if type(b) == "string" then return #b end
    return #b
end

local function bulk_get(b, i)          -- i 从 1 开始
    if b == nil then return 0 end
    if type(b) == "string" then return b:byte(i) or 0 end
    return b[i] or 0
end

local function reg(name)
    if name == nil then return nil end
    return try1(emu.getregister, name)
end

-- ------------------------------- 输出目录 ----------------------------------
local function dir_writable(d)
    if not d or d == "" then return false end
    local ok, fh = pcall(io.open, trim_slash(d) .. "/md_diag_probe.tmp", "wb")
    if not ok or not fh then return false end
    pcall(function() fh:write("t") end)
    pcall(function() fh:close() end)
    pcall(os.remove, trim_slash(d) .. "/md_diag_probe.tmp")
    return true
end

-- ★ 尝试创建目录 (跨平台): 先 Unix `mkdir -p`, 再 Windows `mkdir`
local function try_mkdir(d)
    if not d or d == "" then return false end
    local quoted = '"' .. d .. '"'
    -- Unix / macOS (含 bash/zsh 下 -p 递归创建)
    pcall(os.execute, "mkdir -p " .. quoted .. " >/dev/null 2>&1")
    if dir_writable(d) then return true end
    -- Windows cmd.exe 的 mkdir 也支持多级 (含中间目录)
    pcall(os.execute, "mkdir " .. quoted:gsub("/", "\\") .. " >nul 2>nul")
    return dir_writable(d)
end

local function pick_outdir()
    if OUT_DIR_OVERRIDE ~= "" then
        local d = trim_slash(OUT_DIR_OVERRIDE)
        if dir_writable(d) then return d end
        -- 目录可能不存在 → 尝试创建
        if try_mkdir(d) then return d end
        console.log("[!] OUT_DIR_OVERRIDE 不可写且自动创建失败, 回退自动探测: " .. d)
    end
    local cands = {}
    local up, home = getenv_s("USERPROFILE"), getenv_s("HOME")
    if up   then cands[#cands + 1] = up   .. "/Documents" end
    if home then cands[#cands + 1] = home .. "/Documents" end
    if up   then cands[#cands + 1] = up   end
    if home then cands[#cands + 1] = home end
    cands[#cands + 1] = "."
    for _, d in ipairs(cands) do
        if dir_writable(d) then return trim_slash(d) end
    end
    return nil
end

-- ------------------------------- 域名探测 ----------------------------------
local DOMAIN_NAMES = {}
do
    local seen = {}
    local function add(n)
        if type(n) == "string" and n ~= "" and not seen[n] then
            seen[n] = true
            DOMAIN_NAMES[#DOMAIN_NAMES + 1] = n
        end
    end
    local list = try1(memory.getmemorydomainlist)
    if type(list) == "table" then
        for _, v in pairs(list) do add(v) end
        for k, v in pairs(list) do
            if type(k) == "string" then add(k) end
            if type(v) == "string" then add(v) end
        end
    end
    for _, n in ipairs({ "M68K BUS", "Z80 RAM", "Main RAM", "Z80 BUS", "VRAM", "CRAM", "VSRAM",
                         "ROM", "BOOT ROM", "SRAM", "Cart (Volatile) RAM" }) do
        local b = try1(memory.read_u8, 0, n)
        if b ~= nil then add(n) end
    end
    local cur = try1(memory.getcurrentmemorydomain)
    if type(cur) == "string" then add(cur) end
end

local function hasDomain(name)
    for _, d in ipairs(DOMAIN_NAMES) do
        if d == name then return true end
    end
    return false
end

local MAIN_SZ = try1(memory.getmemorydomainsize, MAIN)
local Z80_SZ  = try1(memory.getmemorydomainsize, Z80)
local MAIN_OK = (try1(memory.read_u8, 0, MAIN) ~= nil)
local Z80_OK  = (try1(memory.read_u8, 0, Z80)  ~= nil)

if not MAIN_OK or not Z80_OK then
    console.log("[错误] 无法访问内存域 '" .. MAIN .. "' / '" .. Z80 .. "'。")
    console.log("  请确认: 已用 gpgx64 (Genesis Plus GX) 核心加载 ROM, 且模拟已启动。")
    console.log("  实际探测到的域名: " .. (next(DOMAIN_NAMES) and table.concat(DOMAIN_NAMES, " | ") or "(无)"))
    return
end

console.log(string.format("[域] %s size=0x%X | %s size=0x%X", MAIN, MAIN_SZ, Z80, Z80_SZ))
console.log("[域] 全部可用: " .. table.concat(DOMAIN_NAMES, " | "))

-- ------------------------------- 寄存器名 ----------------------------------
local R68_PC, R80_PC = nil, nil
local REG_KEYS = {}
do
    local regs = try1(emu.getregisters)
    if type(regs) == "table" then
        for k, _ in pairs(regs) do
            if type(k) == "string" then
                REG_KEYS[#REG_KEYS + 1] = k
                local lk = k:lower()
                if     lk == "m68k pc" then R68_PC = k
                elseif lk == "z80 pc"  then R80_PC = k end
            end
        end
        table.sort(REG_KEYS)
    end
end
if R68_PC == nil then
    for _, c in ipairs({ "M68K PC", "68K PC", "PC" }) do
        if reg(c) ~= nil then R68_PC = c break end
    end
end
if R80_PC == nil then
    for _, c in ipairs({ "Z80 pc", "Z80 PC" }) do
        if reg(c) ~= nil then R80_PC = c break end
    end
end
console.log(string.format("[寄存器] 68K PC 键=%s | Z80 PC 键=%s | 寄存器总数=%d",
    sv(R68_PC), sv(R80_PC), #REG_KEYS))

-- ------------------------------- 输出文件 ----------------------------------
local OUTDIR = pick_outdir()
if not OUTDIR then
    console.log("[错误] 找不到可写目录。请手动创建 /home/evan/Documents/md-recomp/dump 后重试,")
    console.log("      或在脚本头部 OUT_DIR_OVERRIDE 改成一个已存在的绝对路径。")
    return
end
console.log("[输出] 实际写入目录 = " .. OUTDIR)

local ORACLE_PATH = OUTDIR .. "/md_diag_oracle.csv"
local FRAMES_PATH = OUTDIR .. "/md_diag_frames.csv"
local EVENTS_PATH = OUTDIR .. "/md_diag_events.csv"

local ORACLE = io.open(ORACLE_PATH, "w")
local FRAMES = io.open(FRAMES_PATH, "w")
local EV     = io.open(EVENTS_PATH, "w")
if not ORACLE or not FRAMES or not EV then
    console.log("[错误] 输出文件创建失败: " .. OUTDIR)
    if ORACLE then ORACLE:close() end
    if FRAMES then FRAMES:close() end
    if EV     then EV:close()     end
    return
end

ORACLE:write("frame,ready_1f2a,ram_fff807,ram_fff512,ram_fff510,ram_fff563,z80ram_sum,z80_dirty\n")
-- v4 扩列: 在 v3 基础上追加分支状态机/任务块列 (f532..f588, f566, f568, f578, f57a, f57c, f57e, f582, f584, f586, f588)
FRAMES:write("frame,ready_1f2a,ready_hi,ready_lo,ram_fff807,ram_fff512,ram_fff510,ram_fff563," ..
             "z80ram_sum,a11100_peek,a11200_peek,m68k_pc,z80_pc,z80_writes,hook_total," ..
             "f500,f50e,f50f,f514,f518,f52e,f530,f540,f54e,f552,f554,f55a,f55b,f560,f562,f700_head16," ..
             "f532,f534,f542,f544,f566,f568,f578,f57a,f57c,f57e,f582,f584,f586,f588\n")
EV:write("frame,kind,dom,addr,arg1,arg2,arg3,cur,pc68,z80pc\n")

local files = { ORACLE_PATH, FRAMES_PATH, EVENTS_PATH }

do
    local ver   = sv(try1(client.getversion)):gsub(",", ";")
    local rname = sv(try1(gameinfo.getromname)):gsub(",", ";")
    local rhash = sv(try1(gameinfo.getromhash)):gsub(",", ";")
    local rgn   = sv(try1(emu.getdisplaytype))
    local sysid = sv(try1(emu.getsystemid))
    EV:write(string.format("0,INFO,-,-,ver=%s rom=%s hash=%s region=%s sysid=%s fc0=%d,-,-,-,-\n",
        ver, rname, rhash, rgn, sysid, emu.framecount()))
    console.log(string.format("BizHawk=%s ROM=%s region=%s sysid=%s | 输出目录=%s",
        ver, rname, rgn, sysid, OUTDIR))
end

-- ------------------------------- 事件缓冲 ----------------------------------
local stat = { total = 0, logged = 0 }
local evbuf = {}
local zcount_frame = 0

local function buf_event(kind, addr, a1, a2, a3, cur, dom, frame)
    stat.logged = stat.logged + 1
    evbuf[#evbuf + 1] = string.format("%d,%s,%s,%s,%s,%s,%s,%s,%%s,%%s\n",
        frame or emu.framecount(), kind, dom, hx(addr), sv(a1), sv(a2), sv(a3), sv(cur))
end

local function flush_events(p68, p80)
    if #evbuf == 0 then return end
    local p68s, p80s = hx(p68), hx(p80)
    for i = 1, #evbuf do EV:write(evbuf[i]:format(p68s, p80s)) end
    evbuf = {}
end

-- ------------------------------- 断点钩子 ----------------------------------
local HOOK_OK, HOOK_FAIL = 0, 0

local READ_CAPS = {}
local WR_CAPS = {}
local function read_cb(tag, dom)
    return function(a, val, flags)
        if in_peek then return end
        stat.total = stat.total + 1
        if a == nil then return end
        local n = READ_CAPS[tag] or 0
        if n >= CAP_READ then return end
        READ_CAPS[tag] = n + 1
        buf_event(tag, a, val, flags, nil, peekb(a, dom), dom)
    end
end

local function write_cb(tag, dom, addr_filter)
    return function(a, val, flags)
        if in_peek then return end
        stat.total = stat.total + 1
        if a == nil then return end
        if addr_filter and not addr_filter(a) then return end
        if tag == "W_STRUCT" then
            local n = WR_CAPS["W_STRUCT"] or 0
            if n >= CAP_STRUCT then return end
            WR_CAPS["W_STRUCT"] = n + 1
        end
        buf_event(tag, a, val, flags, nil, peekb(a, dom), dom)
    end
end

local function exec_cb(dom)
    return function(a, val, flags)
        if in_peek then return end
        stat.total = stat.total + 1
        if a == nil then return end
        buf_event("EXEC", a, val, flags, nil, "-", dom)
    end
end

local function hook_write(name, addr, tag, dom, filter)
    local guid = try1(event.on_bus_write, write_cb(tag, dom, filter), addr, name, dom)
    if guid ~= nil and guid ~= "00000000-0000-0000-0000-000000000000" and guid ~= "" then
        HOOK_OK = HOOK_OK + 1
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 写钩子注册失败: " .. name)
    end
end

local function hook_read(name, addr, tag, dom)
    local guid = try1(event.on_bus_read, read_cb(tag, dom), addr, name, dom)
    if guid ~= nil and guid ~= "00000000-0000-0000-0000-000000000000" and guid ~= "" then
        HOOK_OK = HOOK_OK + 1
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 读钩子注册失败: " .. name)
    end
end

local function hook_exec(name, addr, dom)
    local guid = try1(event.on_bus_exec, exec_cb(dom), addr, name, dom)
    if guid ~= nil and guid ~= "00000000-0000-0000-0000-000000000000" and guid ~= "" then
        HOOK_OK = HOOK_OK + 1
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 执行钩子注册失败: " .. name)
    end
end

local WILD_ACTIVE, STRUCT_ACTIVE = false, false

local function install_hooks()
    hook_write("md_w_breq", 0xA11100, "W_BREQ", MAIN)
    hook_read ("md_r_breq", 0xA11100, "R_BREQ", MAIN)
    hook_write("md_w_zres", 0xA11200, "W_ZRES", MAIN)
    hook_read ("md_r_zres", 0xA11200, "R_ZRES", MAIN)
    hook_write("md_w_mbox1", 0xA01F2A, "W_MBOX", MAIN)
    hook_write("md_w_mbox2", 0xA01F2B, "W_MBOX", MAIN)
    hook_read ("md_r_mbox1", 0xA01F2A, "R_MBOX", MAIN)
    hook_read ("md_r_mbox2", 0xA01F2B, "R_MBOX", MAIN)
    hook_write("md_w_510", 0xFFF510, "W_51x", MAIN)
    hook_write("md_w_511", 0xFFF511, "W_51x", MAIN)
    hook_write("md_w_512", 0xFFF512, "W_51x", MAIN)
    hook_write("md_w_513", 0xFFF513, "W_51x", MAIN)
    hook_write("md_w_563", 0xFFF563, "W_563", MAIN)
    hook_write("md_w_807", 0xFFF807, "W_807", MAIN)
    for _, ea in ipairs(EXEC_ADDRS) do
        hook_exec("md_exec_" .. string.format("%X", ea), ea, MAIN)
    end
    -- v4 扩区 (Q1-Q4): $F500-$FAFF(任务/分支/通道块) + $F300-$F3FF + $E000-$E2FF + $D400-$D5FF
    local struct_filter = function(a)
        return (a >= 0xFFF500 and a <= 0xFFFAFF) or
               (a >= 0xFFF300 and a <= 0xFFF3FF) or
               (a >= 0xFFE000 and a <= 0xFFE2FF) or
               (a >= 0xFFD400 and a <= 0xFFD5FF)
    end
    local guid2 = try1(event.on_bus_write, write_cb("W_STRUCT", MAIN, struct_filter),
                       nil, "md_struct_w", MAIN)
    if guid2 ~= nil and guid2 ~= "00000000-0000-0000-0000-000000000000" and guid2 ~= "" then
        HOOK_OK = HOOK_OK + 1
        STRUCT_ACTIVE = true
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 结构区写监控注册失败 (快照仍可用)")
    end
    local filter = function(a) return a >= 0xA00000 and a <= 0xA01FFF end
    local guid = try1(event.on_bus_write, write_cb("W_A000", MAIN, filter),
                      nil, "md_wild_w", MAIN)
    if guid ~= nil and guid ~= "00000000-0000-0000-0000-000000000000" and guid ~= "" then
        HOOK_OK = HOOK_OK + 1
        WILD_ACTIVE = true
        return true
    end
    HOOK_FAIL = HOOK_FAIL + 1
    console.log("[!] 上传窗口通配写钩子注册失败 (W_A000 将缺失)")
    return false
end

local ok_install = install_hooks()
WILD_ACTIVE = WILD_ACTIVE and true or false
console.log(string.format("钩子注册: 成功 %d / 失败 %d | scope=%s | 通配上传钩子=%s",
    HOOK_OK, HOOK_FAIL, MAIN, WILD_ACTIVE and "开" or "关"))

-- ------------------------------- 关键帧快照 ----------------------------------
-- ★ 去重记录: 某路径一旦写失败只打印一次, 防止某帧后每帧刷失败导致 flood
local DUMP_FAIL_LOGGED = {}

local function dump_bin(bytes, len, path)
    local fh = io.open(path, "wb")
    if not fh then
        if not DUMP_FAIL_LOGGED[path] then
            DUMP_FAIL_LOGGED[path] = true
            console.log("[!] 快照写入失败 (只报一次): " .. path)
        end
        return false
    end
    if type(bytes) == "string" then
        fh:write(bytes:sub(1, len))
    else
        local parts = {}
        for i = 1, math.min(len, bulk_len(bytes)) do
            parts[#parts + 1] = string.char(bulk_get(bytes, i))
        end
        fh:write(table.concat(parts))
    end
    fh:close()
    files[#files + 1] = path
    return true
end

local function task_dump(f)
    -- Q1/Q4: 任务区全量 $F500-$FA50 (1360B) + 通道块
    local z = string.format("%04d", f)
    local b = bulk_read(0xFFF500, 0x550, MAIN)
    if b ~= nil then
        dump_bin(b, 0x550, OUTDIR .. "/md_diag_task_f" .. z .. ".bin")
    end
end

local function keyframe_dumps(f)
    local z = string.format("%04d", f)
    local function dump_dom(bytes, len, tag)
        if bytes ~= nil then
            dump_bin(bytes, len, OUTDIR .. "/md_diag_" .. tag .. "_f" .. z .. ".bin")
        end
    end
    dump_dom(bulk_read(0, 0x2000, Z80),        0x2000,  "z80")
    dump_dom(bulk_read(0xFF0000, 0x10000, MAIN), 0x10000, "wram")
    if hasDomain("VRAM")  then dump_dom(bulk_read(0, 0x10000, "VRAM"),  0x10000, "vram")  end
    if hasDomain("CRAM")  then dump_dom(bulk_read(0, 0x80,    "CRAM"),  0x80,    "cram")  end
    if hasDomain("VSRAM") then dump_dom(bulk_read(0, 0x80,    "VSRAM"), 0x80,    "vsram") end
    if LOG_SNAPSHOT_OK then
        console.log("[快照] f=" .. f .. " 全量已导出")
    end
end

local function regs_snapshot(f)
    local p68 = reg(R68_PC)
    local p80 = reg(R80_PC)
    if #REG_KEYS == 0 then
        EV:write(string.format("%d,REGS,%s,-,(getregisters 不可用),-,-,-,%s,%s\n",
            f, MAIN, hx(p68), hx(p80)))
        return
    end
    local parts = {}
    for _, n in ipairs(REG_KEYS) do
        parts[#parts + 1] = n .. "=" .. hx(reg(n))
    end
    EV:write(string.format("%d,REGS,%s,-,%s,-,-,-,%s,%s\n",
        f, MAIN, table.concat(parts, " "), hx(p68), hx(p80)))
end

-- ------------------------------- frame0 对齐 --------------------------------
if emu.framecount() ~= 0 then
    console.log("[提示] ROM 已运行 " .. emu.framecount() .. " 帧, 脚本将尝试 reboot 对齐 frame 0 ...")
    local ok = pcall(client.reboot_core)
    local waited = 0
    while emu.framecount() ~= 0 and waited < 600 do
        emu.frameadvance()
        waited = waited + 1
    end
    if emu.framecount() ~= 0 then
        console.log("[错误] 无法对齐 frame 0 (reboot 失败)。")
        console.log("  请手动: File → Reboot Core (或 Reload ROM) → 重新打开本脚本, 本次退出。")
        ORACLE:close(); FRAMES:close(); EV:close()
        return
    end
    console.log("[对齐] 已回到 frame 0 (等了 " .. waited .. " 帧)")
end

try1(event.onexit, function()
    pcall(function() ORACLE:flush() end)
    pcall(function() FRAMES:flush() end)
    pcall(function() EV:flush() end)
    pcall(function() ORACLE:close() end)
    pcall(function() FRAMES:close() end)
    pcall(function() EV:close() end)
    console.log("[中断] 脚本被停止, 已关闭输出文件: " .. OUTDIR)
end, "md_diag_exit")

-- ------------------------------- 主循环 -------------------------------------
local zsum_prev  = nil
local z80_prev   = nil
local zsum_rule_prev = nil

while true do
    local f = emu.framecount()

    local ready_hi = peekb(0x1F2A, Z80) or 0
    local ready_lo = peekb(0x1F2B, Z80) or 0
    local v807 = r16be(0xFFF807, MAIN) or 0
    local v512 = r16be(0xFFF512, MAIN) or 0
    local v510 = r16be(0xFFF510, MAIN) or 0
    local v563 = r16be(0xFFF563, MAIN) or 0
    local pk_breq = peekb(0xA11100, MAIN) or 0
    local pk_res  = peekb(0xA11200, MAIN) or 0

    local z80_cur = bulk_read(0, 0x2000, Z80)
    local zsum = 0
    zcount_frame = 0
    local diff_cap = (f <= BOOT_LOG_END and CAP_DIFF_BOOT) or
                     (f <= 100 and 256) or CAP_DIFF_LATE
    local diff_logged = 0
    if z80_cur ~= nil then
        local n = bulk_len(z80_cur)
        if n > 0x2000 then n = 0x2000 end
        for i = 1, n do
            local b = bulk_get(z80_cur, i)
            zsum = zsum + b
            local pv = (z80_prev ~= nil) and z80_prev[i] or nil
            if pv ~= nil and pv ~= b then
                zcount_frame = zcount_frame + 1
                if diff_logged < diff_cap then
                    diff_logged = diff_logged + 1
                    buf_event("DIFF_Z80", i - 1, pv, b, nil, b, Z80, f - 1)
                end
            end
        end
        if z80_prev == nil then
            z80_prev = {}
        end
        for i = 1, n do z80_prev[i] = bulk_get(z80_cur, i) end
        if diff_logged > 0 and zcount_frame > diff_logged then
            buf_event("DIFF_MORE", zcount_frame - diff_logged, nil, nil, nil, "-", Z80, f - 1)
        end
    else
        zsum = 0
        for i = 0, 0x1FFF do zsum = zsum + (peekb(i, Z80) or 0) end
    end

    if f % 10 == 0 or zsum_rule_prev == nil then
        zsum_rule_prev = zsum
    end

    local p68 = reg(R68_PC)
    local p80 = reg(R80_PC)

    -- v3 基础观测
    local v500 = r16be(0xFFF500, MAIN) or 0
    local v50E = peekb(0xFFF50E, MAIN) or 0
    local v50F = peekb(0xFFF50F, MAIN) or 0
    local v514 = r16be(0xFFF514, MAIN) or 0
    local v518 = r16be(0xFFF518, MAIN) or 0
    local v52E = r16be(0xFFF52E, MAIN) or 0
    local v530 = r16be(0xFFF530, MAIN) or 0
    local v540 = r16be(0xFFF540, MAIN) or 0
    local v54E = peekb(0xFFF54E, MAIN) or 0
    local v552 = r16be(0xFFF552, MAIN) or 0
    local v554 = r16be(0xFFF554, MAIN) or 0
    local v55A = peekb(0xFFF55A, MAIN) or 0
    local v55B = peekb(0xFFF55B, MAIN) or 0
    local v560 = r16be(0xFFF560, MAIN) or 0
    local v562 = peekb(0xFFF562, MAIN) or 0
    local s700 = {}
    for i = 0, 15 do
        s700[#s700 + 1] = string.format("%02X", peekb(0xFFF700 + i, MAIN) or 0)
    end
    local s700hex = table.concat(s700)
    -- v4 扩展观测: 分支状态机 + 任务块字段
    local v532 = r16be(0xFFF532, MAIN) or 0
    local v534 = r16be(0xFFF534, MAIN) or 0
    local v542 = r16be(0xFFF542, MAIN) or 0
    local v544 = r16be(0xFFF544, MAIN) or 0
    local v566 = r16be(0xFFF566, MAIN) or 0
    local v568 = r16be(0xFFF568, MAIN) or 0
    local v578 = r16be(0xFFF578, MAIN) or 0
    local v57A = r16be(0xFFF57A, MAIN) or 0
    local v57C = r16be(0xFFF57C, MAIN) or 0
    local v57E = r16be(0xFFF57E, MAIN) or 0
    local v582 = r16be(0xFFF582, MAIN) or 0
    local v584 = r16be(0xFFF584, MAIN) or 0
    local v586 = r16be(0xFFF586, MAIN) or 0
    local v588 = r16be(0xFFF588, MAIN) or 0

    ORACLE:write(string.format("%d,%d,%d,%d,%d,%d,%s,\n",
        f, ready_hi * 256 + ready_lo, v807, v512, v510, v563, tostring(zsum_rule_prev)))

    -- ★ v4 修复: 格式说明符 45 个 ⇔ 参数 45 个
    --   * v55B / v562 为单字节 → %02X
    --   * v560 为 16-bit → %04X
    --   * f700_head16 (s700hex) 为字符串 → %s
    FRAMES:write(string.format(
        "%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%s,%s,%d,%d," ..
        "%04X,%02X,%02X,%04X,%04X,%04X,%04X,%04X,%02X,%04X," ..
        "%02X,%02X,%02X,%04X,%02X,%s," ..
        "%04X,%04X,%04X,%04X,%04X,%04X,%04X,%04X,%04X,%04X,%04X,%04X,%04X,%04X\n",
        f, ready_hi * 256 + ready_lo, ready_hi, ready_lo,
        v807, v512, v510, v563, zsum_rule_prev,
        pk_breq, pk_res, hx(p68), hx(p80), zcount_frame, stat.total,
        v500, v50E, v50F, v514, v518, v52E, v530, v540, v54E,
        v552, v554, v55A, v55B, v560, v562, s700hex,
        v532, v534, v542, v544, v566, v568, v578, v57A, v57C, v57E, v582, v584, v586, v588))

    flush_events(p68, p80)

    if f % REG_EVERY == 0 then regs_snapshot(f) end

    if f == 1200 and STRUCT_ACTIVE then
        local okun2 = try1(event.unregisterbyname, "md_struct_w")
        STRUCT_ACTIVE = false
        console.log("[窗口] f=" .. f .. " 结构区写监控已注销 (省时)")
    end

    if f == BOOT_LOG_END and WILD_ACTIVE then
        local okun = try1(event.unregisterbyname, "md_wild_w")
        WILD_ACTIVE = false
        console.log("[窗口] f=" .. f .. " 上传窗口结束, 通配写钩子已注销")
    end

    if TASK_DUMP_FRAMES[f] then task_dump(f) end
    if WRAM_DUMP_FRAMES[f] then keyframe_dumps(f) end

    -- ★ 状态报告间隔由 300 提升到 STATUS_EVERY(=600), 降低 Console 输出
    if f % STATUS_EVERY == 0 then
        console.log(string.format(
            "f=%d ready=%04X 512=%04X 510=%04X 563=%04X sum=%d m68kPC=%s z80PC=%s z80diff=%d ev=%d",
            f, ready_hi * 256 + ready_lo, v512, v510, v563, zsum_rule_prev,
            hx(p68), hx(p80), zcount_frame, stat.total))
    end

    ORACLE:flush(); FRAMES:flush(); EV:flush()

    if f >= STOP_FRAME then
        console.log("==================================================")
        console.log("[完成] 跑满 " .. (STOP_FRAME + 1) .. " 行 (f=0.." .. STOP_FRAME .. "), 输出目录:")
        console.log("  " .. OUTDIR)
        -- 文件数可能很大, 只打印 CSV 和摘要 (避免 Console 输出爆炸)
        console.log("  - " .. ORACLE_PATH)
        console.log("  - " .. FRAMES_PATH)
        console.log("  - " .. EVENTS_PATH)
        console.log("  - md_diag_task_f*.bin / md_diag_z80_f*.bin / md_diag_wram_f*.bin / md_diag_vram_f*.bin / md_diag_cram_f*.bin / md_diag_vsram_f*.bin  (共 "
            .. #files .. " 个文件已写出)")
        console.log(string.format("钩子: 成功=%d 失败=%d | 触发总数=%d 落盘事件=%d",
            HOOK_OK, HOOK_FAIL, stat.total, stat.logged))
        if HOOK_OK == 0 then
            console.log("[警告] 本核心/版本未注册上任何内存钩子, 事件日志只剩 DIFF_Z80/REGS/INFO。")
        end
        console.log("[下一步] 把输出目录里全部 md_diag_* 文件打包发回给 AI")
        ORACLE:close(); FRAMES:close(); EV:close()
        return
    end

    READ_CAPS = {}
    WR_CAPS = {}
    emu.frameadvance()
end
