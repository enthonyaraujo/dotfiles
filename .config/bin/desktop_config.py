"""Small, typed Hyprland override file. Never rewrite hand-authored modules."""
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

CONFIG = Path.home() / ".config"
PREFS = CONFIG / "hypr/preferences.lua"
TOOLS = CONFIG / "bin"
THEMES = {"white": "White", "dark": "Dark", "dracula": "Dracula", "latte": "Latte", "mocha": "Mocha"}

# Only these scalar values can be emitted into Lua.
RANGES = {
    "general:gaps_in": (0, 24), "general:gaps_out": (0, 48),
    "general:border_size": (0, 8), "decoration:rounding": (0, 32),
    "input:sensitivity": (-1.0, 1.0), "touchpad_speed": (-1.0, 1.0),
    "touchpad_scroll": (0.1, 2.0), "input:repeat_delay": (150, 1000),
    "input:repeat_rate": (5, 60), "gestures:workspace_swipe_distance": (100, 700),
}
SWITCHES = {
    "decoration:blur:enabled", "decoration:shadow:enabled", "animations:enabled",
    "general:resize_on_border", "input:touchpad:natural_scroll",
    "input:touchpad:tap_to_click", "input:touchpad:disable_while_typing",
    "gestures:workspace_swipe_create_new", "gestures:workspace_swipe_invert",
}
CHOICES = {
    "general:layout": ("dwindle", "master"),
    "input:follow_mouse": (0, 1, 2, 3),
    "input:accel_profile": ("flat", "adaptive"),
    "input:kb_layout": ("br,us", "us,br", "br", "us", "pt"),
    "input:kb_variant": ("abnt2,intl", "intl,abnt2", "abnt2", "", "intl"),
}
OUTPUT = r"[a-zA-Z0-9_.-]+"
MODE = r"\d+x\d+@\d+(?:\.\d+)?"
POSITION = r"(?:-?\d+x-?\d+|auto(?:-(?:left|right|up|down))?)"


def run(*cmd):
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=6)
    if result.returncode:
        raise RuntimeError((result.stderr or result.stdout).strip() or f"{cmd[0]} failed")
    return result.stdout.strip()


def query(*args):
    return json.loads(run("hyprctl", "-j", *args))


def current(key):
    data = query("getoption", key)
    if "css" in data:
        return int(data["css"].split()[0])
    for field in ("bool", "int", "float", "str"):
        if field in data:
            return data[field]
    raise ValueError(f"Unsupported option: {key}")


def valid(key, value):
    if key in SWITCHES:
        return type(value) is bool
    if key in RANGES:
        low, high = RANGES[key]
        return type(value) is type(low) and low <= value <= high
    if key in CHOICES:
        return type(value) is type(CHOICES[key][0]) and value in CHOICES[key]
    if re.fullmatch("display:" + OUTPUT, key) and isinstance(value, str):
        return re.fullmatch(rf"{MODE},{POSITION},[0-4](?:\.\d+)?", value) and float(value.split(",")[2]) >= 0.5
    return False


def render(prefs):
    lines = ["-- Managed by HyprDots Settings. Edit the base modules for custom rules.", "return {"]
    for key, value in sorted(prefs.items()):
        if not valid(key, value):
            raise ValueError(f"Invalid setting: {key}")
        lines.append(f'    ["{key}"] = {json.dumps(value)},')
    return "\n".join([*lines, "}", ""])


def read_preferences():
    text = PREFS.read_text()
    prefs = {key: json.loads(value) for key, value in
             re.findall(r'^    \["([^"]+)"\] = (.*),$', text, re.M)}
    if render(prefs) != text:
        raise ValueError("preferences.lua has manual edits. Check the file before saving.")
    return prefs


def write_atomic(text):
    with tempfile.NamedTemporaryFile("w", dir=PREFS.parent, suffix=".tmp", delete=False) as f:
        f.write(text)
    os.replace(f.name, PREFS)


def check_config():
    error = run("hyprctl", "configerrors")
    if error:
        raise RuntimeError(error)


def apply(changes):
    check_config()
    prefs = read_preferences()
    old = render(prefs)
    for key, value in changes.items():
        if value is None:
            prefs.pop(key, None)
        else:
            prefs[key] = value
    new = render(prefs)
    if new == old:
        return
    reload_cmd = ["hyprctl", "reload"]
    if not any(k.startswith("display:") for k in changes):
        reload_cmd.append("config-only")
    write_atomic(new)
    try:
        run(*reload_cmd)
        check_config()
        for key, value in changes.items():
            if key.startswith(("display:", "touchpad_")) or value is None:
                continue
            if current(key) != value:
                raise RuntimeError(f"Hyprland did not apply {key}")
    except Exception:
        write_atomic(old)
        run(*reload_cmd)
        raise


def preview_monitor(output, spec):
    if not valid("display:" + output, spec):
        raise ValueError("Invalid display settings")
    mode, position, scale = spec.split(",")
    lua = f'hl.monitor({{output="{output}", mode="{mode}", position="{position}", scale={scale}}})'
    if run("hyprctl", "eval", lua) != "ok":
        raise RuntimeError("Display rejected this mode")
