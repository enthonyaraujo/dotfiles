#!/usr/bin/env python3
"""HyprDots Settings. A single on-demand, tiled GTK window."""
import os
import re
import shutil
import subprocess
import sys

# Small on-demand controls need no Vulkan device enumeration on hybrid laptops.
os.environ.setdefault("GSK_RENDERER", "cairo")

import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk

import clipboard
import desktop_config as cfg
from desktop_services import open_panel, power_profiles, set_profile

PAGES = {
    "appearance": ("Appearance", "preferences-desktop-wallpaper-symbolic", "theme latte mocha dracula wallpaper blur animation border rounding shadow"),
    "windows": ("Tiling & Workspaces", "view-grid-symbolic", "gaps layout dwindle master focus gestures"),
    "displays": ("Displays", "video-display-symbolic", "monitor resolution scale refresh position"),
    "input": ("Mouse & Touchpad", "input-mouse-symbolic", "sensitivity acceleration scroll tap pointer"),
    "keyboard": ("Keyboard", "input-keyboard-symbolic", "layout language typing repeat clipboard history paste"),
    "shortcuts": ("Shortcuts", "preferences-desktop-keyboard-shortcuts-symbolic", "binds hotkeys gestures"),
    "devices": ("Sound & Connections", "audio-volume-high-symbolic", "audio microphone volume network wifi wi-fi bluetooth"),
    "power": ("Power & Notifications", "battery-good-symbolic", "battery profile do not disturb lock history brightness"),
    "apps": ("Applications", "view-app-grid-symbolic", "default browser files startup terminal"),
    "welcome": ("Getting Started", "help-browser-symbolic", "welcome tutorial help tips tiling gestures"),
    "advanced": ("System", "emblem-system-symbolic", "advanced editor lua diagnostics programs update"),
}
ERRORS = (RuntimeError, OSError, ValueError, GLib.Error, subprocess.SubprocessError)


def button(title, callback, icon=None):
    obj = Gtk.Button(valign=Gtk.Align.CENTER)
    if icon:
        obj.set_icon_name(icon)
        obj.set_tooltip_text(title)
    else:
        obj.set_label(title)
    obj.connect("clicked", lambda _: callback())
    return obj


def palette(mode):
    name = "light" if mode == "white" else mode
    text = (cfg.CONFIG / "waybar" / f"{name}.css").read_text()
    return dict(re.findall(r"@define-color (\w+) (#[a-fA-F0-9]{6})", text))


def draw_tiles(area, cr, w, h, colors):
    """A small Waybar and three Dwindle tiles, in each theme's actual colors."""
    def rect(x, y, width, height, key, radius=3):
        c = bytes.fromhex(colors[key][1:])
        cr.set_source_rgb(*(i / 255 for i in c))
        r = min(radius, width / 2, height / 2)
        for cx, cy, a in [(x+width-r,y+r,-1), (x+width-r,y+height-r,0),
                          (x+r,y+height-r,1), (x+r,y+r,2)]:
            cr.arc(cx, cy, r, a*1.570796, (a+1)*1.570796)
        cr.close_path()
        cr.fill()
    rect(0, 0, w, h, "base", 8)
    rect(6, 6, w-12, 8, "mantle")
    rect(9, 8, 10, 4, "sky")
    rect(22, 8, 4, 4, "overlay1")
    rect(w-23, 9, 13, 2, "subtext0")
    x = int(w * .55)
    rect(6, 18, x-8, h-24, "sky", 5)
    rect(8, 20, x-12, h-28, "surface0")
    for i, token in enumerate(["mauve", "text", "green"]):
        rect(12, 26 + 6*i, (x-22)*(.6 if i != 1 else .9), 2, token)
    rect(x+2, 18, w-x-8, 17, "surface1")
    rect(x+2, 39, w-x-8, h-45, "surface0")
    rect(x+7, 44, w-x-19, 3, "peach")


