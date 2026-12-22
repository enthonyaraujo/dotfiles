#!/usr/bin/env python3
"""Choose a system update command for the host running the Rofi menu."""
import argparse
import os
import platform
import shlex
import shutil
import subprocess
from pathlib import Path


# Each tuple is a sequence of commands. Stop if a metadata refresh fails.
UPDATES = {
    "apt": ("apt update", "apt upgrade"),
    "apt-get": ("apt-get update", "apt-get upgrade"),
    "dnf": ("dnf upgrade --refresh",),
    "dnf5": ("dnf5 upgrade --refresh",),
    "yum": ("yum update",),
    "pacman": ("pacman -Syu",),
    "zypper": ("zypper update",),
    "apk": ("apk update", "apk upgrade"),
    "xbps-install": ("xbps-install -Su",),
    "emerge": ("emerge --sync", "emerge --ask --update --deep --newuse @world"),
    "eopkg": ("eopkg upgrade",),
    "urpmi": ("urpmi.update -a", "urpmi --auto-select"),
    "swupd": ("swupd update",),
}
FAMILIES = {
    "debian ubuntu linuxmint": ("apt", "apt-get"),
    "fedora rhel centos rocky almalinux": ("dnf", "dnf5", "yum"),
    "arch manjaro endeavouros": ("pacman",),
    "opensuse opensuse-leap suse sles": ("zypper",),
    "alpine": ("apk",),
    "void": ("xbps-install",),
    "gentoo": ("emerge",),
    "solus": ("eopkg",),
    "mageia": ("urpmi",),
    "clear-linux-os": ("swupd",),
}


def select_update(release):
    distro = release.get("ID", "")
    # Image-based hosts may also have the usual RPM tools installed.
    if Path("/run/ostree-booted").exists():
        if not shutil.which("rpm-ostree") and shutil.which("bootc"):
            return ("bootc upgrade",)
        return ("rpm-ostree upgrade",)
    if distro in ("opensuse-microos", "opensuse-aeon", "opensuse-kalpa"):
        return ("transactional-update dup",)
    if distro in ("opensuse-tumbleweed", "opensuse-slowroll"):
        return ("zypper dup",)
    if distro == "nixos":
        if Path("/etc/nixos/flake.nix").exists():
            raise SystemExit("Update your NixOS flake using its configured inputs.")
        return ("nixos-rebuild switch --upgrade",)

    for family in [distro, *release.get("ID_LIKE", "").split()]:
        for names, managers in FAMILIES.items():
            if family in names.split():
                for manager in managers:
                    if shutil.which(manager):
                        return UPDATES[manager]
                raise SystemExit(f"Missing package manager for {distro}: {', '.join(managers)}")

    # Prefer the distribution's PackageKit backend over guessing between tools.
    if shutil.which("pkcon"):
        return ("pkcon refresh", "pkcon update")
    available = []
    for managers in FAMILIES.values():
        manager = next((name for name in managers if shutil.which(name)), None)
        if manager:
            available.append(manager)
    if len(available) == 1:
        return UPDATES[available[0]]
    raise SystemExit("Cannot identify a unique system updater. No changes made.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true", help="only print the update commands")
    args = parser.parse_args()
    try:
        release = platform.freedesktop_os_release()
    except (OSError, AttributeError):  # Python < 3.10 lacks freedesktop_os_release
        release = {}
    commands = [shlex.split(line) for line in select_update(release)]
    for command in commands:
        if not shutil.which(command[0]):
            raise SystemExit(f"Missing command: {command[0]}")
    if os.geteuid() and commands[0][0] not in ("pkcon", "rpm-ostree"):
        helper = next((tool for tool in ("sudo", "doas") if shutil.which(tool)), None)
        if not helper:
            raise SystemExit("This update requires sudo or doas.")
        commands = [[helper, *command] for command in commands]

    print(release.get("PRETTY_NAME", "Linux"))
    print(" && ".join(shlex.join(command) for command in commands))
    if args.dry_run or input("Start system update? [y/N] ").strip().lower() not in ("y", "yes"):
        return
    for command in commands:
        result = subprocess.run(command)
        if result.returncode:
            raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
