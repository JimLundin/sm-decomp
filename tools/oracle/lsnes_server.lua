-- The lsnes backend's server (crates/oracle/src/lsnes.rs). lsnes rr2-beta23
-- (bsnes v085 core) runs it as a separate process; no emulator code is linked.
--
-- Requests arrive on stdin, one line each. The first is read at start and
-- each later one right after the previous record:
--   S <pad hex> <registers|full> [<next pad hex>]
--                                step: this frame's pad, then run to its cut;
--                                the next step's pad, when the client knows it
--   T <ppu|ppu-and-apu>         select the optional record streams
--   V <path>                     save the state at the frame boundary that
--                                ends the coming step: after its cut, or
--                                inside its NMI, but before the next NMI
--   W <offset hex> <word hex>    write a little-endian word to work RAM
--                                ($7E:0000 + offset); asked for before a
--                                resumed run's state has loaded, right
--                                after it loads
--   Q                            quit
-- One record per video frame, cut at the NMI handler's RTI, or at lsnes's
-- frame boundary (line 241) in a frame without an NMI. It is written to
-- OH_RECORD (overwritten each time) and announced on stdout as "R <bytes>":
-- at the boundary, or at the RTI when the NMI outlasts the boundary.
--
-- lsnes commits a frame's input at its start (on_input, at the boundary), and
-- input.set has no effect anywhere else. An NMI that outlasts the boundary
-- returns early in the next lsnes frame, whose input is already committed,
-- so that frame takes the next pad the client announced with this step; the
-- next step must then bring the same pad. Without an announced pad such a
-- frame is still cut at the boundary, with its NMI running.
local unpack = table.unpack or unpack
local record_path = assert(os.getenv("OH_RECORD"), "set OH_RECORD")
-- Lua errors in callbacks otherwise reach only lsnes.log; keep them here too.
local log_path = os.getenv("OH_LOG")

local function log(text)
    if log_path == nil then return end
    local file = io.open(log_path, "a")
    if file then file:write(text, "\n"); file:close() end
end

-- Run a callback under a handler that logs the error with its traceback and
-- quits, so a failing script ends the run instead of desyncing it. Only for
-- the frame callbacks: wrapping the memory callbacks costs speed in the hot
-- ones (joypad reads, wait loops) and the cut.
local function guarded(callback)
    return function(...)
        local ok, message = xpcall(callback, debug.traceback, ...)
        if not ok then
            log("frame " .. tostring(movie.currentframe()) .. ": " .. tostring(message))
            exec("quit-emulator")
        end
    end
end
-- Native NMI vector target ($00:FFEA), the game's wait sites (game::WAIT_SITES).
local BUS = 0x1000000
local NMI = memory.readword(BUS + 0xFFEA)
local WAIT_ENTRIES = {0x808338, 0x858136, 0x8584A3}

-- The NMI handler's own RTI, found once from the ROM: the vector's
-- `REP #$30; JML handler`, then the handler's one epilogue, which pops what its
-- prologue pushed (PLY PLX PLA PLD PLB RTI). A callback that stays registered
-- there takes the cut. Unregistering a callback from inside lsnes's dispatcher
-- made lsnes call the freed entry (docs/ORACLE.md, Pitfalls: "lsnes crashes").
local function find_rti()
    local function byte(address) return memory.readbyte(BUS + address) end
    assert(byte(NMI) == 0xC2 and byte(NMI + 1) == 0x30 and byte(NMI + 2) == 0x5C,
        "NMI vector is not REP #$30; JML")
    local handler = byte(NMI + 3) + byte(NMI + 4) * 256 + byte(NMI + 5) * 65536
    local epilogue = {0x7A, 0xFA, 0x68, 0x2B, 0xAB, 0x40}
    local found = nil
    for at = handler, handler + 0x200 - #epilogue do
        local matches = true
        for offset, value in ipairs(epilogue) do
            if byte(at + offset - 1) ~= value then matches = false; break end
        end
        if matches then
            assert(found == nil, "NMI handler has more than one epilogue")
            found = at + #epilogue - 1
        end
    end
    return assert(found, "NMI handler epilogue not found")
end
local NMI_RTI = find_rti()

