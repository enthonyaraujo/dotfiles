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
    name  = "aether-applets",
    match = { class = "^io[.]aether[.](Volume|Wifi|Bluetooth|Power|Session)$" },
    float = true,
    pin   = true,
    move  = "monitor_w-window_w-12 36",
})

hl.window_rule({
    name   = "aether-centered",
    match  = { class = "^io[.]aether[.](Calendar|Wallpaper|Displays)$" },
    float  = true,
    pin    = true,
    center = true,
})

hl.window_rule({
    name     = "aether-dock",
    match    = { class = "^io[.]aether[.]Dock$" },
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
    name = "aether-overview",
    match = { class = "^io[.]aether[.]Overview$" },
    float = true,
    center = true,
})

hl.window_rule({
    name = "aether-quick",
    match = { class = "^io[.]aether[.]Quick$" },
    float = true,
    move = "monitor_w-window_w-12 36",
})

hl.window_rule({
    name = "aether-launcher",
    match = { class = "^io[.]aether[.](Launcher|Switcher|Themes|Clipboard)$" },
    float = true,
    center = true,
})
