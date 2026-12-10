-- ============================================================================
-- bizhawk_p2_diag_dump_v2.lua  (P2 Case B 三方对质 · 诊断版 v2)
-- 适用环境: BizHawk 2.11.1 (NLua) + Genesis Plus GX (gpgx64) 核心
--           YM2612 = MAME_YM2612, REGION = japan_NTSC
-- ROM     : md_yuyusfws.BIN
--
-- v2 变更 (v1 在 2.11.1 上启动即报 "[错误] 读不到内存域" 的根因与修复):
--   [根因] BizHawk 2.9+ 的 Lua 已换成 NLua, C# 函数代理不再是 Lua 原生 function,
--          v1 的 pcallv() 里 `type(fn) ~= "function"` 把 memory.getmemorydomainlist
--          误判为不可调用, 返回 nil → 空表 → 误报 "读不到内存域"。
--   [修复] 全部调用改为直接 pcall, 不再做任何 type 检查。
--   [修复] memory.getmemorydomainlist() 在 2.11.1 返回 0 起始索引的表,
--          ipairs 会漏掉下标 0 → 改用 pairs + 逐名探测兜底。
--   [重写] v1 用的 memory.registerwrite/registerread/registerexec 在 2.11.1 已删除。
--          2.11.1 的内存钩子 API 是 (签名已按 2.11.1 源码核实):
--              event.on_bus_write(cb, addr, name, scope)
--              event.on_bus_read (cb, addr, name, scope)   -- addr=nil 表示全通配
--              event.on_bus_exec (cb, addr, name, scope)
--              event.unregisterbyname(name)
--          gpgx64 核心唯一支持的 scope 是 "M68K BUS"; 回调参数 (addr, val, flags)。
--   [重写] emu.getRegisterValue("68K","PC") 已删除 → emu.getregister("M68K PC"),
--          寄存器全名清单用 emu.getregisters() 的键 (M68K PC / Z80 pc ...)。
--   [重写] client.reloadrom 已删除 → client.reboot_core()。
--   [增强] Z80 RAM 每帧做字节级 diff (DIFF_Z80 事件) —— Z80 自身写 RAM 不经过
--          68K 总线, 钩子看不见, 只有 diff 能抓到 (Q2/Q3 的关键证据)。
--   [增强] 大块内存读取用 memory.read_bytes_as_binary_string / read_bytes_as_array
--          (v1 的 readrange 在 2.11.1 不存在; 逐字节 peekb 循环也快得多)。
--
-- 用法 (务必严格照做, 否则行号与 md 侧不对齐):
--   1) 只挂这一个 Lua 脚本, 不要同时挂其他脚本; 运行中不要暂停/帧步进/拖动进度条
--   2) BizHawk 打开 ROM (gpgx64 核心, NTSC, MAME_YM2612) → Lua Console → Open Script
--   3) 若 framecount 已非 0, 脚本自动 client.reboot_core() 对齐 frame 0;
--      自动失败时请手动 File→Reboot Core (或 Reload ROM) 后重开脚本
--   4) 跑满 1801 行 (f=0..1800, 与 md 侧 1801 行完全对齐) 自动停止, 约 1-3 分钟
--   5) 结束后把输出目录里所有 md_diag_* 文件打包发回
--
-- 事件行 frame=F 的语义: 该事件发生在"行 F 快照之后、行 F+1 快照之前"的那一帧模拟内。
-- 行 f 快照 = 第 f 帧帧界 (V-int 行末) 状态, 与 md-recomp-p2-verify.md §7.2 对齐。
--
-- 输出文件 (目录自动探测: Windows %USERPROFILE%\Documents / Linux $HOME/Documents /
--           当前目录; 可用 OUT_DIR_OVERRIDE 强制指定):
--   md_diag_oracle.csv   : 与旧版 8 列格式逐字兼容 (可直接与 md_oracle_dump.csv diff)
--   md_diag_frames.csv   : 逐帧诊断快照 (含 ready 单字节、总线端口 peek、双 CPU PC、
--                          本帧 Z80 RAM 变化字节数、钩子计数)
--   md_diag_events.csv   : 断点事件日志 (核心产出)
--                          kind: W_BREQ/R_BREQ/W_ZRES/R_ZRES/W_MBOX/R_MBOX/W_51x/
--                                W_563/W_807/W_A000(上传窗口通配)/EXEC/DIFF_Z80/
--                                DIFF_MORE/INFO/REGS
--   md_diag_*.bin        : 关键帧内存快照
--
-- 已知局限 (BizHawk 2.11.1 Lua 能力边界, 非脚本问题):
--   L1  事件行的 pc68 是"帧界 68K PC", 不是写入指令自身的 PC —— NLua 回调内取
--       寄存器有风险, 脚本统一在帧界采样。写入者身份靠"帧内事件+帧界 PC+例程
--       地址 EXEC 断点"三方交叉推断。
--   L2  Z80 侧对自身 RAM 的写不经过 M68K BUS scope, 钩子不可见; 用 DIFF_Z80 的
--       帧级 diff 兜底 (帧内时序不可见, 但"哪帧哪些字节变了"完整)。
--   L3  YM2612/PSG 内部状态在 2.11.1 的 Lua 中无任何 API, 音频一致性仍需用
--       wav 录音对比等手段另行验证。
-- ============================================================================

