-- ============================================================================
-- bizhawk_p8_tick_body_v6.lua  (P8 · 任务状态机 / low_ram / PC 归因版 v6.0)
-- 适用环境: BizHawk 2.11.1 (NLua) + Genesis Plus GX (gpgx64) 核心
--           ROM: md_yuyusfws.BIN (NTSC, MAME_YM2612)
-- 前序(P8 引擎侧已定位, 本脚本用于 GPGX 侧钉死 tick 体机制):
--   · 装配命令 $F512=2 的写者 = 任务状态机 $44AC（slot0, fn=$44AC,
--     param=$0040, state 字 $8006 每 tick +2, 14 态跳表 @ $44E0）。
--     state0: F512=2 + $FF18→$FF1C 命令交接 + $A097=1;
--     state2: $A060(Z80 模式邮箱)设置 + $216F0 模式派发 + 通道配置
--             拷贝($27FF68→$E080, 0x40 词) + $48D4/$48FA;
--     $44B8-44CC: OR($F798..$F79B) bit7 → 状态快进 26（GPGX 的
--             $F7D1=0x80 与本检查的关系待本脚本证实）。
--   · GPGX 装配 tick 体 ≥231 行 vs 引擎 31 行（~80-90k 周期缺口）。
--     引擎侧 tick 体无 VDP 写、无自旋环；缺口主体 = GPGX 侧任务
--     状态机 / Z80 模式处理 / 某种等待 —— 本脚本以 PC 归因定位。
-- 目标 (全部要):
--   Q6 任务表快照: WRAM $FF8000-$FF9FFF (8KB, $8000.W 符号扩展任务表)
--      在 f9(boot F7D1 置位帧)/740/742-747/750/800 导出 bin。
--      引擎侧对照: slot0 fn=$0044AC param=$0040 state 逐 tick +2。
--   Q7 PC 归因写事件: $F50E/F50F/F500/F501/F510/F511/F512/F516/F517/
--      F807/F54E/F54F/F57C-F57F/F7D0/F7D1/F798-F79B/F80A-F80D 写事件
--      全部带 (frame, addr, value, PC) —— 钉死 $F7D1=0x80 的 GPGX 写者
--      (引擎侧 f2 写 0 后恒 0, 无 bit7 写者)。
--   Q8 $A060 模式邮箱: 68k 侧读/写钩子($A00060) —— 模式派发路径。
--   Q9 VDP 口访问: $C00000/$C00002/$C00004/$C00006 写 + $C00004 读
--      (HV/状态轮询探测), 窗口帧 735-765 逐事件带 PC; 全程仅计数。
--   Q10 逐帧 VDP 计数: data_w / ctrl_w 每帧计数(boot 期 FIFO/DMA
--      费率标定用, 引擎侧 vdp.stat 对照)。
--   Q11 oracle 六列延续(v4/v5 口径, 含 ready/512/510/807/563/z80ram)。
-- 已知局限 (承 v5): GPGX 写事件 addr 列奇地址会缺字/错位; 分析以
--   快照列为准; PC 列若 getregisters 在回调内不可用则记录 "-"。
--
-- 用法 (与 v4/v5 相同):
--   1) 只挂这一个 Lua 脚本; 运行中不要暂停/帧步进/拖动进度条
--   2) BizHawk 打开 ROM (gpgx64 核心, NTSC, MAME_YM2612) → Lua Console → Open Script
--   3) 若 framecount 已非 0, 脚本自动 client.reboot_core() 对齐 frame 0
--   4) 跑满 1801 行 (f=0..1800) 自动停止, 约 3-6 分钟
--   5) 结束后把输出目录里所有 md_diag_v6_* 文件打包发回
-- ============================================================================

