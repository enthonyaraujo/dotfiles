-- ██     ██ ██ ███  ██ ████▄  ▄████▄ ██     ██ ▄█████   ▄████▄ ███  ██ ████▄    
-- ██ ▄█▄ ██ ██ ██ ▀▄██ ██  ██ ██  ██ ██ ▄█▄ ██ ▀▀▀▄▄▄   ██▄▄██ ██ ▀▄██ ██  ██   
--  ▀██▀██▀  ██ ██   ██ ████▀  ▀████▀  ▀██▀██▀  █████▀   ██  ██ ██   ██ ████▀    
                                                                                                                        
-- ██     ██ ▄████▄ █████▄  ██ ▄█▀ ▄█████ █████▄ ▄████▄ ▄█████ ██████ ▄█████ 
-- ██ ▄█▄ ██ ██  ██ ██▄▄██▄ ████   ▀▀▀▄▄▄ ██▄▄█▀ ██▄▄██ ██     ██▄▄   ▀▀▀▄▄▄ 
--  ▀██▀██▀  ▀████▀ ██   ██ ██ ▀█▄ █████▀ ██     ██  ██ ▀█████ ██▄▄▄▄ █████▀ 

-- See https://wiki.hypr.land/configuring/core/rules/

-- Example window rules:
-- hl.window_rule({
--     name  = "kitty-float",
--     match = { class = "^(kitty)$" },
--     float = true,
-- })

-- hl.window_rule({
--     name   = "kitty-size",
--     match  = { class = "^(kitty)$" },
--     size   = "900 600",
--     center = true,
-- })

-- hl.window_rule({
--     name  = "fix-xwayland-drags",
--     match = {
--         class      = "^$",
--         title      = "^$",
--         xwayland   = true,
--         float      = true,
--         fullscreen = false,
--         pin        = false,
--     },
--     no_focus = true,
-- })

-- Example workspace rule:
-- hl.workspace_rule({
--     workspace = 1,
--     monitor   = "eDP-1",
-- })

-- Native desktop applets stay above the tiled windows.
hl.window_rule({
    name  = "hyprdots-applets",
    match = { class = "^io[.]hyprdots[.](Volume|Wifi|Bluetooth|Power|Session)$" },
    float = true,
    pin   = true,
    move  = "monitor_w-window_w-12 36",
})

hl.window_rule({
    name   = "hyprdots-centered",
    match  = { class = "^io[.]hyprdots[.](Calendar|Wallpaper|Displays)$" },
    float  = true,
    pin    = true,
    center = true,
})

hl.window_rule({
    name     = "hyprdots-dock",
    match    = { class = "^io[.]hyprdots[.]Dock$" },
    float    = true,
    pin      = true,
    no_focus = true,
    no_shadow = true,
    no_blur = true,
    border_size = 0,
    move     = "(monitor_w-window_w)/2 monitor_h-window_h",
})

-- Suppress maximize requests from all apps (fixes new windows covering others)
hl.window_rule({
    name           = "suppress-maximize-events",
    match          = { class = ".*" },
    suppress_event = "maximize",
})

-- Transient controls must not rearrange the tiled windows they describe.
hl.window_rule({
    name = "hyprdots-overview",
    match = { class = "^io[.]hyprdots[.]Overview$" },
    float = true,
    center = true,
})

hl.window_rule({
    name = "hyprdots-quick",
    match = { class = "^io[.]hyprdots[.]Quick$" },
    float = true,
    move = "monitor_w-window_w-12 36",
})

hl.window_rule({
    name = "hyprdots-launcher",
    match = { class = "^io[.]hyprdots[.](Launcher|Switcher|Themes|Clipboard)$" },
    float = true,
    center = true,
})
