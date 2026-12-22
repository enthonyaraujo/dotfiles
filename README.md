<h1 align="center">
  <img src="https://img.shields.io/badge/Hyprland-58E1FF?style=for-the-badge&logo=hyprland&logoColor=white" alt="Hyprland"/>
</h1>

<h3 align="center">Dotfiles</h3>

<p align="center">
  A tiling Hyprland desktop with GTK settings, a workspace overview, Waybar applets and five color schemes.
</p>

---

## Desktop

![Desktop](preview/desktop.png)

## Previews

| | |
|:---:|:---:|
| ![Rofi](preview/rofi.png) | ![Calendar](preview/calendar.png) |
| **Rofi Launcher** | **Calendar & Notifications** |
| ![Wi-Fi](preview/wifi.png) | ![Bluetooth](preview/bluetooth.png) |
| **Wi-Fi Applet** | **Bluetooth Applet** |
| ![Volume](preview/volume.png) | ![Battery](preview/battery.png) |
| **Volume Control** | **Battery & Power** |

---

## HyprDots Settings

![HyprDots Settings](preview/settings.png)

Press **Super** → **Settings** → **Getting Started** for a guided introduction.
The settings window tiles with your other apps. At narrow widths the top left
button reveals the sidebar. Press **Ctrl + F** to find a setting.

| Shortcut | Action |
|---|---|
| Super + comma | Open Settings |
| Super + / | Search the live shortcut list |
| Super + D | Launch an application |
| Super + A | Quick Settings, also available from the gear in Waybar |
| Super + Tab | Workspace overview, also available by right-clicking the launcher |
| Alt + Tab | Rofi window switcher |
| Super + P | Displays with a 15-second preview |
| Super + 1–0 | Switch workspace |
| Super + Shift + 1–0 | Move the focused window |
| Super + V | Toggle floating |
| Super + S / Super + Ctrl + S | Show the scratchpad / send a window there |
| Super + Shift + S | Select and annotate a screenshot |
| Super + Shift + V | Open optional clipboard history |

Swipe with three fingers horizontally to switch workspaces, up for the overview
and down to dismiss it. Drag a window title onto a workspace or use its menu.
The overview draws window geometry without capturing window contents.
The image below uses example windows.

![Workspace overview](preview/workspaces.png)

![Quick Settings](preview/quick-settings.png)

Settings writes validated overrides to `~/.config/hypr/preferences.lua`.
Use the undo button to restore the current section. Keep hand-written rules
in the original Lua modules, accessible from **System**. Monitor settings
persist only after confirmation. Additional startup apps are stored by desktop
ID in `~/.config/hypr/startup.json`.

Clipboard history starts off. Enabling it in **Keyboard** starts a user service
for this session with a 50-item runtime database. Text can include passwords.
The service skips selections explicitly marked sensitive by the clipboard provider.
Disable it to discard this history. Requires systemd, wl-clipboard and cliphist.

## Components

| Component | Tool |
|---|---|
| Window Manager | [Hyprland](https://hyprland.org) |
| Status Bar | [Waybar](https://github.com/Alexays/Waybar) |
| App Launcher | [Rofi](https://github.com/davatorium/rofi) |
| Terminal | [Kitty](https://sw.koez.com/kitty/) |
| Wallpaper | [Hyprpaper](https://github.com/hyprwm/hyprpaper) |
| Lock Screen | [Hyprlock](https://github.com/hyprwm/hyprlock) |
| Idle Daemon | [Hypridle](https://github.com/hyprwm/hypridle) |
| Notifications | [Dunst](https://dunst-project.org) |
| File Manager | [Nautilus](https://apps.gnome.org/Nautilus/) |
| Dock | Custom Dash to Dock (GTK4 Layer Shell) |
| Icons | [Kora](https://github.com/bikass/kora) |

## Tools

- [Obsidian](https://obsidian.md) — Notes & second brain
- [Neovim](https://neovim.io) — Editor
- [LaTeX & TeXstudio](https://www.texstudio.org) — Academic writing
- [Xournal++](https://xournalpp.github.io) — Handwriting & PDF annotation

## Features

- **Custom Dash to Dock** — Native Wayland GTK4 dock with intellihide (visible on empty workspace, auto-hides with windows, edge reveal), running dots, right-click pinning, and Rofi app launcher
- **Unified Theme Switcher** — Choose White, Dark, Dracula, Catppuccin Latte or Catppuccin Mocha (Waybar, Rofi, Kitty, Dunst, GTK, Dock, Hyprland borders, Btop)
- **Wallpaper Picker** — GTK3 applet with 16:9 thumbnails for quick wallpaper switching
- **Custom GTK Applets** — Wi-Fi, Bluetooth, Battery, Volume, Calendar — all built with Python + GTK3
- **Rofi Menus** — Power menu, app launcher, and theme/wallpaper settings

---

## Installation

### Portable desktop setup

Use a separate checkout with a Lua-capable Hyprland (tested on 0.57.2),
Python 3.11+, PyGObject with Cairo, GTK 3, GTK 4.12+, libadwaita 1.6+,
and the desktop commands listed by the check. A Nerd Font provides menu glyphs.

```bash
git clone https://github.com/enthonyaraujo/hyprdots.git ~/hyprdots
cd ~/hyprdots
python3 scripts/desktop.py check
python3 scripts/desktop.py install
```

The portable installer copies the tracked desktop components from the checkout
into `~/.config`. It leaves the system package manager, drivers, login shell
and unrelated configuration alone. Sign in to Hyprland to start the desktop.
A first installation opens Getting Started. For a checkout already in your
home directory, use `check` only.

Backups live in `~/.local/state/hyprdots`. Run the restore command printed
by the installer from the same checkout. Restore preserves files edited after
deployment. Review those paths manually if needed.

The GTK panels use NetworkManager, BlueZ and PipeWire. Advanced panels prefer
nm-connection-editor, blueman-manager and pavucontrol, with GNOME Settings as
a fallback. Power profiles use D-Bus with tuned-ppd or power-profiles-daemon.
Install an authentication agent such as hyprpolkitagent for graphical privilege
prompts. Screen sharing requires PipeWire and xdg-desktop-portal-hyprland.

Run `python3 scripts/test-desktop.py` for isolated configuration and restore tests.

### Legacy Arch setup

This separate script modifies system packages and shell configuration.
Review it before running. Use the portable setup above on other distributions.

```bash
git clone https://github.com/enthonyaraujo/hyprdots.git ~/hyprdots
cd ~/hyprdots
./scripts/hypr-install.sh
```

---

<p align="center">
  <sub>Made with by <a href="https://github.com/enthonyaraujo">enthonyaraujo</a></sub>
</p>
