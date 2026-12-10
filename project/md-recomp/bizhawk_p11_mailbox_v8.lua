-- bizhawk_p11_mailbox_v8.lua
-- [!] 已作废 (2026-12-10 修正轮): v8.0 存在三处缺陷, 用户实测加载即崩
--     (line 69 "attempt to call a nil value (field 'registerread')"):
--       (1) memory.registerread/registerwrite 在 BizHawk 2.11.1 已删除
--         (v2 轮已记录过 v1 同坑, v8 误回退 v1 API);
--       (2) 写回调签名误用 (addr,size,value), 实际 (addr,val,prev) ——
--         即使不崩, W_* 事件也会记成"写前旧值";
--       (3) 主循环 for line=1,262 emu.frameadvance() —— frameadvance 是
--         整帧推进, "逻辑帧"=262 真实帧, 快照帧号全错且要跑数小时。
--     修复版 = bizhawk_p11_mailbox_v9.lua (同目录)。请加载 v9。
-- P11/P12 观测脚本 v8.0（基于 v7.3 基线扩展）
-- 目的：为流播放节奏/通道状态机分歧提供 GPGX 侧逐帧观测
--
-- 新增（相对 v7.3）：
--   1. 逐行采样 Z80 RAM $1FFF（信号量）——记录每帧 $1FFF==1 的行窗口
--      （kind=FFF 行：frame,line,value），用于对齐引擎侧流自旋窗口；
--   2. 逐帧快照新增列：z1ffb/z1ffc/z1ffd/z1f2c（v7 已有 z1ffe/z1f2a）；
--   3. 事件钩子新增：W_A01FFB / W_A01FFD（68k 侧邮箱参数/标志写，
--      M68K BUS scope 下 68k 写可钩）；
--   4. 保留 v7.3 全部观测（R_A01F2A/W_A01F2A/YM0W/YM1W/ZW 邮箱写、
--      Z80 RAM 快照、INFO 行）。
--
-- 用法（BizHawk 2.11.1，Genesis Plus GX 核心，Genesis 游戏）：
--   1. 打开 ROM md_yuyusfws.BIN；
--   2.加载本脚本（ScriptHawk 或 Lua Console）；
--   3. 从上电运行至目标帧数（建议 ≥1800 帧）；
--   4. 输出文件在 BizHawk 目录下 ./md_diag_v8_*.{csv,bin}；
--   5. 回传整个 md_diag_v8_* 文件集。
--
-- 输出：
--   md_diag_v8_frames.csv  逐帧快照（VE/HI 两相位行）
--   md_diag_v8_events.csv  事件流（R_A01F2A/W_A01F2A/YM0W/YM1W/ZW/W_A01FFB/W_A01FFD/FFF）
--   md_diag_v8_z80_fNNNN.bin  Z80 RAM 快照（帧 733/750/800/900/1200/1800）
--   md_diag_v8_INFO 行含版本与钩子自检

console.log("[!] v8.0 已作废(三缺陷: 2.11.1 已删除 registerread/write 致 line69 崩溃 / 写回调签名错 / 262x 帧语义错)。请加载 bizhawk_p11_mailbox_v9.lua。本脚本拒绝运行。")
do return end

local FRAMES = 1800          -- 目标帧数（可按需改）
local SNAP_FRAMES = {[733]=true,[750]=true,[800]=true,[900]=true,[1200]=true,[1800]=true}
local POLL_LOG_PER_FRAME = 8 -- R_A01F2A 常规采样限流（值翻转不限）

-- ---- 域与回调可用性自检（v7.3 实测口径）----
local doms = memory.getmemorydomainlist()
local has_mbus = false
for _, d in ipairs(doms) do
    if d == "M68K BUS" then has_mbus = true end
end
local mbus_peek_ram = "N"    -- v7.3 实测：M68K BUS peek 不真实分发 RAM 镜像读

local z80_ram -- "Z80 RAM" 域（0x2000）
for _, d in ipairs(doms) do
    if d == "Z80 RAM" then z80_ram = d end
end

local f_out = assert(io.open("md_diag_v8_frames.csv", "w"))
local e_out = assert(io.open("md_diag_v8_events.csv", "w"))
f_out:write("frame,phase,f50e,f512,f510,ready_1f2a,z1f2c,z1f2e,z1f30,z1ffe,z1ffb,z1ffc,z1ffd,fff1_lines,ym_w_68k,ym_timer_w_68k,ym_st,bank_peek\n")
e_out:write("frame,kind,dom,addr,value,pc\n")

local frame = 0
local fff1_lines = 0        -- 本帧 $1FFF==1 的行计数
local poll_cnt = 0
local poll_last = nil
local n_r, n_w = 0, 0

local function rd_mbus(addr) return memory.read_u8(addr, "M68K BUS") end
local function rd_z80(addr)
    if z80_ram then return memory.read_u8(addr, z80_ram) end
    return nil
end
local function rd_wram(addr) return memory.read_u8(addr, "68K RAM") end

local function emit(kind, dom, addr, value, pc)
    e_out:write(string.format("%d,%s,%s,%s,%02X,%s\n", frame, kind, dom, addr, value, pc or "-"))
end

