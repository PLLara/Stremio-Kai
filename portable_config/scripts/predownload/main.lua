local mp = require("mp")
local utils = require("mp.utils")
local dir = mp.get_script_directory()
local python = utils.join_path(dir, "../../../python.exe")
local worker = utils.join_path(dir, "download.py")
local status = utils.join_path(os.getenv("TEMP") or dir, "kai-download-" .. utils.getpid() .. ".txt")
local job
local overlay = mp.create_osd_overlay("ass-events")
local last_path, last_state

-- Publish only the state and percentage. Paths and torrent URLs stay local.
local function publish(value)
    mp.set_property("user-data/kai-download", value)
end

local function refresh()
    if job then
        publish(job.url == mp.get_property("path") and (job.progress or "starting") or "busy")
    else
        publish(last_path == mp.get_property("path") and last_state or "idle")
    end
end

mp.register_event("file-loaded", refresh)
mp.register_event("end-file", function() if not job then publish("idle") end end)
refresh()

local function show_progress()
    local file = io.open(status, "r")
    if not file then return end
    local done, total = file:read("*n", "*n")
    file:close()
    if not done or not total or total <= 0 then return end
    local percent = math.min(99, math.floor(done * 100 / total))
    job.progress = tostring(percent)
    refresh()
    if job.url ~= mp.get_property("path") then overlay:remove(); return end
    overlay.res_y = 720
    overlay.data = string.format(
        "{\\an8\\fs21\\bord2\\shad0\\1c&HFFFFFF&\\3c&H181421&\\pos(%d,92)}" ..
        "Baixando  %d%%   ·   %.2f / %.2f GB   ·   Ctrl+D para pausar",
        math.floor(360 * mp.get_property_number("osd-dimensions/aspect", 16/9)),
        percent, done / 1e9, total / 1e9)
    overlay:update()
end

local timer = mp.add_periodic_timer(1, show_progress)
timer:kill()

local function toggle()
    if job then
        if job.url ~= mp.get_property("path") then
            mp.osd_message("Outro vídeo está sendo baixado. Volte a ele para pausar.", 4)
            return
        end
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
    job = {url = url}
    refresh()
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
        last_path = url
        if ok and result.status == 0 and result.stdout ~= "" then
            last_state = "saved"
            mp.osd_message(result.stdout, 6)
        elseif paused then
            last_state = "paused"
            mp.osd_message("Download pausado. Use Baixar no mesmo vídeo para retomar.", 5)
        elseif ok and result.status == 1 and result.stdout ~= "" then
            last_state = "error"
            mp.osd_message(result.stdout, 6)
        else
            last_state = "error"
            mp.msg.error(result and result.stderr or "Could not start downloader")
            mp.osd_message("Falha ao iniciar o download. Verifique o Python do Kai.", 5)
        end
        refresh()
    end)
end

mp.register_script_message("toggle-download", toggle)
local browsing = false
mp.register_script_message("browse-downloads", function()
    if browsing then return end
    browsing = true
    mp.command_native_async({
        name = "subprocess",
        args = { python, worker, "--browse" },
        playback_only = false,
    }, function(ok, result)
        browsing = false
        if not ok or result.status ~= 0 then
            mp.osd_message("Não foi possível abrir os vídeos salvos. Verifique a pasta Vídeos e o MPV.", 6)
        end
    end)
end)
mp.add_key_binding("Ctrl+d", "toggle-download", toggle)
mp.register_event("shutdown", function()
    if job then mp.abort_async_command(job.id) end
    os.remove(status)
end)
