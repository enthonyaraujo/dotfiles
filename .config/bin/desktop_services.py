"""Shared system integrations for HyprDots settings and the GTK applets."""
import os
import shutil
import subprocess

from gi.repository import Gio, GLib


PANELS = {
    "sound": "pavucontrol",
    "wifi": "nm-connection-editor",
    "bluetooth": "blueman-manager",
}


def open_panel(panel):
    tool = PANELS[panel]
    if shutil.which(tool):
        subprocess.Popen([tool])
    elif shutil.which("gnome-control-center"):
        # Only this child needs the GNOME panel selection environment.
        env = dict(os.environ, XDG_CURRENT_DESKTOP="GNOME")
        subprocess.Popen(["gnome-control-center", panel], env=env)
    else:
        raise RuntimeError(f"Install {tool} to open advanced {panel} settings.")


def notify_error(message):
    if shutil.which("notify-send"):
        subprocess.run(["notify-send", "-u", "critical", "HyprDots", str(message)])


def power_call(method, *args):
    """Use the common tuned-ppd / power-profiles-daemon D-Bus API."""
    bus = Gio.bus_get_sync(Gio.BusType.SYSTEM)
    for name in ("org.freedesktop.UPower.PowerProfiles", "net.hadess.PowerProfiles"):
        try:
            return bus.call_sync(
                name, "/" + name.replace(".", "/"), "org.freedesktop.DBus.Properties",
                method, GLib.Variant("(ssv)" if method == "Set" else "(ss)", (name, *args)),
                None, Gio.DBusCallFlags.NONE, 4000, None,
            ).unpack()
        except GLib.Error as error:
            if Gio.DBusError.get_remote_error(error) not in (
                "org.freedesktop.DBus.Error.ServiceUnknown",
                "org.freedesktop.DBus.Error.UnknownObject",
                "org.freedesktop.DBus.Error.UnknownInterface",
            ):
                raise RuntimeError(error.message) from error
    raise RuntimeError("Power profile service unavailable.")


def power_profiles():
    try:
        active = power_call("Get", "ActiveProfile")[0]
        profiles = power_call("Get", "Profiles")[0]
        return active, [p["Profile"] for p in profiles]
    except (GLib.Error, RuntimeError):
        return None, []


def set_profile(profile):
    if profile not in power_profiles()[1]:
        raise RuntimeError("This power profile is unavailable.")
    try:
        power_call("Set", "ActiveProfile", GLib.Variant("s", profile))
    except GLib.Error as error:
        raise RuntimeError(error.message) from error
    if power_profiles()[0] != profile:
        raise RuntimeError("The system did not confirm the power profile change.")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("panel", choices=PANELS)
    try:
        open_panel(parser.parse_args().panel)
    except (OSError, RuntimeError) as error:
        notify_error(error)
        raise SystemExit(1)
