-- ============================================================================
-- bizhawk_p9_ready_train_v7.lua  (P9 · ready 脉冲节奏 / YM Timer / Z80 域版 v7.3)
-- 适用环境: BizHawk 2.11.1 (NLua) + Genesis Plus GX (gpgx64) 核心
--           ROM: md_yuyusfws.BIN (NTSC, MAME_YM2612)
--
-- v7.3 变更 (修复 v7.2 暴露的 "Z80 BUS" 域名解析失败; 源码级根因已钉死):
--   · 用户实测: v7.2 报 "Unable to find domain: Z80 BUS, falling back to
--     current"。BizHawk 对未知名域不报错, 而是静默回落到"当前域"继续读
--     —— pcall 拦不住(不是异常), 危害: ①ym_st/bank_peek 逐帧读到"当前
--     域"字节=数据污染; ②zbus_peek_io 自检假阳性; ③每帧 4 条告警刷屏。
--   · 源码级根因(BizHawk 2.11.1 GPGX.IMemoryDomains.cs): "Z80 BUS"
--     (0x10000, gpgx_peek_z80_bus) 仅在 SystemId ~= GEN(SMS 等)分支注册;
--     Genesis 只有 "M68K BUS"(0x1000000, gpgx_peek_m68k_bus) 总线域。
--     Genesis 下 Z80 总线视角域结构性不存在。上轮 handoff 记录的
--     "Z80_BUS=0x1000000 实测" 系误判(0x1000000 是 M68K BUS 尺寸)。
--   · 修复: 启动时 memory.getmemorydomainlist() 枚举全部内存域(名+尺寸,
--     完整记入 INFO 行 doms= 字段与控制台 [域清单] 行), 按候选名三级解析
--     (归一化精确相等→子串全含→可带排除词); 未解析的域一律不发读(杜绝
--     回落污染), 相关列记 "-"; 所有读带域尺寸边界保护。
--   · 自检语义修正: v7.2 的 zbus_peek_ram 用 ZBUS $0100/$1F00 与 Z80 RAM
--     域比对——Z80 总线视角 $0000-$1FFF 是 bank 窗口(ROM), 与物理 RAM 不
--     对应, 即使分发正常也必判 false。v7.3 改 RAM 区对 RAM 区(ZBUS
--     $2010/$3F00 ↔ Z80RAM $0010/$1F00), 并新增 mbus_peek_ram 自检(M68K
--     BUS $A02010/$A03F00 ↔ Z80RAM $0010/$1F00, 68K $A00000-$A0FFFF = Z80
--     空间 1:1 镜像)→ 决定 ym_st68 列可信度。
--   · Q14 通道降级(确定性): ym_st(Z80 BUS) 在 GEN 下恒 "-", TOF 主通道 =
--     ym_st68(M68K BUS $A04000, gpgx_peek_m68k_bus 真总线 peek)。
--     frames.csv 列结构与 v7.2 完全一致。旧 v7.2 输出须删除重跑(其
--     ym_st/bank_peek 已被回落读污染)。
--
-- v7.2 变更 (依据用户实测 BizHawk 2.11.1 的确定性结论):
--   · 实测结论: GPGX 核心的内存回调 scope 仅支持 "M68K BUS" —— "Z80 RAM"
--     与 "Z80 BUS" 均被核心拒绝 ("Z80 RAM is not an available scope for
--     Genplus-gx")。Z80 侧总线级钩子在本核心不可用(确定性, 非"未证实")。
--     v7.1 的 9 条 FAIL 与核心告警即源于此。v7.2 移除全部 Z80 域钩子注册
--     (消掉刷屏), Z80 侧观测改走三条替代通道:
--     ① 轮询事件带值(Q12 主通道): R_A01F2A 回调内嵌读 Z80 RAM 域 $1F2A
--        (不同域, 不与钩子互相触发), 轮询读到置位值的瞬间即"置位时刻"——
--        精度恢复到总线级; 首次读到新值(0↔非0 翻转)无条件记录, 其余每帧
--        限 8 条; 计数精确不受限流影响。68K 清除时刻由 W_A01F2A 事件
--        (带写值+M68K PC)钉死。
--     ② 逐帧 YM 状态 peek(Q14 降级主通道): YM2612 status 的 Timer A/B
--        溢出锁存位(TOF)经总线 peek 采样 —— 新列 ym_st(Z80 BUS $4000) +
--        ym_st68(M68K BUS $A04000, 交叉验证)。若驱动按 Timer 节奏清 TOF,
--        逐帧序列即 GPGX 侧 Timer 打拍代理。启动时自检: zbus_peek_ram
--        (Z80 BUS $0100 与 Z80 RAM 域比对, 判定 bus peek 是否真实分发),
--        结果记入 INFO 行。
--     ③ ready 首脉冲窗口快照加密: Q15 快照帧加入 f733-f750 逐帧(原仅
--        736/740/744/745/746/747/750), 支撑驱动内部状态逐帧差分。
--   · bank: Z80 侧写钩子已删; 保留 68K 侧 W_A06000 事件 + 新列 bank_peek
--     (Z80 BUS $6000 读; GPGX 对 bank 口读预期返回 FF=写-only, 由数据说话)。
--   · 列名修正: ym_w_total/ym_timer_w → ym_w_68k/ym_timer_w_68k
--     (口径=仅 68K 侧数据口写 $A04001/$A04003; Z80 侧 YM 写在本核心
--     不可观测, 若游戏 68K 不直写 YM 则 n_ym_w=0 属正常, Q14 的
--     Timer 打拍差以 ym_st 序列为准)。
--   · events.csv 预计回落到 ~1-3MB(YM 全流已不可能, 轮询限流+带值)。
--
-- v7.1 变更(背景):
--   · 修复 v7.0 在 "Z80 RAM"(8KB) 域读 $6000 的越界告警刷屏
--     ("attempted read of 24576 outside the memory size of 8192");
--     bank 改事件驱动(68K 侧 M68K BUS $A06000 = Z80 空间镜像 bank 口)。
--   · YM 口地址修正: 68K 侧 = $A04000(addr0)/$A04001(data0)/$A04002(addr1)/
--     $A04003(data1)(对照引擎 system.rs 0xA00000..=0xBFFFFF 分支);
--     数据口事件带地址口锁存上下文(YM0W/YM1W, addr=寄存器号, FFFF=未捕获)。
--   · 轮询限流 / CAP 2000 / INFO 域清单与逐钩子状态 / M68K PC(实测 OK)。
--
-- 前序(P9 引擎侧已修复, 本脚本用于 GPGX 侧钉死 ready 脉冲节奏):
--   · ADDQ-on-An 步进翻倍已修复(ADR-0032): ready 首脉冲 e736 vs GPGX
--     g745(lag=11 对齐期望 e734, 残差 2 帧); 节奏仍稀疏(引擎 64 vs
--     GPGX 118, 间隔 26/44 vs 2-13 帧)。
--   · BC=0 LDIR(0x10000 次)两侧真实发生(z80pc $0560/$0325)。
-- 目标 (Q12-Q16 + 观测增强):
--   Q12 ready 字 $1F2A: 置位时刻 = 轮询读首次读到非 0(R_A01F2A 事件带值,
--      总线级精度); 清除时刻 = W_A01F2A 事件(带值+PC); Z80 侧写本身
--      不可钩(核心限制), 以逐帧 ready_1f2a 列 + Q15 快照差分兜底。
--   Q13 68k $A01F2A 轮询(计数精确+带值限流)与清除写(全量)。
--   Q14 YM: 68K 侧数据口事件(带寄存器上下文) + 逐帧 YM 写计数(68K 口径)
--      + ym_st/ym_st68 逐帧 TOF 序列(Timer 打拍代理)。
--   Q15 Z80 RAM 8KB 快照(f733-f750 逐帧 + f8/800/900/1200/1800)。
--   Q16 逐帧 Z80 RAM 反馈区字($1F2A/$1F2C/$1F2E/$1F30) + oracle 六列延续。
--   Q17(新) bank 观测: BANK68K 事件 + bank_peek 列(预期 FF)。
-- 已知局限:
--   · Z80 侧: 总线级写钩子不可用(核心 scope 限制, 2.11.1 实测); Z80 PC
--     键不可用(v6/本轮探测均 "-", Z80 事件无 pc)。
--   · "Z80 BUS" 域在 Genesis 下结构性不存在(2.11.1 源码: 仅 SystemId ~= GEN
--     分支注册) → v7.3 动态解析, 解析失败则 ym_st/bank_peek 恒 "-"(不再
--     回落读防污染); Q14 的 TOF 主通道 = ym_st68(M68K BUS $A04000), 可信度
--     看 mbus_peek_ram 自检。
--   · bank_peek(若域可用)预期恒 FF(bank 口写-only); bank 真值仅 68K 侧写
--     事件可见(BANK68K 事件), 不受本项影响。
--
-- 用法 (与 v4/v5/v6 相同):
--   1) 只挂这一个 Lua 脚本; 运行中不要暂停/帧步进/拖动进度条
--   2) BizHawk 打开 ROM (gpgx64 核心, NTSC, MAME_YM2612) → Lua Console → Open Script
--   3) 若 framecount 已非 0, 脚本自动 client.reboot_core() 对齐 frame 0
--   4) 跑满 1801 行 (f=0..1800) 自动停止, 约 3-6 分钟
--   5) 结束后把输出目录里所有 md_diag_v7_* 文件打包发回
--      (注意: 先删除此前 v7.0/v7.1/v7.2 运行遗留的 md_diag_v7_* 旧文件;
--       v7.2 的 ym_st/bank_peek 列被"回落读"污染不可用; v7.3 列结构与
--       v7.2 相同但数据干净, 不可与旧文件混包)
-- ============================================================================

