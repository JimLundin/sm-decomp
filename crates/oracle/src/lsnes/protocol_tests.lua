local script, scenario = arg[1], arg[2]
local reads, writes, instructions = {}, {}, {}
local words, commands, input_ports = {}, {}, {}
local frame, lag = 0, "read"
local bus, nmi, handler = 0x1000000, 0x9000, 0x809100
local rti, wait = handler + 5, 0x808338
local stack = 0x1FF0
local rom = {[nmi] = 0xC2, [nmi + 1] = 0x30, [nmi + 2] = 0x5C,
    [nmi + 3] = 0x00, [nmi + 4] = 0x91, [nmi + 5] = 0x80}
for offset, byte in ipairs({0x7A, 0xFA, 0x68, 0x2B, 0xAB, 0x40}) do
    rom[handler + offset - 1] = byte
end
local registers = setmetatable({a = 0x1234, x = 0xABCD, y = 0xBCDE, s = stack, pc = 0x9123,
    d = 0x0472, pb = 0x80, db = 0x7E, p = 0x24, e = 1, vcounter = 224, hcounter = 1330,
    ppu_display_brightness = 11, ppu_bg_mode = 3, ppu_mode7_extbg = 1},
    {__index = function() return 0 end})
local regions = {[0x7E0000] = {0x20000, 1}, [0x10000] = {0x10000, 2}, [0x21000] = {0x200, 3},
    [0x20000] = {0x220, 4}, [0x10000000] = {0x2000, 5}, [0] = {0x10000, 6}}

movie = {
    currentframe = function() return frame end,
    framecount = function() return 4 end,
    readonly = function() return true end,
}
input = {set = function(port, button, value)
    assert(port == 0)
    input_ports[button] = value
end}
exec = function(command) commands[#commands + 1] = command end
memory = {
    registerread = function(address, callback) reads[address] = callback end,
    registerwrite = function(address, callback) writes[address] = callback end,
    registerexec = function(address, callback) instructions[address] = callback end,
    getregisters = function() return setmetatable({}, {__index = registers}) end,
    get_lag_flag = function() return lag == "lagged" end,
    readword = function(address)
        if address == bus + 0xFFEA then return nmi end
        return words[address] or 0
    end,
    writeword = function(address, value) words[address] = value end,
    readbyte = function(address)
        if address >= bus then
            return rom[address - bus] or (address == bus + 0x437A and 0x9A or 0)
        end
        local saved = {0x10, 0x43, 0x83, 0x80}
        return saved[address - 0x7E0000 - stack] or 0
    end,
    find_vma = function(base) return {baseaddr = base, size = regions[base][1]} end,
    readregion = function(base, size)
        assert(size == regions[base][1])
        local data = {}
        for index = 0, size - 1 do data[index] = regions[base][2] end
        return data
    end,
}

local function emit(address, callbacks, value)
    if callbacks[bus + address] then callbacks[bus + address](bus + address, value) end
end

local function bytes(path)
    local file = assert(io.open(path, "rb"))
    local data = assert(file:read("*a"))
    assert(file:close())
    return data
end

local function write(path, data)
    local file = assert(io.open(path, "wb"))
    assert(file:write(data))
    assert(file:close())
end

if scenario == "lag" then
    dofile(script)
    local seed_dir = os.getenv("SM_LSNES_SEEDS")
    local seed_wait = instructions[bus + 0x808348]
    local function seed_table_contains(expected)
        if seed_dir then
            assert(bytes(seed_dir .. "/rooms.toml"):find(expected, 1, true))
        else
            assert(seed_wait == nil)
        end
    end
    local function finish_frame(counter, input_state)
        frame = frame + 1
        words[0x7E05B6], words[0x7E05B8] = counter, counter + 10
        words[0x7E0AF6], words[0x7E0AFA] = counter + 20, counter + 30
        lag = input_state
        on_frame_emulated()
    end
    words[0x7E079B], words[0x7E0998] = 0xDD58, 7
    if seed_wait then seed_wait() end
    finish_frame(1, "lagged")
    words[0x7E0998] = 8
    if seed_wait then
        seed_wait()
        assert(bytes(seed_dir .. "/rooms.toml") == "")
    end
    finish_frame(2, "read")
    if seed_wait then
        assert(bytes(seed_dir .. "/rooms.toml") == "")
        seed_wait()
        seed_wait()
    end
    seed_table_contains("movie_frame = 2\nnmi = 2")
    words[0x7E7800] = 1
    finish_frame(3, "lagged")
    if seed_wait then seed_wait() end
    seed_table_contains("room = \"DD58\"")
    words[0x7E079B] = 0x1234
    finish_frame(4, "read")
    assert(commands[#commands] == "quit-emulator")
    on_quit()
    return
end

local record = assert(os.getenv("OH_RECORD"))
local path = assert(os.getenv("OH_TEST_DIR"))
local failure = os.getenv("OH_LOG")
local function reply(name)
    local data = bytes(record)
    write(path .. "/" .. name .. ".record", data)
    return data
end

dofile(script)
if scenario == "refuse" then
    assert(commands[#commands] == "quit-emulator")
    assert(not io.open(record, "rb"))
    io.write(bytes(failure))
elseif scenario == "late-stream" then
    frame = 1
    on_frame_emulated()
    on_frame()
    assert(commands[#commands] == "quit-emulator")
    io.write(bytes(failure))
elseif scenario == "capture" then
    frame = 1
    on_input()
    assert(input_ports[0] == 1)
    emit(0x822141, writes, 0x33)
    emit(0x852143, reads, 0x56)
    on_frame_emulated()
    on_frame()
    reply("first")
    assert(commands[#commands] == "quit-emulator")
elseif scenario == "running" then
    frame = 1
    registers.e = 0
    emit(nmi, instructions)
    emit(0x804218, reads)
    on_frame_emulated()
    on_frame()
    reply("first")
    assert(commands[#commands] == "quit-emulator")
elseif scenario == "resumed" then
    assert(commands[#commands]:match("^load%-state "))
    assert(words[0x7E0123] == nil)
    on_post_load()
    assert(words[0x7E0123] == 0x5678)
    frame = 10
    registers.e = 0
    emit(wait, instructions)
    emit(0x804218, reads)
    emit(rti, instructions)
    assert(not io.open(record, "rb"))
    emit(0x804218, reads)
    emit(wait, instructions)
    emit(nmi, instructions)
    emit(0x804219, reads)
    on_frame_emulated()
    on_frame()
    assert(not io.open(record, "rb"))
    assert(commands[#commands]:match("^save%-state "))
    frame = 11
    on_input()
    assert(input_ports[1] == 1)
    emit(rti, instructions)
    local received = reply("first")
    emit(nmi, instructions)
    emit(rti, instructions)
    assert(bytes(record) == received)
    on_frame_emulated()
    on_frame()
    reply("second")
    assert(commands[#commands] == "quit-emulator")
else
    error("unknown protocol scenario")
end
