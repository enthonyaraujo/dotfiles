"""Restore the saved monitor rules on timeout or when the preview window dies."""
import select
import subprocess
import sys

if not select.select([sys.stdin], [], [], 17)[0] or sys.stdin.readline() != "keep\n":
    subprocess.run(["hyprctl", "reload"], timeout=6)