class DesktopWindow(Adw.ApplicationWindow):
    def __init__(self, **kwargs):
        super().__init__(**kwargs)
        # Missing icon themes must not turn controls into placeholder images.
        icons = Gtk.IconTheme.get_for_display(self.get_display())
        if not icons.has_icon("input-keyboard-symbolic"):
            Gtk.Settings.get_default().set_property("gtk-icon-theme-name", "Adwaita")
        self.current_page = None
        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(self.get_display(), self.provider, 700)
        self.load_theme()

    def load_theme(self):
        path = cfg.CONFIG / "theme.mode"
        self.mode = path.read_text().strip() if path.exists() else "dark"
        if self.mode not in cfg.THEMES:
            self.mode = "dark"
        light = self.mode in ("white", "latte")
        Adw.StyleManager.get_default().set_color_scheme(
            Adw.ColorScheme.FORCE_LIGHT if light else Adw.ColorScheme.FORCE_DARK)
        p = palette(self.mode)
        accent = p["blue"] if light else p["sky"]
        css = """
        :root {
            --window-bg-color: %(base)s; --window-fg-color: %(text)s;
            --sidebar-bg-color: %(mantle)s; --sidebar-fg-color: %(text)s;
            --headerbar-bg-color: %(base)s; --headerbar-fg-color: %(text)s;
            --card-bg-color: %(surface0)s; --card-fg-color: %(text)s;
            --accent-color: %(accent)s; --accent-bg-color: %(accent)s;
            --accent-fg-color: %(base)s;
        }
        .palette { padding: 4px; border: 2px solid transparent; border-radius: 13px;
                   background: %(surface0)s; color: %(text)s; box-shadow: none; }
        .palette:hover { background: %(surface1)s; }
        .palette.selected { border-color: %(accent)s; }
        .palette.selected label { color: %(accent)s; }
        .palette label { font-weight: 600; font-size: 13px; }
        .navigation-sidebar row:selected { background: alpha(%(accent)s, 0.16); }
        .navigation-sidebar row:selected image { color: %(accent)s; }
        .keycap { background: %(surface1)s; border-radius: 6px; padding: 4px 8px;
                  font: 12px monospace; }
        """ % dict(p, accent=accent)
        self.provider.load_from_string(css)

