#!/usr/bin/env bash
# Keep portals available in a plain Hyprland login. UWSM manages its own target.
set -eu
vars=(WAYLAND_DISPLAY XDG_CURRENT_DESKTOP HYPRLAND_INSTANCE_SIGNATURE)
for var in DISPLAY XDG_SESSION_TYPE; do
    if [[ -n ${!var:-} ]]; then vars+=("$var"); fi
done
dbus-update-activation-environment --systemd "${vars[@]}"

# Start session services after importing the Wayland environment.
if ! systemctl --user start hyprpolkitagent.service 2>/dev/null; then
    for agent in hyprpolkitagent /usr/lib/hyprpolkitagent/hyprpolkitagent /usr/libexec/hyprpolkitagent; do
        if command -v "$agent" >/dev/null; then "$agent" & break; fi
    done
fi
sunset="$HOME/.config/hypr/hyprsunset.conf"
if [[ -f $sunset ]] && grep -q '^# HyprDots night light [1-4] ' "$sunset"; then
    systemctl --user start hyprsunset.service || true
fi

if ! command -v systemd-run >/dev/null || systemctl --user is-active --quiet graphical-session.target; then
    exit 0
fi

pid=$("$HOME/.config/bin/hyprdots" session-pid)
[[ $pid =~ ^[1-9][0-9]*$ ]]
if command -v waitpid >/dev/null; then
    waiter=(waitpid -e "$pid")
else
    waiter=(tail --pid="$pid" -f /dev/null)
fi
systemd-run --user --collect --quiet --unit="hyprdots-session-$pid" \
    --property=BindsTo=graphical-session.target --property=After=graphical-session.target \
    "${waiter[@]}"