-- ------------------------------- 配置区 ------------------------------------
local OUT_DIR_OVERRIDE = ""        -- 例: "C:/md_diag" 或 "/home/evan/md_diag"; 留空 = 自动探测
local STOP_FRAME       = 1800      -- 写完行 1800 后停止 (行 0..1800 共 1801 行, 与 md 侧对齐)
local BOOT_LOG_END     = 12        -- f<=12: 68K 对 0xA00000-0xA01FFF 的写逐条记录 (上传窗口)
local REG_EVERY        = 100       -- 每 100 帧记录一次 68K+Z80 全寄存器快照
local DUMP_FRAMES = {              -- 关键帧: 全量二进制快照
    [10]  = true,                  -- 上传完成 (Q2)
    [745] = true,                  -- $FFF510=4 首现 + $1F2A=0x4000 首脉冲 (Q5)
    [749] = true,                  -- sum 持续变化起点前夜
    [750] = true,                  -- Z80 驱动持续执行起点 (分析报告 §3)
    [1799] = true,
    [1800] = true,                 -- 末帧
}
local EXEC_ADDRS = { 0x38AA6, 0x38AC2 }   -- 上传例程入口 (执行断点, 附项)

local MAIN = "M68K BUS"            -- 68k 全长总线视角 (16MB), WRAM 位于 0xFF0000+
local Z80  = "Z80 RAM"             -- Z80 域内 8KB RAM, 邮箱 $1F2A 即 68K 视角 $A01F2A

-- 事件行数上限 (防失控; 达到上限后本帧剩余事件只计总数)
local CAP_DIFF_BOOT = 1024         -- f<=12 每帧 DIFF_Z80 行数上限
local CAP_DIFF_LATE = 64           -- f>100  每帧 DIFF_Z80 行数上限
local CAP_READ      = 16           -- 每帧每个"读"类钩子的落盘行数上限 (计数不受限)

-- ------------------------------- 工具函数 ----------------------------------
-- 2.11.1 的 C# 函数代理不要用 type() 检查 (NLua 下不是 "function"), 直接 pcall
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

-- 自己的 Lua 读取是"窥视" (peek), 不是总线周期, 不应触发读钩子/污染事件统计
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

-- 大块读取: 兼容 read_bytes_as_binary_string 返回字符串 (NLua 会把 byte[] 转字符串)
-- 与 read_bytes_as_array 返回 1 起始索引表两种形态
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

local function reg(name)               -- emu.getregister(name) -> 整数或 nil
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

local function pick_outdir()
    if OUT_DIR_OVERRIDE ~= "" then
        if dir_writable(OUT_DIR_OVERRIDE) then return trim_slash(OUT_DIR_OVERRIDE) end
        console.log("[!] OUT_DIR_OVERRIDE 不可写, 回退自动探测: " .. OUT_DIR_OVERRIDE)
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

-- ------------------------------- 启动自检 ----------------------------------
-- 域名收集: pairs 兼容 0 起始索引; 探测兜底; 当前域名兜底。任何一步失败都不致命。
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
    -- 注意: getmemorydomainsize 对不存在的域名会返回"当前域大小"(非 nil),
    -- 不能用来探测存在性; 必须用真实读取验证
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
    console.log("  如果上面明明有 '" .. MAIN .. "'/'" .. Z80 .. "' 却报错, 请把本输出发回给 AI。")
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
    console.log("[错误] 找不到可写目录, 请在脚本头部 OUT_DIR_OVERRIDE 填一个绝对路径后重试")
    return