class Settings(DesktopWindow):
    def __init__(self, app):
        super().__init__(application=app, title="HyprDots Settings",
                         default_width=990, default_height=700, width_request=350, height_request=360)
        self.split = Adw.OverlaySplitView(min_sidebar_width=224, max_sidebar_width=244,
                                          sidebar_width_fraction=0.26)
        self.set_content(self.split)
        side = Adw.ToolbarView()
        head = Adw.HeaderBar()
        head.set_title_widget(Adw.WindowTitle(title="HyprDots", subtitle="Settings"))
        side.add_top_bar(head)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        self.search = Gtk.SearchEntry(placeholder_text="Find a setting", margin_start=12,
                                      margin_end=12, margin_top=8)
        self.search.connect("search-changed", self.filter_pages)
        self.search.connect("activate", self.first_result)
        box.append(self.search)
        self.nav = Gtk.ListBox(css_classes=["navigation-sidebar"], activate_on_single_click=True)
        self.items = {}
        for key, (name, icon, _) in PAGES.items():
            item = Gtk.ListBoxRow()
            line = Gtk.Box(spacing=12, margin_start=8, margin_end=8, height_request=42)
            line.append(Gtk.Image.new_from_icon_name(icon))
            line.append(Gtk.Label(label=name, xalign=0))
            item.set_child(line)
            self.items[key] = item
            self.nav.append(item)
        self.nav.connect("row-activated", lambda _, row: self.select(
            next(k for k, v in self.items.items() if v == row)))
        self.empty = Gtk.Label(label="No matching settings", visible=False, css_classes=["dim-label"])
        box.append(self.empty)
        box.append(Gtk.ScrolledWindow(child=self.nav, vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER))
        side.set_content(box)
        self.split.set_sidebar(side)
        self.toolbar = Adw.ToolbarView()
        self.header = Adw.HeaderBar()
        self.title_label = Adw.WindowTitle()
        self.header.set_title_widget(self.title_label)
        self.menu = button("Show settings", lambda: self.split.set_show_sidebar(True), "adw-sidebar-symbolic")
        self.menu.set_visible(False)
        self.header.pack_start(self.menu)
        self.reset = button("Restore this section", self.reset_section, "edit-undo-symbolic")
        self.header.pack_end(self.reset)
        self.toolbar.add_top_bar(self.header)
        self.toasts = Adw.ToastOverlay(child=self.toolbar)
        self.split.set_content(self.toasts)
        bp = Adw.Breakpoint.new(Adw.BreakpointCondition.parse("max-width: 699px"))
        bp.add_setter(self.split, "collapsed", True)
        bp.add_setter(self.menu, "visible", True)
        self.add_breakpoint(bp)
        keys = Gtk.EventControllerKey()
        keys.connect("key-pressed", self.on_key)
        self.add_controller(keys)

    def on_key(self, _, key, code, state):
        if key == Gdk.KEY_f and state & Gdk.ModifierType.CONTROL_MASK:
            self.split.set_show_sidebar(True)
            self.search.grab_focus()
            return True
        return False

    def filter_pages(self, entry):
        term = entry.get_text().strip().casefold()
        for key, item in self.items.items():
            name, _, keywords = PAGES[key]
            item.set_visible(term in (name + " " + keywords).casefold())
        self.empty.set_visible(not any(i.get_visible() for i in self.items.values()))

    def first_result(self, _):
        for key, item in self.items.items():
            if item.get_visible():
                self.select(key)
                break

    def toast(self, text):
        self.toasts.add_toast(Adw.Toast(title=str(text)[:180], timeout=4, use_markup=False))

    def safe(self, fn, refresh=False):
        try:
            fn()
        except ERRORS as exc:
            self.toast(exc)
            refresh = True
        if refresh:
            self.select(self.current_page)

    def select(self, key):
        self.current_page = key
        self.nav.select_row(self.items[key])
        if self.split.get_collapsed():
            self.split.set_show_sidebar(False)
        self.title_label.set_title(PAGES[key][0])
        self.section_keys = set()
        self.page = Adw.PreferencesPage()
        self.toolbar.set_content(self.page)
        try:
            getattr(self, "page_" + key)()
        except ERRORS as exc:
            self.group("Could not load settings", str(exc))
            self.action("Try again", lambda: self.select(key))
        self.reset.set_visible(bool(self.section_keys))
        try:
            self.reset.set_sensitive(bool(self.section_keys.intersection(cfg.read_preferences())))
        except ERRORS as exc:
            self.reset.set_sensitive(False)
            self.toast(exc)

    def reset_section(self):
        changes = {k: None for k in self.section_keys}
        def reset():
            cfg.apply(changes)
            self.toast("Restored base configuration")
        self.safe(reset, True)

    def group(self, title="", description=""):
        self.rows = Adw.PreferencesGroup(title=GLib.markup_escape_text(title), description=GLib.markup_escape_text(description))
        self.page.add(self.rows)

    def action(self, name, fn, subtitle="", icon="go-next-symbolic"):
        row = Adw.ActionRow(title=name, subtitle=subtitle, activatable=True, use_markup=False)
        row.add_suffix(Gtk.Image.new_from_icon_name(icon))
        row.connect("activated", lambda _: self.safe(fn))
        self.rows.add(row)

    def launch(self, name, command, subtitle=""):
        self.action(name, lambda: subprocess.Popen([str(arg) for arg in command]), subtitle, "adw-external-link-symbolic")

    def save(self, changes):
        def apply():
            cfg.apply(changes)
            self.reset.set_sensitive(True)
        self.safe(apply)

    def switch(self, name, value, fn, subtitle=""):
        row = Adw.SwitchRow(title=name, subtitle=subtitle, active=value)
        row.connect("notify::active", lambda r, _: self.safe(lambda: fn(r.get_active())))
        self.rows.add(row)

    def toggle(self, name, key, subtitle=""):
        self.section_keys.add(key)
        self.switch(name, cfg.current(key), lambda value: self.save({key:value}), subtitle)

    def number(self, name, key, step=1, value=None):
        self.section_keys.add(key)
        low, high = cfg.RANGES[key]
        row = Adw.SpinRow.new_with_range(low, high, step)
        row.set_title(name)
        row.set_digits(2 if step < 1 else 0)
        row.set_value(cfg.current(key) if value is None else value)
        row.connect("notify::value", lambda r, _: self.save(
            {key: round(r.get_value(), 2) if step < 1 else int(r.get_value())}))
        self.rows.add(row)

    def combo(self, title, labels, index, callback=None):
        row = Adw.ComboRow(title=title, model=Gtk.StringList.new(labels), selected=index)
        if callback:
            row.connect("notify::selected", lambda r, _: self.safe(lambda: callback(r.get_selected())))
        self.rows.add(row)
        return row

    def choice(self, name, key, labels):
        self.section_keys.add(key)
        choices = cfg.CHOICES[key]
        self.combo(name, labels, choices.index(cfg.current(key)), lambda i: self.save({key:choices[i]}))

    def page_appearance(self):
        self.group("Color scheme", "Applies to the bar, menus, terminal, notifications and window borders.")
        grid = Gtk.FlowBox(selection_mode=Gtk.SelectionMode.NONE, homogeneous=True,
                           min_children_per_line=2, max_children_per_line=5, column_spacing=4, row_spacing=4)
        for mode, label in cfg.THEMES.items():
            tile = Gtk.Button(css_classes=["palette"], tooltip_text=label)
            if mode == self.mode:
                tile.add_css_class("selected")
            content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
            preview = Gtk.DrawingArea(content_width=64, content_height=64)
            preview.set_draw_func(draw_tiles, palette(mode))
            content.append(preview)
            content.append(Gtk.Label(label=("✓ " if mode == self.mode else "") + label))
            tile.set_child(content)
            tile.connect("clicked", lambda _, m=mode: self.safe(lambda: self.change_theme(m)))
            grid.insert(tile, -1)
        self.rows.add(grid)
        self.group()
        self.launch("Wallpaper", [cfg.TOOLS / "wallpaper-applet.py"], "Choose a background for your desktop")
        self.group("Window style")
        self.number("Corner radius", "decoration:rounding")
        self.number("Border width", "general:border_size")
        self.toggle("Blur", "decoration:blur:enabled")
        self.toggle("Shadows", "decoration:shadow:enabled")
        self.toggle("Animations", "animations:enabled")

    def change_theme(self, mode):
        if mode != self.mode:
            cfg.run(cfg.TOOLS / "switch-theme-mode.sh", mode)
            self.load_theme()
            self.select("appearance")
            self.toast(cfg.THEMES[mode] + " applied")

    def page_windows(self):
        self.group("Tiling", "New windows share the screen automatically.")
        self.choice("Layout", "general:layout", ["Dwindle", "Master"])
        self.number("Gap between windows", "general:gaps_in")
        self.number("Gap at screen edges", "general:gaps_out")
        self.toggle("Resize from window borders", "general:resize_on_border")
        self.choice("Pointer focus", "input:follow_mouse",
                    ["Click to focus", "Follow pointer", "Separate keyboard focus", "Click without moving pointer"])
        self.group("Workspaces", "Swipe horizontally with three fingers. Use Super + 1–0 to jump directly.")
        self.toggle("Swipe left to go right", "gestures:workspace_swipe_invert")
        self.toggle("Create workspaces by swiping", "gestures:workspace_swipe_create_new")
        self.number("Swipe distance", "gestures:workspace_swipe_distance", 10)
        self.action("Keyboard shortcuts", lambda: self.select("shortcuts"))

    def page_input(self):
        self.group("Mouse")
        self.number("Pointer speed", "input:sensitivity", .05)
        self.choice("Acceleration", "input:accel_profile", ["Flat", "Adaptive"])
        self.group("Touchpad")
        if any(m["name"] == "pixa3848:00-093a:3848-touchpad" for m in cfg.query("devices")["mice"]):
            prefs = cfg.read_preferences()
            self.number("Touchpad speed", "touchpad_speed", .05, prefs.get("touchpad_speed", -.2))
            self.number("Scrolling speed", "touchpad_scroll", .05, prefs.get("touchpad_scroll", .5))
        self.toggle("Natural scrolling", "input:touchpad:natural_scroll")
        self.toggle("Tap to click", "input:touchpad:tap_to_click")
        self.toggle("Disable while typing", "input:touchpad:disable_while_typing")

    def page_keyboard(self):
        self.group("Input", "Press Super + Space to cycle through enabled layouts.")
        key = "input:kb_layout"
        self.section_keys.update([key, "input:kb_variant"])
        layouts = cfg.CHOICES[key]
        self.combo("Keyboard layout", ["Brazil + US", "US + Brazil", "Brazil (ABNT2)", "US", "Portugal"],
                   layouts.index(cfg.current(key)),
                   lambda i: self.save({key: layouts[i], "input:kb_variant": ["abnt2,intl","intl,abnt2","abnt2","",""][i]}))
        self.number("Repeat delay (ms)", "input:repeat_delay", 25)
        self.number("Repeat rate (keys/s)", "input:repeat_rate")
        self.action("Keyboard shortcuts", lambda: self.select("shortcuts"))

        self.group("Clipboard", "Super + Shift + V opens recent text. Copied passwords can be included. "
                   "Turning history off or ending the session clears this list.")
        if clipboard.supported():
            self.switch("Keep the last 50 text items this session", clipboard.active(), clipboard.set_enabled)
        else:
            self.rows.add(Adw.ActionRow(title="Requires systemd, wl-clipboard, cliphist and Rofi"))

    def page_shortcuts(self):
        self.group("Keyboard shortcuts", "From the current Hyprland session. Super is the Windows key.")
        search = Gtk.SearchEntry(placeholder_text="Search shortcuts")
        self.rows.add(search)
        self.group()
        rows = []
        for binding in cfg.query("binds"):
            key = binding["key"]
            if key == "Super_R":
                continue
            if key == "Super_L":
                combo = "Super"
            else:
                modifiers = [m for mask, m in [(64, "Super"), (4, "Ctrl"), (8, "Alt"), (1, "Shift")]
                             if binding["modmask"] & mask]
                key = {"mouse:272": "Left click", "mouse:273": "Right click", "slash": "/"}.get(key, key)
                combo = " + ".join([*modifiers, key.replace("XF86", "").replace("_", " ")])
            name = binding["description"] or binding["dispatcher"]
            row = Adw.ActionRow(title=name, use_markup=False)
            row.add_suffix(Gtk.Label(label=combo, css_classes=["keycap"], valign=Gtk.Align.CENTER))
            self.rows.add(row)
            rows.append((row, (name + " " + combo).casefold()))
        empty = Adw.ActionRow(title="No matching shortcuts", visible=False)
        self.rows.add(empty)

        def filter_rows(entry):
            for row, terms in rows:
                row.set_visible(entry.get_text().strip().casefold() in terms)
            empty.set_visible(not any(r.get_visible() for r, _ in rows))
        search.connect("search-changed", filter_rows)

    def page_displays(self):
        self.group("Monitor setup", "Preview changes before saving. Unconfirmed changes revert in 15 seconds.")
        self.action("Detect displays", lambda: self.select("displays"), icon="view-refresh-symbolic")
        monitors = cfg.query("monitors")
        for m in monitors:
            output = m["name"]
            current = f'{m["width"]}x{m["height"]}@{m["refreshRate"]:.2f}'
            modes = [item.removesuffix("Hz") for item in m["availableModes"]]
            modes = list(dict.fromkeys([current, *modes]))
            scales = sorted({m["scale"], 1, 1.25, 1.5, 1.75, 2})
            self.group(output, f'{m["width"]} × {m["height"]}  ·  {m["refreshRate"]:.2f} Hz  ·  {m["scale"]*100:g}%')
            mode = self.combo("Display mode", [x.replace("@", "  ·  ")+" Hz" for x in modes], 0)
            scale = self.combo("Scale", [f"{x*100:g}%" for x in scales], scales.index(m["scale"]))
            positions = [f'{m["x"]}x{m["y"]}', "auto-left", "auto-right", "auto-up", "auto-down"]
            position = self.combo("Position", ["Keep position", "Left", "Right", "Above", "Below"], 0)
            position.set_visible(len(monitors) > 1)

            def preview(output=output, modes=modes, mode=mode, scales=scales, scale=scale,
                        positions=positions, position=position):
                spec = f"{modes[mode.get_selected()]},{positions[position.get_selected()]},{scales[scale.get_selected()]}"
                self.try_display(output, spec)
            self.action("Test display settings", preview, icon="video-display-symbolic")
        self.edit("monitors.lua", "Edit base monitor rules")

    def try_display(self, output, spec):
        cfg.check_config()
        # This process also reverts the temporary override if Settings crashes.
        guard = subprocess.Popen([sys.executable, str(cfg.TOOLS / "display_guard.py")],
                                 stdin=subprocess.PIPE)
        try:
            cfg.preview_monitor(output, spec)
        except Exception:
            guard.stdin.close()
            raise
        dialog = Adw.AlertDialog(heading="Keep these display settings?", close_response="undo")
        dialog.add_response("undo", "Revert")
        dialog.add_response("keep", "Keep changes")
        dialog.set_response_appearance("keep", Adw.ResponseAppearance.SUGGESTED)
        remaining = 15

        def tick():
            nonlocal remaining
            remaining -= 1
            if remaining <= 0:
                dialog.close()
                return False
            dialog.set_body(f"Reverting in {remaining} seconds.")
            return True

        def finish(_, response):
            if remaining > 0:
                GLib.source_remove(timer)
            try:
                if response == "keep" and remaining > 0 and guard.poll() is None:
                    cfg.apply({"display:" + output: spec})
                    guard.stdin.write(b"keep\n")
                    self.toast("Saved display settings")
            except ERRORS as exc:
                self.toast(exc)
            finally:
                guard.stdin.close()
                guard.wait(timeout=8)
                self.select("displays")
        dialog.set_body("Reverting in 15 seconds.")
        dialog.connect("response", finish)
        timer = GLib.timeout_add_seconds(1, tick)
        dialog.present(self)

    def page_devices(self):
        self.group("Sound")
        self.launch("Volume & devices", [cfg.TOOLS / "volume-applet.py"], "Output, microphone and mute")
        self.action("Advanced sound settings", lambda: open_panel("sound"))
        self.group("Connections")
        for title, panel in [("Wi-Fi", "wifi"), ("Bluetooth", "bluetooth")]:
            self.launch(title, [cfg.TOOLS / (panel + "-applet.py")])
            self.action(f"Advanced {title} settings", lambda p=panel: open_panel(p))

    def page_power(self):
        self.group("Power")
        active, profiles = power_profiles()
        if active in profiles:
            self.combo("Power profile", [p.replace("-", " ").title() for p in profiles],
                       profiles.index(active), lambda i: set_profile(profiles[i]))
        else:
            self.rows.add(Adw.ActionRow(title="Power profiles unavailable"))
        if shutil.which("brightnessctl"):
            value = int(cfg.run("brightnessctl", "get"))
            maximum = int(cfg.run("brightnessctl", "max"))
            if maximum > 0:
                row = Adw.SpinRow.new_with_range(1, 100, 5)
                row.set_title("Brightness (%)")
                row.set_value(round(value * 100 / maximum))
                row.connect("notify::value", lambda r, _: self.safe(
                    lambda: cfg.run("brightnessctl", "set", f"{int(r.get_value())}%")))
                self.rows.add(row)
        self.launch("Battery status", [cfg.TOOLS / "power-applet.py"])
        self.group("Notifications")
        if shutil.which("dunstctl"):
            self.switch("Do not disturb", cfg.run("dunstctl", "is-paused") == "true",
                        lambda v: cfg.run("dunstctl", "set-paused", str(v).lower()))
        self.launch("Calendar & history", [cfg.TOOLS / "calendar-applet.py"])
        self.group("Lock & sleep")
        self.launch("Lock screen", ["hyprlock"])
        self.edit("hypridle.conf", "Edit idle timers")

    def page_apps(self):
        self.group("Default applications", "Applies to links and folders opened by desktop applications.")
        for title, types in [("Web browser", ["x-scheme-handler/https", "x-scheme-handler/http", "text/html"]),
                             ("Folders", ["inode/directory"]), ("Text files", ["text/plain"]),
                             ("PDF documents", ["application/pdf"])]:
            apps = Gio.AppInfo.get_all_for_type(types[0])
            active = Gio.AppInfo.get_default_for_type(types[0], False)
            if not apps:
                continue
            labels = [app.get_display_name() for app in apps]
            selected = next((i for i, a in enumerate(apps) if active and a.equal(active)), Gtk.INVALID_LIST_POSITION)

            def change(index, apps=apps, types=types):
                for mime in types:
                    apps[index].set_as_default_for_type(mime)
            self.combo(title, labels, selected, change)
        self.group("Start with Hyprland", "These apps launch the next time you sign in.")
        from startup import entries, set_enabled
        ids = entries()
        choices = sorted((a for a in Gio.AppInfo.get_all() if a.should_show() and a.get_id()),
                         key=lambda a: a.get_display_name().casefold())
        search = Gtk.SearchEntry(placeholder_text="Find an application")
        self.rows.add(search)
        self.group()
        rows = []
        for app in sorted(choices, key=lambda a: a.get_id() not in ids):
            name, ident = app.get_display_name(), app.get_id()
            row = Adw.SwitchRow(title=name, use_markup=False, active=ident in ids)
            row.connect("notify::active", lambda r, _, ident=ident: self.safe(
                lambda: set_enabled(ident, r.get_active())))
            rows.append((row, name.casefold()))
            self.rows.add(row)
        def search_apps(entry):
            for row, name in rows:
                row.set_visible(entry.get_text().casefold() in name)
        search.connect("search-changed", search_apps)

    def edit(self, name, label):
        path = cfg.CONFIG / "hypr" / name
        editor = next((cmd for cmd in ("nvim", "nano", "vi") if shutil.which(cmd)), "vi")
        self.launch(label, ["kitty", "-e", editor, path], name)

    def page_welcome(self):
        self.group("Welcome to HyprDots", "Windows tile automatically. Open two apps to try a split, "
                   "then hold Super and drag with the left button to move or the right button to resize.")
        self.launch("Open applications", ["rofi", "-show", "drun"], "Super + D")
        self.action("Pick a color scheme", lambda: self.select("appearance"))
        self.action("Set up your displays", lambda: self.select("displays"), "Super + P")
        self.action("Choose your keyboard layout", lambda: self.select("keyboard"))
        self.group("Moving around", "Swipe left or right with three fingers to switch workspaces. "
                   "Swipe up to see open windows and down to dismiss the overview.")
        self.launch("See your workspaces", [cfg.TOOLS / "panels.py"], "Super + Tab")
        self.launch("Open Quick Settings", [cfg.TOOLS / "panels.py", "quick"], "Super + A")
        self.action("Explore shortcuts", lambda: self.select("shortcuts"), "Super + /")

    def page_advanced(self):
        self.group("System")
        if not shutil.which("hyprpolkitagent") and not any(os.path.exists(p) for p in
                ("/usr/lib/hyprpolkitagent/hyprpolkitagent", "/usr/libexec/hyprpolkitagent")):
            self.rows.add(Adw.ActionRow(title="Hyprpolkitagent not found",
                subtitle="Administrative prompts require a graphical authentication agent."))
        self.launch("Update system", ["kitty", "--hold", "-e", cfg.TOOLS / "system-update.py"])
        self.launch("System monitor", ["kitty", "-e", "btop"])
        self.group("Session")
        for name, unit in [("Desktop portal", "xdg-desktop-portal"),
                           ("Screen sharing", "xdg-desktop-portal-hyprland"),
                           ("Audio", "pipewire")]:
            active = subprocess.run(["systemctl", "--user", "is-active", "--quiet", unit + ".service"]).returncode == 0
            self.rows.add(Adw.ActionRow(title=name, subtitle="Active" if active else "Not running"))
        self.action("Check Hyprland configuration", lambda: (cfg.check_config(), self.toast("Configuration OK")))
        self.group("Advanced", "Open the Lua source in your terminal editor. Settings overrides take priority.")
        for name, title in [("lookandfell", "Appearance"), ("monitors", "Displays"),
                            ("input_keybinds", "Input & shortcuts"), ("window_workspace", "Window rules"),
                            ("my_programs", "Programs"), ("environmentvariables", "Environment variables")]:
            self.edit(name + ".lua", title)


def main():
    app = Adw.Application(application_id="io.hyprdots.Settings", flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE)

    def launch(app, cmd):
        args = cmd.get_arguments()
        key = args[1] if len(args) > 1 else "appearance"
        win = app.get_active_window() or Settings(app)
        win.load_theme()
        win.select(key if key in PAGES else "appearance")
        win.present()
        if key == "welcome":
            (cfg.CONFIG / "hypr/.hyprdots-welcome").unlink(missing_ok=True)
        return 0

    app.connect("command-line", launch)
    return app.run(sys.argv)


if __name__ == "__main__":
    sys.exit(main())
