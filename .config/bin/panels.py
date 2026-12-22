#!/usr/bin/env python3
"""Transient desktop panels. Never take screenshots or poll hidden workspaces."""
import re
import shutil
import subprocess
import sys

from settings import Adw, DesktopWindow, ERRORS, Gdk, Gio, GLib, Gtk, button, cfg, palette
from desktop_services import power_profiles, set_profile
from gi.repository import Pango


def dispatch(action):
    result = cfg.run("hyprctl", "dispatch", f"hl.dsp.{action}")
    if result != "ok":
        raise RuntimeError(result)


class Panel(DesktopWindow):
    def __init__(self, app, title, width, height):
        super().__init__(application=app, title=title, default_width=width, default_height=height)
        self.body = Adw.ToolbarView()
        self.toasts = Adw.ToastOverlay(child=self.body)
        self.set_content(self.toasts)
        self.head = Adw.HeaderBar(show_start_title_buttons=False, show_end_title_buttons=False)
        self.head.pack_end(button("Close", self.close, "window-close-symbolic"))
        self.body.add_top_bar(self.head)
        keys = Gtk.EventControllerKey()
        keys.connect("key-pressed", self.key)
        self.add_controller(keys)

    def key(self, _, key, code, state):
        if key == Gdk.KEY_Escape:
            self.close()
            return True
        return False

    def invoke(self, function, close=False):
        try:
            function()
            if close:
                self.close()
        except ERRORS as exc:
            self.toasts.add_toast(Adw.Toast(title=str(exc)[:150], use_markup=False))

    def launch(self, *args):
        self.invoke(lambda: subprocess.Popen(args), True)


class Quick(Panel):
    def __init__(self, app):
        super().__init__(app, "Quick Settings", 410, 532)
        self.head.pack_start(button("All settings", lambda: self.launch(cfg.TOOLS / "settings.py"),
                                    "emblem-system-symbolic"))
        page = Adw.PreferencesPage()
        self.body.set_content(page)
        group = Adw.PreferencesGroup()
        page.add(group)
        self.rows = group
        if shutil.which("wpctl"):
            self.invoke(self.volume)
        if shutil.which("brightnessctl"):
            self.invoke(self.brightness)
        controls = Gtk.Grid(column_spacing=10, row_spacing=10, column_homogeneous=True)
        for index, (label, icon, tool) in enumerate([
                ("Wi-Fi", "network-wireless-symbolic", "wifi-applet.py"),
                ("Bluetooth", "bluetooth-active-symbolic", "bluetooth-applet.py"),
                ("Audio", "audio-volume-high-symbolic", "volume-applet.py"),
                ("Battery", "battery-good-symbolic", "power-applet.py")]):
            b = Gtk.Button()
            b.set_child(Adw.ButtonContent(icon_name=icon, label=label))
            b.set_size_request(-1, 46)
            b.connect("clicked", lambda _, tool=tool: self.launch(cfg.TOOLS / tool))
            controls.attach(b, index % 2, index // 2, 1, 1)
        group = Adw.PreferencesGroup()
        page.add(group)
        group.add(controls)
        group = Adw.PreferencesGroup()
        page.add(group)
        active, profiles = power_profiles()
        if active in profiles:
            row = Adw.ComboRow(title="Power profile",
                               model=Gtk.StringList.new([p.replace("-", " ").title() for p in profiles]),
                               selected=profiles.index(active))
            def change(r, _):
                def apply():
                    try:
                        set_profile(profiles[r.get_selected()])
                    finally:
                        actual, _ = power_profiles()
                        if actual in profiles:
                            with r.handler_block(handler):
                                r.set_selected(profiles.index(actual))
                self.invoke(apply)
            handler = row.connect("notify::selected", change)
            group.add(row)
        if shutil.which("dunstctl"):
            self.invoke(lambda: self.dnd(group))
        theme = Adw.ActionRow(title="Appearance", subtitle=cfg.THEMES[self.mode], activatable=True)
        theme.add_suffix(Gtk.Image.new_from_icon_name("go-next-symbolic"))
        theme.connect("activated", lambda _: self.launch(cfg.TOOLS / "settings.py", "appearance"))
        group.add(theme)

    def dnd(self, group):
        row = Adw.SwitchRow(title="Do not disturb", active=cfg.run("dunstctl", "is-paused") == "true")
        def change(r, _):
            try:
                cfg.run("dunstctl", "set-paused", str(r.get_active()).lower())
            except ERRORS:
                with r.handler_block(handler):
                    r.set_active(not r.get_active())
                raise
        handler = row.connect("notify::active", lambda r, p: self.invoke(lambda: change(r, p)))
        group.add(row)

    def slider(self, name, icon, level, minimum, fn):
        line = Gtk.Box(spacing=12, hexpand=True, height_request=54, margin_start=16, margin_end=16)
        line.append(Gtk.Image.new_from_icon_name(icon))
        line.append(Gtk.Label(label=name, xalign=0, width_chars=10))
        scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, minimum, 100, 1)
        scale.set_value(level)
        scale.set_tooltip_text(name)
        scale.update_property([Gtk.AccessibleProperty.LABEL], [name])
        scale.set_hexpand(True)
        label = Gtk.Label(label=f"{level}%", width_chars=5)
        def changed(slider):
            value = int(slider.get_value())
            label.set_label(f"{value}%")
            self.invoke(lambda: fn(value))
        scale.connect("value-changed", changed)
        line.append(scale)
        line.append(label)
        self.rows.add(line)

    def volume(self):
        sink = "@DEFAULT_AUDIO_SINK@"
        status = cfg.run("wpctl", "get-volume", sink)
        level = round(float(status.split()[1]) * 100)
        def adjust(v):
            cfg.run("wpctl", "set-volume", sink, f"{v}%")
            if v and "[MUTED]" in status:
                cfg.run("wpctl", "set-mute", sink, "0")
        if "[MUTED]" in status:
            level = 0
        self.slider("Volume", "audio-volume-high-symbolic", level, 0, adjust)

    def brightness(self):
        value = int(cfg.run("brightnessctl", "get"))
        maximum = int(cfg.run("brightnessctl", "max"))
        if maximum:
            self.slider("Brightness", "display-brightness-symbolic", round(value*100/maximum), 1,
                        lambda v: cfg.run("brightnessctl", "set", f"{v}%"))


