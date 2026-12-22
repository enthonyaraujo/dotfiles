-- ██ ███  ██ █████▄ ██  ██ ██████   ▄████▄ ███  ██ ████▄    ██ ▄█▀ ██████ ██  ██ █████▄ ██ ███  ██ ████▄  ██ ███  ██  ▄████  ▄█████   
-- ██ ██ ▀▄██ ██▄▄█▀ ██  ██   ██     ██▄▄██ ██ ▀▄██ ██  ██   ████   ██▄▄    ▀██▀  ██▄▄██ ██ ██ ▀▄██ ██  ██ ██ ██ ▀▄██ ██  ▄▄▄ ▀▀▀▄▄▄   
-- ██ ██   ██ ██     ▀████▀   ██     ██  ██ ██   ██ ████▀    ██ ▀█▄ ██▄▄▄▄   ██   ██▄▄█▀ ██ ██   ██ ████▀  ██ ██   ██  ▀███▀  █████▀   

hl.config({
    input = {
        kb_layout      = "br,us",
        kb_variant     = "abnt2,intl",
        kb_options     = "grp:win_space_toggle",

        follow_mouse   = 1,
        accel_profile  = "flat",
        force_no_accel = false,
        sensitivity    = 0,

        touchpad = {
            natural_scroll = true,
        },
    },
    gestures = {
        workspace_swipe_invert = true,
    },
})

-- Swipe left to move to the workspace on the right, and vice versa.
hl.gesture({ fingers = 3, direction = "horizontal", action = "workspace" })

hl.gesture({ fingers = 3, direction = "up", action = function()
    hl.exec_cmd("$HOME/.config/bin/aether overview")
end })
hl.gesture({ fingers = 3, direction = "down", action = function()
    hl.exec_cmd("gapplication action io.aether.Overview close")
end })

-- GRAPHICS TABLET AND PER-DEVICE TOUCHPAD
local prefs = require("preferences")
hl.device({
    name          = "pixa3848:00-093a:3848-touchpad",
    sensitivity   = prefs.touchpad_speed or -0.2,
    accel_profile = "adaptive",
    scroll_factor = prefs.touchpad_scroll or 0.5,
})

hl.device({
    name      = "ugtablet-ugee-s640-pen",
    transform = 0,
    output    = "HDMI-A-2", -- Change display according to usage
})

local mainMod = "SUPER"

local terminal = terminal or "kitty"
local fileManager = fileManager or "dolphin"
local menu = menu or "$HOME/.config/bin/aether launcher"

-- The shortcut guide reads the live descriptions from hyprctl binds.
local counts = {}
local function bind(description, keys, dispatcher, options)
    options = options or {}
    options.description = description
    counts[description] = (counts[description] or 0) + 1
    local saved = prefs["bind:" .. description .. "-" .. counts[description]]
    if saved then
        keys = saved:match("|(.+)$") or keys
        options.release = false
    end
    hl.bind(keys, dispatcher, options)
end

-- Custom keybinds

bind("Session menu", mainMod .. " + R", hl.dsp.exec_cmd("$HOME/.config/bin/aether session"))
bind("Firefox", mainMod .. " + F", hl.dsp.exec_cmd("firefox"))
bind("Visual Studio Code", mainMod .. " + O", hl.dsp.exec_cmd("code"))
bind("ZapZap", mainMod .. " + Z", hl.dsp.exec_cmd("flatpak run com.rtosta.zapzap"))
bind("Neovim", mainMod .. " + N", hl.dsp.exec_cmd("kitty nvim"))

bind("Restart Waybar", mainMod .. " + W", hl.dsp.exec_cmd("killall waybar && waybar"))
-- Screenshots
bind("Capture area", "Print", hl.dsp.exec_cmd("~/.config/bin/screenshot.sh area"))
bind("Capture screen", "SHIFT + Print", hl.dsp.exec_cmd("~/.config/bin/screenshot.sh full"))
bind("Capture and annotate", mainMod .. " + SHIFT + S", hl.dsp.exec_cmd("~/.config/bin/screenshot.sh edit"))

-- Desktop controls
bind("Display settings", mainMod .. " + P", hl.dsp.exec_cmd("$HOME/.config/bin/aether settings displays"))
bind("Aether Settings", mainMod .. " + I", hl.dsp.exec_cmd("$HOME/.config/bin/aether settings"))
bind("Shortcut guide", mainMod .. " + slash", hl.dsp.exec_cmd("$HOME/.config/bin/aether settings shortcuts"))
bind("Workspace overview", mainMod .. " + Tab", hl.dsp.exec_cmd("$HOME/.config/bin/aether overview"))
bind("Quick settings", mainMod .. " + A", hl.dsp.exec_cmd("$HOME/.config/bin/aether quick"))
bind("Clipboard history", mainMod .. " + SHIFT + V", hl.dsp.exec_cmd("$HOME/.config/bin/aether clipboard"))
bind("Switch windows", "ALT + Tab", hl.dsp.exec_cmd("$HOME/.config/bin/aether switcher held"))
bind("Lock screen", mainMod .. " + L", hl.dsp.exec_cmd("hyprlock"))

