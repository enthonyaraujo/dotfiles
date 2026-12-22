"""Store desktop application IDs only. No startup commands from text inputs."""
import json
from pathlib import Path
from gi.repository import Gio

FILE = Path.home() / ".config/hypr/startup.json"


def entries():
    return set(json.loads(FILE.read_text())) if FILE.exists() else set()


def set_enabled(ident, enabled):
    apps = entries()
    if enabled:
        apps.add(ident)
    else:
        apps.discard(ident)
    tmp = FILE.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(sorted(apps), indent=2) + "\n")
    tmp.replace(FILE)


if __name__ == "__main__":
    from gi.repository import GLib
    for ident in sorted(entries()):
        try:
            app = Gio.DesktopAppInfo.new(ident)
            if app:
                app.launch([], None)
        except (GLib.Error, TypeError) as error:
            print(f"Cannot start {ident}: {error}")
