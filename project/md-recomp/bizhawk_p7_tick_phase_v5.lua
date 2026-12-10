-- ============================================================================
-- bizhawk_p7_tick_phase_v5.lua  (P7 · 装配 tick 相位 / 命令链双采样版 v5.1)
-- 适用环境: BizHawk 2.11.1 (NLua) + Genesis Plus GX (gpgx64) 核心
--           ROM: md_yuyusfws.BIN (NTSC, MAME_YM2612)
-- 前序(P7 引擎侧已定位, 本脚本用于 GPGX 侧证实):
--   · 命令链门 = H-int#3(每帧 line~204) 的 $32D6 入口 $F50E bit7:
--       bit7=1 → $32DC 路径(发装配命令, bset bit6) —— GPGX g745 发出;
--       bit7=0 → $3314 路径($654, bit7 重置) —— 引擎 e709-e800 卡此路径。
--   · bit7 由装配帧 V-int tick 的 $2EE4(mv.b #$80,$F50E) 置位,
--     由 tick 尾部 $2F6E(clr.b $F50E) 清除。
--   · 引擎侧实测: tick 的 $3A2E 调用(装配帧 L261)→$2F6E(次帧 L36),
--     早于 H-int#3(L204) → 一次性命令丢失。
--   · GPGX 侧需证实: $2F6E 清 bit7 落在 g745 的 H-int#3 之后
--     (即 tick 全长 ≥ 242 行), 以及 $F516 光栅字 0→2→4 序列。
-- 目标 (全部要):
--   Q1 双采样钉相位: 每帧两次采样 —— VS(onframestart, 帧界) 与
--      VE(主循环顶, 上一帧 frameadvance 返回后), 分别记录 $F50E/$F50F/
--      $F500/$F516/$F807/$F512/$F510/$F552 + ready $1F2A + $A01FFE。
--   Q2 $F50E 写事件全量: 钩 $FFF50E/$FFF50F 字节写, 记 (frame,value)。
--   Q3 $F516 写事件: 钩 $FFF516/$FFF517 字节写。
--   Q4 $F500/$F501/$F807 写事件: 装配命令通道 + Z80 应答标志时序。
--   Q5 oracle 六列延续(与 v4/v3 对拍口径一致)。
-- 已知局限 (承 v4): GPGX 写事件 addr 列奇地址会缺字/错位(已实测),
--   本脚本只钩偶地址, 分析以快照列为准; 事件无 PC 列(帧界 PC 代替)。
--
-- v5.1 修复:
--   * 结束(STOP_FRAME 命中)后主动 unregister 所有事件回调, 避免
--     BizHawk 继续触发 onframestart / on_bus_write 时操作已关闭的文件
--     ("attempt to use a closed file")。
--   * 全局 g_done 标志 + 回调内 pcall 保护。
--   * 关闭前统一 flush。
--
-- 用法 (与 v4 相同):
--   1) 只挂这一个 Lua 脚本; 运行中不要暂停/帧步进/拖动进度条
--   2) BizHawk 打开 ROM (gpgx64 核心, NTSC, MAME_YM2612) → Lua Console → Open Script
--   3) 若 framecount 已非 0, 脚本自动 client.reboot_core() 对齐 frame 0
--   4) 跑满 1801 行 (f=0..1800) 自动停止, 约 3-5 分钟
--   5) 结束后把输出目录里所有 md_diag_v5_* 文件打包发回
-- ============================================================================

-- ------------------------------- 配置区 ------------------------------------
local OUT_DIR_OVERRIDE = "/home/evan/Documents/md-recomp/dump"
local STOP_FRAME       = 1800
local CAP_EVENTS_FRAME = 48       -- 每帧写事件上限(防洪泛; 命令链窗口内足够)
local REG_EVERY        = 100

-- ------------------------------- 基础工具 ----------------------------------
local g_done = false

local function sv(v) if v == nil then return "-" end return tostring(v) end
local function hx(v) if v == nil then return "-" end return string.format("%X", v) end
local function try1(fn, ...) if fn == nil then return nil end return pcall(fn, ...) end

