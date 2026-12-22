use super::*;
use std::{io::Write, process::Stdio};
pub const THEMES: [(&str, &str); 5] = [
    ("white", "White"),
    ("dark", "Dark"),
    ("dracula", "Dracula"),
    ("latte", "Latte"),
    ("mocha", "Mocha"),
];
pub fn mode() -> String {
    let m = fs::read_to_string(path("theme.mode")).unwrap_or_default();
    if m.trim() == "light" {
        return "white".into();
    }
    THEMES
        .iter()
        .find(|(id, _)| id == &m.trim())
        .map_or("dark", |x| x.0)
        .into()
}
pub fn theme(name: &str) -> Result<()> {
    run(&[
        path("bin/switch-theme-mode.sh").to_str().context("Path")?,
        name,
    ])?;
    Ok(())
}
fn pipe(args: &[&str], input: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut p = cmd(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut writer = p.stdin.take().context("Pipe")?;
    let bytes = input.to_vec();
    let feed = std::thread::spawn(move || writer.write_all(&bytes));
    let out = p.wait_with_output()?;
    if args[0] == "rofi" && !out.status.success() {
        return Ok(None);
    }
    feed.join()
        .map_err(|_| anyhow::anyhow!("Input stream closed"))??;
    ensure!(out.status.success(), "{} failed", args[0]);
    Ok(Some(out.stdout))
}
fn select(items: &[&str]) -> Result<Option<usize>> {
    let input = items.join("\n");
    let res = pipe(
        &[
            "rofi",
            "-dmenu",
            "-no-custom",
            "-format",
            "i",
            "-p",
            "",
            "-lines",
            &items.len().to_string(),
            "-theme-str",
            "window { width: 450px; }",
        ],
        input.as_bytes(),
    )?;
    Ok(res
        .and_then(|bytes| String::from_utf8_lossy(&bytes).trim().parse().ok())
        .filter(|i| *i < items.len()))
}
pub fn terminal_update() -> Result<()> {
    spawn(&[
        "kitty",
        "--hold",
        "-e",
        env::current_exe()?.to_str().context("Path")?,
        "update",
    ])
}
pub fn advanced(panel: &str) -> Result<()> {
    let tool = match panel {
        "sound" => "pavucontrol",
        "wifi" => "nm-connection-editor",
        "bluetooth" => "blueman-manager",
        _ => bail!("Unknown panel"),
    };
    if has(tool) {
        spawn(&[tool])
    } else {
        ensure!(
            has("gnome-control-center"),
            "Install {tool} for advanced settings"
        );
        cmd(&["gnome-control-center", panel])
            .env("XDG_CURRENT_DESKTOP", "GNOME")
            .spawn()?;
        Ok(())
    }
}
const UNIT: &str = "hyprdots-clipboard.service";
pub fn supported() -> bool {
    env::var_os("XDG_RUNTIME_DIR").is_some()
        && [
            "systemd-run",
            "systemctl",
            "wl-paste",
            "wl-copy",
            "cliphist",
            "rofi",
        ]
        .iter()
        .all(|s| has(s))
}
pub fn active() -> bool {
    supported() && run(&["systemctl", "--user", "is-active", "--quiet", UNIT]).is_ok()
}
pub fn enable(b: bool) -> Result<()> {
    if b {
        run(&[
            "systemd-run",
            "--user",
            "--collect",
            "--quiet",
            "--unit",
            UNIT,
            "-p",
            "PartOf=graphical-session.target",
            "-p",
            "Requisite=graphical-session.target",
            "-p",
            "RuntimeDirectory=hyprdots-clipboard",
            "-p",
            "RuntimeDirectoryMode=0700",
            "-p",
            "UMask=0077",
            "wl-paste",
            "--type",
            "text",
            "--watch",
            env::current_exe()?.to_str().context("Path")?,
            "store",
        ])?;
    } else {
        run(&["systemctl", "--user", "stop", UNIT])?;
    }
    ensure!(active() == b, "Could not change clipboard history");
    Ok(())
}
fn clipboard(store: bool) -> Result<()> {
    if store && env::var("CLIPBOARD_STATE").is_ok_and(|v| v != "data") {
        return Ok(());
    }
    if !store && !active() {
        return launch(&["settings", "keyboard"]);
    }
    let db = format!("{}/hyprdots-clipboard/db", env::var("XDG_RUNTIME_DIR")?);
    let mut args = ["cliphist", "-db-path", &db, "-max-items", "50", "list"];
    if store {
        args[5] = "store";
        ensure!(cmd(&args).status()?.success(), "History failed");
        return Ok(());
    }
    let entries = run(&args)?;
    if entries.is_empty() {
        return spawn(&["notify-send", "Clipboard", "No text copied yet."]);
    }
    if let Some(pick) = pipe(
        &[
            "rofi",
            "-dmenu",
            "-no-custom",
            "-p",
            "Clipboard",
            "-display-columns",
            "2",
        ],
        entries.as_bytes(),
    )? {
        ensure!(
            entries
                .lines()
                .any(|l| l.as_bytes() == pick.strip_suffix(b"\n").unwrap_or(&pick)),
            "Invalid entry"
        );
        args[5] = "decode";
        if let Some(bytes) = pipe(&args, &pick)? {
            pipe(&["wl-copy"], &bytes)?;
        }
    }
    Ok(())
}
pub fn execute(mode: &str, arg: &str) -> Result<()> {
    match mode {
        "store" | "clipboard" => clipboard(mode == "store"),
        "advanced" => advanced(arg),
        "session-pid" => {
            let id = env::var("HYPRLAND_INSTANCE_SIGNATURE")?;
            let instances = query("instances")?;
            let proc = list(&instances)
                .iter()
                .find(|x| x["instance"] == id)
                .context("Hyprland session")?;
            println!("{}", proc["pid"]);
            Ok(())
        }
        "system" => launch(&["session"]),
        "themes" => {
            let current = self::mode();
            let names = THEMES
                .iter()
                .enumerate()
                .map(|(i, (id, label))| {
                    format!(
                        "{}   {}{}",
                        if matches!(i, 0 | 3) { "󰖨" } else { "󰃭" },
                        [
                            "White Theme",
                            "Dark Theme",
                            "Dracula",
                            "Catppuccin Latte",
                            "Catppuccin Mocha"
                        ]
                        .get(i)
                        .unwrap_or(label),
                        if *id == current { "  (Active)" } else { "" }
                    )
                })
                .collect::<Vec<_>>();
            if let Some(i) = select(&names.iter().map(String::as_str).collect::<Vec<_>>())? {
                theme(THEMES[i].0)?;
            }
            Ok(())
        }
        _ => match select(&[
            "   Hyprland Wiki",
            "󰀻   Applications",
            "󰕰   Workspaces",
            "󰒓   Quick Settings",
            "   Switch Wallpaper",
            "󰔎   Switch Theme",
            "   Settings",
            "   System Monitor",
            "   System",
            "󰚰   Update",
            "   About",
        ])? {
            Some(0) => spawn(&["xdg-open", "https://wiki.hypr.land"]),
            Some(1) => spawn(&["rofi", "-show", "drun"]),
            Some(2) => launch(&["overview"]),
            Some(3) => launch(&["quick"]),
            Some(4) => launch(&["wallpaper"]),
            Some(5) => execute("themes", ""),
            Some(6) => launch(&["settings"]),
            Some(7) => spawn(&["kitty", "--start-as", "maximized", "--hold", "-e", "btop"]),
            Some(8) => launch(&["session"]),
            Some(9) => terminal_update(),
            Some(10) => spawn(&["kitty", "--hold", "-e", "fastfetch"]),
            _ => Ok(()),
        },
    }
}
