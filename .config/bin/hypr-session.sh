#!/usr/bin/env bash
# Keep portals available in a plain Hyprland login. UWSM manages its own target.
set -eu
vars=(WAYLAND_DISPLAY XDG_CURRENT_DESKTOP HYPRLAND_INSTANCE_SIGNATURE)
for var in DISPLAY XDG_SESSION_TYPE; do
    if [[ -n ${!var:-} ]]; then vars+=("$var"); fi
done
dbus-update-activation-environment --systemd "${vars[@]}"
if ! command -v systemd-run >/dev/null || systemctl --user is-active --quiet graphical-session.target; then
    exit 0
fi

pid=$(hyprctl -j instances | python3 -c '
import json, os, sys
for session in json.load(sys.stdin):
    if session["instance"] == os.environ["HYPRLAND_INSTANCE_SIGNATURE"]:
        print(session["pid"])
        break
')
[[ $pid =~ ^[1-9][0-9]*$ ]]
if command -v waitpid >/dev/null; then
    waiter=(waitpid -e "$pid")
else
    waiter=(tail --pid="$pid" -f /dev/null)
fi
systemd-run --user --collect --quiet --unit="hyprdots-session-$pid" \
    --property=BindsTo=graphical-session.target --property=After=graphical-session.target \
    "${waiter[@]}"
