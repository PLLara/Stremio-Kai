-- Private to the embedded MPV process. All window operations belong to Kai.
local mp = require "mp"
local function event(name, ...)
    mp.commandv("script-message", "kai-player", name, ...)
end
local utils = require "mp.utils"
local last, total = 0, 0
local function status()
    local pos = mp.get_property_number("time-pos")
    if not pos then return end
    last, total = pos, mp.get_property_number("duration", 0)
    event("status", tostring(pos), mp.get_property("duration", "0"),
        mp.get_property("pause", "no"), mp.get_property("volume", "100"),
        mp.get_property("mute", "no"), mp.get_property("paused-for-cache", "no"))
end
mp.add_periodic_timer(0.25, status)
-- Botões e barras respondem na hora, sem esperar o próximo quarto de segundo.
for _, name in ipairs({"pause", "volume", "mute", "paused-for-cache"}) do
    mp.observe_property(name, "native", status)
end
mp.register_event("playback-restart", status)
-- Velocidade e trechos guardados, para a faixa cinza da barra.
local function network()
    local cache = mp.get_property_native("demuxer-cache-state") or {}
    local ranges = {}
    for i, r in ipairs(cache["seekable-ranges"] or {}) do
        ranges[i] = {r.start, r["end"]}
    end
    event("network", utils.format_json({
        far = mp.get_property_native("demuxer-via-network"),
        rate = mp.get_property_number("cache-speed", 0),
        ahead = mp.get_property_number("demuxer-cache-duration", 0),
        idle = cache.idle or false,
        ranges = #ranges > 0 and ranges or nil
    }))
end
mp.add_periodic_timer(1, network)
mp.register_event("playback-restart", network)
mp.add_hook("on_unload", 20, status)
mp.register_event("end-file", function(e)
    if e.reason ~= "eof" then return end
    -- Uma conexão que cai também chega como fim de arquivo. Longe do final, não terminou.
    local near = total <= 0 or last >= total - math.max(30, total * 0.03)
    event(near and "finished" or "dropped")
end)
-- O MPV encerra logo depois do fim. Sem esta folga o aviso acima às vezes não chega ao aplicativo.
mp.add_hook("on_after_end_file", 50, function(hook)
    hook:defer()
    mp.add_timeout(0.1, function() hook:cont() end)
end)
mp.observe_property("track-list", "native", function(_, list)
    event("tracks", utils.format_json(list or {}))
end)
mp.observe_property("chapter-list", "native", function(_, list)
    event("chapters", utils.format_json(list or {}))
end)

-- The video surface and the surrounding Slint controls may receive focus in turn.
local bindings = {
    {"SPACE","pause"}, {"MBTN_LEFT","pause"}, {"MBTN_LEFT_DBL","fullscreen"},
    {"f","fullscreen"}, {"F11","fullscreen"}, {"ESC","escape"}, {"q","back"},
    {"LEFT","rewind"}, {"RIGHT","forward"}, {"UP","louder"}, {"DOWN","quieter"},
    {"WHEEL_UP","louder"}, {"WHEEL_DOWN","quieter"}, {"m","mute"},
    {"j","subtitles"}, {"a","audio"}, {"SHARP","cycle-audio"}, {"o","options"},
    {"n","next"}, {"b","previous"}, {"i","mini"}, {"ENTER","skip"}, {"s","shot"},
    {".","frame"}, {"[","slower"}, {"]","faster"}, {"TAB","stats"}, {"Ctrl+d","download"},
    {"PLAYPAUSE","pause"}, {"PLAY","pause"}, {"PAUSE","pause"}, {"STOP","back"},
    {"NEXT","next"}, {"PREV","previous"}, {"FORWARD","forward"}, {"REWIND","rewind"}
}
for i, pair in ipairs(bindings) do
    local action = pair[2]
    mp.add_forced_key_binding(pair[1], "kai-" .. i, function() event(action) end)
end
