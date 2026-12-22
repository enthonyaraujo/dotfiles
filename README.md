# <img src=".config/waybar/aether.svg" width="32" height="32" alt=""> Aether

*The simplicity of a desktop. The power of tiling.*

Hyprland dotfiles with Waybar, five themes and a launcher and settings panel built in Rust with GTK4.

![Hyprland with Aether dotfiles](preview/desktop.png)

<details>
<summary>More screenshots</summary>

![Hyprland with the Aether dock enabled](preview/dock.png)

| App launcher | Quick Settings |
|:---:|:---:|
| ![Application search](preview/launcher.png) | ![Quick Settings panel](preview/quick-settings.png) |
| **Settings** | **Themes** |
| ![Appearance settings](preview/settings.png) | ![Theme picker](preview/themes.png) |

</details>

## Install

Use a separate checkout. You’ll need Hyprland with Lua support, Rust (edition 2024), Cargo, pkg-config and development files for GTK 4.12+ and libadwaita 1.6+.

```bash
git clone https://github.com/enthonyaraujo/aether-dotfiles.git ~/aether-dotfiles
cd ~/aether-dotfiles
./scripts/desktop check
./scripts/desktop install
```

Sign in to Hyprland and press **Super + I** to open Settings.

The installer copies files to `~/.config` and saves backups in `~/.local/state/aether`. To undo the installation, run the restore command printed by the installer.

## Shortcuts

| Keys | Action |
| --- | --- |
| Super + D | Launch apps |
| Super + I | Open Settings |
| Super + A | Open Quick Settings |
| Super + P | Arrange displays |
| Super + Tab | Show workspaces |
| Super + / | View and edit shortcuts |
