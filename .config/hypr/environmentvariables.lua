--    ██████ ███  ██ ██  ██ ██ █████▄  ▄████▄ ███  ██ ██▄  ▄██ ██████ ███  ██ ██████   ██  ██ ▄████▄ █████▄  ██ ▄████▄ █████▄ ██     ██████ ▄█████ 
--    ██▄▄   ██ ▀▄██ ██▄▄██ ██ ██▄▄██▄ ██  ██ ██ ▀▄██ ██ ▀▀ ██ ██▄▄   ██ ▀▄██   ██     ██▄▄██ ██▄▄██ ██▄▄██▄ ██ ██▄▄██ ██▄▄██ ██     ██▄▄   ▀▀▀▄▄▄ 
--    ██▄▄▄▄ ██   ██  ▀██▀  ██ ██   ██ ▀████▀ ██   ██ ██    ██ ██▄▄▄▄ ██   ██   ██      ▀██▀  ██  ██ ██   ██ ██ ██  ██ ██▄▄█▀ ██████ ██▄▄▄▄ █████▀ 

hl.env("LC_TIME", "en_US.UTF-8")
hl.env("XCURSOR_THEME", "Adwaita")
hl.env("GDK_SCALE", "1")
hl.env("QT_SCALE_FACTOR", "1")
local cursor_size = 24
hl.env("XCURSOR_SIZE", tostring(cursor_size))
hl.env("HYPRCURSOR_THEME", "Adwaita")
hl.env("HYPRCURSOR_SIZE", tostring(cursor_size))
hl.env("QT_WAYLAND_DISABLE_WINDOWDECORATION", "1")
hl.env("QT_AUTO_SCREEN_SCALE_FACTOR", "1")
hl.env("QT_QPA_PLATFORM", "wayland;xcb")
hl.env("ELECTRON_OZONE_PLATFORM_HINT", "auto")
hl.env("QT_QPA_PLATFORMTHEME", "qt6ct")
hl.env("QT_QPA_PLATFORMTHEME", "qt5ct")

-- Keep the pointer close to its 1x pixel size on fractional-scale outputs.
local cursor_sizes = { [1.25] = 21, [1.5] = 18, [2] = 14 }
local last_size
local function update_cursor()
    local monitor = hl.get_monitor_at_cursor()
    if not monitor or monitor.scale <= 0 then return end
    local size = cursor_sizes[monitor.scale] or math.max(1, math.floor(cursor_size / monitor.scale + 0.5))
    if size == last_size then return end
    last_size = size
    hl.exec_cmd("hyprctl setcursor Adwaita " .. size)
end

hl.on("hyprland.start", update_cursor)
hl.on("config.reloaded", update_cursor)
hl.on("monitor.layout_changed", update_cursor)
hl.on("monitor.focused", update_cursor)
