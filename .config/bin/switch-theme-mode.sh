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

if [[ ${2:-} != --apps-only ]]; then
    for file in "waybar/$theme.css" "kitty/themes/$theme.conf" \
                "dunst/themes/dunstrc.$theme"; do
        [[ -r $file ]] || { echo "Missing theme file: $file" >&2; exit 1; }
    done
fi

scheme=dark
gtk=adw-gtk3-dark
prefer_dark=1
if [[ $theme == light || $theme == latte ]]; then
    scheme=light
    gtk=adw-gtk3
    prefer_dark=0
fi

if [[ ! -r /usr/share/themes/$gtk/gtk-3.0/gtk.css ]]; then
    gtk=Adwaita
    if (( prefer_dark )); then gtk=Adwaita-dark; fi
fi
icons=Adwaita
for dir in "$HOME/.icons" "${XDG_DATA_HOME:-$HOME/.local/share}/icons" /usr/local/share/icons /usr/share/icons; do
    if [[ -f $dir/kora/index.theme ]]; then icons=kora; break; fi
done
# Preserve other keys, sections and symlinks in user settings.
for dir in gtk-{3,4}.0; do
    mkdir -p "$dir"
    settings=$dir/settings.ini
    if [[ ! -e $settings ]]; then printf '[Settings]\n' > "$settings"; fi
    tmp=$(mktemp "$dir/.settings.XXXXXX")
    awk -v theme="$gtk" -v icons="$icons" -v dark="$prefer_dark" '
        function preferences() {
            print "gtk-theme-name=" theme
            print "gtk-icon-theme-name=" icons
            print "gtk-application-prefer-dark-theme=" dark
        }
        /^[[:space:]]*\[/ {
            section = ($0 ~ /^[[:space:]]*\[Settings\][[:space:]]*$/)
            if (section) { found=1; print; preferences(); next }
        }
        section && /^[[:space:]]*gtk-(theme-name|icon-theme-name|application-prefer-dark-theme)[[:space:]]*=/ { next }
        { print }
        END { if (!found) { print "[Settings]"; preferences() } }
    ' "$settings" > "$tmp"
    if ! cmp -s "$tmp" "$settings"; then cat "$tmp" > "$settings"; fi
    unlink "$tmp"
done
gsettings set org.gnome.desktop.interface color-scheme "prefer-$scheme" || true
gsettings set org.gnome.desktop.interface gtk-theme "$gtk" || true
gsettings set org.gnome.desktop.interface icon-theme "$icons" || true

if [[ ${2:-} == --apps-only ]]; then exit 0; fi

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
cp "kitty/themes/$theme.conf" kitty/current-theme.conf
cp "dunst/themes/dunstrc.$theme" dunst/dunstrc
if [[ -f btop/btop.conf ]]; then
    sed -i "s/^color_theme = .*/color_theme = \"$btop\"/" btop/btop.conf
fi

# Publish the selection only after all styles are ready.
echo "$mode" > theme.mode
hyprctl reload >/dev/null 2>&1 || true
killall -SIGUSR2 waybar 2>/dev/null || true
killall -SIGUSR1 kitty 2>/dev/null || true
dunstctl reload 2>/dev/null || true
notify-send -a "Theme Switcher" "$label Theme Activated" 2>/dev/null || true
