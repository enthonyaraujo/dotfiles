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
menu = "rofi -show drun -theme-str 'window { width: 500px; height: 600px; }'"
editor = "nano"
-- Autostart programs on hyprland.start event
hl.on("hyprland.start", function()
    hl.exec_cmd("$HOME/.config/bin/hypr-session.sh")

    -- Core daemons and bars
    hl.exec_cmd("waybar")
    hl.exec_cmd("hyprpaper")
    hl.exec_cmd("hypridle")
    hl.exec_cmd("dunst")
    hl.exec_cmd('test ! -f "$HOME/.config/hypr/startup.json" || "$HOME/.config/bin/hyprdots" startup')

    hl.exec_cmd('test ! -f "$HOME/.config/hypr/.hyprdots-welcome" || "$HOME/.config/bin/hyprdots" settings welcome')

    -- Polkit agent and automount (if available)
    hl.exec_cmd([[for agent in hyprpolkitagent /usr/lib/hyprpolkitagent/hyprpolkitagent /usr/libexec/hyprpolkitagent; do
        if command -v "$agent" >/dev/null 2>&1; then exec "$agent"; fi
    done]])
    hl.exec_cmd("command -v udiskie >/dev/null 2>&1 && udiskie -A")
end)

return {
    terminal = terminal,
    fileManager = fileManager,
    menu = menu,
    editor = editor,
}
