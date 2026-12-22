#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import os
import re
import subprocess
from desktop_services import power_profiles, set_profile
import sys

THEME_PATH = os.path.expanduser("~/.config/rofi/applet.rasi")

def notify(summary, body, urgency="normal"):
    subprocess.run(["notify-send", "-u", urgency, "-a", "Power", summary, body])

def run_rofi(prompt, options_list):
    cmd = ["rofi", "-dmenu", "-p", prompt]
    if os.path.exists(THEME_PATH):
        cmd.extend(["-theme", THEME_PATH])
    proc = subprocess.run(
        cmd,
        input="\n".join(options_list),
        text=True,
        stdout=subprocess.PIPE
    )
    return proc.stdout.strip()

def get_battery_info():
    devices = subprocess.run(["upower", "-e"], capture_output=True, text=True).stdout
    bat_path = None
    for line in devices.splitlines():
        if "battery" in line:
            bat_path = line.strip()
            break
    
    pct = "100"
    state = "Full"
    health = ""
    
    if bat_path:
        out = subprocess.run(["upower", "-i", bat_path], capture_output=True, text=True).stdout
        m_pct = re.search(r"percentage:\s*(\d+)%", out)
        if m_pct:
            pct = m_pct.group(1)
        
        m_state = re.search(r"state:\s*(\S+)", out)
        if m_state:
            raw_state = m_state.group(1).lower()
            if "charging" in raw_state and "dis" not in raw_state:
                state = "Charging"
            elif "discharging" in raw_state:
                state = "Discharging"
            elif "fully" in raw_state:
                state = "Full"
            else:
                state = raw_state.capitalize()

        m_cap = re.search(r"capacity:\s*([\d,\.]+)%", out)
        if m_cap:
            health = f"Health: {m_cap.group(1)}%"

    return pct, state, health

def main():
    pct, state, health = get_battery_info()
    active, profiles = power_profiles()
    if not profiles:
        notify("Power", "Power profiles unavailable", "critical")
        return
    options = {p.replace("-", " ").title() + (" (Active)" if p == active else ""): p for p in profiles}
    choice = run_rofi(f"󰁹  {pct}% · {state} {health}", list(options))
    if choice in options:
        try:
            set_profile(options[choice])
        except RuntimeError as error:
            notify("Power", str(error), "critical")
            return
        notify("Power Profile", f"{options[choice]} activated.")


if __name__ == "__main__":
    main()
