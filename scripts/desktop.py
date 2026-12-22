#!/usr/bin/env python3
"""Check, deploy or restore the desktop subset of a HyprDots checkout."""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
COMPONENTS = "bin btop dock dunst hypr kitty rofi swappy wallpapers waybar".split()
REQUIRED = "Hyprland hyprctl waybar rofi kitty hyprpaper hypridle hyprlock dunst dunstctl notify-send wpctl cargo rustc pkg-config".split()
OPTIONAL = ("pavucontrol nm-connection-editor blueman-manager gnome-control-center hyprpolkitagent "
            "nmcli bluetoothctl busctl pactl upower brightnessctl playerctl grim slurp swappy cliphist wl-copy wl-paste "
            "nautilus btop fastfetch").split()


def check():
    missing = [name for name in REQUIRED if not shutil.which(name)]
    optional = [name for name in OPTIONAL if not shutil.which(name)]
    if shutil.which("pkg-config"):
        for package, version in [("gtk4", "4.12"), ("libadwaita-1", "1.6")]:
            if subprocess.run(["pkg-config", "--atleast-version=" + version, package]).returncode:
                missing.append(f"{package} >= {version} development files")
    if not missing:
        result = subprocess.run(["Hyprland", "--help"], capture_output=True, text=True)
        if "--verify-config" not in result.stdout + result.stderr:
            missing.append("Hyprland with Lua configuration support")
    print("Required tools missing:", ", ".join(missing) or "none")
    print("Optional tools not found in PATH:", ", ".join(optional) or "none")
    return not missing


def paths():
    files = subprocess.check_output(["git", "-C", ROOT, "ls-files", "-z", "--",
                                     *[".config/" + name for name in COMPONENTS]])
    return [Path(os.fsdecode(f)).relative_to(".config") for f in files.split(b"\0") if f]


def target(base, relative):
    path = base / relative
    if relative.is_absolute() or ".." in relative.parts or not any(
            relative.is_relative_to(c) for c in COMPONENTS):
        raise ValueError(f"Invalid desktop path: {relative}")
    if path.parent.resolve() != path.parent or (path.exists() and not path.is_file() and not path.is_symlink()):
        raise ValueError(f"Check destination before deploying: {path}")
    return path


def fingerprint(path):
    if path.is_symlink():
        return "link:" + os.readlink(path)
    if path.exists():
        return hashlib.sha256(path.read_bytes()).hexdigest() + ":" + oct(path.stat().st_mode)
    return None


def copy(source, destination):
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as folder:
        temp = Path(folder) / "file"
        shutil.copy2(source, temp, follow_symlinks=False)
        temp.replace(destination)


def restore(base, backup):
    manifest = json.loads((backup / "files.json").read_text())
    skipped = 0
    for name, (before, installed) in manifest.items():
        dest = target(base, Path(name))
        if fingerprint(dest) == before:
            continue
        if fingerprint(dest) != installed:
            print("Kept later edits:", name)
            skipped += 1
            continue
        if before is None:
            dest.unlink()
        else:
            original = target(backup, Path(name))
            if fingerprint(original) != before:
                raise ValueError(f"Backup mismatch: {name}")
            copy(original, dest)
    print(f"Restore complete. Kept {skipped} changed paths.")


def install(base, state):
    src = ROOT / ".config"
    if src.resolve() == base:
        raise SystemExit("This checkout is already your active configuration.")
    fresh = not (base / "hypr/hyprland.lua").exists()
    items = paths()
    if not items:
        raise SystemExit("No tracked desktop files found.")
    executable = Path("bin/hyprdots")
    binary = Path(subprocess.check_output(
        [ROOT / "scripts/build-desktop.sh", "--build-only"], text=True).strip())
    items.append(executable)
    state.mkdir(parents=True, exist_ok=True, mode=0o700)
    backup = Path(tempfile.mkdtemp(prefix="snapshot-", dir=state))
    manifest = {}
    for name in items:
        dest = target(base, name)
        original = binary if name == executable else target(src, name)
        if original.is_symlink() and not original.resolve().is_relative_to(src):
            raise ValueError(f"External link: {name}")
        before, after = fingerprint(dest), fingerprint(original)
        if after is None:
            raise ValueError(f"Missing tracked file: {name}")
        if before == after or (before and name == Path("hypr/preferences.lua")):
            continue
        if before:
            copy(dest, backup / name)
        manifest[str(name)] = [before, after]
    marker = "hypr/.hyprdots-welcome"
    if fresh and fingerprint(target(base, Path(marker))) is None:
        welcome = backup / "welcome"
        welcome.touch(mode=0o600)
        manifest[marker] = [None, fingerprint(welcome)]
    (backup / "files.json").write_text(json.dumps(manifest, indent=2))
    print("Backup:", backup)
    try:
        for name, (before, after) in manifest.items():
            dest = target(base, Path(name))
            if fingerprint(dest) != before:
                raise RuntimeError(f"Changed during setup: {dest}")
            source = binary if name == str(executable) else src / name
            copy(backup / "welcome" if name == marker else source, dest)
    except (Exception, KeyboardInterrupt):
        restore(base, backup)
        raise
    print(f"Deployed {len(manifest)} files. Sign into Hyprland and press Super + comma.")
    print("To restore, run python3 scripts/desktop.py restore", backup.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("check", "install", "restore"), default="check", nargs="?")
    parser.add_argument("snapshot", nargs="?")
    args = parser.parse_args()
    base = (Path.home() / ".config").resolve()
    state = (Path.home() / ".local/state/hyprdots").resolve()
    if args.action == "restore":
        if not re.fullmatch(r"snapshot-[a-z0-9_]+", args.snapshot or ""):
            parser.error("Provide the snapshot name printed by install")
        restore(base, state / args.snapshot)
    elif not check():
        raise SystemExit(1)
    elif args.action == "install":
        install(base, state)


if __name__ == "__main__":
    main()
