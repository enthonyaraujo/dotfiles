#!/usr/bin/env bash
# Apply one palette across the desktop. Keep the original light/dark aliases.
set -euo pipefail
cd "$HOME/.config"
mode=${1:-toggle}
if [[ $mode == toggle ]]; then
    case "$(cat theme.mode 2>/dev/null || true)" in
        white|light) mode=dark ;;
        latte) mode=mocha ;;
        mocha) mode=latte ;;
        *) mode=white ;;
    esac
fi

case "$mode" in
    white|light) mode=white; theme=light; btop=whiteout; label=White ;;
    dark) theme=dark; btop=Default; label=Dark ;;
    dracula) theme=$mode; btop=$mode; label=Dracula ;;
    latte) theme=$mode; btop=$mode; label="Catppuccin Latte" ;;
    mocha) theme=$mode; btop=$mode; label="Catppuccin Mocha" ;;
    *) echo "Usage: $0 [white|dark|dracula|latte|mocha|toggle]" >&2; exit 1 ;;
esac

for file in "waybar/$theme.css" "rofi/themes/theme-$theme.rasi" "kitty/themes/$theme.conf" \
            "dunst/themes/dunstrc.$theme" "dock/style-$theme.css"; do
    [[ -r $file ]] || { echo "Missing theme file: $file" >&2; exit 1; }
done

scheme=dark
gtk=adw-gtk3-dark
prefer_dark=1
if [[ $theme == light || $theme == latte ]]; then
    scheme=light
    gtk=adw-gtk3
    prefer_dark=0
fi

# Hyprland reads this Lua module at startup and on configuration reload.
case "$theme" in
    light)   first=0284c7; second=3daee9; inactive=c4c8cb ;;
    dark)    first=3daee9; second=1d99f3; inactive=31363b ;;
    dracula) first=bd93f9; second=ff79c6; inactive=44475a ;;
    latte)   first=1e66f5; second=8839ef; inactive=bcc0cc ;;
    mocha)   first=89b4fa; second=cba6f7; inactive=45475a ;;
esac
cat > hypr/.theme_colors.tmp <<LUA
return {
    active_border = { colors = {"rgba(${first}ee)", "rgba(${second}ee)"}, angle = 45 },
    inactive_border = "rgba(${inactive}cc)",
}
LUA
mv -f hypr/.theme_colors.tmp hypr/theme_colors.lua

ln -sfn "$theme.css" waybar/current-theme.css
ln -sfn "theme-$theme.rasi" rofi/themes/theme.rasi
cp "kitty/themes/$theme.conf" kitty/current-theme.conf
cp "dunst/themes/dunstrc.$theme" dunst/dunstrc
cp "dock/style-$theme.css" dock/style.css
if [[ -f btop/btop.conf ]]; then
    sed -i "s/^color_theme = .*/color_theme = \"$btop\"/" btop/btop.conf
fi

icons=Adwaita
for dir in "$HOME/.icons" "${XDG_DATA_HOME:-$HOME/.local/share}/icons" /usr/local/share/icons /usr/share/icons; do
    if [[ -f $dir/kora/index.theme ]]; then icons=kora; break; fi
done
for settings in gtk-{3,4}.0/settings.ini; do
    [[ -f $settings ]] || continue
    sed -i "s/^gtk-theme-name=.*/gtk-theme-name=$gtk/
            s/^gtk-icon-theme-name=.*/gtk-icon-theme-name=$icons/
            s/^gtk-application-prefer-dark-theme=.*/gtk-application-prefer-dark-theme=$prefer_dark/" "$settings"
done
gsettings set org.gnome.desktop.interface color-scheme "prefer-$scheme" || true
gsettings set org.gnome.desktop.interface gtk-theme "$gtk" || true
gsettings set org.gnome.desktop.interface icon-theme "$icons" || true

# Publish the selection only after all styles are ready for the dock monitor.
echo "$mode" > theme.mode
hyprctl reload >/dev/null 2>&1 || true
killall -SIGUSR2 waybar 2>/dev/null || true
killall -SIGUSR1 kitty 2>/dev/null || true
dunstctl reload 2>/dev/null || true
notify-send -a "Theme Switcher" "$label Theme Activated" 2>/dev/null || true