-- ------------------------------- 配置区 ------------------------------------
local OUT_DIR_OVERRIDE = "/home/evan/Documents/md-recomp/dump"
local STOP_FRAME       = 1800
local CAP_EVENTS_FRAME = 2000      -- 单帧事件记录上限(计数器不受影响)
local REG_EVERY        = 100
local POLL_LOG_PER_FRAME = 8       -- R_A01F2A 每帧最多常规记录条数(值翻转不受限)
local Z80_SNAP_FRAMES  = {[8]=1,
    [733]=1,[734]=1,[735]=1,[736]=1,[737]=1,[738]=1,[739]=1,[740]=1,
    [741]=1,[742]=1,[743]=1,[744]=1,[745]=1,[746]=1,[747]=1,[748]=1,
    [749]=1,[750]=1,
    [800]=1,[900]=1,[1200]=1,[1800]=1}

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

local function pick_outdir()
    local cands = {}
    if OUT_DIR_OVERRIDE and #OUT_DIR_OVERRIDE > 0 then cands[#cands + 1] = OUT_DIR_OVERRIDE end
    local home = os.getenv("HOME") or "/tmp"
    cands[#cands + 1] = home .. "/Documents/md-recomp/dump"
    cands[#cands + 1] = "/tmp/md_diag_v7"
    for _, d in ipairs(cands) do
        local ok = pcall(function()
            local f = io.open(d .. "/.probe_v7", "w")
            if f then f:close() os.remove(d .. "/.probe_v7") end
        end)
        if ok then return d end
    end
    return nil
end

-- ------------------------- 内存域与寄存器探测 -------------------------------
-- v7.3: 域名动态解析(源码级根因见文件头) —— Genesis 下 "Z80 BUS" 域不存在,
--       BizHawk 对未知名域会静默回落到"当前域"读数(污染数据)。原则:
--       未解析成功的域一律不发起任何读; 所有读带域尺寸边界保护。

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

-- 三级解析: 归一化精确相等 → 全部词子串命中(可带排除词, 同为归一化子串)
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

local MAIN = resolve_dom({ "M68K", "BUS" }, { "Z80", "S68K" })  -- 68K 总线域(钩子唯一可用 scope; GEN 0x1000000)
local Z80  = resolve_dom({ "Z80", "RAM" })                      -- Z80 物理 RAM(8KB)
local ZBUS = resolve_dom({ "Z80", "BUS" }, { "RAM" })           -- Z80 总线视角域(GEN 下不存在 → nil)

-- v7.2 起: Z80 RAM / Z80 BUS 作为回调 scope 被核心拒绝(2.11.1 实测确定性),
--          不注册 Z80 域钩子; Z80 侧观测走逐帧采样 + 轮询带值 + 快照差分。

-- 带域尺寸边界保护的读: 域缺失/越界一律返回 nil, 不触发 BizHawk 告警回落
local function peekb(addr, dom)
    if dom == nil or addr == nil then return nil end
    local sz = DOM_SIZES[dom]
    if sz == nil or addr < 0 or addr >= sz then return nil end
    local ok, v = pcall(memory.read_u8, addr, dom)
    if ok then return v end
    return nil
end

-- 总线 peek 分发自检(仅对已解析的域发起读; 域缺失记 "-")
--   zbus_peek_ram: ZBUS $2010/$3F00 ↔ Z80RAM $0010/$1F00 —— Z80 总线视角
--     $2000-$3FFF = 工作 RAM, 应与物理 Z80 RAM 一致 → 证明分发真实。
--     [v7.2 用 $0100/$1F00 与 RAM 比对是设计错误: Z80 总线 $0000-$1FFF 是
--      bank 窗口(ROM), 与物理 RAM 不对应, 即使分发正常也必判 false]
--   zbus_peek_io:  ZBUS $4000 读成功(YM status 区)
--   mbus_peek_ram: M68K BUS $A02010/$A03F00 ↔ Z80RAM $0010/$1F00 —— 68K
--     $A00000-$A0FFFF = Z80 地址空间 1:1 镜像 → 决定 ym_st68 列可信度
--   (GEN 下 ZBUS=nil → zbus_peek_* 记 "-", mbus_peek_ram 照常自检)
local ZBUS_PEEK_RAM = nil
local ZBUS_PEEK_IO  = nil
local MBUS_PEEK_RAM = nil
do
    local a1 = peekb(0x0010, Z80)
    local a2 = peekb(0x1F00, Z80)
    if ZBUS ~= nil then
        local b1 = peekb(0x2010, ZBUS)
        local b2 = peekb(0x3F00, ZBUS)
        if b1 ~= nil and a1 ~= nil and b2 ~= nil and a2 ~= nil then
            ZBUS_PEEK_RAM = (b1 == a1) and (b2 == a2)
        end
        ZBUS_PEEK_IO = (peekb(0x4000, ZBUS) ~= nil)
    end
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

-- Z80 域寄存器键探测（Z80 PC）—— 沿用 v7.0/v7.1
local R80_PC = nil
do
    local ok, keys = pcall(emu.getregisters, Z80)
    if ok and keys then
        for k, _ in pairs(keys) do
            if k:lower() == "z80 pc" then R80_PC = k end
        end
    end
    if R80_PC == nil then
        local ok2, keys2 = pcall(emu.getregisters, MAIN)
        if ok2 and keys2 then
            for k, _ in pairs(keys2) do
                if k:lower() == "z80 pc" then R80_PC = k end
            end
        end
    end
end

-- 68K PC 直接探测（GPGX 源码: PCRegisterName = "M68K PC"; 用户实测 OK）
local R68_PC = nil
if regval("M68K PC") ~= nil then R68_PC = "M68K PC" end

local function cur_pc68()
    local v = regval(R68_PC)
    if v == nil then return "-" end
    return string.format("%06X", v)
end

-- (peekb 已在"内存域与寄存器探测"区定义: 带域/边界保护版本)
local function r16be(a, dom)
    local hi = peekb(a, dom)
    local lo = peekb(a + 1, dom)
    if hi == nil or lo == nil then return nil end
    return hi * 256 + lo
end

-- ------------------------------- 输出文件 ----------------------------------
local OUTDIR = pick_outdir()
if not OUTDIR then
    console.log("[错误] 找不到可写目录。请把 OUT_DIR_OVERRIDE 改成已存在的绝对路径。")
    return
end
console.log("[输出] 实际写入目录 = " .. OUTDIR)

local FRAMES_PATH = OUTDIR .. "/md_diag_v7_frames.csv"
local EVENTS_PATH = OUTDIR .. "/md_diag_v7_events.csv"
local ORACLE_PATH = OUTDIR .. "/md_diag_v7_oracle.csv"

local FRAMES = io.open(FRAMES_PATH, "w")
local EV     = io.open(EVENTS_PATH, "w")
local ORACLE = io.open(ORACLE_PATH, "w")
if not FRAMES or not EV or not ORACLE then
    console.log("[错误] 输出文件创建失败: " .. OUTDIR)
    return
end

-- Q16 逐帧列 + Q14 计数列 + v7.2 观测列
FRAMES:write("frame,phase,f50e,f512,f510,ready_1f2a,z1f2c,z1f2e,z1f30,z1ffe,a11100_peek,z80_bank_hint,ym_w_68k,ym_timer_w_68k,ym_st,ym_st68,bank_peek\n")
EV:write("frame,kind,dom,addr,value,pc\n")
ORACLE:write("frame,ready_1f2a,ram_fff807,ram_fff512,ram_fff510,ram_fff563,z80ram_sum,z80_dirty\n")

do
    local ver = csvsafe(sv(try1(client.getversion)))
    local rname = csvsafe(sv(try1(gameinfo.getromname)))
    -- v7.3: 完整域清单(名:尺寸)一次记全 —— 版本/核心差异以后以此为准
    local dp = {}
    for _, n in ipairs(DOM_NAMES) do
        dp[#dp + 1] = csvsafe(n) .. ":" .. (DOM_SIZES[n] and hx(DOM_SIZES[n]) or "?")
    end
    local doms = table.concat(dp, ";")
    local cur = csvsafe(sv(try1(memory.getcurrentmemorydomain)))
    local flag = function(x) return sv(x == nil and "-" or (x and "Y" or "N")) end
    EV:write(string.format("0,INFO,-,-,ver=%s rom=%s doms=%s cur=%s pc68=%s z80_pc_key=%s mbus=%s zbus=%s zbus_peek_ram=%s zbus_peek_io=%s mbus_peek_ram=%s script=v7.3,-\n",
        ver, rname, doms, cur, R68_PC and "OK" or "-", sv(R80_PC),
        sv(MAIN), sv(ZBUS), flag(ZBUS_PEEK_RAM), flag(ZBUS_PEEK_IO), flag(MBUS_PEEK_RAM)))
    console.log(string.format("BizHawk=%s ROM=%s | 输出目录=%s | 当前域=%s | M68K PC=%s | Z80 PC键=%s",
        ver, rname, OUTDIR, cur, R68_PC and "OK" or "-", sv(R80_PC)))
    console.log("[域清单] " .. doms)
    console.log(string.format("[域解析] M68K总线=%s | Z80RAM=%s | Z80总线=%s | 自检 mbus_peek_ram=%s zbus_peek_ram=%s zbus_peek_io=%s",
        sv(MAIN), sv(Z80), sv(ZBUS), flag(MBUS_PEEK_RAM), flag(ZBUS_PEEK_RAM), flag(ZBUS_PEEK_IO)))
    console.log("[i] v7.3: 域名动态解析+边界保护, 未解析的域不发读(杜绝回落污染); Z80 侧总线钩子已跳过(核心限制, 非错误)")
    if ZBUS == nil then
        console.log("[!] 域清单中无 Z80 总线域(Genesis 下属预期, 源码级确认): ym_st/bank_peek 两列记 '-', Q14 以 ym_st68(M68K BUS $A04000)为主通道, 可信度看 mbus_peek_ram; 请把上行 [域清单] 整行存档")
    end
end

-- v7.3: 关键域缺失则终止(域清单已写入 INFO 行与控制台, 供回传诊断),
--       不产出被回落污染的数据
if MAIN == nil or Z80 == nil then
    console.log("[!] 关键内存域未解析: M68K总线=" .. sv(MAIN) .. " Z80RAM=" .. sv(Z80))
    console.log("[!] 请把上行 [域清单] 整行 + BizHawk 版本/核心名发回给 AI。脚本终止, 未生成有效 dump。")
    FRAMES:close(); EV:close(); ORACLE:close()
    return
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
    evbuf[#evbuf + 1] = string.format("%d,%s,%s,%04X,%02X,%s\n", f, kind, dom, addr, val, pc or "-")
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
-- Q14 计数器(68K 侧; Z80 侧在本核心不可观测)
local n_ym_w = 0        -- 68K 侧 YM 数据口写累计($A04001/$A04003)
local n_ym_timer = 0    -- 68K 侧 regs $24-$27 数据写累计
-- bank / 轮询计数
local n_bank_68 = 0     -- 68K 侧 bank 写($A06000)
local n_r_a01f2a = 0    -- 68K 轮询读累计
local n_w_a01f2a = 0    -- 68K 清除写累计
-- bank 状态(最近一次 68K 侧装载原始值)
local bank_cur = nil
-- YM 地址口锁存: [1]=addr0($A04000), [2]=addr1($A04002)
local ym_addr = {nil, nil}
-- 轮询限流状态
local poll_frame = -1
local poll_cnt = 0
local poll_last_val = nil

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
        console.log("[!] 钩子注册失败: " .. name .. " dom=" .. dom .. " err=" .. csvsafe(tostring(guid)))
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
        console.log("[!] 钩子注册失败: " .. name .. " dom=" .. dom .. " err=" .. csvsafe(tostring(guid)))
    end
end

-- Q12/Q13: 68k 侧轮询读(计数精确; 常规每帧限 8 条 + 值翻转不限)
--   回调内嵌读 Z80 RAM 域 $1F2A(不同域不与钩子互触) —— 读到置位值的
--   首个轮询即"置位时刻", 总线级精度。
local function on_poll_read(a)
    if g_done then return end
    n_r_a01f2a = n_r_a01f2a + 1
    local v = peekb(0x1F2A, Z80) or 0xFF
    local f = emu.framecount()
    if f ~= poll_frame then poll_frame = f; poll_cnt = 0 end
    if poll_cnt < POLL_LOG_PER_FRAME or v ~= poll_last_val then
        poll_cnt = poll_cnt + 1
        poll_last_val = v
        buf_event("R_A01F2A", "MAIN", a, v, cur_pc68())
    end
end

-- Q12: 68k 清除写(全量, 带写值+M68K PC)
local function on_clear_write(a, val)
    if g_done then return end
    n_w_a01f2a = n_w_a01f2a + 1
    buf_event("W_A01F2A", "MAIN", a, val, cur_pc68())
end

-- Q14: YM 地址口(锁存, 不记事件)与数据口(记事件带寄存器上下文)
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
        buf_event(part == 1 and "YM0W" or "YM1W", "MAIN", reg or 0xFFFF, val, cur_pc68())
    end
end

-- Q17: bank 写(68K 侧 $A06000 = Z80 空间镜像 bank 口)
local function on_bank68(a, val)
    if g_done then return end
    n_bank_68 = n_bank_68 + 1
    bank_cur = val
    buf_event("BANK68K", "MAIN", a, val, cur_pc68())
end

-- 注册: 全部为 M68K BUS 域(本核心唯一可用回调 scope, 用户实测 7/7 OK)
reg_hook_read(MAIN, 0xA01F2A, "R_A01F2A", on_poll_read)
reg_hook(MAIN, 0xA01F2A, "W_A01F2A", on_clear_write)
reg_hook(MAIN, 0xA04000, "W_A04000", on_ym_addr68)
reg_hook(MAIN, 0xA04002, "W_A04002", on_ym_addr68)
reg_hook(MAIN, 0xA04001, "W_A04001", mk_ym_data68(1))
reg_hook(MAIN, 0xA04003, "W_A04003", mk_ym_data68(2))
reg_hook(MAIN, 0xA06000, "W_A06000", on_bank68)

console.log(string.format("[钩子] 成功=%d 失败=%d | bank68k=%s | YM68k=%s | poll=%s clear=%s",
    HOOK_OK, HOOK_FAIL,
    tostring(HOOKS_REG["W_A06000"]), tostring(HOOKS_REG["W_A04001"]),
    tostring(HOOKS_REG["R_A01F2A"]), tostring(HOOKS_REG["W_A01F2A"])))

-- 第二行 INFO: 逐钩子注册状态
do
    local names = {"R_A01F2A","W_A01F2A","W_A04000","W_A04002","W_A04001","W_A04003","W_A06000"}
    local parts = {}
    for _, k in ipairs(names) do
        parts[#parts + 1] = k .. "=" .. tostring(HOOKS_REG[k] or "SKIP")
    end
    EV:write("0,INFO,-,-,hooks=" .. table.concat(parts, ";") .. ",-\n")
end

-- ------------------------------- 采样器 ------------------------------------
local function sample_row(phase)
    if g_done then return emu.framecount() end
    local f = emu.framecount()
    local v50e = peekb(0xFFF50E, MAIN) or 0
    local v512 = r16be(0xFFF512, MAIN) or 0
    local v510 = r16be(0xFFF510, MAIN) or 0
    local rhi  = peekb(0x1F2A, Z80) or 0
    local rlo  = peekb(0x1F2B, Z80) or 0
    local z2c  = peekb(0x1F2C, Z80) or 0
    local z2e  = peekb(0x1F2E, Z80) or 0
    local z30  = peekb(0x1F30, Z80) or 0
    local z1fe = peekb(0x1FFE, Z80) or 0
    local breq = peekb(0xA11100, MAIN) or 0
    -- v7.3 观测列: YM status(TOF 锁存) 双路 peek + bank 口 peek
    -- (peekb 自带域/边界保护: ZBUS 未解析时返回 nil → 列记 "-")
    local ymst   = peekb(0x4000, ZBUS)
    local ymst68 = peekb(0xA04000, MAIN)
    local bankpk = peekb(0x6000, ZBUS)
    local banks  = (bank_cur == nil) and "-" or string.format("%02X", bank_cur)
    local line = string.format(
        "%d,%s,%02X,%04X,%04X,%04X,%02X,%02X,%02X,%02X,%02X,%s,%d,%d,%s,%s,%s\n",
        f, phase, v50e, v512, v510, rhi * 256 + rlo, z2c, z2e, z30, z1fe, breq, banks,
        n_ym_w, n_ym_timer,
        ymst and string.format("%02X", ymst) or "-",
        ymst68 and string.format("%02X", ymst68) or "-",
        bankpk and string.format("%02X", bankpk) or "-")
    pcall(FRAMES.write, FRAMES, line)
    return f
end

-- Q15: Z80 RAM 快照（8KB）
local function z80_dump(f)
    local z = string.format("%04d", f)
    local path = OUTDIR .. "/md_diag_v7_z80_f" .. z .. ".bin"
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
    console.log(ok and ("[Q15] z80 dump f" .. z) or ("[!] z80 dump 失败 f" .. z))
end

-- 帧界采样（VS）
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
    end, "md_v7_vs")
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

    -- oracle 六列 (v4/v5/v6 口径)
    local ready_hi = peekb(0x1F2A, Z80) or 0
    local ready_lo = peekb(0x1F2B, Z80) or 0
    local v807 = r16be(0xFFF807, MAIN) or 0
    local v512 = r16be(0xFFF512, MAIN) or 0
    local v510 = r16be(0xFFF510, MAIN) or 0
    local v563 = r16be(0xFFF563, MAIN) or 0

    local zsum = 0
    local z80_cur = bulk_read(Z80, 0x2000)
    if z80_cur ~= nil then
        local n = 0x2000
        for i = 1, n do
            local b = bulk_get(z80_cur, i)
            zsum = zsum + b
        end
        if z80_prev == nil then z80_prev = {} end
        for i = 1, n do z80_prev[i] = bulk_get(z80_cur, i) end
    else
        for i = 0, 0x1FFF do zsum = zsum + (peekb(i, Z80) or 0) end
    end
    if f % 10 == 0 or zsum_rule_prev == nil then zsum_rule_prev = zsum end

    ORACLE:write(string.format("%d,%d,%d,%d,%d,%d,%s,\n",
        f, ready_hi * 256 + ready_lo, v807, v512, v510, v563, tostring(zsum_rule_prev)))

    -- Q15: Z80 RAM 快照帧
    if Z80_SNAP_FRAMES[f] then z80_dump(f) end

    flush_events()

    if f % REG_EVERY == 0 then
        EV:write(string.format("%d,REGS,-,-,m68k=%s,-\n", f, hx6(regval(R68_PC))))
    end

    if f % 600 == 0 then
        console.log(string.format("f=%d ready=%04X 512=%04X 510=%04X 563=%04X sum=%d ym68k=%d timer=%d bank=%s poll=%d clear=%d ev=%d",
            fr, ready_hi * 256 + ready_lo, v512, v510, v563, zsum_rule_prev,
            n_ym_w, n_ym_timer,
            bank_cur == nil and "-" or string.format("%02X", bank_cur),
            n_r_a01f2a, n_w_a01f2a, stat.logged))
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
        console.log("  - md_diag_v7_z80_f*.bin (见配置 Z80_SNAP_FRAMES)")
        console.log(string.format("[统计] 事件 总=%d 记录=%d 钩子 成功=%d 失败=%d",
            stat.total, stat.logged, HOOK_OK, HOOK_FAIL))
        console.log(string.format("[计数] ym68k=%d ym24_27_68k=%d bank68k=%d poll=%d clear=%d",
            n_ym_w, n_ym_timer, n_bank_68, n_r_a01f2a, n_w_a01f2a))
        console.log("[下一步] 把输出目录里全部 md_diag_v7_* 文件打包发回给 AI")
        FRAMES:close(); EV:close(); ORACLE:close()
        return
    end

    emu.frameadvance()
end