end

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
FRAMES:write("frame,ready_1f2a,ready_hi,ready_lo,ram_fff807,ram_fff512,ram_fff510,ram_fff563," ..
             "z80ram_sum,a11100_peek,a11200_peek,m68k_pc,z80_pc,z80_writes,hook_total\n")
EV:write("frame,kind,dom,addr,arg1,arg2,arg3,cur,pc68,z80pc\n")

local files = { ORACLE_PATH, FRAMES_PATH, EVENTS_PATH }

-- 环境信息行 (进入事件日志, 供报告引用)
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
-- 钩子回调触发在帧内; 事件先缓冲, 帧界统一落盘并带上当帧帧界 PC (见局限 L1)
local stat = { total = 0, logged = 0 }
local evbuf = {}
local zcount_frame = 0             -- 本帧 Z80 RAM 发生变化的字节数 (diff 口径)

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
-- 2.11.1 API: event.on_bus_write/read/exec(回调, 单地址, 名字, scope)
-- gpgx64 只支持 scope="M68K BUS"; 回调参数 (addr, val, flags); 不返回值=不改总线数据
local HOOK_OK, HOOK_FAIL = 0, 0

local READ_CAPS = {}               -- tag -> 本帧已落盘的读事件数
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
        console.log("[!] 写钩子注册失败: " .. name .. " (核心不支持内存回调?)")
    end
end

local function hook_read(name, addr, tag, dom)
    local guid = try1(event.on_bus_read, read_cb(tag, dom), addr, name, dom)
    if guid ~= nil and guid ~= "00000000-0000-0000-0000-000000000000" and guid ~= "" then
        HOOK_OK = HOOK_OK + 1
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 读钩子注册失败: " .. name .. " (核心不支持内存回调?)")
    end
end

local function hook_exec(name, addr, dom)
    local guid = try1(event.on_bus_exec, exec_cb(dom), addr, name, dom)
    if guid ~= nil and guid ~= "00000000-0000-0000-0000-000000000000" and guid ~= "" then
        HOOK_OK = HOOK_OK + 1
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 执行钩子注册失败: " .. name .. " (核心不支持 exec 回调, 仅此项缺失可忽略)")
    end
end

local function install_hooks()
    -- 常驻单地址钩子 (68K 总线视角, 事件名沿用 v1 便于分析脚本复用)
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
    -- 上传窗口通配写钩子 (f<=12 记 0xA00000-0xA01FFF 全部 68K 写; f=12 末注销)
    local filter = function(a) return a >= 0xA00000 and a <= 0xA01FFF end
    local guid = try1(event.on_bus_write, write_cb("W_A000", MAIN, filter),
                      nil, "md_wild_w", MAIN)
    if guid ~= nil and guid ~= "00000000-0000-0000-0000-000000000000" and guid ~= "" then
        HOOK_OK = HOOK_OK + 1
        return true
    end
    HOOK_FAIL = HOOK_FAIL + 1
    console.log("[!] 上传窗口通配写钩子注册失败 (W_A000 将缺失, 仍有 DIFF_Z80 兜底)")
    return false
end

local WILD_ACTIVE = install_hooks()
console.log(string.format("钩子注册: 成功 %d / 失败 %d | scope=%s | 通配上传钩子=%s",
    HOOK_OK, HOOK_FAIL, MAIN, WILD_ACTIVE and "开" or "关"))

-- ------------------------------- 关键帧快照 ----------------------------------
local function dump_bin(bytes, len, path)
    local fh = io.open(path, "wb")
    if not fh then
        console.log("[!] 快照写入失败: " .. path)
        return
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
end

