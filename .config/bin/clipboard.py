#!/usr/bin/env python3
"""Opt-in text history, limited to the current desktop session."""
import os
import shutil
import subprocess
import sys
from pathlib import Path

UNIT = "hyprdots-clipboard.service"
TOOLS = ("systemd-run", "systemctl", "wl-paste", "wl-copy", "cliphist", "rofi")


def supported():
    return bool(os.getenv("XDG_RUNTIME_DIR")) and all(shutil.which(t) for t in TOOLS)


def active():
    return supported() and subprocess.run(
        ["systemctl", "--user", "is-active", "--quiet", UNIT]).returncode == 0


def history(cmd):
    db = Path(os.environ["XDG_RUNTIME_DIR"]) / "hyprdots-clipboard" / "db"
    return ["cliphist", "-db-path", str(db), "-max-items", "50", cmd]


def set_enabled(enabled):
    if enabled:
        args = [
            "systemd-run", "--user", "--collect", "--quiet", "--unit=" + UNIT,
            "-p", "PartOf=graphical-session.target", "-p", "Requisite=graphical-session.target",
            "-p", "RuntimeDirectory=hyprdots-clipboard", "-p", "RuntimeDirectoryMode=0700",
            "-p", "UMask=0077", "wl-paste", "--type", "text", "--watch", sys.executable,
            str(Path(__file__).resolve()), "store",
        ]
    else:
        args = ["systemctl", "--user", "stop", UNIT]
    subprocess.run(args, check=True, timeout=5)
    if active() != enabled:
        raise RuntimeError("Could not change clipboard history.")


def show():
    if not active():
        subprocess.Popen([Path(__file__).with_name("settings.py"), "keyboard"])
        return
    entries = subprocess.run(history("list"), capture_output=True, check=True).stdout
    if not entries:
        subprocess.run(["notify-send", "Clipboard", "No text copied yet."])
        return
    selected = subprocess.run(["rofi", "-dmenu", "-no-custom", "-p", "Clipboard", "-display-columns", "2"],
                              input=entries, stdout=subprocess.PIPE)
    if selected.returncode == 0 and selected.stdout.rstrip(b"\n") in entries.splitlines():
        data = subprocess.run(history("decode"), input=selected.stdout, stdout=subprocess.PIPE, check=True)
        subprocess.run(["wl-copy"], input=data.stdout, check=True)


if __name__ == "__main__":
    if sys.argv[1:] == ["store"]:
        if os.getenv("CLIPBOARD_STATE", "data") == "data":
            os.execvp("cliphist", history("store"))
    else:
        show()
