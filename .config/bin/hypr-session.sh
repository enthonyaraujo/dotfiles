#!/usr/bin/env bash
# Keep portals available in a plain Hyprland login. UWSM manages its own target.
set -eu
export QT_QPA_PLATFORMTHEME=gtk3
vars=(QT_QPA_PLATFORMTHEME WAYLAND_DISPLAY XDG_CURRENT_DESKTOP HYPRLAND_INSTANCE_SIGNATURE)
for var in DISPLAY XDG_SESSION_TYPE; do
    if [[ -n ${!var:-} ]]; then vars+=("$var"); fi
done
dbus-update-activation-environment --systemd "${vars[@]}"

# The Settings portal requires graphical-session.target on Fedora.
start_graphical_session() {
    if ! command -v systemd-run >/dev/null || systemctl --user is-active --quiet graphical-session.target; then
        return 0
    fi

    for attempt in {1..20}; do
        if pid=$("$HOME/.config/bin/aether" session-pid); then break; fi
        sleep 0.1
    done
    [[ $pid =~ ^[1-9][0-9]*$ ]] || return 1
    if command -v waitpid >/dev/null; then
        waiter=(waitpid -e "$pid")
    else
        waiter=(tail --pid="$pid" -f /dev/null)
    fi
    systemd-run --user --collect --quiet --unit="aether-session-$pid" \
        --property=BindsTo=graphical-session.target --property=After=graphical-session.target \
        "${waiter[@]}"
}
start_graphical_session || echo "Could not start graphical session target" >&2

if [[ -s $HOME/.config/theme.mode ]]; then
    "$HOME/.config/bin/switch-theme-mode.sh" "$(cat "$HOME/.config/theme.mode")" --apps-only || true
fi

# Start session services after importing the Wayland environment.
if ! systemctl --user start hyprpolkitagent.service 2>/dev/null; then
    for agent in hyprpolkitagent /usr/lib/hyprpolkitagent/hyprpolkitagent /usr/libexec/hyprpolkitagent; do
        if command -v "$agent" >/dev/null; then "$agent" & break; fi
    done
fi
sunset="$HOME/.config/hypr/hyprsunset.conf"
if [[ -f $sunset ]] && grep -q '^# Aether night light [1-4] ' "$sunset"; then
    systemctl --user start hyprsunset.service || true
fi