-- ---- 事件钩子（M68K BUS scope：68k 侧访问可钩）----
if has_mbus then
    -- R_A01F2A：68k 读 ready 字（镜像 Lua v7 R_A01F2A）
    memory.registerread(0xA01F2A, 1, function()
        local v = memory.read_u8(0xA01F2A, "M68K BUS")
        n_r = n_r + 1
        local flip = (poll_last == nil) or (poll_last ~= v)
        if poll_cnt < POLL_LOG_PER_FRAME or flip then
            poll_cnt = poll_cnt + 1
            poll_last = v
            emit("R_A01F2A", "MAIN", "A01F2A", v)
        end
    end)
    -- W_A01F2A：68k 写 ready 字
    memory.registerwrite(0xA01F2A, 1, function(addr, size, value)
        n_w = n_w + 1
        emit("W_A01F2A", "MAIN", "A01F2A", value)
    end)
    -- YM2612 68k 直写（v7 口径）
    for a, k in pairs({[0xA04000]="YM0W",[0xA04002]="YM1W"}) do
        -- 锁存口与数据口分开：数据口 0xA04001/0xA04003 才是有效写
    end
    memory.registerwrite(0xA04001, 1, function(addr, size, value)
        emit("YM0W", "MAIN", "A04001", memory.read_u8(0xA04000, "M68K BUS"))
    end)
    memory.registerwrite(0xA04003, 1, function(addr, size, value)
        emit("YM1W", "MAIN", "A04003", memory.read_u8(0xA04002, "M68K BUS"))
    end)
    -- v8 新增：68k 邮箱参数/标志写
    memory.registerwrite(0xA01FFB, 1, function(addr, size, value)
        emit("W_A01FFB", "MAIN", "A01FFB", value)
    end)
    memory.registerwrite(0xA01FFD, 1, function(addr, size, value)
        emit("W_A01FFD", "MAIN", "A01FFD", value)
    end)
    memory.registerwrite(0xA01FFE, 1, function(addr, size, value)
        emit("W_A01FFE", "MAIN", "A01FFE", value)
    end)
end

-- Z80 RAM 域直读的邮箱写镜像（v7 ZW 口径：$1F2A/$1FFE/$1FFF/$1FFD/$1FFC）
-- 注：v7.3 实测 M68K BUS scope 的 Z80 域写钩子不可用，此处仍以逐行采样替代；
--     若 BizHawk 版本支持 "Z80 RAM" 域 registerwrite，则自动启用。
if z80_ram and memory.registerwrite ~= nil then
    local ok_zw = pcall(function()
        memory.registerwrite(0x1FFD, 1, function(addr, size, value)
            if z80_ram and memory.getcurrentmemorydomainname() == z80_ram then
                emit("ZW", z80_ram, "1FFD", value)
            end
        end)
    end)
end

-- ---- INFO 行 ----
local function info()
    local hooks = string.format("R_A01F2A=%s;W_A01F2A=%s;W_A01FFB=%s;W_A01FFD=%s;W_A01FFE=%s;YM0W=%s;YM1W=%s",
        has_mbus and "OK" or "-", has_mbus and "OK" or "-", has_mbus and "OK" or "-",
        has_mbus and "OK" or "-", has_mbus and "OK" or "-", has_mbus and "OK" or "-", has_mbus and "OK" or "-")
    local line = string.format(
        "0,INFO,-,-,ver=2.11.1 rom=md yuyusfws script=v8.0 doms=%s cur=M68K BUS mbus_peek_ram=%s hooks=%s,-",
        table.concat(doms, ";"), mbus_peek_ram, hooks)
    e_out:write(line .. "\n")
end
info()

-- ---- 主循环：逐帧逐行 ----
local bank_hint = "-"
while frame < FRAMES do
    for line = 1, 262 do
        emu.frameadvance()  -- 一行 = 一帧推进的近似口径（v7 同款：以帧为粒度）
        -- v8 逐行采样 $1FFF（信号量窗口）
        local fff = rd_z80(0x1FFF)
        if fff == 1 then
            fff1_lines = fff1_lines + 1
            emit("FFF", z80_ram or "Z80 RAM", "1FFF", 1, tostring(line))
        end
    end
    -- 帧界快照（v7 VE 相位口径 + v8 新列）
    local f = frame
    local function snap(phase)
        f_out:write(string.format("%d,%s,%02X,%04X,%04X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%02X,%d,%d,%d,%s,%s\n",
            f, phase,
            rd_wram(0xF50E) or 0, rd_wram(0xF512) or 0, rd_wram(0xF510) or 0,
            rd_mbus(0xA01F2A) or 0,
            rd_z80(0x1F2C) or 0, rd_z80(0x1F2E) or 0, rd_z80(0x1F30) or 0,
            rd_z80(0x1FFE) or 0,
            rd_z80(0x1FFB) or 0, rd_z80(0x1FFC) or 0, rd_z80(0x1FFD) or 0,
            fff1_lines,
            0, 0, "-", bank_hint))
    end
    snap("VE")
    fff1_lines = 0
    poll_cnt = 0
    poll_last = nil
    frame = frame + 1
    -- Z80 RAM 快照
    if SNAP_FRAMES[frame] and z80_ram then
        local out = assert(io.open(string.format("md_diag_v8_z80_f%04d.bin", frame), "wb"))
        for a = 0, 0x1FFF do
            out:write(string.char(rd_z80(a) or 0))
        end
        out:close()
    end
end

f_out:close()
e_out:close()
print(string.format("v8 dump 完成: %d 帧, R_A01F2A=%d W_A01F2A=%d", frame, n_r, n_w))
