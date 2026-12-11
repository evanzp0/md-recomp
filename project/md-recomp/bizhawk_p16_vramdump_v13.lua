-- ============================================================================
-- bizhawk_p16_vramdump_v13.lua  (P17 前置 · VRAM/CRAM/VSRAM/寄存器 全量快照)
-- 适用环境: BizHawk 2.11.1 (NLua) + Genesis Plus GX (gpgx64) 核心
--           ROM: md_yuyusfws.BIN (NTSC, MAME_YM2612)
--
-- 用途: P16（ADR-0038 DMA 语义修复）之后引擎 VRAM 内容已变，2.2 人工关卡
--       前置的 VRAM 重对拍需要 GPGX 侧 oracle。本脚本在指定帧一次性导出:
--         VRAM 64KB / CRAM 128B / VSRAM 80B / VDP 寄存器 32B / Z80 RAM 8KB
--       输出文件名 md_diag_v13_*，与 v9-v12 事件流脚本互不混包。
--
--   ★ 与 v12 的关系: v12（bizhawk_p15_cmdsource_v12.lua）是事件流脚本，
--     已随第十九/二十轮回传并被 P16 消费完毕，无需重跑。本脚本独立运行，
--     只做快照，不挂事件钩子，对帧率无影响。
--
-- 用法:
--   1) 只挂这一个 Lua 脚本; 运行中不要暂停 / 帧步进 / 拖动进度条
--   2) BizHawk 打开 ROM (gpgx64 核心, NTSC, MAME_YM2612) → Lua Console
--      → Open Script
--   3) 若 framecount 已非 0, 脚本自动 reboot 对齐 frame 0
--   4) 跑满 f=0..800 自动停止（约 1-2 分钟）
--   5) 结束后把输出目录里所有 md_diag_v13_* 文件打包发回
--      （先删除此前旧版本遗留的 md_diag_v9_*/v10_*/v11_*/v12_* 文件,
--        避免混包; 本脚本输出文件名带 fNNNN, 请勿改名）
--
-- 输出:
--   md_diag_v13_vram_fNNNN.bin   VRAM 64KB 全量
--   md_diag_v13_cram_fNNNN.bin   CRAM 128B（64 字 × 9-bit 格式原始字节）
--   md_diag_v13_vsram_fNNNN.bin  VSRAM 80B
--   md_diag_v13_regs_fNNNN.txt   VDP 寄存器 32 个（hex 文本，每行 reg=xx）
--   md_diag_v13_z80_fNNNN.bin    Z80 RAM 8KB（状态交叉核对用）
-- ============================================================================

-- ------------------------------- 配置区 ------------------------------------
local OUT_DIR_OVERRIDE = "/home/evan/Documents/md-recomp/dump"
local STOP_FRAME       = 800
-- 快照帧: 240=标题稳定画面; 700=VM 启动前; 744=VM 启动帧; 750/760=ready 窗口
local SNAP_FRAMES      = {[240]=1, [700]=1, [744]=1, [750]=1, [760]=1}

-- ------------------------------- 域探测 ------------------------------------
local g_done = false

local function resolve_dom(subs, excl)
    local doms = memory.getmemorydomainlist()
    for _, name in ipairs(doms) do
        local hit = true
        for _, sub in ipairs(subs) do
            if not string.find(string.lower(name), string.lower(sub), 1, true) then
                hit = false
                break
            end
        end
        if hit and excl then
            for _, ex in ipairs(excl) do
                if string.find(string.lower(name), string.lower(ex), 1, true) then
                    hit = false
                    break
                end
            end
        end
        if hit then return name end
    end
    return nil
end

local DOM_VRAM  = resolve_dom({ "VRAM" })
local DOM_CRAM  = resolve_dom({ "CRAM" })
local DOM_VSRAM = resolve_dom({ "VSRAM" })
local DOM_Z80   = resolve_dom({ "Z80", "RAM" })
local DOM_BUS   = resolve_dom({ "Z80", "BUS" }, { "RAM" })

