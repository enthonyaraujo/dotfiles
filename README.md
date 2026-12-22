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
| **Super** opens the GTK4 application list. Type to filter, use the arrow keys and press Enter. | ![Calendar](preview/calendar.png) |
| **Application launcher** | **Calendar & Notifications** |
| ![Wi-Fi](preview/wifi.png) | ![Bluetooth](preview/bluetooth.png) |
| **Wi-Fi Applet** | **Bluetooth Applet** |
| ![Volume](preview/volume.png) | ![Battery](preview/battery.png) |
| **Volume Control** | **Battery & Power** |

---

## HyprDots Settings

![HyprDots Settings](preview/settings.png)

Press **Super + comma** and select **Getting Started** for a guided introduction.
The settings window tiles with your other apps. At narrow widths the top left
button reveals the sidebar. Press **Ctrl + F** to find a setting.

| Shortcut | Action |
|---|---|
| Super + comma | Open Settings |
| Super + / | Search the live shortcut list |
| Super or Super + D | Open applications, also available from the Waybar launcher |
| Super + A | Quick Settings, also available from the status group in Waybar |
| Super + Tab | Workspace overview, also available by right-clicking the launcher |
| Alt + Tab | GTK4 window switcher |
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

Click any icon in the status group at the right end of Waybar to open or close
Quick Settings. The network icon follows the active connection. Click the
Wi-Fi or Bluetooth tile to toggle it, or its arrow to manage devices and
connections. The Wi-Fi page also includes wired connections. Audio, battery
and session actions open inside the same panel. Escape goes back one page
or closes the panel. The power button asks for confirmation before shutdown.

![Quick Settings](preview/quick-settings.png)

Night light uses hyprsunset. Choose a schedule and color temperature in
Settings → Appearance. The Quick Settings switch selects manual On or Off.
Custom hyprsunset.conf files are preserved. The session starts hyprpolkitagent
and uses hyprshutdown for logout, restart and power off when installed.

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
| App Launcher | HyprDots (Rust + GTK4) |
| Terminal | [Kitty](https://sw.koez.com/kitty/) |
| Wallpaper | [Hyprpaper](https://github.com/hyprwm/hyprpaper) |
| Lock Screen | [Hyprlock](https://github.com/hyprwm/hyprlock) |
| Idle Daemon | [Hypridle](https://github.com/hyprwm/hypridle) |
| Notifications | [Dunst](https://dunst-project.org) |
| File Manager | [Nautilus](https://apps.gnome.org/Nautilus/) |
| Dock | Optional HyprDots dock (Rust, GTK4) |
| Icons | [Kora](https://github.com/bikass/kora) |

## Tools

- [Obsidian](https://obsidian.md) — Notes & second brain
- [Neovim](https://neovim.io) — Editor
- [LaTeX & TeXstudio](https://www.texstudio.org) — Academic writing
- [Xournal++](https://xournalpp.github.io) — Handwriting & PDF annotation

## Features

- **Custom Dash to Dock** — GTK4 dock with edge reveal, running app indicators, right-click pinning and the GTK4 application launcher
- **Unified Theme Switcher** — Choose White, Dark, Dracula, Catppuccin Latte or Catppuccin Mocha (Waybar, Kitty, Dunst, GTK, Dock, Hyprland borders, Btop)
- **Wallpaper Picker** — GTK4 applet with 16:9 thumbnails for quick wallpaper switching
- **Custom GTK Applets** — Wi-Fi, Bluetooth, Battery, Volume, Calendar and Session use Rust, gtk-rs and libadwaita
- **GTK4 selectors** — Window switcher, theme picker and optional clipboard history. Press Esc to close even when searching.

---

## Installation

### Portable desktop setup

Use a separate checkout with a Lua-capable Hyprland (tested on 0.57.2),
a current Rust toolchain with Cargo (edition 2024), pkg-config, the GTK 4.12+
and libadwaita 1.6+ development files and the desktop commands listed by
the check. A Nerd Font provides menu glyphs.

```bash
git clone https://github.com/enthonyaraujo/hyprdots.git ~/hyprdots
cd ~/hyprdots
./scripts/desktop check
./scripts/desktop install
```

The portable installer copies the tracked desktop components from the checkout
into `~/.config`. It leaves the system package manager, drivers, login shell
and unrelated configuration alone. Sign in to Hyprland to start the desktop.
A first installation opens Getting Started. For a checkout already in your
home directory, use `check` and build the native launcher in place.

### Native desktop components

The Rust project lives in `.config/hyprdots`. Run these commands from the
repository root after changing Rust sources or pulling a desktop update.

```bash
./scripts/build-desktop.sh
~/.config/bin/hyprdots settings
```

The build uses Cargo.lock and replaces `~/.config/bin/hyprdots` atomically.
The first build needs network access unless all crates are cached. The portable
installer builds the same executable before deploying files and includes it
in the restore manifest. The executable and Cargo build directory stay local.

The Waybar buttons and Hyprland shortcuts select a component by name. Try
`quick`, `overview`, `launcher`, `switcher`, `themes`, `wallpaper`, `wifi`, `bluetooth`, `volume`,
`power`, `calendar` or `session`. Run `~/.config/bin/hyprdots dock` to
toggle the optional dock. The dock uses Hyprland window rules and socket
events. It stays disabled at login by default. The desktop uses GTK's Cairo
renderer unless `GSK_RENDERER` is already set.

### Restore a portable installation

Backups live in `~/.local/state/hyprdots`. Run the restore command printed
by the installer from the same checkout. Restore preserves files edited after
deployment. Review those paths manually if needed.

The GTK panels use NetworkManager, BlueZ and PipeWire. Advanced panels prefer
nm-connection-editor, blueman-manager and hyprpwcenter (or pavucontrol), with GNOME Settings as
a fallback. Power profiles use D-Bus with tuned-ppd or power-profiles-daemon.
Install an authentication agent such as hyprpolkitagent for graphical privilege
prompts. Screen sharing requires PipeWire and xdg-desktop-portal-hyprland.

Run `cargo test --locked --manifest-path .config/hyprdots/Cargo.toml` for Rust tests, Waybar checks and isolated deployment and restore tests.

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
