-- ============================================================================
-- bizhawk_p17_z80rhythm_v16.lua  (P18/P19 · HV 计数器锚定轮 v16.0)
-- 适用环境: BizHawk 2.11.1 (NLua) + Genesis Plus GX (gpgx64) 核心
--           ROM: md_yuyusfws.BIN (NTSC, MAME_YM2612)
--
-- v16 = v15.0 的超集（v12/v14/v15 全部 43 个 M68K BUS 域钩子 + Z80 侧
--   POLL 降级机制 + 逐帧快照机制全保留, 行为一致）。
--   ★ v16 相对 v15 的唯一变化 = HV 计数器锚定:
--     P18 结论: 链结构两侧完全同构(开链 ISR -> 嵌套 H-int#1 -> drain/装载
--     -> 大编程 VM -> 嵌套闭链 V-int -> 停止任务 -> $2F6E), 剩余分歧 =
--     ① 大编程逐笔节奏(引擎 ~560 vs GPGX ~537 周期/笔, +7~11 行)
--     ② 闭链 V-int 内 VM 任务表工作量(引擎 37 行 vs GPGX ~0)
--     ③ 游戏时钟漂移(音乐首帧 -3, 停链字写 -10, 播放期累计 +7 帧≈0.96%)
--     以上全部缺 GPGX 侧"行位"直接证据(v15 事件只有帧内序, 无行号)。
--     v16 = 在每个事件上记录 HV 计数器 (peek $C00008, 高字节=V 行号),
--     并新增 R_C00008 读钩(行变化折叠, 记录 HV 等待循环的逐行推进与退出
--     值) —— 一次性钉死 GPGX 侧全部关键行位:
--       - 蹦床 HV 等待退出值(音乐期 $0D/$0F, H-int#3 的 $CE)
--       - 链首/大编程/闭链 V-int 内每笔 YM 写的 V 行号
--       - 帧界(VS/VE 采样)的 HV 值(帧边界验证)
--   HV peek 自适应: 首次 peek $C00008 失败自动停用(全部输出 "-", 不报错),
--   INFO 行 hvpk=Y/N 标记。
--
-- 用法（与 v15 完全相同）:
--   1) 只挂这一个 Lua 脚本（bizhawk_p17_z80rhythm_v16.lua）; 运行中不要
--      暂停 / 帧步进 / 拖动进度条
--   2) BizHawk 打开 ROM (gpgx64 核心, NTSC, MAME_YM2612) → Lua Console
--      → Open Script
--   3) 若 framecount 已非 0, 脚本自动 reboot 对齐 frame 0
--   4) 跑满 f=0..1800 自动停止（每帧 VS+VE 两行）。C00008 读钩会增加
--      Lua 调用, 预计 5-15 分钟（v15 为 3-6 分钟）, 属正常。
--   5) 结束后把输出目录里所有 md_diag_v16_* 文件打包发回
--      （先删除此前旧版本遗留的 md_diag_v9_*/v10_*/.../v15_* 文件,
--      避免混包）
--
-- 输出:
--   md_diag_v16_frames.csv   逐帧快照（每帧 VS+VE 两行, 末尾增 hv 列）
--   md_diag_v16_events.csv   事件流（v15 全部种类 + hv 列）
--   md_diag_v16_hv.csv       HV 锚定流（R_C00008 行变化: frame,kind,hv,pc）
--   md_diag_v16_z80_fNNNN.bin Z80 RAM 8KB 快照（窗口帧与 v15 相同）
-- ============================================================================

-- ------------------------------- 配置区 ------------------------------------
local OUT_DIR_OVERRIDE = "/home/evan/Documents/md-recomp/dump"
local STOP_FRAME       = 1800
local A11100_WIN       = {[743]=1,[744]=1,[745]=1,[746]=1,[747]=1}  -- busreq 自旋全量记录窗口
local CAP_EVENTS_FRAME = 2000      -- 单帧事件记录上限(计数器不受影响)
local REG_EVERY        = 100
local POLL_LOG_PER_FRAME = 8       -- 读侧每帧每类最多常规记录条数(值翻转不限)
local Z80_SNAP_FRAMES  = {[733]=1,[735]=1,[736]=1,[744]=1,[745]=1,[750]=1,[800]=1,[900]=1,[1200]=1,[1800]=1}
for f_ = 720, 760 do Z80_SNAP_FRAMES[f_] = 1 end   -- v11: VM 起始窗口逐帧

-- ------------------------------- 基础工具 ----------------------------------
local g_done = false

local function sv(v) if v == nil then return "-" end return tostring(v) end
local function hx(v) if v == nil then return "-" end return string.format("%X", v) end
local function hx6(v) if v == nil then return "-" end return string.format("%06X", v) end
local function try1(fn, ...)
    if fn == nil then return nil end
    local ok, r = pcall(fn, ...)
    if ok then return r end
    return nil
end
local function csvsafe(s) return tostring(s):gsub(",", ";"):gsub("[%c]", " ") end