local pad, capture_mode = 0, "full"
-- The next step's pad, as announced; the pad committed ahead for the frame
-- after a boundary inside an NMI; the save that waits for this step's boundary.
local next_pad, committed, save_path = nil, nil, nil
-- A resumed state saved inside an NMI returns from it first, with the counts
-- of a step already recorded: they restart at that RTI.
local start = os.getenv("OH_START")
local nmi = start and "resumed" or "outside"
-- nmi_frame: the lsnes frame the running NMI began in, the record's frame
-- even when the NMI returns in the next one.
local nmi_s, nmi_pc, nmi_frame
local reads, nmi_reads = 0, 0
local wait_entry = nil
-- Work-RAM writes waiting for the start state: a load requested at start
-- happens at the coming frame boundary, after the first requests are read.
local pending_writes = start and {}

local function write_word(offset, value)
    memory.writeword(0x7E0000 + offset, value)
end

local function u8(v) return string.char(v % 256) end
local function u16(v) return string.char(v % 256, math.floor(v / 256) % 256) end
local function u32(v) return u16(v % 65536) .. u16(math.floor(v / 65536)) end

local function region(base, size)
    local bytes = memory.readregion(base, size)
    local parts = {}
    for at = 0, size - 1, 4096 do
        parts[#parts + 1] = string.char(unpack(bytes, at, math.min(at + 4095, size - 1)))
    end
    return table.concat(parts)
end

-- Stop the run: an error raised in a memory callback reaches only lsnes.log
-- and lsnes keeps running, desynced.
local function abort(message)
    log("frame " .. tostring(movie.currentframe()) .. ": " .. message)
    exec("quit-emulator")
end

-- The record's optional streams (request `T <ppu|ppu-and-apu>`),
-- appended after the memories as "OHS2", a stream tag and the parts, PPU first:
--   PPU registers  the record's PpuRegisters bytes up to `setini`, rebuilt
--                  from memory.getregisters() at the cut, then $43x0-$43xA
--   APU log        u32 count, then (W for write or R for read, port, value) for
--                  each CPU access to $2140-$2143 in the interval
-- Without a T request the record has no streams section.
local streams = nil
local registration = "pending"
local apu_log, apu_cut, ppu_cut = {}, {}, ""

local function set_streams(choice)
    if choice ~= "ppu" and choice ~= "ppu-and-apu" then
        abort("bad streams request: " .. choice)
        return false
    end
    if choice == "ppu-and-apu" and registration == "closed" then
        abort("APU log asked for after the first step")
        return false
    end
    streams = choice
    if choice == "ppu" or registration == "registered" then return true end
    -- Registered from the main chunk only, as with every callback here.
    registration = "registered"
    -- In every bank that maps the I/O page ($00-$3F, $80-$BF): the game
    -- reaches the ports through its data bank too ($82, $85), not only
    -- through $00 and $80.
    for bank = 0x00, 0xBF do
        for port = 0, 3 do
            if bank < 0x40 or bank >= 0x80 then
                local address = BUS + bank * 0x10000 + 0x2140 + port
                memory.registerwrite(address, function(_, value)
                    if streams == "ppu-and-apu" then apu_log[#apu_log + 1] = "W" .. string.char(port, value) end
                end)
                memory.registerread(address, function(_, value)
                    if streams == "ppu-and-apu" then apu_log[#apu_log + 1] = "R" .. string.char(port, value) end
                end)
            end
        end
    end
    return true
end

local function bit(value) return (value == true or value == 1) and 1 or 0 end

-- The registers as the game wrote them, rebuilt from bsnes's decoded fields.
local function ppu_bytes(r)
    local function g(name) return r["ppu_" .. name] end
    local function bits(name, order)
        local value = 0
        for shift, index in ipairs(order) do
            if index then value = value + bit(g(name .. "[" .. index .. "]")) * 2 ^ (shift - 1) end
        end
        return value
    end
    local out = {}
    local function byte(v) out[#out + 1] = u8(v) end
    local function word(v) out[#out + 1] = u16(v) end
    byte(bit(g("display_disabled")) * 128 + g("display_brightness"))
    byte(g("oam_basesize") * 32 + g("oam_nameselect") * 8 + math.floor(g("oam_tdaddr") / 16384))
    byte(bits("bg_tilesize", {0, 1, 2, 3}) * 16 + bit(g("bg3_priority")) * 8 + g("bg_mode"))
    byte(g("mosaic_size") * 16 + bits("mosaic_enabled", {0, 1, 2, 3}))
    for layer = 0, 3 do
        byte(math.floor(g("bg_scaddr[" .. layer .. "]") / 512) + g("bg_scsize[" .. layer .. "]"))
    end
    byte(math.floor(g("bg_tdaddr[0]") / 8192) + math.floor(g("bg_tdaddr[1]") / 512))
    byte(math.floor(g("bg_tdaddr[2]") / 8192) + math.floor(g("bg_tdaddr[3]") / 512))
    for layer = 0, 3 do
        word(g("bg_hofs[" .. layer .. "]") % 1024)
        word(g("bg_vofs[" .. layer .. "]") % 1024)
    end
    byte(g("mode7_repeat") * 64 + bit(g("mode7_vflip")) * 2 + bit(g("mode7_hflip")))
    for _, name in ipairs({"m7a", "m7b", "m7c", "m7d", "m7x", "m7y"}) do word(g(name)) end
    local function window_pair(low, high)
        local function nibble(index)
            return bit(g("window1_invert[" .. index .. "]")) + bit(g("window1_enabled[" .. index .. "]")) * 2
                + bit(g("window2_invert[" .. index .. "]")) * 4 + bit(g("window2_enabled[" .. index .. "]")) * 8
        end
        return nibble(low) + nibble(high) * 16
    end
    byte(window_pair(0, 1)); byte(window_pair(2, 3)); byte(window_pair(4, 5))
    for _, name in ipairs({"window1_left", "window1_right", "window2_left", "window2_right"}) do byte(g(name)) end
    byte(g("window_mask[0]") + g("window_mask[1]") * 4 + g("window_mask[2]") * 16 + g("window_mask[3]") * 64)
    byte(g("window_mask[4]") + g("window_mask[5]") * 4)
    local layers = {0, 1, 2, 3, 4}
    byte(bits("bg_enabled", layers)); byte(bits("bgsub_enabled", layers))
    byte(bits("window_enabled", layers)); byte(bits("sub_window_enabled", layers))
    byte(g("color_mask") * 64 + g("colorsub_mask") * 16 + bit(g("addsub_mode")) * 2 + bit(g("direct_color")))
    byte(bit(g("color_mode")) * 128 + bit(g("color_halve")) * 64 + bits("color_enabled", {0, 1, 2, 3, 4, 5}))
    byte(g("color_r")); byte(g("color_g")); byte(g("color_b"))
    byte(bit(g("mode7_extbg")) * 64 + bit(g("pseudo_hires")) * 8 + bit(g("overscan")) * 4
        + bit(g("oam_interlace")) * 2 + bit(g("interlace")))
    for channel = 0, 7 do
        for offset = 0, 10 do byte(memory.readbyte(BUS + 0x4300 + channel * 16 + offset)) end
    end
    return table.concat(out)
end

-- At the cut: the PPU registers, and the APU accesses up to it.
local function cut_streams(r)
    if streams then ppu_cut = ppu_bytes(r) end
    apu_cut, apu_log = apu_log, {}
end

local function send_streams()
    if not streams then return "" end
    local parts = {"OHS2", streams == "ppu" and "P" or "A", ppu_cut}
    if streams == "ppu-and-apu" then
        parts[#parts + 1] = u32(#apu_cut)
        parts[#parts + 1] = table.concat(apu_cut)
    end
    return table.concat(parts)
end

local function read_request()
    while true do
        local line = io.stdin:read("*l")
        if line == nil or line == "Q" then exec("quit-emulator"); return end
        local op, rest = line:match("^(%u) (.+)$")
        if op == "S" then
            local hex, mode, ahead = rest:match("^(%x+) (%a+) (%x+)$")
            if hex == nil then hex, mode = rest:match("^(%x+) (%a+)$") end
            local requested = hex and tonumber(hex, 16)
            local preview = ahead and tonumber(ahead, 16)
            if not requested or requested > 0xFFFF or (preview and preview > 0xFFFF)
                or (mode ~= "registers" and mode ~= "full") then
                abort("bad request: " .. line)
                return
            end
            pad, capture_mode = requested, mode
            next_pad = preview
            if committed ~= nil and committed ~= pad then
                abort(string.format("step pad %04x, announced %04x", pad, committed))
                return
            end
            committed = nil
            return
        elseif op == "V" then
            save_path = rest
        elseif op == "T" then
            if not set_streams(rest) then return end
        elseif op == "W" then
            local offset, value = rest:match("^(%x+) (%x+)$")
            offset = offset and tonumber(offset, 16)
            value = value and tonumber(value, 16)
            if not offset or offset >= 0x20000 - 1 or not value or value >= 0x10000 then
                abort("bad write: " .. line)
                return
            end
            if pending_writes then
                pending_writes[#pending_writes + 1] = {offset, value}
            else
                write_word(offset, value)
            end
        else
            abort("bad request: " .. line)
            return
        end
    end
end

local captured
local delivery = "pending"

-- r: the CPU registers, as memory.getregisters() returns them.
local cut_tags = {returned = 0, vblank = 1, running = 2}
local cpu_modes = {[0] = "N", [1] = "E"}
local function capture(kind, pc, r)
    local mode = assert(cpu_modes[r.e], "invalid CPU mode")
    -- The header preserves the recorder's standard scan observation. SETINI is in the PPU stream.
    local parts = {
        "OHR2", u8(cut_tags[kind]), u32(pc), nmi_reads > 0 and "R" or "S", u32(reads),
        wait_entry and ("W" .. u16(wait_entry[1]) .. u16(wait_entry[2])) or ("N" .. u16(0) .. u16(0)),
        "S", u32(kind == "vblank" and movie.currentframe() or nmi_frame), u16(pad),
        u16(r.a), u16(r.x), u16(r.y), u16(r.s), u16(r.pc % 65536), u16(r.d),
        u8(r.pb), u8(r.db), u8(r.p), mode,
        capture_mode == "full" and "F" or "R",
    }
    if capture_mode == "full" then
        parts[#parts + 1] = region(0x7E0000, 0x20000)
        parts[#parts + 1] = region(0x10000, 0x10000)
        parts[#parts + 1] = region(0x21000, 0x200)
        parts[#parts + 1] = region(0x20000, 0x220)
        parts[#parts + 1] = region(0x10000000, 0x2000)
    end
    captured = table.concat(parts)
    cut_streams(r)
end

-- One record per step; then the next requests.
-- The watched-PC trace (OH_TRACE: hex addresses, comma-separated; OH_TRACE_LOG):
-- the beam at each watched address, and a "cut" line after each record, so the
-- client's steps delimit the trace. lsnes fires exec callbacks on operand fetches too, so watch
-- instruction starts only. A write callback on $420B never fired here.
local trace_path = os.getenv("OH_TRACE_LOG")
local trace = {}

local function trace_cut()
    if trace_path == nil then return end
    trace[#trace + 1] = "cut " .. tostring(movie.currentframe())
    local file = io.open(trace_path, "a")
    if file then file:write(table.concat(trace, "\n"), "\n"); file:close() end
    trace = {}
end

local function send()
    trace_cut()
    local data = captured .. send_streams()
    local file = assert(io.open(record_path, "wb"))
    assert(file:write(data))
    assert(file:close())
    io.stdout:write("R " .. #data .. "\n")
    io.stdout:flush()
    captured, reads, wait_entry = nil, 0, nil
    read_request()
end

local function stack_byte(s, offset)
    return memory.readbyte(0x7E0000 + (s + offset) % 0x2000)
end

-- The cut: the handler's RTI with S back at the NMI's S, so the RTI returns to
-- the interrupted instruction. The record holds the registers after the RTI:
-- it pops P, PC and PB, and with P.x set the index registers' high bytes clear.
-- PC is the interrupted instruction's address, the one the RTI returns to (an
-- exec callback at that instruction would report one past it).
memory.registerexec(BUS + NMI_RTI, function()
    if nmi == "resumed" then
        nmi, reads, wait_entry = "outside", 0, nil
        return
    end
    if nmi ~= "running" then return end
    local r = memory.getregisters()
    if r.s ~= nmi_s then return end
    nmi = "outside"
    if captured ~= nil then return end
    local p = stack_byte(nmi_s, 1)
    r.s, r.p = (nmi_s + 4) % 65536, p
    r.pc, r.pb = nmi_pc % 65536, math.floor(nmi_pc / 65536)
    if math.floor(p / 16) % 2 == 1 then r.x, r.y = r.x % 256, r.y % 256 end
    capture("returned", nmi_pc, r)
    if delivery == "return" then
        delivery = "pending"
        send()
    end
end)

memory.registerexec(BUS + NMI, function()
    if nmi == "running" then return end
    local s = memory.getregisters().s
    nmi_s = s
    nmi_pc = stack_byte(s, 2) + stack_byte(s, 3) * 256 + stack_byte(s, 4) * 65536
    nmi, nmi_reads = "running", 0
    nmi_frame = movie.currentframe()
end)
for _, bank in ipairs({0x00, 0x80}) do
    for address = 0x4218, 0x421F do
        memory.registerread(BUS + bank * 0x10000 + address, function()
            reads = reads + 1
            if nmi == "running" then nmi_reads = nmi_reads + 1 end
        end)
    end
end
for _, entry in ipairs(WAIT_ENTRIES) do
    memory.registerexec(BUS + entry, function()
        if wait_entry == nil then
            local r = memory.getregisters()
            wait_entry = {r.vcounter, r.hcounter}
        end
    end)
end

on_input = guarded(function()
    local frame_pad = committed or pad
    for index = 0, 11 do
        input.set(0, index, math.floor(frame_pad / 2 ^ (15 - index)) % 2)
    end
end)

on_frame_emulated = guarded(function()
    if save_path ~= nil then
        exec("save-state " .. save_path)
        save_path = nil
    end
    if captured == nil and nmi == "running" and next_pad ~= nil then
        delivery, committed = "return", next_pad
        return
    end
    if captured == nil then
        local r = memory.getregisters()
        if nmi == "running" then capture("running", nmi_pc, r) else capture("vblank", 0, r) end
    end
    delivery = "boundary"
end)

-- lsnes runs on_frame after on_frame_emulated, before the next frame's
-- on_input. A record due at the boundary is sent here; a record owed to the
-- RTI is sent there, inside the next lsnes frame.
on_frame = guarded(function()
    if delivery ~= "boundary" then return end
    delivery = "pending"
    send()
end)

-- The start state is in: apply the writes asked for before it loaded. A save
-- requested now would land a frame later (lsnes saves before it loads at a
-- boundary, and a save asked for here waits for the next one), so an edited
-- seed is its base state plus these writes (crates/oracle/src/lsnes.rs).
on_post_load = guarded(function()
    local writes = pending_writes
    if not writes then return end
    pending_writes = nil
    for _, write in ipairs(writes) do write_word(write[1], write[2]) end
end)

if trace_path ~= nil then
    -- Hits from this lsnes frame on (OH_TRACE_FROM); cut lines always.
    local trace_from = tonumber(os.getenv("OH_TRACE_FROM") or "0")
    local peek = tonumber(os.getenv("OH_TRACE_PEEK") or "", 16)
    for hex in string.gmatch(os.getenv("OH_TRACE") or "", "%x+") do
        local address = tonumber(hex, 16)
        memory.registerexec(BUS + address, function()
            if movie.currentframe() < trace_from then return end
            local r = memory.getregisters()
            local line = string.format("pc %06x %d %d", address, r.vcounter, r.hcounter)
            if peek and address ~= NMI_RTI then
                line = line .. string.format(" %02x%02x%02x%02x",
                    memory.readbyte(0x7E0000 + peek), memory.readbyte(0x7E0001 + peek),
                    memory.readbyte(0x7E0002 + peek), memory.readbyte(0x7E0003 + peek))
            end
            trace[#trace + 1] = line
        end)
    end
end

exec("set-speed turbo")
-- A resumed run. On the command line a state's core type (snes_ntsc) does not
-- match the ROM's (SNES) and lsnes hangs, so the script loads it: read-write,
-- so on_input still sets the pads, at the coming frame boundary, before any
-- frame is emulated.
if start then exec("load-state " .. start) end
read_request()
if registration == "pending" then registration = "closed" end