-- ------------------------------- 配置区 ------------------------------------
local OUT_DIR_OVERRIDE = "/home/evan/Documents/md-recomp/dump"
local STOP_FRAME       = 1800
local CAP_EVENTS_FRAME = 400       -- 事件帧上限( widened: 窗口期 VDP 口事件密集)
local REG_EVERY        = 100
local VDP_WINDOW       = {735, 765}   -- VDP 口逐事件记录窗口
local LOWRAM_FRAMES    = {[9]=1,[740]=1,[742]=1,[743]=1,[744]=1,[745]=1,[746]=1,[747]=1,[750]=1,[800]=1}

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
    cands[#cands + 1] = "/tmp/md_diag_v6"
    for _, d in ipairs(cands) do
        local ok = pcall(function()
            local f = io.open(d .. "/.probe_v6", "w")
            if f then f:close() os.remove(d .. "/.probe_v6") end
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

-- 事件回调内的 PC 归因（pcall 保护; 失败记 "-"）
local function cur_pc68()
    if R68_PC == nil then return "-" end
    local ok, v = pcall(reg, R68_PC)
    if ok and v ~= nil then return string.format("%06X", v) end
    return "-"
end

-- ------------------------------- 输出文件 ----------------------------------
local OUTDIR = pick_outdir()
if not OUTDIR then
    console.log("[错误] 找不到可写目录。请把 OUT_DIR_OVERRIDE 改成已存在的绝对路径。")
    return
end
console.log("[输出] 实际写入目录 = " .. OUTDIR)

local FRAMES_PATH = OUTDIR .. "/md_diag_v6_frames.csv"
local EVENTS_PATH = OUTDIR .. "/md_diag_v6_events.csv"
local ORACLE_PATH = OUTDIR .. "/md_diag_v6_oracle.csv"

local FRAMES = io.open(FRAMES_PATH, "w")
local EV     = io.open(EVENTS_PATH, "w")
local ORACLE = io.open(ORACLE_PATH, "w")
if not FRAMES or not EV or not ORACLE then
    console.log("[错误] 输出文件创建失败: " .. OUTDIR)
    return
end

-- 双采样帧列 + Q10 VDP 计数列
FRAMES:write("frame,phase,f50e,f50f,f500,f516,f807,f512,f510,f552,f54e,f54f,f7d0,f7d1,f798,f80a,ready_1f2a,z1ffe,a11100_peek,a11200_peek,vdp_data_w,vdp_ctrl_w\n")
EV:write("frame,kind,dom,addr,value,pc\n")
ORACLE:write("frame,ready_1f2a,ram_fff807,ram_fff512,ram_fff510,ram_fff563,z80ram_sum,z80_dirty\n")

do
    local ver = sv(try1(client.getversion)):gsub(",", ";")
    local rname = sv(try1(gameinfo.getromname)):gsub(",", ";")
    EV:write(string.format("0,INFO,-,-,ver=%s rom=%s pc_key=%s,-\n", ver, rname, sv(R68_PC)))
    console.log(string.format("BizHawk=%s ROM=%s | 输出目录=%s | PC键=%s", ver, rname, OUTDIR, sv(R68_PC)))
end

if emu.framecount() ~= 0 then
    console.log("[对齐] framecount ~= 0, reboot core ...")
    pcall(client.reboot_core)
    while emu.framecount() ~= 0 do emu.frameadvance() end
end

-- ------------------------------- 事件缓冲 ----------------------------------
local stat = { total = 0, logged = 0 }
local evbuf = {}
local ev_cnt_frame = 0
local ev_cap_frame = -1

local function buf_event(kind, addr, val, pc)
    if g_done then return end
    stat.total = stat.total + 1
    local f = emu.framecount()
    if f ~= ev_cap_frame then ev_cap_frame = f; ev_cnt_frame = 0 end
    if ev_cnt_frame >= CAP_EVENTS_FRAME then return end
    ev_cnt_frame = ev_cnt_frame + 1
    stat.logged = stat.logged + 1
    evbuf[#evbuf + 1] = string.format("%d,%s,%s,%04X,%02X,%s\n", f, kind, "MAIN", addr, val, pc or "-")
end

local function flush_events()
    if #evbuf == 0 then return end
    if EV == nil then return end
    for i = 1, #evbuf do
        pcall(EV.write, EV, evbuf[i])
    end
    evbuf = {}
end

-- ------------------------------- 写钩子 ------------------------------------
local HOOK_OK, HOOK_FAIL = 0, 0
local hook_guids = {}
-- Q10 计数器（累计值; 分析取行间差分）—— 必须在钩子闭包之前声明
local n_data_w = 0
local n_ctrl_w = 0

-- 写钩子（gated=true 时仅窗口帧内逐事件记录；计数器回调不限）
local function hook_write(name, addr, gated)
    local ok, guid = pcall(event.on_bus_write, function(a, val)
        if g_done then return end
        -- Q10 计数器：不限窗口，全程累加（分析时按行间差分）
        if name == "W_C00000" or name == "W_C00002" then n_data_w = n_data_w + 1 end
        if name == "W_C00004" or name == "W_C00006" then n_ctrl_w = n_ctrl_w + 1 end
        if gated then
            local f = emu.framecount()
            if f < VDP_WINDOW[1] or f > VDP_WINDOW[2] then return end
        end
        buf_event(name, a, val, cur_pc68())
    end, addr, name, MAIN)
    if ok and guid and guid ~= "" and guid ~= "00000000-0000-0000-0000-000000000000" then
        HOOK_OK = HOOK_OK + 1
        hook_guids[#hook_guids + 1] = guid
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 写钩子注册失败: " .. name .. " err=" .. tostring(guid))
    end
end

-- 读钩子（Q9: $C00004 HV/状态轮询探测; Q8: $A060 模式邮箱读）
local function hook_read(name, addr, gated)
    local ok, guid = pcall(event.on_bus_read, function(a)
        if g_done then return end
        if gated then
            local f = emu.framecount()
            if f < VDP_WINDOW[1] or f > VDP_WINDOW[2] then return end
        end
        buf_event(name, a, 0, cur_pc68())
    end, addr, name, MAIN)
    if ok and guid and guid ~= "" and guid ~= "00000000-0000-0000-0000-000000000000" then
        HOOK_OK = HOOK_OK + 1
        hook_guids[#hook_guids + 1] = guid
    else
        HOOK_FAIL = HOOK_FAIL + 1
        console.log("[!] 读钩子注册失败: " .. name .. " err=" .. tostring(guid))
    end
end

-- Q7: 命令链 + 装配 + Z80 应答 + F7xx 音频状态块
hook_write("W_F50E", 0xFFF50E)
hook_write("W_F50F", 0xFFF50F)
hook_write("W_F500", 0xFFF500)
hook_write("W_F501", 0xFFF501)
hook_write("W_F510", 0xFFF510)
hook_write("W_F511", 0xFFF511)
hook_write("W_F512", 0xFFF512)
hook_write("W_F516", 0xFFF516)
hook_write("W_F517", 0xFFF517)
hook_write("W_F807", 0xFFF807)
hook_write("W_F54E", 0xFFF54E)
hook_write("W_F54F", 0xFFF54F)
hook_write("W_F57C", 0xFFF57C)
hook_write("W_F57E", 0xFFF57E)
hook_write("W_F7D0", 0xFFF7D0)
hook_write("W_F7D1", 0xFFF7D1)
hook_write("W_F798", 0xFFF798)
hook_write("W_F799", 0xFFF799)
hook_write("W_F79A", 0xFFF79A)
hook_write("W_F79B", 0xFFF79B)
hook_write("W_F80A", 0xFFF80A)
hook_write("W_F80B", 0xFFF80B)
hook_write("W_F80C", 0xFFF80C)
hook_write("W_F80D", 0xFFF80D)
-- Q8: Z80 模式邮箱（68k 视角 $A00060）
hook_write("W_A060", 0xA00060)
hook_read("R_A060", 0xA00060, false)
-- Q9: VDP 口（窗口帧内逐事件, 全程走计数器）
hook_write("W_C00000", 0xC00000, true)
hook_write("W_C00002", 0xC00002, true)
hook_write("W_C00004", 0xC00004, true)
hook_write("W_C00006", 0xC00006, true)
hook_read("R_C00004", 0xC00004, true)
hook_read("R_C00006", 0xC00006, true)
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
    local v54e = peekb(0xFFF54E, MAIN) or 0
    local v54f = peekb(0xFFF54F, MAIN) or 0
    local v7d0 = peekb(0xFFF7D0, MAIN) or 0
    local v7d1 = peekb(0xFFF7D1, MAIN) or 0
    local v798 = peekb(0xFFF798, MAIN) or 0
    local v80a = peekb(0xFFF80A, MAIN) or 0
    local rhi  = peekb(0x1F2A, Z80) or 0
    local rlo  = peekb(0x1F2B, Z80) or 0
    local z1fe = peekb(0x1FFE, Z80) or 0
    local breq = peekb(0xA11100, MAIN) or 0
    local zres = peekb(0xA11200, MAIN) or 0
    local line = string.format(
        "%d,%s,%02X,%02X,%04X,%04X,%02X,%04X,%04X,%04X,%02X,%02X,%02X,%02X,%02X,%02X,%04X,%02X,%02X,%02X,%d,%d\n",
        f, phase, v50e, v50f, v500, v516, v807, v512, v510, v552,
        v54e, v54f, v7d0, v7d1, v798, v80a, rhi * 256 + rlo, z1fe, breq, zres,
        n_data_w, n_ctrl_w)
    pcall(FRAMES.write, FRAMES, line)
    return f
end

-- Q6: 任务表快照（WRAM $FF8000-$FF9FFF = 8KB）
local function lowram_dump(f)
    local z = string.format("%04d", f)
    local path = OUTDIR .. "/md_diag_v6_lowram_f" .. z .. ".bin"
    local ok = pcall(function()
        local fh = io.open(path, "wb")
        if not fh then return end
        local parts = {}
        for i = 0, 0x1FFF do
            parts[#parts + 1] = string.char(peekb(0xFF8000 + i, MAIN) or 0)
        end
        fh:write(table.concat(parts))
        fh:close()
    end)
    console.log(ok and ("[Q6] lowram dump f" .. z) or ("[!] lowram dump 失败 f" .. z))
end

-- Q1: VS = 帧界(onframestart)采样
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
    end, "md_v6_vs")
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

    -- VDP 口计数（累计值直接入行，分析取行间差分）
    -- VE = 主循环顶(上一帧 frameadvance 返回后)采样
    local fr = sample_row("VE")

    -- oracle 六列 (v4/v5 口径)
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

    -- Q6: 任务表快照帧
    if LOWRAM_FRAMES[f] then lowram_dump(f) end

    flush_events()

    if f % REG_EVERY == 0 then
        local p68 = R68_PC and reg(R68_PC) or nil
        local p80 = R80_PC and reg(R80_PC) or nil
        EV:write(string.format("%d,REGS,-,-,m68k=%s,z80=%s,-\n", f, hx(p68), hx(p80)))
    end

    if f % 600 == 0 then
        console.log(string.format("f=%d ready=%04X 512=%04X 510=%04X 563=%04X sum=%d dw=%d cw=%d ev=%d",
            fr, ready_hi * 256 + ready_lo, v512, v510, v563, zsum_rule_prev, n_data_w, n_ctrl_w, stat.logged))
    end

    FRAMES:flush(); EV:flush(); ORACLE:flush()

    if f >= STOP_FRAME then
        g_done = true
        if vs_guid then pcall(event.unregisterbyid, vs_guid) end
        for _, g in ipairs(hook_guids) do pcall(event.unregisterbyid, g) end

        flush_events()
        pcall(FRAMES.flush, FRAMES); pcall(EV.flush, EV); pcall(ORACLE.flush, ORACLE)

        console.log("==================================================")
        console.log("[完成] 跑满 " .. (STOP_FRAME + 1) .. " 行 (f=0.." .. STOP_FRAME .. "), 输出目录: " .. OUTDIR)
        console.log("  - " .. FRAMES_PATH)
        console.log("  - " .. EVENTS_PATH)
        console.log("  - " .. ORACLE_PATH)
        console.log("  - md_diag_v6_lowram_f*.bin (" .. tostring(LOWRAM_FRAMES and "见配置") .. ")")
        console.log(string.format("[统计] 事件 总=%d 记录=%d 钩子 成功=%d 失败=%d",
            stat.total, stat.logged, HOOK_OK, HOOK_FAIL))
        console.log("[下一步] 把输出目录里全部 md_diag_v6_* 文件打包发回给 AI")
        FRAMES:close(); EV:close(); ORACLE:close()
        return
    end

    emu.frameadvance()
end