-- ------------------------------- 输出目录 ----------------------------------
local function pick_outdir()
    local cands = {}
    if OUT_DIR_OVERRIDE and #OUT_DIR_OVERRIDE > 0 then cands[#cands + 1] = OUT_DIR_OVERRIDE end
    local home = os.getenv("HOME") or "/tmp"
    cands[#cands + 1] = home .. "/Documents/md-recomp/dump"
    cands[#cands + 1] = "/tmp/md_diag_v13"
    for _, d in ipairs(cands) do
        if home ~= "/tmp" then
            pcall(os.execute, 'mkdir -p "' .. d .. '" >/dev/null 2>&1')
        end
        local f = io.open(d .. "/.probe_v13", "w")
        if f then
            f:close()
            pcall(os.remove, d .. "/.probe_v13")
            return d
        end
    end
    return nil
end

local OUTDIR = pick_outdir()

-- ------------------------------- 快照 --------------------------------------
local function dump_block(name, dom, size, fno)
    if dom == nil then
        print("[!] 域不可用: " .. name)
        return
    end
    local path = OUTDIR .. "/md_diag_v13_" .. name .. "_f" .. string.format("%04d", fno) .. ".bin"
    local ok, err = pcall(function()
        local fh = io.open(path, "wb")
        if not fh then error("open fail") end
        -- 分块读取（64KB 一次读完会触发 NLua 表开销, 每 4KB 一批）
        for base = 0, size - 1, 4096 do
            local n = math.min(4096, size - base)
            local bytes = {}
            for i = 0, n - 1 do
                local v = memory.read_u8(base + i, dom)
                bytes[#bytes + 1] = string.char(v or 0)
            end
            fh:write(table.concat(bytes))
        end
        fh:close()
    end)
    print(ok and ("[快照] " .. name .. " f" .. fno .. " → " .. path)
              or ("[!] " .. name .. " 快照失败 f" .. fno .. ": " .. tostring(err)))
end

local function dump_regs(fno)
    local path = OUTDIR .. "/md_diag_v13_regs_f" .. string.format("%04d", fno) .. ".txt"
    local ok, err = pcall(function()
        local fh = io.open(path, "w")
        if not fh then error("open fail") end
        -- VDP 寄存器经 Z80 总线域的 YM/bank 区不可读, 改从 VDP 状态口逐个
        -- 重建不可行; 直接用 gpgx 的 "VDP Registers" 域（若存在）
        local dom = resolve_dom({ "VDP", "REG" })
        if dom then
            local sz = memory.getmemorydomainsize(dom)
            for i = 0, math.min(31, sz - 1) do
                fh:write(string.format("reg%02d=%02X\n", i, memory.read_u8(i, dom) or 0))
            end
        else
            -- 回退: 无寄存器域时仅记录提示行（P17 可改用 savestate 方案）
            fh:write("# VDP Registers 域不存在, 请改用 BizHawk savestate 或 Hex Editor 导出\n")
        end
        fh:close()
    end)
    print(ok and ("[快照] regs f" .. fno .. " → " .. path)
              or ("[!] regs 快照失败 f" .. fno .. ": " .. tostring(err)))
end

local function take_snapshot(fno)
    print("===== 快照 f" .. fno .. " =====")
    dump_block("vram",  DOM_VRAM,  0x10000, fno)
    dump_block("cram",  DOM_CRAM,  0x80,    fno)
    dump_block("vsram", DOM_VSRAM, 0x80,    fno)
    dump_block("z80",   DOM_Z80,   0x2000,  fno)
    dump_regs(fno)
end

-- ------------------------------- 主循环 ------------------------------------
if OUTDIR == nil then
    print("[致命] 无可写输出目录, 脚本终止")
    return
end
print("[v13] 输出目录: " .. OUTDIR)
print("[v13] VRAM=" .. tostring(DOM_VRAM) .. " CRAM=" .. tostring(DOM_CRAM)
      .. " VSRAM=" .. tostring(DOM_VSRAM) .. " Z80=" .. tostring(DOM_Z80))

if emu.framecount() ~= 0 then
    print("[对齐] framecount ~= 0, reboot core ...")
    pcall(emu.reboot)
    while emu.framecount() ~= 0 do emu.frameadvance() end
end

while not g_done do
    local f = emu.framecount()
    if f > STOP_FRAME then
        g_done = true
        break
    end
    if SNAP_FRAMES[f] == 1 then
        take_snapshot(f)
    end
    emu.frameadvance()
end

print("[v13] 完成: 已到 f" .. emu.framecount() ..
      ", 快照帧 240/700/744/750/760（存在即已导出）。请回传全部 md_diag_v13_* 文件。")