local function pick_outdir()
    local cands = {}
    if OUT_DIR_OVERRIDE and #OUT_DIR_OVERRIDE > 0 then cands[#cands + 1] = OUT_DIR_OVERRIDE end
    local home = os.getenv("HOME") or "/tmp"
    cands[#cands + 1] = home .. "/Documents/md-recomp/dump"
    cands[#cands + 1] = "/tmp/md_diag_v5"
    for _, d in ipairs(cands) do
        local ok = pcall(function()
            local f = io.open(d .. "/.probe_v5", "w")
            if f then f:close() os.remove(d .. "/.probe_v5") end
        end)
        if ok then return d end
    end
    return nil
end

local MAIN = "M68K BUS"
local Z80  = "Z80 RAM"

local function peekb(addr, dom) return memory.read_u8(addr, dom) end
local function r16be(a, dom)
    local hi = memory.read_u8(a, dom)
    local lo = memory.read_u8(a + 1, dom)
    if hi == nil or lo == nil then return nil end
    return hi * 256 + lo
end

local function reg(name) return emu.getregister ~= nil and emu.getregister(name) or nil end
local R68_PC, R80_PC = nil, nil
do
    local ok, keys = pcall(emu.getregisters, MAIN)
    if ok and keys then
        for k, _ in pairs(keys) do
            local lk = k:lower()
            if lk == "m68k pc" then R68_PC = k elseif lk == "z80 pc" then R80_PC = k end
        end
    end
end

-- ------------------------------- 输出文件 ----------------------------------
local OUTDIR = pick_outdir()
if not OUTDIR then
    console.log("[错误] 找不到可写目录。请把 OUT_DIR_OVERRIDE 改成已存在的绝对路径。")
    return
end
console.log("[输出] 实际写入目录 = " .. OUTDIR)

local FRAMES_PATH = OUTDIR .. "/md_diag_v5_frames.csv"
local EVENTS_PATH = OUTDIR .. "/md_diag_v5_events.csv"
local ORACLE_PATH = OUTDIR .. "/md_diag_v5_oracle.csv"

local FRAMES = io.open(FRAMES_PATH, "w")
local EV     = io.open(EVENTS_PATH, "w")
local ORACLE = io.open(ORACLE_PATH, "w")
if not FRAMES or not EV or not ORACLE then
    console.log("[错误] 输出文件创建失败: " .. OUTDIR)
    return
end

-- 双采样帧列: phase VS = onframestart(帧界) / VE = 主循环顶(帧advance 后)
FRAMES:write("frame,phase,f50e,f50f,f500,f516,f807,f512,f510,f552,ready_1f2a,z1ffe,a11100_peek,a11200_peek\n")
EV:write("frame,kind,dom,addr,value,prev\n")
ORACLE:write("frame,ready_1f2a,ram_fff807,ram_fff512,ram_fff510,ram_fff563,z80ram_sum,z80_dirty\n")

do
    local ver = sv(try1(client.getversion)):gsub(",", ";")
    local rname = sv(try1(gameinfo.getromname)):gsub(",", ";")
    EV:write(string.format("0,INFO,-,-,ver=%s rom=%s fc0=%d,-\n", ver, rname, emu.framecount()))
    console.log(string.format("BizHawk=%s ROM=%s | 输出目录=%s", ver, rname, OUTDIR))
end

if emu.framecount() ~= 0 then
    console.log("[对齐] framecount ~= 0, reboot core ...")
    pcall(client.reboot_core)
    while emu.framecount() ~= 0 do emu.frameadvance() end
end

-- ------------------------------- 事件缓冲 ----------------------------------
local stat = { total = 0, logged = 0 }
local evbuf = {}
local ev_cap_frame = -1
local ev_cnt_frame = 0

local function buf_event(kind, addr, val, prev)
    if g_done then return end
    stat.total = stat.total + 1
    local f = emu.framecount()
    if f ~= ev_cap_frame then ev_cap_frame = f; ev_cnt_frame = 0 end
    if ev_cnt_frame >= CAP_EVENTS_FRAME then return end
    ev_cnt_frame = ev_cnt_frame + 1
    stat.logged = stat.logged + 1
    evbuf[#evbuf + 1] = string.format("%d,%s,%s,%04X,%02X,%s\n", f, kind, "MAIN", addr, val, sv(prev))
end

local function flush_events()
    if #evbuf == 0 or g_done == nil then
        if #evbuf == 0 then return end
    end
    if EV == nil then return end
    for i = 1, #evbuf do
        pcall(EV.write, EV, evbuf[i])
    end
    evbuf = {}
end

-- ------------------------------- 写钩子 ------------------------------------
local HOOK_OK, HOOK_FAIL = 0, 0
local hook_guids = {}

local function hook_write(name, addr)
    local ok, guid = pcall(event.on_bus_write, function(a, val, prev)
        if g_done then return end
        buf_event(name, a, val, prev)
    end, addr, name, MAIN)
    if ok and guid and guid ~= "" and guid ~= "00000000-0000-0000-0000-000000000000" then
        HOOK_OK = HOOK_OK + 1
        hook_guids[#hook_guids + 1] = guid
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 写钩子注册失败: " .. name .. " err=" .. tostring(guid))
    end
end

hook_write("W_F50E", 0xFFF50E)   -- Q2: bit7/bit6/bit0 生命周期
hook_write("W_F50F", 0xFFF50F)   -- Q2: $3074/$306E 写 1/0
hook_write("W_F500", 0xFFF500)   -- Q4: $303A=81 / $3048=00 / $2306 系
hook_write("W_F501", 0xFFF501)   -- Q4: $2306=00 / 装配期 0x80
hook_write("W_F516", 0xFFF516)   -- Q3: 光栅字高字节(0)
hook_write("W_F517", 0xFFF517)   -- Q3: 光栅字低字节(2/4)
hook_write("W_F807", 0xFFF807)   -- Q4: Z80 应答标志
hook_write("W_F510", 0xFFF510)   -- 装配标志字低字节($30D4)
hook_write("W_F511", 0xFFF511)   -- 装配标志字高字节
hook_write("W_F512", 0xFFF512)   -- VM 状态字
console.log(string.format("[钩子] 成功=%d 失败=%d", HOOK_OK, HOOK_FAIL))

-- ------------------------------- 采样器 ------------------------------------
local function sample_row(phase)
    if g_done then return emu.framecount() end
    local f = emu.framecount()
    local v50e = peekb(0xFFF50E, MAIN) or 0
    local v50f = peekb(0xFFF50F, MAIN) or 0
    local v500 = r16be(0xFFF500, MAIN) or 0
    local v516 = r16be(0xFFF516, MAIN) or 0
    local v807 = peekb(0xFFF807, MAIN) or 0
    local v512 = r16be(0xFFF512, MAIN) or 0
    local v510 = r16be(0xFFF510, MAIN) or 0
    local v552 = r16be(0xFFF552, MAIN) or 0
    local rhi  = peekb(0x1F2A, Z80) or 0
    local rlo  = peekb(0x1F2B, Z80) or 0
    local z1fe = peekb(0x1FFE, Z80) or 0
    local breq = peekb(0xA11100, MAIN) or 0
    local zres = peekb(0xA11200, MAIN) or 0
    local line = string.format("%d,%s,%02X,%02X,%04X,%04X,%02X,%04X,%04X,%04X,%04X,%02X,%02X,%02X\n",
        f, phase, v50e, v50f, v500, v516, v807, v512, v510, v552,
        rhi * 256 + rlo, z1fe, breq, zres)
    pcall(FRAMES.write, FRAMES, line)
    return f
end

-- Q1: VS = 帧界(onframestart)采样 —— GPGX 帧边界处理前
local vs_guid = nil
do
    local ok, guid = pcall(event.onframestart, function()
        if g_done then return end
        local ok2, err = pcall(function()
            local f = emu.framecount()
            if f > STOP_FRAME then return end
            sample_row("VS")
        end)
        if not ok2 then
            if not g_done then
                g_done = true
                console.log("[!] VS 采样异常, 已停用事件: " .. tostring(err))
            end
        end
    end, "md_v5_vs")
    if ok then vs_guid = guid end
end

-- ------------------------------- 主循环 ------------------------------------
local z80_prev  = nil
local zsum_rule_prev = nil

local function bulk_read(dom, len)
    local ok, t = pcall(memory.readblock, 0, len, dom)
    if ok and t ~= nil then return t end
    return nil
end
local function bulk_get(t, i)
    if type(t) == "table" then return t[i] end
    if type(t) == "string" then return t:byte(i) or 0 end
    return peekb(i - 1, Z80) or 0
end

while true do
    local f = emu.framecount()

    -- VE = 主循环顶(上一帧 frameadvance 返回后)采样
    local fr = sample_row("VE")

    -- oracle 六列 (v4 口径)
    local ready_hi = peekb(0x1F2A, Z80) or 0
    local ready_lo = peekb(0x1F2B, Z80) or 0
    local v807 = r16be(0xFFF807, MAIN) or 0
    local v512 = r16be(0xFFF512, MAIN) or 0
    local v510 = r16be(0xFFF510, MAIN) or 0
    local v563 = r16be(0xFFF563, MAIN) or 0

    local zsum = 0
    local zcount_frame = 0
    local z80_cur = bulk_read(Z80, 0x2000)
    if z80_cur ~= nil then
        local n = 0x2000
        for i = 1, n do
            local b = bulk_get(z80_cur, i)
            zsum = zsum + b
            local pv = z80_prev ~= nil and z80_prev[i] or nil
            if pv ~= nil and pv ~= b then zcount_frame = zcount_frame + 1 end
        end
        if z80_prev == nil then z80_prev = {} end
        for i = 1, n do z80_prev[i] = bulk_get(z80_cur, i) end
    else
        for i = 0, 0x1FFF do zsum = zsum + (peekb(i, Z80) or 0) end
    end
    if f % 10 == 0 or zsum_rule_prev == nil then zsum_rule_prev = zsum end

    ORACLE:write(string.format("%d,%d,%d,%d,%d,%d,%s,\n",
        f, ready_hi * 256 + ready_lo, v807, v512, v510, v563, tostring(zsum_rule_prev)))

    flush_events()

    if f % REG_EVERY == 0 then
        local p68 = R68_PC and reg(R68_PC) or nil
        local p80 = R80_PC and reg(R80_PC) or nil
        EV:write(string.format("%d,REGS,-,-,m68k=%s,z80=%s,-\n", f, hx(p68), hx(p80)))
    end

    if fr % 600 == 0 then
        console.log(string.format("f=%d ready=%04X 512=%04X 510=%04X 563=%04X sum=%d ev=%d",
            fr, ready_hi * 256 + ready_lo, v512, v510, v563, zsum_rule_prev, stat.logged))
    end

    FRAMES:flush(); EV:flush(); ORACLE:flush()

    if f >= STOP_FRAME then
        -- 先卸载所有事件回调, 避免 return 后 BizHawk 仍触发它们去写已关闭的文件
        g_done = true
        if vs_guid then pcall(event.unregisterbyid, vs_guid) end
        for _, g in ipairs(hook_guids) do pcall(event.unregisterbyid, g) end

        -- 最后一批事件 / flush
        flush_events()
        pcall(FRAMES.flush, FRAMES); pcall(EV.flush, EV); pcall(ORACLE.flush, ORACLE)

        console.log("==================================================")
        console.log("[完成] 跑满 " .. (STOP_FRAME + 1) .. " 行 (f=0.." .. STOP_FRAME .. "), 输出目录: " .. OUTDIR)
        console.log("  - " .. FRAMES_PATH)
        console.log("  - " .. EVENTS_PATH)
        console.log("  - " .. ORACLE_PATH)
        console.log(string.format("[统计] 事件 总=%d 记录=%d 钩子 成功=%d 失败=%d",
            stat.total, stat.logged, HOOK_OK, HOOK_FAIL))
        console.log("[下一步] 把输出目录里全部 md_diag_v5_* 文件打包发回给 AI")
        FRAMES:close(); EV:close(); ORACLE:close()
        return
    end

    emu.frameadvance()
end