-- Default system and window keybinds
bind("Terminal", mainMod .. " + Return", hl.dsp.exec_cmd(terminal))
bind("Close window", mainMod .. " + C", hl.dsp.window.close())
bind("Log out", mainMod .. " + M", hl.dsp.exec_cmd("if command -v hyprshutdown >/dev/null 2>&1; then exec hyprshutdown; else hyprctl dispatch 'hl.dsp.exit()'"))
bind("File manager", mainMod .. " + E", hl.dsp.exec_cmd(fileManager))
bind("Toggle floating", mainMod .. " + V", hl.dsp.window.float({ action = "toggle" }))
bind("Applications", mainMod .. " + D", hl.dsp.exec_cmd(menu))
bind("Change split direction", mainMod .. " + J", hl.dsp.layout("togglesplit"))

bind("Kitty", mainMod .. " + Q", hl.dsp.exec_cmd("kitty"))

-- Window focus movement
bind("Focus left", mainMod .. " + left",  hl.dsp.focus({ direction = "left" }))
bind("Focus right", mainMod .. " + right", hl.dsp.focus({ direction = "right" }))
bind("Focus up", mainMod .. " + up",    hl.dsp.focus({ direction = "up" }))
bind("Focus down", mainMod .. " + down",  hl.dsp.focus({ direction = "down" }))

-- Workspace switching (1 to 10)
for i = 1, 10 do
    local key = i % 10
    bind("Workspace " .. i, mainMod .. " + " .. key,         hl.dsp.focus({ workspace = i }))
    bind("Move window to workspace " .. i, mainMod .. " + SHIFT + " .. key, hl.dsp.window.move({ workspace = i }))
end

-- Special workspace (scratchpad magic)
bind("Show scratchpad", mainMod .. " + S",         hl.dsp.workspace.toggle_special("magic"))
bind("Send window to scratchpad", mainMod .. " + CTRL + S", hl.dsp.window.move({ workspace = "special:magic" }))

-- Scroll through existing workspaces
bind("Next workspace", mainMod .. " + mouse_down", hl.dsp.focus({ workspace = "e+1" }))
bind("Previous workspace", mainMod .. " + mouse_up",   hl.dsp.focus({ workspace = "e-1" }))

-- Move / resize windows by dragging with mouse
bind("Drag window", mainMod .. " + mouse:272", hl.dsp.window.drag(),   { mouse = true })
bind("Resize window", mainMod .. " + mouse:273", hl.dsp.window.resize(), { mouse = true })

-- Multimedia and volume keys
bind("Mute microphone", "XF86AudioMicMute", hl.dsp.exec_cmd("pactl set-source-mute @DEFAULT_SOURCE@ toggle"), { locked = true })

bind("Volume up", "XF86AudioRaiseVolume", hl.dsp.exec_cmd("~/.config/bin/volume.sh up"),   { locked = true, repeating = true })
bind("Volume down", "XF86AudioLowerVolume", hl.dsp.exec_cmd("~/.config/bin/volume.sh down"), { locked = true, repeating = true })
bind("Mute sound", "XF86AudioMute",        hl.dsp.exec_cmd("~/.config/bin/volume.sh mute"), { locked = true })

-- Screen brightness
bind("Brightness up", "XF86MonBrightnessUp",   hl.dsp.exec_cmd("~/.config/bin/brightness.sh up"),   { locked = true, repeating = true })
bind("Brightness down", "XF86MonBrightnessDown", hl.dsp.exec_cmd("~/.config/bin/brightness.sh down"), { locked = true, repeating = true })

-- Media playback control (playerctl)
bind("Next track", "XF86AudioNext",  hl.dsp.exec_cmd("playerctl next"),       { locked = true })
bind("Play or pause", "XF86AudioPause", hl.dsp.exec_cmd("playerctl play-pause"), { locked = true })
bind("Play or pause", "XF86AudioPlay",  hl.dsp.exec_cmd("playerctl play-pause"), { locked = true })
bind("Previous track", "XF86AudioPrev",  hl.dsp.exec_cmd("playerctl previous"),   { locked = true })

-- Resize active window with keyboard
bind("Reduce width", mainMod .. " + SHIFT + left",  hl.dsp.window.resize({ x = -10, y = 0,  relative = true }), { repeating = true })
bind("Increase width", mainMod .. " + SHIFT + right", hl.dsp.window.resize({ x = 10,  y = 0,  relative = true }), { repeating = true })
bind("Reduce height", mainMod .. " + SHIFT + up",    hl.dsp.window.resize({ x = 0,   y = -10, relative = true }), { repeating = true })
bind("Increase height", mainMod .. " + SHIFT + down",  hl.dsp.window.resize({ x = 0,   y = 10,  relative = true }), { repeating = true })

-- Dismiss transient panels on a real click, not on focus-follows-mouse.
local popups = {
    Quick = true, Launcher = true, Themes = true, Clipboard = true,
    Calendar = true, Session = true, Overview = true, Switcher = true,
    Volume = true, Wifi = true, Bluetooth = true, Power = true, Wallpaper = true,
}

local function dismiss_outside()
    local p = hl.get_cursor_pos()
    if not p then return end
    for _, w in ipairs(hl.get_windows({ mapped = true })) do
        local id = w.class:match("^io%.aether%.(%a+)$")
        if popups[id] and w.visible then
            local at, size = w.at, w.size
            if p.x < at.x or p.y < at.y or p.x >= at.x + size.x or p.y >= at.y + size.y then
                hl.exec_cmd("gapplication action io.aether." .. id .. " close")
            end
        end
    end
end

for _, button in ipairs({ "mouse:272", "mouse:273", "mouse:274" }) do
    hl.bind(button, dismiss_outside, { non_consuming = true })
end
