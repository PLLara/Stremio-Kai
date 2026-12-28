local mp = require("mp")
local utils = require("mp.utils")
local dir = mp.get_script_directory()
local python = utils.join_path(dir, "../../../python.exe")
local worker = utils.join_path(dir, "download.py")
local status = utils.join_path(os.getenv("TEMP") or dir, "kai-download-" .. utils.getpid() .. ".txt")
local job
local overlay = mp.create_osd_overlay("ass-events")

local function show_progress()
    local file = io.open(status, "r")
    if not file then return end
    local done, total = file:read("*n", "*n")
    file:close()
    if not done or not total or total <= 0 then return end
    overlay.res_y = 720
    overlay.data = string.format(
        "{\\an8\\fs21\\bord2\\shad0\\1c&HFFFFFF&\\3c&H181421&\\pos(%d,92)}" ..
        "Baixando  %d%%   ·   %.2f / %.2f GB   ·   Ctrl+D para pausar",
        math.floor(360 * mp.get_property_number("osd-dimensions/aspect", 16/9)),
        math.min(99, math.floor(done * 100 / total)), done / 1e9, total / 1e9)
    overlay:update()
end

local timer = mp.add_periodic_timer(1, show_progress)
timer:kill()

local function toggle()
    if job then
        job.paused = true
        mp.abort_async_command(job.id)
        return
    end
    local url = mp.get_property("path", "")
    local host = url:match("^(https?://[^/]+)/%x+/%-?%d+")
    if host ~= "http://127.0.0.1:11470" and host ~= "http://localhost:11470"
        and host ~= "https://local.strem.io:12470" then
        mp.osd_message("Abra um torrent no player para baixar.", 4)
        return
    end
    -- Keep tracker URLs and tokens out of the process arguments.
    local source = url:match("^[^?#]+")
    local filters = {}
    for filter in url:gmatch("[?&](f=[^&#]*)") do
        table.insert(filters, filter)
    end
    if #filters > 0 then source = source .. "?" .. table.concat(filters, "&") end
    os.remove(status)
    job = {}
    mp.osd_message("Preparando download…", 1)
    timer:resume()
    job.id = mp.command_native_async({
        name = "subprocess",
        args = { python, worker, status, source },
        capture_stdout = true,
        capture_stderr = true,
        playback_only = false,
    }, function(ok, result)
        timer:kill()
        overlay:remove()
        os.remove(status)
        local paused = job.paused
        job = nil
        if ok and result.status == 0 and result.stdout ~= "" then
            mp.osd_message(result.stdout, 6)
        elseif paused then
            mp.osd_message("Download pausado. Use Baixar no mesmo vídeo para retomar.", 5)
        else
            mp.msg.error(result and result.stderr or "Could not start downloader")
            mp.osd_message("Falha ao iniciar o download. Verifique o Python do Kai.", 5)
        end
    end)
end

mp.register_script_message("toggle-download", toggle)
mp.add_key_binding("Ctrl+d", "toggle-download", toggle)
mp.register_event("shutdown", function()
    if job then mp.abort_async_command(job.id) end
    os.remove(status)
end)