-- 输出目录探测（v9 口径: 直接判 nil, Linux 先 mkdir -p）
local function pick_outdir()
    local cands = {}
    if OUT_DIR_OVERRIDE and #OUT_DIR_OVERRIDE > 0 then cands[#cands + 1] = OUT_DIR_OVERRIDE end
    local home = os.getenv("HOME") or "/tmp"
    cands[#cands + 1] = home .. "/Documents/md-recomp/dump"
    cands[#cands + 1] = "/tmp/md_diag_v15"
    for _, d in ipairs(cands) do
        if home ~= "/tmp" then
            pcall(os.execute, 'mkdir -p "' .. d .. '" >/dev/null 2>&1')
        end
        local f = io.open(d .. "/.probe_v10", "w")
        if f then
            f:close()
            pcall(os.remove, d .. "/.probe_v10")
            return d
        end
    end
    return nil
end

-- ------------------------- 内存域与寄存器探测 -------------------------------
local function dom_size(name)
    local ok, v = pcall(memory.getmemorydomainsize, name)
    if ok and type(v) == "number" then return v end
    return nil
end

local function dom_list()
    local ok, t = pcall(memory.getmemorydomainlist)
    if not ok or t == nil then return {} end
    local names = {}
    if type(t) == "table" then
        for _, v in pairs(t) do names[#names + 1] = tostring(v) end
    elseif type(t) == "string" then
        for s in string.gmatch(t, "[^,]+") do names[#names + 1] = s end
    end
    table.sort(names)
    return names
end

local DOM_NAMES = dom_list()
local DOM_SIZES = {}
for _, n in ipairs(DOM_NAMES) do DOM_SIZES[n] = dom_size(n) end

local function norm_dom(s)
    return (string.lower(string.gsub(tostring(s), "[%s%-_]", "")))
end

local function resolve_dom(subs, excl)
    local wlist = {}
    for _, w in ipairs(subs) do wlist[#wlist + 1] = norm_dom(w) end
    local joined = table.concat(wlist, "")
    for _, n in ipairs(DOM_NAMES) do
        if norm_dom(n) == joined then return n end
    end
    for _, n in ipairs(DOM_NAMES) do
        local ln = norm_dom(n)
        local hit = true
        for _, w in ipairs(wlist) do
            if not string.find(ln, w, 1, true) then
                hit = false
                break
            end
        end
        if hit and excl then
            for _, e in ipairs(excl) do
                if string.find(ln, norm_dom(e), 1, true) then
                    hit = false
                    break
                end
            end
        end
        if hit then return n end
    end
    return nil
end

local MAIN = resolve_dom({ "M68K", "BUS" }, { "Z80", "S68K" })
local Z80  = resolve_dom({ "Z80", "RAM" })
local ZBUS = resolve_dom({ "Z80", "BUS" }, { "RAM" })

local function peekb(addr, dom)
    if dom == nil or addr == nil then return nil end
    local sz = DOM_SIZES[dom]
    if sz == nil or addr < 0 or addr >= sz then return nil end
    local ok, v = pcall(memory.read_u8, addr, dom)
    if ok then return v end
    return nil
end

local MBUS_PEEK_RAM = nil
do
    local a1 = peekb(0x0010, Z80)
    local a2 = peekb(0x1F00, Z80)
    if MAIN ~= nil then
        local c1 = peekb(0xA02010, MAIN)
        local c2 = peekb(0xA03F00, MAIN)
        if c1 ~= nil and c2 ~= nil and a1 ~= nil and a2 ~= nil then
            MBUS_PEEK_RAM = (c1 == a1) and (c2 == a2)
        end
    end
end

local function regval(key)
    if key == nil then return nil end
    local ok, v = pcall(emu.getregister, key)
    if not ok or v == nil then return nil end
    if type(v) == "number" then return v end
    if type(v) == "string" then
        local n = tonumber(v)
        if n == nil then n = tonumber(v, 16) end
        return n
    end
    return nil
end

local R68_PC = nil
if regval("M68K PC") ~= nil then R68_PC = "M68K PC" end

local function cur_pc68()
    local v = regval(R68_PC)
    if v == nil then return "-" end
    return string.format("%06X", v)
end

local function r16be(a, dom)
    local hi = peekb(a, dom)
    local lo = peekb(a + 1, dom)
    if hi == nil or lo == nil then return nil end
    return hi * 256 + lo
end

-- --------------------- v16: HV 计数器 peek（自适应） ------------------------
-- $C00008 = HV 计数器（高字节 = V 行号 0..261, 低字节 = H 计数）。
-- 全部事件/采样行附带 hv 列; peek 失败自动停用（hvpk=N, 输出 "-"）。
local HV_OK = nil   -- nil=未测 true=可用 false=已停用
local function cur_hv()
    if MAIN == nil or HV_OK == false then return nil end
    local v = r16be(0xC00008, MAIN)
    if v == nil then
        HV_OK = false
        return nil
    end
    HV_OK = true
    return v
end

local function hv_str()
    local v = cur_hv()
    if v == nil then return "-" end
    return string.format("%04X", v)
end

-- ------------------------------- 输出文件 ----------------------------------
local OUTDIR = pick_outdir()
if not OUTDIR then
    console.log("[错误] 找不到可写目录。请把 OUT_DIR_OVERRIDE 改成已存在的绝对路径。")
    return
end
console.log("[输出] 实际写入目录 = " .. OUTDIR)

local FRAMES_PATH = OUTDIR .. "/md_diag_v16_frames.csv"
local EVENTS_PATH = OUTDIR .. "/md_diag_v16_events.csv"

local FRAMES = io.open(FRAMES_PATH, "w")
local EV     = io.open(EVENTS_PATH, "w")
if not FRAMES or not EV then
    console.log("[错误] 输出文件创建失败: " .. OUTDIR)
    return
end

FRAMES:write("frame,phase,f50e,f50f,f510,f512,f514,f516,f6d1,ready_1f2a,z1f2a,z1f2b,z1f2c,z1f2e,z1f30,z1ffe,z1ffb,z1ffc,z1ffd,fff1_lines,ym_w_68k,ym_timer_w_68k,ym_st,bank_peek,f500,f501,f502,f504,f506,z1fe2,z1fe4,z1fe6,z1fe8,z1fea,f560,f561,f562,f563,f564,f80a,f809,z1f2a_chg,z1f2b_chg,z1ffb_chg,z1ffd_chg,z1ffe_chg,z1fff_chg,hv\n")
EV:write("frame,kind,dom,addr,value,pc,hv\n")

if MAIN == nil or Z80 == nil then
    console.log("[!] 关键内存域未解析: M68K总线=" .. sv(MAIN) .. " Z80RAM=" .. sv(Z80))
    console.log("[!] 请把上行 [域清单] 整行 + BizHawk 版本/核心名发回给 AI。脚本终止, 未生成有效 dump。")
    FRAMES:close(); EV:close()
    return
end

-- ------------------- v15: Z80 域回调可用性探测（仅 1 次） --------------------
-- gpgx64 核心回调 scope 白名单仅 "M68K BUS"（GPGX_IDebuggable.cs:
-- _memoryCallbacks = new(["M68K BUS"]), 三路派发 scope 恒为 "M68K BUS",
-- Z80 访存无埋点）-> Z80 RAM 域注册必然拿不到有效 GUID。
-- 探测成功 -> 6 钩全走真回调（未来核心兼容）; 失败 -> 全部 POLL 模式。
local Z80_CB_OK = false
if Z80 ~= nil then
    local probe = function(a, val) end
    local ok, guid = pcall(event.on_bus_write, probe, 0x1F2A, "PROBE_Z80RAM", Z80)
    if ok and guid and guid ~= "" and guid ~= "00000000-0000-0000-0000-000000000000" then
        Z80_CB_OK = true
        pcall(event.unregisterbyid, guid)
        console.log("[i] Z80 RAM 域总线回调可用（本核心版本支持, 6 钩走真回调）")
    end
end

-- INFO 第 1 行
do
    local ver = csvsafe(sv(try1(client.getversion)))
    local rname = csvsafe(sv(try1(gameinfo.getromname)))
    local dp = {}
    for _, n in ipairs(DOM_NAMES) do
        dp[#dp + 1] = csvsafe(n) .. ":" .. (DOM_SIZES[n] and hx(DOM_SIZES[n]) or "?")
    end
    local doms = table.concat(dp, ";")
    local cur = csvsafe(sv(try1(memory.getcurrentmemorydomain)))
    local flag = function(x) return sv(x == nil and "-" or (x and "Y" or "N")) end
    local hvprobe = (MAIN ~= nil) and (r16be(0xC00008, MAIN) ~= nil)
    EV:write(string.format("0,INFO,-,-,ver=%s rom=%s doms=%s cur=%s pc68=%s mbus_peek_ram=%s z80cb=%s hvpk=%s script=v16.0,-\n",
        ver, rname, doms, cur, R68_PC and "OK" or "-", flag(MBUS_PEEK_RAM), flag(Z80_CB_OK), flag(hvprobe)))
    console.log(string.format("BizHawk=%s ROM=%s | 输出目录=%s | 当前域=%s | M68K PC=%s | mbus_peek_ram=%s | z80cb=%s",
        ver, rname, OUTDIR, cur, R68_PC and "OK" or "-", flag(MBUS_PEEK_RAM), flag(Z80_CB_OK)))
    console.log("[域清单] " .. doms)
    console.log("[i] v16.0: v15 全钩保留 + R_C00008 HV 读钩(行变化折叠) + events/frames hv 列 + md_diag_v16_hv.csv")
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

local function buf_event(kind, dom, addr, val, pc)
    if g_done then return end
    stat.total = stat.total + 1
    local f = emu.framecount()
    if f ~= ev_cap_frame then ev_cap_frame = f; ev_cnt_frame = 0 end
    if ev_cnt_frame >= CAP_EVENTS_FRAME then return end
    ev_cnt_frame = ev_cnt_frame + 1
    stat.logged = stat.logged + 1
    evbuf[#evbuf + 1] = string.format("%d,%s,%s,%04X,%02X,%s,%s\n", f, kind, dom, addr, val, pc or "-", hv_str())
end

local function flush_events()
    if #evbuf == 0 then return end
    if EV == nil then return end
    for i = 1, #evbuf do
        pcall(EV.write, EV, evbuf[i])
    end
    evbuf = {}
end

-- ------------------------------- 计数与状态 ---------------------------------
local cnt_r_f2a = {0}
local n_w_a01f2a = 0
local cnt_w_ffb = {0}
local cnt_w_ffc = {0}
local cnt_w_ffd = {0}
local cnt_w_ffe = {0}
local cnt_w_fff = {0}
local cnt_r_ffb = {0}
local cnt_r_ffc = {0}
local cnt_r_ffd = {0}
local cnt_r_ffe = {0}
local cnt_r_fff = {0}
local n_ym_w = 0
local n_ym_timer = 0
local n_bank_68 = 0
local bank_cur = nil
local ym_addr = {nil, nil}
-- v10 计数
local cnt_w_f50e = {0}
local cnt_w_f50f = {0}
local cnt_w_vm   = {0}   -- F510/F512/F514/F516/F517/F6D1 写合计

-- ------------------------------- 钩子 --------------------------------------
local HOOK_OK, HOOK_FAIL = 0, 0
local hook_guids = {}
local HOOKS_REG = {}

local function reg_hook(dom, addr, name, fn)
    local ok, guid = pcall(event.on_bus_write, fn, addr, name, dom)
    if ok and guid and guid ~= "" and guid ~= "00000000-0000-0000-0000-000000000000" then
        HOOK_OK = HOOK_OK + 1
        hook_guids[#hook_guids + 1] = guid
        HOOKS_REG[name] = "OK"
    else
        HOOK_FAIL = HOOK_FAIL + 1
        HOOKS_REG[name] = "FAIL"
        console.log("[!] 钩子注册失败: " .. name .. " dom=" .. tostring(dom) .. " err=" .. csvsafe(tostring(guid)))
    end
end

local function reg_hook_read(dom, addr, name, fn)
    local ok, guid = pcall(event.on_bus_read, fn, addr, name, dom)
    if ok and guid and guid ~= "" and guid ~= "00000000-0000-0000-0000-000000000000" then
        HOOK_OK = HOOK_OK + 1
        hook_guids[#hook_guids + 1] = guid
        HOOKS_REG[name] = "OK"
    else
        HOOK_FAIL = HOOK_FAIL + 1
        HOOKS_REG[name] = "FAIL"
        console.log("[!] 钩子注册失败: " .. name .. " dom=" .. tostring(dom) .. " err=" .. csvsafe(tostring(guid)))
    end
end

local poll_state = {}
local function mk_poll_read(kind, zaddr, cnttbl)
    return function(a)
        if g_done then return end
        cnttbl[1] = cnttbl[1] + 1
        local v = peekb(zaddr, Z80) or 0xFF
        local f = emu.framecount()
        local st = poll_state[kind]
        if st == nil then st = {frame = -1, cnt = 0, last = nil}; poll_state[kind] = st end
        if st.frame ~= f then st.frame = f; st.cnt = 0 end
        if st.cnt < POLL_LOG_PER_FRAME or v ~= st.last then
            st.cnt = st.cnt + 1
            st.last = v
            buf_event(kind, "MAIN", a, v, cur_pc68())
        end
    end
end

local function mk_mbwrite(kind, cnttbl)
    return function(a, val)
        if g_done then return end
        cnttbl[1] = cnttbl[1] + 1
        buf_event(kind, "MAIN", a, val or 0, cur_pc68())
    end
end

local function on_clear_write(a, val)
    if g_done then return end
    n_w_a01f2a = n_w_a01f2a + 1
    buf_event("W_A01F2A", "MAIN", a, val or 0, cur_pc68())
end

local function on_ym_addr68(a, val)
    if g_done then return end
    if a == 0xA04000 then ym_addr[1] = val else ym_addr[2] = val end
end

local function mk_ym_data68(part)
    return function(a, val)
        if g_done then return end
        n_ym_w = n_ym_w + 1
        local reg = ym_addr[part]
        if reg and reg >= 0x24 and reg <= 0x27 then n_ym_timer = n_ym_timer + 1 end
        buf_event(part == 1 and "YM0W" or "YM1W", "MAIN", reg or 0xFFFF, val or 0, cur_pc68())
    end
end

local function on_bank68(a, val)
    if g_done then return end
    n_bank_68 = n_bank_68 + 1
    bank_cur = val
    buf_event("BANK68K", "MAIN", a, val or 0, cur_pc68())
end

-- v10: VM 链写钩工厂（全量记录, val=写入值; 字写钩子粒度未标定 → 原样记录）
local function mk_vmwrite(kind, cnttbl)
    return function(a, val)
        if g_done then return end
        cnttbl[1] = cnttbl[1] + 1
        buf_event(kind, "MAIN", a, val or 0, cur_pc68())
    end
end

-- v9 邮箱/YM/bank 钩（原样）
reg_hook_read(MAIN, 0xA01F2A, "R_A01F2A", mk_poll_read("R_A01F2A", 0x1F2A, cnt_r_f2a))
reg_hook(MAIN, 0xA01F2A, "W_A01F2A", on_clear_write)
reg_hook_read(MAIN, 0xA01FFB, "R_A01FFB", mk_poll_read("R_A01FFB", 0x1FFB, cnt_r_ffb))
reg_hook_read(MAIN, 0xA01FFC, "R_A01FFC", mk_poll_read("R_A01FFC", 0x1FFC, cnt_r_ffc))
reg_hook_read(MAIN, 0xA01FFD, "R_A01FFD", mk_poll_read("R_A01FFD", 0x1FFD, cnt_r_ffd))
reg_hook_read(MAIN, 0xA01FFE, "R_A01FFE", mk_poll_read("R_A01FFE", 0x1FFE, cnt_r_ffe))
reg_hook_read(MAIN, 0xA01FFF, "R_A01FFF", mk_poll_read("R_A01FFF", 0x1FFF, cnt_r_fff))
reg_hook(MAIN, 0xA01FFB, "W_A01FFB", mk_mbwrite("W_A01FFB", cnt_w_ffb))
reg_hook(MAIN, 0xA01FFC, "W_A01FFC", mk_mbwrite("W_A01FFC", cnt_w_ffc))
reg_hook(MAIN, 0xA01FFD, "W_A01FFD", mk_mbwrite("W_A01FFD", cnt_w_ffd))
reg_hook(MAIN, 0xA01FFE, "W_A01FFE", mk_mbwrite("W_A01FFE", cnt_w_ffe))
reg_hook(MAIN, 0xA01FFF, "W_A01FFF", mk_mbwrite("W_A01FFF", cnt_w_fff))
reg_hook(MAIN, 0xA04000, "W_A04000", on_ym_addr68)
reg_hook(MAIN, 0xA04002, "W_A04002", on_ym_addr68)
reg_hook(MAIN, 0xA04001, "W_A04001", mk_ym_data68(1))
reg_hook(MAIN, 0xA04003, "W_A04003", mk_ym_data68(2))
reg_hook(MAIN, 0xA06000, "W_A06000", on_bank68)

-- v10 VM 链钩（P13 新增）
reg_hook(MAIN, 0xFFF50E, "W_F50E",  mk_vmwrite("W_F50E",  cnt_w_f50e))
reg_hook(MAIN, 0xFFF50F, "W_F50F",  mk_vmwrite("W_F50F",  cnt_w_f50f))
reg_hook(MAIN, 0xFFF510, "W_F510W", mk_vmwrite("W_F510W", cnt_w_vm))
reg_hook(MAIN, 0xFFF511, "W_F511",  mk_vmwrite("W_F511",  cnt_w_vm))
reg_hook(MAIN, 0xFFF512, "W_F512W", mk_vmwrite("W_F512W", cnt_w_vm))
reg_hook(MAIN, 0xFFF513, "W_F513",  mk_vmwrite("W_F513",  cnt_w_vm))
reg_hook(MAIN, 0xFFF514, "W_F514W", mk_vmwrite("W_F514W", cnt_w_vm))
reg_hook(MAIN, 0xFFF516, "W_F516W", mk_vmwrite("W_F516W", cnt_w_vm))
reg_hook(MAIN, 0xFFF517, "W_F517",  mk_vmwrite("W_F517",  cnt_w_vm))
reg_hook(MAIN, 0xFFF6D1, "W_F6D1",  mk_vmwrite("W_F6D1",  cnt_w_vm))

-- v11 音乐态/命令流钩（P14 新增）
reg_hook(MAIN, 0xFFF500, "W_F500", mk_vmwrite("W_F500", cnt_w_vm))
reg_hook(MAIN, 0xFFF501, "W_F501", mk_vmwrite("W_F501", cnt_w_vm))
reg_hook(MAIN, 0xFFF502, "W_F502", mk_vmwrite("W_F502", cnt_w_vm))
reg_hook(MAIN, 0xFFF504, "W_F504", mk_vmwrite("W_F504", cnt_w_vm))
reg_hook(MAIN, 0xFFF505, "W_F505", mk_vmwrite("W_F505", cnt_w_vm))
reg_hook(MAIN, 0xFFF506, "W_F506", mk_vmwrite("W_F506", cnt_w_vm))
reg_hook(MAIN, 0xFFF507, "W_F507", mk_vmwrite("W_F507", cnt_w_vm))

-- v12 声音请求门控/命令队列钩（P15 新增）
reg_hook(MAIN, 0xFFF560, "W_F560", mk_vmwrite("W_F560", cnt_w_vm))
reg_hook(MAIN, 0xFFF561, "W_F561", mk_vmwrite("W_F561", cnt_w_vm))
reg_hook(MAIN, 0xFFF562, "W_F562", mk_vmwrite("W_F562", cnt_w_vm))
reg_hook(MAIN, 0xFFF563, "W_F563", mk_vmwrite("W_F563", cnt_w_vm))
reg_hook(MAIN, 0xFFF564, "W_F564", mk_vmwrite("W_F564", cnt_w_vm))
reg_hook(MAIN, 0xFFF80A, "W_F80A", mk_vmwrite("W_F80A", cnt_w_vm))
reg_hook(MAIN, 0xFFF809, "W_F809", mk_vmwrite("W_F809", cnt_w_vm))

-- v15 Z80 侧写钩（P17/P18: Z80 驱动自身信号量/忙标写者）
-- CB 模式 = 真回调; POLL 模式 = 逐采样变化检测（见文件头说明）
local cnt_w_z1f2a = {0}; local win_z1f2a = {0}
local cnt_w_z1f2b = {0}; local win_z1f2b = {0}
local cnt_w_z1ffe = {0}; local win_z1ffe = {0}
local cnt_w_z1fff = {0}; local win_z1fff = {0}
local cnt_w_z1ffb = {0}; local win_z1ffb = {0}
local cnt_w_z1ffd = {0}; local win_z1ffd = {0}
local Z80_TARGETS = {
    {0x1F2A, "W_Z1F2A", cnt_w_z1f2a, win_z1f2a},
    {0x1F2B, "W_Z1F2B", cnt_w_z1f2b, win_z1f2b},
    {0x1FFE, "W_Z1FFE", cnt_w_z1ffe, win_z1ffe},
    {0x1FFF, "W_Z1FFF", cnt_w_z1fff, win_z1fff},
    {0x1FFB, "W_Z1FFB", cnt_w_z1ffb, win_z1ffb},
    {0x1FFD, "W_Z1FFD", cnt_w_z1ffd, win_z1ffd},
}
local poll_targets = {}
local poll_order = {}
local function mk_zwrite_cb(t)
    return function(a, val)
        if g_done then return end
        t[3][1] = t[3][1] + 1
        t[4][1] = t[4][1] + 1
        buf_event(t[2], "Z80RAM", a, val or 0, "-")
    end
end
if Z80_CB_OK then
    for _, t in ipairs(Z80_TARGETS) do
        reg_hook(Z80, t[1], t[2], mk_zwrite_cb(t))
    end
else
    for _, t in ipairs(Z80_TARGETS) do
        HOOKS_REG[t[2]] = "POLL"
        poll_targets[t[1]] = t
        poll_order[#poll_order + 1] = t[1]
    end
    console.log('[i] Z80 RAM 域总线回调不可用: gpgx64 核心回调 scope 白名单仅 "M68K BUS"（核心源码 GPGX_IDebuggable.cs: _memoryCallbacks = new(["M68K BUS"]), Z80 访存无埋点; 与 BizHawk 版本无关, 非脚本缺陷）')
    console.log("[i] 6 个 Z80 侧写钩自动降级 = 逐采样变化检测: VS/VE 双采样点 peek $1F2A/$1F2B/$1FFB/$1FFD/$1FFE/$1FFF, 值变化记事件; events 中 pc='P' 标记; 帧级粒度, 值计数为真实写下界（同值重写/半帧内翻转不可见）")
end
local Z80_MODE = Z80_CB_OK and "CB" or "POLL"

-- v14 busreq 授予自旋钩（$A11100: 读=自旋轮询, 写=断言/释放）
local cnt_r_a11100 = {0}
local cnt_w_a11100 = {0}
local a11100_state = {}
local function on_a11100_read(a)
    if g_done then return end
    cnt_r_a11100[1] = cnt_r_a11100[1] + 1
    local f = emu.framecount()
    if A11100_WIN[f] ~= 1 then return end  -- 窗口外只计数
    local st = a11100_state["R"]
    if st == nil then st = {last = nil}; a11100_state["R"] = st end
    -- 窗口内全量记录（授予自旋次数 = 每笔写内读次数）
    buf_event("R_A11100", "MAIN", a, 0, cur_pc68())
end
local function on_a11100_write(a, val)
    if g_done then return end
    cnt_w_a11100[1] = cnt_w_a11100[1] + 1
    local f = emu.framecount()
    if A11100_WIN[f] ~= 1 then return end
    buf_event("W_A11100", "MAIN", a, val or 0, cur_pc68())
end
reg_hook_read(MAIN, 0xA11100, "R_A11100", on_a11100_read)
reg_hook(MAIN, 0xA11100, "W_A11100", on_a11100_write)

-- v16: R_C00008 HV 计数器读钩（行变化折叠, 独立落盘 md_diag_v16_hv.csv）
-- 每次游戏读 HV 时 peek 当前 HV; 仅当 V 行号(高字节)相对上次记录变化才记,
-- 即每个含 HV 读取的扫描线至多 1 行 → 循环退出值(锚点)必被记录。
local HV_PATH = OUTDIR .. "/md_diag_v16_hv.csv"
local HVF = io.open(HV_PATH, "w")
if not HVF then
    console.log("[错误] hv.csv 创建失败: " .. OUTDIR)
    return
end
HVF:write("frame,kind,hv,pc\n")
local HVCAP = 600            -- 每帧 hv 事件上限（防异常刷屏; 正常 ~50-300/帧）
local stat_hv = { total = 0, logged = 0 }
local hvbuf = {}
local hv_cnt_frame = 0
local hv_cap_frame = -1
local hv_last_line = nil
local function hv_buf(kind, hv, pc)
    if g_done then return end
    stat_hv.total = stat_hv.total + 1
    local f = emu.framecount()
    if f ~= hv_cap_frame then hv_cap_frame = f; hv_cnt_frame = 0 end
    if hv_cnt_frame >= HVCAP then return end
    hv_cnt_frame = hv_cnt_frame + 1
    stat_hv.logged = stat_hv.logged + 1
    hvbuf[#hvbuf + 1] = string.format("%d,%s,%04X,%s\n", f, kind, hv, pc or "-")
end
local function on_hv_read(a)
    if g_done then return end
    local hv = cur_hv()
    if hv == nil then return end
    local line = math.floor(hv / 256)
    if hv_last_line ~= nil and line == hv_last_line then return end
    hv_last_line = line
    hv_buf("R_C00008", hv, cur_pc68())
end
reg_hook_read(MAIN, 0xC00008, "R_C00008", on_hv_read)
local function flush_hv()
    if HVF == nil or #hvbuf == 0 then return end
    for i = 1, #hvbuf do pcall(HVF.write, HVF, hvbuf[i]) end
    hvbuf = {}
end

console.log(string.format("[钩子] 成功=%d 失败=%d Z80=%s | 邮箱W=%s/%s/%s/%s/%s | 邮箱R=%s/%s/%s/%s/%s | poll=%s clear=%s | YM=%s bank=%s | VM链=%s/%s/%s",
    HOOK_OK, HOOK_FAIL, Z80_MODE,
    tostring(HOOKS_REG["W_A01FFB"]), tostring(HOOKS_REG["W_A01FFC"]), tostring(HOOKS_REG["W_A01FFD"]),
    tostring(HOOKS_REG["W_A01FFE"]), tostring(HOOKS_REG["W_A01FFF"]),
    tostring(HOOKS_REG["R_A01FFB"]), tostring(HOOKS_REG["R_A01FFC"]), tostring(HOOKS_REG["R_A01FFD"]),
    tostring(HOOKS_REG["R_A01FFE"]), tostring(HOOKS_REG["R_A01FFF"]),
    tostring(HOOKS_REG["R_A01F2A"]), tostring(HOOKS_REG["W_A01F2A"]),
    tostring(HOOKS_REG["W_A04001"]), tostring(HOOKS_REG["W_A06000"]),
    tostring(HOOKS_REG["W_F50E"]), tostring(HOOKS_REG["W_F50F"]), tostring(HOOKS_REG["W_F6D1"])))

-- INFO 第 2 行: 逐钩子注册状态
do
    local names = {"R_A01F2A","W_A01F2A","R_A01FFB","R_A01FFC","R_A01FFD","R_A01FFE","R_A01FFF",
                   "W_A01FFB","W_A01FFC","W_A01FFD","W_A01FFE","W_A01FFF",
                   "W_A04000","W_A04002","W_A04001","W_A04003","W_A06000",
                   "W_F50E","W_F50F","W_F510W","W_F511","W_F512W","W_F513","W_F514W","W_F516W","W_F517","W_F6D1",
                   "W_F500","W_F501","W_F502","W_F504","W_F505","W_F506","W_F507",
                   "W_F560","W_F561","W_F562","W_F563","W_F564","W_F80A","W_F809",
                   "W_Z1F2A","W_Z1F2B","W_Z1FFE","W_Z1FFF","W_Z1FFB","W_Z1FFD",
                   "R_A11100","W_A11100","R_C00008"}
    local parts = {}
    for _, k in ipairs(names) do
        parts[#parts + 1] = k .. "=" .. tostring(HOOKS_REG[k] or "SKIP")
    end
    EV:write("0,INFO,-,-,hooks=" .. table.concat(parts, ";") .. ",-\n")
end

-- ------------------------------- 采样器 ------------------------------------
-- 每帧 VS+VE 两个采样点; v11 扩展: VM 链状态字 + 音乐态 + 命令块游标
-- v15: POLL 模式的 Z80 侧变化检测也在本函数内做（zlast = 上次采样值）
local zlast = {}
local function zpoll_detect()
    for _, addr in ipairs(poll_order) do
        local t = poll_targets[addr]
        local v = peekb(addr, Z80)
        if v ~= nil then
            local last = zlast[addr]
            if last ~= nil and v ~= last then
                t[3][1] = t[3][1] + 1
                t[4][1] = t[4][1] + 1
                buf_event(t[2], "Z80RAM", addr, v, "P")
            end
            zlast[addr] = v
        end
    end
end

local function sample_row(phase)
    if g_done then return emu.framecount() end
    local f = emu.framecount()
    zpoll_detect()
    local v50e = peekb(0xFFF50E, MAIN) or 0
    local v50f = peekb(0xFFF50F, MAIN) or 0
    local v510 = r16be(0xFFF510, MAIN) or 0
    local v512 = r16be(0xFFF512, MAIN) or 0
    local v514 = r16be(0xFFF514, MAIN) or 0
    local v516 = r16be(0xFFF516, MAIN) or 0
    local v6d1 = peekb(0xFFF6D1, MAIN) or 0
    local z1f2a = peekb(0x1F2A, Z80) or 0
    local z1f2b = peekb(0x1F2B, Z80) or 0
    local ready = z1f2a * 256 + z1f2b
    local z2c  = peekb(0x1F2C, Z80) or 0
    local z2e  = peekb(0x1F2E, Z80) or 0
    local z30  = peekb(0x1F30, Z80) or 0
    local z1fe = peekb(0x1FFE, Z80) or 0
    local z1fb = peekb(0x1FFB, Z80) or 0
    local z1fc = peekb(0x1FFC, Z80) or 0
    local z1fd = peekb(0x1FFD, Z80) or 0
    local zfff = peekb(0x1FFF, Z80)
    local fff1 = (zfff == 1) and 1 or 0
    local ymst = peekb(0x4000, ZBUS)
    local banks = (bank_cur == nil) and "-" or string.format("%02X", bank_cur)
    local v500 = peekb(0xFFF500, MAIN) or 0
    local v501 = peekb(0xFFF501, MAIN) or 0
    local v502 = peekb(0xFFF502, MAIN) or 0
    local v504 = peekb(0xFFF504, MAIN) or 0
    local v506 = peekb(0xFFF506, MAIN) or 0
    local zfe2 = peekb(0x1FE2, Z80) or 0
    local zfe4 = peekb(0x1FE4, Z80) or 0
    local zfe6 = peekb(0x1FE6, Z80) or 0
    local zfe8 = peekb(0x1FE8, Z80) or 0
    local zfea = peekb(0x1FEA, Z80) or 0
    local v560 = peekb(0xFFF560, MAIN) or 0
    local v561 = peekb(0xFFF561, MAIN) or 0
    local v562 = peekb(0xFFF562, MAIN) or 0
    local v563 = peekb(0xFFF563, MAIN) or 0
    local v564 = peekb(0xFFF564, MAIN) or 0
    local v80a = peekb(0xFFF80A, MAIN) or 0
    local v809 = peekb(0xFFF809, MAIN) or 0
    local line = string.format(
        "%d,%s,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%04X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%d,%d,%d,%s,%s,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%d,%d,%d,%d,%d,%d,%s\n",
        f, phase, v50e, v50f, v510, v512, v514, v516, v6d1,
        ready, z1f2a, z1f2b, z2c, z2e, z30, z1fe, z1fb, z1fc, z1fd,
        fff1, n_ym_w, n_ym_timer,
        ymst and string.format("%02X", ymst) or "-",
        banks, v500, v501, v502, v504, v506, zfe2, zfe4, zfe6, zfe8, zfea,
        v560, v561, v562, v563, v564, v80a, v809,
        win_z1f2a[1], win_z1f2b[1], win_z1ffb[1], win_z1ffd[1], win_z1ffe[1], win_z1fff[1],
        hv_str())
    pcall(FRAMES.write, FRAMES, line)
    -- 本采样窗口计数已落行, 清零（CB 模式的窗口计数由回调累加, POLL 模式由检测累加）
    for _, t in ipairs(Z80_TARGETS) do t[4][1] = 0 end
    return f
end

local function z80_dump(f)
    local z = string.format("%04d", f)
    local path = OUTDIR .. "/md_diag_v16_z80_f" .. z .. ".bin"
    local ok = pcall(function()
        local fh = io.open(path, "wb")
        if not fh then return end
        local parts = {}
        for i = 0, 0x1FFF do
            parts[#parts + 1] = string.char(peekb(i, Z80) or 0)
        end
        fh:write(table.concat(parts))
        fh:close()
    end)
    console.log(ok and ("[快照] z80 dump f" .. z) or ("[!] z80 dump 失败 f" .. z))
end

-- VS 采样（帧起点, onframestart）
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
    end, "md_v10_vs")
    if ok then vs_guid = guid end
end

-- ------------------------------- 主循环 ------------------------------------
while true do
    local f = emu.framecount()

    local fr = sample_row("VE")

    flush_events()

    if f % REG_EVERY == 0 then
        EV:write(string.format("%d,REGS,-,-,m68k=%s,-\n", f, hx6(regval(R68_PC))))
    end

    if Z80_SNAP_FRAMES[f] then z80_dump(f) end

    if f % 600 == 0 then
        console.log(string.format(
            "f=%d ready=%04X 512=%04X 510=%04X f50e=%02X f50f=%02X f6d1=%02X | W:FFB=%d FFC=%d FFD=%d FFE=%d FFF=%d R:FFB=%d FFC=%d FFD=%d FFE=%d FFF=%d | ym68k=%d timer=%d bank=%s F50Ew=%d VMw=%d ev=%d | Z:2A=%d 2B=%d FFB=%d FFD=%d FFE=%d FFF=%d %s",
            fr, r16be(0x1F2A, Z80) or 0, r16be(0xFFF512, MAIN) or 0, r16be(0xFFF510, MAIN) or 0,
            peekb(0xFFF50E, MAIN) or 0, peekb(0xFFF50F, MAIN) or 0, peekb(0xFFF6D1, MAIN) or 0,
            cnt_w_ffb[1], cnt_w_ffc[1], cnt_w_ffd[1], cnt_w_ffe[1], cnt_w_fff[1],
            cnt_r_ffb[1], cnt_r_ffc[1], cnt_r_ffd[1], cnt_r_ffe[1], cnt_r_fff[1],
            n_ym_w, n_ym_timer,
            bank_cur == nil and "-" or string.format("%02X", bank_cur),
            cnt_w_f50e[1], cnt_w_vm[1],
            stat.logged,
            cnt_w_z1f2a[1], cnt_w_z1f2b[1], cnt_w_z1ffb[1], cnt_w_z1ffd[1], cnt_w_z1ffe[1], cnt_w_z1fff[1],
            Z80_MODE))
    end

    FRAMES:flush(); EV:flush(); flush_hv(); pcall(HVF.flush, HVF)

    if f >= STOP_FRAME then
        g_done = true
        if vs_guid then pcall(event.unregisterbyid, vs_guid) end
        for _, g in ipairs(hook_guids) do pcall(event.unregisterbyid, g) end

        flush_events()
        pcall(FRAMES.flush, FRAMES); pcall(EV.flush, EV)

        console.log("==================================================")
        console.log("[完成] 跑满 f=0.." .. STOP_FRAME .. " (每帧 VS+VE 两行), 输出目录: " .. OUTDIR)
        console.log("  - " .. FRAMES_PATH)
        console.log("  - " .. EVENTS_PATH)
        console.log("  - " .. HV_PATH)
        console.log("  - md_diag_v16_z80_f*.bin (见配置 Z80_SNAP_FRAMES)")
        console.log(string.format("[统计] 事件 总=%d 记录=%d 钩子 成功=%d 失败=%d Z80模式=%s | HV读 总=%d 记录=%d",
            stat.total, stat.logged, HOOK_OK, HOOK_FAIL, Z80_MODE, stat_hv.total, stat_hv.logged))
        console.log(string.format(
            "[计数] poll(R_A01F2A)=%d clear(W_A01F2A)=%d | W:FFB=%d FFC=%d FFD=%d FFE=%d FFF=%d | R:FFB=%d FFC=%d FFD=%d FFE=%d FFF=%d | ym68k=%d ym24_27=%d bank68k=%d | F50Ew=%d F50Fw=%d VMw=%d",
            cnt_r_f2a[1], n_w_a01f2a,
            cnt_w_ffb[1], cnt_w_ffc[1], cnt_w_ffd[1], cnt_w_ffe[1], cnt_w_fff[1],
            cnt_r_ffb[1], cnt_r_ffc[1], cnt_r_ffd[1], cnt_r_ffe[1], cnt_r_fff[1],
            n_ym_w, n_ym_timer, n_bank_68,
            cnt_w_f50e[1], cnt_w_f50f[1], cnt_w_vm[1]))
        console.log(string.format(
            "[Z80侧] 模式=%s | W_Z1F2A=%d W_Z1F2B=%d W_Z1FFB=%d W_Z1FFD=%d W_Z1FFE=%d W_Z1FFF=%d | 语义: CB=真实写次数 POLL=值变化次数(下界)",
            Z80_MODE,
            cnt_w_z1f2a[1], cnt_w_z1f2b[1], cnt_w_z1ffb[1], cnt_w_z1ffd[1], cnt_w_z1ffe[1], cnt_w_z1fff[1]))
        console.log("[下一步] 把输出目录里全部 md_diag_v16_* 文件打包发回给 AI（先删旧版本遗留文件）")
        flush_hv()
        pcall(HVF.flush, HVF); pcall(HVF.close, HVF)
        FRAMES:close(); EV:close()
        return
    end

    emu.frameadvance()
end
