-- Keep hardware defaults unless a display mode was confirmed in Settings.
local configured = {}
local preferences = require("preferences")
local function monitor(spec)
    local saved = preferences["display:" .. spec.output]
    if saved then
        local mode, position, scale = saved:match("^([^,]+),([^,]+),([^,]+)$")
        spec.mode, spec.position, spec.scale = mode, position, tonumber(scale)
    end
    configured[spec.output] = true
    hl.monitor(spec)
end

monitor({
    output = "eDP-1",
    mode = "1920x1080@144.15",
    position = "556x1296",
    scale = 1.25,
})

monitor({
    output = "DP-1",
    mode = "1920x1080@180",
    position = "2092x1080",
    scale = 1.0,
})

monitor({
    output = "HDMI-A-2",
    mode = "1920x1080@180",
    position = "2092x1080",
    scale = 1.0,
})

for key in pairs(preferences) do
    local output = key:match("^display:(.+)$")
    if output and not configured[output] then monitor({output = output}) end
end

-- Ignore initial enumeration and coalesce events from docks.
local started = os.time()
local pending
hl.on("monitor.added", function()
    if os.time() == started then return end
    if pending then pending:set_enabled(false) end
    pending = hl.timer(function()
        pending = nil
        if #hl.get_monitors() > 1 then
            hl.exec_cmd("$HOME/.config/bin/hyprdots displays")
        end
    end, { timeout = 600, type = "oneshot" })
end)
