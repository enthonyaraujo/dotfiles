#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import os
import subprocess

def config_menu():
    script = os.path.join(os.path.dirname(os.path.abspath(__file__)), "settings.py")
    subprocess.Popen([script])


def system_menu():
    keys = (
        "󰤄   Suspend",
        "󰌾   Lock",
        "󰜉   Restart",
        "   UEFI Firmware",
        "󰐥   Power Off",
    )
    actions = (
        "systemctl suspend",
        "hyprlock",
        "systemctl reboot",
        "systemctl reboot --firmware-setup",
        "systemctl poweroff",
    )

    options = "\n".join(keys)
    result = subprocess.run(
        [
            "rofi",
            "-dmenu",
            "-p", "",
            "-lines", str(len(keys)),
            "-theme-str", "window { width: 420px; }"
        ],
        input=options,
        text=True,
        stdout=subprocess.PIPE
    ).stdout.strip()

    if result in keys:
        subprocess.run(actions[keys.index(result)], shell=True)

def theme_menu():
    theme_file = os.path.expanduser("~/.config/theme.mode")
    current_mode = "dark"
    if os.path.exists(theme_file):
        try:
            with open(theme_file, "r") as f:
                current_mode = f.read().strip()
        except Exception:
            pass

    if current_mode == "light":
        current_mode = "white"

    themes = {
        "white": "󰖨   White Theme",
        "dark": "󰃭   Dark Theme",
        "dracula": "󰃭   Dracula",
        "latte": "󰖨   Catppuccin Latte",
        "mocha": "󰃭   Catppuccin Mocha",
    }
    keys = {
        label + ("  (Active)" if mode == current_mode else ""): mode
        for mode, label in themes.items()
    }

    options = "\n".join(keys)
    result = subprocess.run(
        [
            "rofi",
            "-dmenu",
            "-p", "",
            "-lines", str(len(keys)),
            "-theme-str", "window { width: 380px; }"
        ],
        input=options,
        text=True,
        stdout=subprocess.PIPE
    ).stdout.strip()

    if result in keys:
        script = os.path.expanduser("~/.config/bin/switch-theme-mode.sh")
        subprocess.run([script, keys[result]], check=True)

def system_update():
    script = os.path.join(os.path.dirname(os.path.abspath(__file__)), "system-update.py")
    subprocess.Popen(["kitty", "--hold", "-e", script])


def menu_main():
    keys = (
        "   Hyprland Wiki",
        "󰀻   Applications",
        "󰕰   Workspaces",
        "󰒓   Quick Settings",
        "   Switch Wallpaper",
        "󰔎   Switch Theme",
        "   Settings",
        "   System Monitor",
        "   System",
        "󰚰   Update",
        "   About",
    )

    actions = (
        "firefox --new-tab https://wiki.hypr.land",
        "rofi -show drun",
        "$HOME/.config/bin/panels.py",
        "$HOME/.config/bin/panels.py quick",
        "$HOME/.config/bin/switch-theme.sh", 
        theme_menu,
        config_menu,
        "sh -c 'TERMINAL=kitty kitty --start-as maximized --hold -e btop'",
        system_menu,
        system_update,
        "sh -c 'TERMINAL=kitty kitty --hold -e fastfetch'",
    )
    
    options = "\n".join(keys)
    result = subprocess.run(
        [
            "rofi",
            "-dmenu",
            "-p", "",
            "-lines", str(len(keys)),
            "-theme-str", "window { width: 450px; }"
        ],
        input=options,
        text=True,
        stdout=subprocess.PIPE
    ).stdout.strip()

    if result in keys:
        idx = keys.index(result)
        action = actions[idx]

        if callable(action):
            action()
        else:
            subprocess.Popen(action, shell=True)

if __name__ == "__main__":
    menu_main()