class Overview(Panel):
    def __init__(self, app):
        super().__init__(app, "Workspaces", 950, 580)
        self.head.pack_start(button("Applications", lambda: self.launch("rofi", "-show", "drun")))
        self.search = Gtk.SearchEntry(placeholder_text="Find a window", width_chars=16)
        self.search.connect("search-changed", lambda _: self.render())
        self.search.connect("activate", lambda _: self.focus(self.matches[0]) if self.matches else None)
        self.head.set_title_widget(self.search)
        self.head.pack_end(button("Refresh", self.refresh, "view-refresh-symbolic"))
        self.scroll = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        self.body.set_content(self.scroll)
        self.body.add_bottom_bar(Gtk.Label(label="Drag a window title to another workspace or use its menu.",
                                          css_classes=["dim-label"], wrap=True, margin_bottom=16))
        self.colors = palette(self.mode)
        self.refresh()

    def refresh(self):
        self.monitors = {m["id"]:m for m in cfg.query("monitors")}
        self.workspaces = {w["id"]:w for w in cfg.query("workspaces") if w["id"] > 0}
        self.clients = [c for c in cfg.query("clients") if c["mapped"] and c["workspace"]["id"] > 0
                        and c["class"] != "io.hyprdots.Overview" and re.fullmatch(r"0x[0-9a-f]+", c["address"])]
        self.active = cfg.query("activeworkspace")["id"]
        self.render()
        return False

    def render(self):
        grid = Gtk.FlowBox(selection_mode=Gtk.SelectionMode.NONE, homogeneous=True, column_spacing=12,
                           row_spacing=12, margin_top=12, margin_bottom=18, margin_start=18, margin_end=18,
                           min_children_per_line=1, max_children_per_line=3, valign=Gtk.Align.START)
        search = self.search.get_text().casefold()
        self.matches = [c for c in self.clients if search in (c["class"]+" "+c["title"]).casefold()]
        new_id = next(i for i in range(1, len(self.workspaces)+2) if i not in self.workspaces)
        for wid in [*sorted(self.workspaces), new_id]:
            clients = [c for c in self.matches if c["workspace"]["id"] == wid]
            if search and not clients:
                continue
            card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, css_classes=["card"],
                           valign=Gtk.Align.START, margin_bottom=4)
            name = f"Workspace {wid}" if wid in self.workspaces else f"+ New workspace {wid}"
            title = button(name, lambda w=wid: self.invoke(lambda: dispatch(f"focus({{workspace={w}}})"), True))
            title.add_css_class("suggested-action" if wid == self.active else "flat")
            card.append(title)
            area = Gtk.DrawingArea(content_width=238, content_height=126)
            area.set_draw_func(self.draw, clients)
            card.append(area)
            target = Gtk.DropTarget.new(str, Gdk.DragAction.MOVE)
            target.connect("drop", lambda _, addr, x, y, w=wid: self.move(addr, w))
            card.add_controller(target)
            for index, c in enumerate(clients, 1):
                card.append(self.window_row(c, index))
            grid.insert(card, -1)
        if search and not self.matches:
            self.scroll.set_child(Adw.StatusPage(title="No matching windows", icon_name="system-search-symbolic"))
        else:
            self.scroll.set_child(grid)

    def draw(self, area, cr, width, height, clients):
        def rgb(key):
            cr.set_source_rgb(*(i/255 for i in bytes.fromhex(self.colors[key][1:])))
        rgb("mantle")
        cr.rectangle(8, 0, width-16, height)
        cr.fill()
        for i, c in enumerate(clients):
            m = self.monitors.get(c["monitor"])
            if not m:
                continue
            sx, sy = (width-16)*m["scale"]/m["width"], height*m["scale"]/m["height"]
            x, y = 8+(c["at"][0]-m["x"])*sx, (c["at"][1]-m["y"])*sy
            w, h = c["size"][0]*sx, c["size"][1]*sy
            rgb("surface0")
            cr.rectangle(x+2,y+2,max(1,w-4),max(1,h-4))
            cr.fill_preserve()
            rgb(("sky","mauve","green","peach")[i % 4])
            cr.set_line_width(2)
            cr.stroke()
            if w > 22 and h > 22:
                cr.set_font_size(14)
                cr.move_to(x+w/2-4,y+h/2+5)
                cr.show_text(str(i+1))

    def window_row(self, c, number):
        row = Gtk.Box(margin_start=4, margin_end=4, margin_bottom=4)
        b = button("Focus", lambda: self.focus(c))
        b.set_hexpand(True)
        b.set_tooltip_text(c["title"])
        b.add_css_class("flat")
        b.set_child(Gtk.Label(label=f'{number}   {c["title"] or c["class"]}', xalign=0,
                              max_width_chars=17, ellipsize=Pango.EllipsizeMode.END))
        source = Gtk.DragSource(actions=Gdk.DragAction.MOVE)
        source.connect("prepare", lambda *_: Gdk.ContentProvider.new_for_value(c["address"]))
        b.add_controller(source)
        row.append(b)
        menu = Gtk.MenuButton(icon_name="view-more-symbolic", tooltip_text="Window actions", css_classes=["flat"])
        actions = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        pop = Gtk.Popover(child=actions)
        menu.set_popover(pop)
        addr = c["address"]
        for text, cmd in [("Tile" if c["floating"] else "Float", "float"),
                          ("Pin" if not c["pinned"] else "Unpin", "pin"), ("Close window", "close")]:
            if cmd == "pin" and not c["floating"]:
                continue
            actions.append(button(text, lambda cmd=cmd: self.invoke(
                lambda: dispatch(f'window.{cmd}({{window="address:{addr}"}})'), True)))
        dest = Gtk.SpinButton.new_with_range(1, 99, 1)
        dest.set_value(c["workspace"]["id"])
        actions.append(dest)
        actions.append(button("Move to workspace", lambda: self.move(addr, dest.get_value_as_int())))
        row.append(menu)
        return row

    def focus(self, c):
        self.invoke(lambda: dispatch(f'focus({{window="address:{c["address"]}"}})'), True)

    def move(self, addr, wid):
        if not any(c["address"] == addr for c in self.clients):
            return False
        self.invoke(lambda: dispatch(f'window.move({{window="address:{addr}",workspace={wid},follow=false}})'))
        GLib.timeout_add(150, self.refresh)
        return True


def main():
    view = Quick if sys.argv[1:] == ["quick"] else Overview
    app = Adw.Application(application_id="io.hyprdots." + view.__name__)
    def toggle(app):
        window = app.get_active_window()
        if window:
            window.close()
        else:
            win = view(app)
            win.present()
            if view is Overview:
                win.search.grab_focus()
    def register(app):
        close = Gio.SimpleAction.new("close", None)
        close.connect("activate", lambda *_: app.quit())
        app.add_action(close)
    app.connect("startup", register)
    app.connect("activate", toggle)
    return app.run(sys.argv[:1])


if __name__ == "__main__":
    sys.exit(main())