local function keyframe_dumps(f)
    local z = string.format("%04d", f)
    local ok_any = false
    local function dump_dom(bytes, len, tag)
        if bytes ~= nil then
            dump_bin(bytes, len, OUTDIR .. "/md_diag_" .. tag .. "_f" .. z .. ".bin")
            ok_any = true
        end
    end
    dump_dom(bulk_read(0, 0x2000, Z80),        0x2000,  "z80")
    dump_dom(bulk_read(0xFF0000, 0x10000, MAIN), 0x10000, "wram")
    if hasDomain("VRAM")  then dump_dom(bulk_read(0, 0x10000, "VRAM"),  0x10000, "vram")  end
    if hasDomain("CRAM")  then dump_dom(bulk_read(0, 0x80,    "CRAM"),  0x80,    "cram")  end
    if hasDomain("VSRAM") then dump_dom(bulk_read(0, 0x80,    "VSRAM"), 0x80,    "vsram") end
    console.log("[快照] f=" .. f .. (ok_any and " 已导出" or " 全部读取失败 (域名或地址异常)"))
end

-- 全寄存器快照 (每 REG_EVERY 帧)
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

-- 脚本被手动停止时收尾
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
local z80_prev   = nil            -- 上一帧 Z80 RAM 全量 (表: 1..8192)
local zsum_rule_prev = nil        -- oracle 规则口径 (f%10==0 才刷新) 的携带值

while true do
    local f = emu.framecount()

    -- 行 f = 第 f 帧帧界快照 (row 0 = 上电快照)
    local ready_hi = peekb(0x1F2A, Z80) or 0
    local ready_lo = peekb(0x1F2B, Z80) or 0
    local v807 = r16be(0xFFF807, MAIN) or 0
    local v512 = r16be(0xFFF512, MAIN) or 0
    local v510 = r16be(0xFFF510, MAIN) or 0
    local v563 = r16be(0xFFF563, MAIN) or 0
    local pk_breq = peekb(0xA11100, MAIN) or 0
    local pk_res  = peekb(0xA11200, MAIN) or 0

    -- Z80 RAM 全量 + 逐字节 diff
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
-- 事件行号约定 (与 v1 完全一致): frame=F = 第 F 帧模拟内发生 (行 F 快照之后、
-- 行 F+1 快照之前)。DIFF 在帧界发现, 故标注 fc-1。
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

    -- oracle 口径: f%10==0 才把新 sum 落地, 其余帧沿用旧值 (与 md 侧规则一致)
    if f % 10 == 0 or zsum_rule_prev == nil then
        zsum_rule_prev = zsum
    end

    local p68 = reg(R68_PC)
    local p80 = reg(R80_PC)

    ORACLE:write(string.format("%d,%d,%d,%d,%d,%d,%s,\n",
        f, ready_hi * 256 + ready_lo, v807, v512, v510, v563, tostring(zsum_rule_prev)))
    FRAMES:write(string.format("%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%s,%s,%d,%d\n",
        f, ready_hi * 256 + ready_lo, ready_hi, ready_lo,
        v807, v512, v510, v563, zsum_rule_prev,
        pk_breq, pk_res, hx(p68), hx(p80), zcount_frame, stat.total))

    flush_events(p68, p80)

    if f % REG_EVERY == 0 then regs_snapshot(f) end

    if f == BOOT_LOG_END and WILD_ACTIVE then
        -- 上传窗口结束: 注销通配写钩子 (单地址钩子保留)
        local okun = try1(event.unregisterbyname, "md_wild_w")
        WILD_ACTIVE = false
        console.log("[窗口] f=" .. f .. " 上传窗口结束, 通配写钩子已注销 (" ..
            (okun == true and "ok" or "返回异常, 事件可能继续出现") .. ")")
    end

    if DUMP_FRAMES[f] then keyframe_dumps(f) end

    if f % 300 == 0 then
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
        for _, p in ipairs(files) do console.log("  - " .. p) end
        console.log(string.format("钩子: 成功=%d 失败=%d | 触发总数=%d 落盘事件=%d",
            HOOK_OK, HOOK_FAIL, stat.total, stat.logged))
        if HOOK_OK == 0 then
            console.log("[警告] 本核心/版本未注册上任何内存钩子, 事件日志只剩 DIFF_Z80/REGS/INFO。")
            console.log("  写事件请改用 BizHawk Debugger 手动断点: $A11200 / $A01F2A / $FFF510 写断点")
        end
        console.log("[下一步] 把输出目录里全部 md_diag_* 文件打包发回给 AI")
        ORACLE:close(); FRAMES:close(); EV:close()
        return
    end

    READ_CAPS = {}
    emu.frameadvance()
end
