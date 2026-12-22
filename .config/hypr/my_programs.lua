-- ██▄  ▄██ ██  ██   █████▄ █████▄  ▄████▄  ▄████  █████▄  ▄████▄ ██▄  ▄██ ▄█████ 
-- ██ ▀▀ ██  ▀██▀    ██▄▄█▀ ██▄▄██▄ ██  ██ ██  ▄▄▄ ██▄▄██▄ ██▄▄██ ██ ▀▀ ██ ▀▀▀▄▄▄ 
-- ██    ██   ██     ██     ██   ██ ▀████▀  ▀███▀  ██   ██ ██  ██ ██    ██ █████▀ 

hl.config({
    xwayland = {
        enabled = true,
        force_zero_scaling = true,
    },
})
-- Default applications
terminal = "kitty"
fileManager = "nautilus"
menu = "$HOME/.config/bin/aether launcher"
editor = "nano"
-- Autostart programs on hyprland.start event
hl.on("hyprland.start", function()
    hl.exec_cmd("$HOME/.config/bin/hypr-session.sh")

    -- Core daemons and bars
    hl.exec_cmd("waybar")
    hl.exec_cmd("hyprpaper")
    hl.exec_cmd("hypridle")
    hl.exec_cmd("dunst")
    hl.exec_cmd('"$HOME/.config/bin/aether" startup')

    hl.exec_cmd('test ! -f "$HOME/.config/hypr/.aether-welcome" || "$HOME/.config/bin/aether" settings welcome')

    -- Automount (if available)
    hl.exec_cmd("command -v udiskie >/dev/null 2>&1 && udiskie -A")
end)

return {
    terminal = terminal,
    fileManager = fileManager,
    menu = menu,
    editor = editor,
}
