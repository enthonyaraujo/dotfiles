use super::*;
use std::io::Write;
use std::process::Stdio;

fn simple(args: &[&str]) -> Result<()> {
    run(args).map(|_| ())
}
fn slider(g: &adw::PreferencesGroup, name: &str, value: f64, cb: fn(u32) -> Result<()>) {
    let r = row(g, name, "");
    r.add_suffix(&scale(value, cb));
}
pub fn scale(value: f64, cb: impl Fn(u32) -> Result<()> + 'static) -> gtk::Scale {
    synced_scale(value, cb).0
}
pub fn synced_scale(
    value: f64,
    cb: impl Fn(u32) -> Result<()> + 'static,
) -> (gtk::Scale, impl Fn(f64)) {
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0., 100., 1.);
    scale.set_hexpand(true);
    scale.set_width_request(140);
    scale.set_value(value);
    let cb = std::rc::Rc::new(cb);
    let timer = std::rc::Rc::new(std::cell::RefCell::new(None::<glib::SourceId>));
    let editing = timer.clone();
    let handler = scale.connect_value_changed(move |s| {
        if let Some(id) = timer.take() {
            id.remove()
        }
        let pending = timer.clone();
        let cb = cb.clone();
        let value = s.value().round() as u32;
        // Avoid spawning a process for every motion event.
        let id = glib::timeout_add_local_once(Duration::from_millis(65), move || {
            pending.take();
            report(cb(value));
        });
        timer.replace(Some(id));
    });
    let weak = scale.downgrade();
    (scale, move |level| {
        if let Some(s) = weak.upgrade()
            && editing.borrow().is_none()
            && !s.state_flags().contains(gtk::StateFlags::ACTIVE)
        {
            s.block_signal(&handler);
            s.set_value(level);
            s.unblock_signal(&handler);
        }
    })
}
pub fn brightness_value() -> Option<f64> {
    let value = run(&["brightnessctl", "get"]).ok()?.parse::<f64>().ok()?;
    let max = run(&["brightnessctl", "max"]).ok()?.parse::<f64>().ok()?;
    (max > 0.).then_some(value * 100. / max)
}
pub fn set_brightness(p: u32) -> Result<()> {
    simple(&["brightnessctl", "set", &format!("{}%", p.max(1))])
}
pub fn brightness(g: &adw::PreferencesGroup) {
    if let Some(value) = brightness_value() {
        slider(g, "Brightness", value, set_brightness)
    }
}
const SINK: &str = "@DEFAULT_AUDIO_SINK@";
pub fn audio() -> Option<(f64, bool)> {
    let status = run(&["wpctl", "get-volume", SINK]).ok()?;
    let v = status.split_whitespace().nth(1)?.parse::<f64>().ok()?;
    Some((v * 100., status.contains("MUTED")))
}
pub fn set_volume(p: u32) -> Result<()> {
    simple(&["wpctl", "set-volume", SINK, &format!("{p}%")])
}
pub fn mute(on: bool) -> Result<()> {
    simple(&["wpctl", "set-mute", SINK, if on { "1" } else { "0" }])
}
pub fn dnd(g: &adw::PreferencesGroup) {
    show_dnd(g, dnd_state());
}
pub fn dnd_state() -> Option<bool> {
    run(&["dunstctl", "is-paused"]).ok().map(|s| s == "true")
}
pub fn show_dnd(g: &adw::PreferencesGroup, state: Option<bool>) {
    if let Some(paused) = state {
        switch(g, "Do not disturb", paused, |on| {
            simple(&["dunstctl", "set-paused", &on.to_string()])
        });
    }
}
fn property(service: &str, key: &str) -> Result<V> {
    let data: V = serde_json::from_str(&run(&[
        "busctl",
        "--json=short",
        "get-property",
        service,
        &format!("/{}", service.replace('.', "/")),
        service,
        key,
    ])?)?;
    Ok(data["data"].clone())
}
pub fn profiles(g: &adw::PreferencesGroup) {
    show_profiles(g, profile_state());
}
pub struct Profiles {
    service: &'static str,
    choices: Vec<String>,
    index: usize,
}
pub fn profile_state() -> Option<Profiles> {
    for service in [
        "org.freedesktop.UPower.PowerProfiles",
        "net.hadess.PowerProfiles",
    ] {
        if let (Ok(available), Ok(active)) = (
            property(service, "Profiles"),
            property(service, "ActiveProfile"),
        ) {
            let options = list(&available)
                .iter()
                .filter_map(|v| v["Profile"]["data"].as_str())
                .collect::<Vec<_>>();
            let Some(index) = options.iter().position(|&s| s == active) else {
                continue;
            };
            let choices = options.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            return Some(Profiles {
                service,
                choices,
                index,
            });
        }
    }
    None
}
pub fn show_profiles(g: &adw::PreferencesGroup, state: Option<Profiles>) {
    if let Some(Profiles {
        service,
        choices,
        index,
    }) = state
    {
        let labels = choices.clone();
        let names = labels
            .iter()
            .map(|s| match s.as_str() {
                "power-saver" => "Power saver",
                "balanced" => "Balanced",
                "performance" => "Performance",
                _ => s.as_str(),
            })
            .collect::<Vec<_>>();
        combo(g, "Power profile", &names, index, move |i| {
            simple(&[
                "busctl",
                "set-property",
                service,
                &format!("/{}", service.replace('.', "/")),
                service,
                "ActiveProfile",
                "s",
                &choices[i],
            ])?;
            ensure!(
                property(service, "ActiveProfile")? == choices[i],
                "Power profile did not change"
            );
            Ok(())
        });
        return;
    }
    row(
        g,
        "Power profiles unavailable",
        "Check the power profiles service.",
    );
}
fn job(
    g: &adw::PreferencesGroup,
    w: &Win,
    title: &str,
    desc: &str,
    work: impl Fn() -> Result<()> + Send + Sync + 'static,
) {
    let weak = w.downgrade();
    let work = std::sync::Arc::new(work);
    action(g, title, desc, move || {
        if let Some(w) = weak.upgrade() {
            let f = work.clone();
            background(&w, move || f())
        }
        Ok(())
    });
}
fn wifi_join(ssid: &str, pass: Option<&str>) -> Result<()> {
    let mut proc = cmd(&[
        "nmcli", "--wait", "25", "--ask", "device", "wifi", "connect", ssid,
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()?;
    if let Some(password) = pass {
        writeln!(proc.stdin.take().context("Password input")?, "{password}")?;
    }
    ensure!(
        proc.wait()?.success(),
        "Could not connect. Check the credentials or open advanced Wi-Fi settings."
    );
    Ok(())
}
pub fn wireless_state(kind: &str) -> Result<bool> {
    match kind {
        "wifi" => Ok(run(&["nmcli", "radio", "wifi"])? == "enabled"),
        "bluetooth" => Ok(run(&["bluetoothctl", "show"])?.contains("Powered: yes")),
        _ => bail!("Unknown radio"),
    }
}
pub fn set_wireless(kind: &str, on: bool) -> Result<()> {
    let state = if on { "on" } else { "off" };
    match kind {
        "wifi" => simple(&["nmcli", "radio", "wifi", state]),
        "bluetooth" if on => enable_bluetooth(simple),
        "bluetooth" => simple(&["bluetoothctl", "power", "off"]),
        _ => bail!("Unknown radio"),
    }
}
fn enable_bluetooth(mut execute: impl FnMut(&[&str]) -> Result<()>) -> Result<()> {
    let power = &["bluetoothctl", "power", "on"];
    let blocked = |err: &anyhow::Error| err.to_string().contains("org.bluez.Error.Blocked");
    match execute(power) {
        Err(err) if blocked(&err) => (),
        result => return result,
    }
    execute(&["rfkill", "unblock", "bluetooth"])
        .context("Bluetooth is blocked. Check rfkill permissions or airplane mode.")?;
    // The laptop radio and the adapter can report the change separately.
    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(100));
        match execute(power) {
            Err(err) if blocked(&err) => continue,
            result => return result,
        }
    }
    bail!("Bluetooth is still blocked. Check the hardware switch or airplane mode.")
}

#[test]
fn bluetooth_unblocks_only_after_bluez_reports_a_block() {
    let mut calls = Vec::new();
    enable_bluetooth(|args| {
        calls.push(args.join(" "));
        if calls.len() == 1 {
            bail!("Failed to set power on: org.bluez.Error.Blocked");
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(
        calls,
        [
            "bluetoothctl power on",
            "rfkill unblock bluetooth",
            "bluetoothctl power on"
        ]
    );
    let mut attempts = 0;
    assert!(
        enable_bluetooth(|_| {
            attempts += 1;
            bail!("No default controller available");
        })
        .is_err()
    );
    assert_eq!(attempts, 1);
}

fn wifi(w: &Win, page: &adw::PreferencesPage) -> Result<()> {
    let g = group(page, "", "");
    let on = wireless_state("wifi")?;
    if let Ok(devices) = run(&["nmcli", "-t", "-f", "TYPE,STATE,DEVICE", "device", "status"]) {
        for line in devices.lines() {
            let mut fields = line.splitn(3, ':');
            if let (Some("ethernet"), Some(state), Some(device)) =
                (fields.next(), fields.next(), fields.next())
            {
                let device = device.to_owned();
                let connected = state.starts_with("connected");
                job(
                    &g,
                    w,
                    "Ethernet",
                    if connected {
                        "Connected  ·  Disconnect"
                    } else {
                        "Connect cable network"
                    },
                    move || {
                        simple(&[
                            "nmcli",
                            "device",
                            if connected { "disconnect" } else { "connect" },
                            &device,
                        ])
                    },
                );
            }
        }
    }
    job(
        &g,
        w,
        if on {
            "Turn Wi-Fi off"
        } else {
            "Turn Wi-Fi on"
        },
        "",
        move || set_wireless("wifi", !on),
    );
    action(&g, "Advanced Wi-Fi settings", "", || menu::advanced("wifi"));
    if !on {
        return Ok(());
    }
    job(&g, w, "Scan for networks", "", || {
        simple(&["nmcli", "device", "wifi", "rescan"])
    });
    let g = group(page, "Networks", "");
    let saved = run(&[
        "nmcli",
        "-t",
        "--escape",
        "no",
        "-f",
        "NAME",
        "connection",
        "show",
    ])
    .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    for line in run(&[
        "nmcli",
        "-t",
        "--escape",
        "no",
        "-f",
        "IN-USE,SIGNAL,SECURITY,SSID",
        "device",
        "wifi",
        "list",
        "--rescan",
        "no",
    ])?
    .lines()
    {
        let fields = line.splitn(4, ':').collect::<Vec<_>>();
        let [active, signal, security, ssid] = fields[..] else {
            continue;
        };
        if ssid.is_empty() || !seen.insert(ssid) {
            continue;
        }
        let name = ssid.to_string();
        let sub = format!("{signal}%  ·  {security}");
        if active == "*" {
            job(&g, w, ssid, "Connected  ·  Disconnect", move || {
                simple(&["nmcli", "connection", "down", "id", &name])
            });
        } else if security.is_empty() || security == "--" || saved.lines().any(|s| s == ssid) {
            job(&g, w, ssid, &sub, move || wifi_join(&name, None));
        } else {
            let weak = w.downgrade();
            action(&g, ssid, &sub, move || {
                let w = weak.upgrade().context("Window closed")?;
                let entry = gtk::PasswordEntry::builder()
                    .show_peek_icon(true)
                    .placeholder_text("Password")
                    .build();
                let dialog = adw::AlertDialog::builder()
                    .heading(&name)
                    .extra_child(&entry)
                    .close_response("cancel")
                    .build();
                dialog.add_response("cancel", "Cancel");
                dialog.add_response("join", "Connect");
                dialog.set_default_response(Some("join"));
                entry.set_activates_default(true);
                let name = name.clone();
                let weak = w.downgrade();
                dialog.connect_response(Some("join"), move |_, _| {
                    if let Some(w) = weak.upgrade() {
                        let pass = entry.text().to_string();
                        entry.set_text("");
                        let name = name.clone();
                        background(&w, move || wifi_join(&name, Some(&pass)));
                    }
                });
                dialog.present(Some(&w));
                Ok(())
            });
        }
    }
    Ok(())
}
fn bluetooth(w: &Win, page: &adw::PreferencesPage) -> Result<()> {
    let g = group(page, "", "");
    action(&g, "Advanced Bluetooth settings", "", || {
        menu::advanced("bluetooth")
    });
    let on = wireless_state("bluetooth")?;
    job(
        &g,
        w,
        if on {
            "Turn Bluetooth off"
        } else {
            "Turn Bluetooth on"
        },
        "",
        move || set_wireless("bluetooth", !on),
    );
    if !on {
        return Ok(());
    }
    job(
        &g,
        w,
        "Scan for devices",
        "Search for eight seconds",
        || simple(&["bluetoothctl", "--timeout", "8", "scan", "on"]),
    );
    let g = group(page, "Devices", "");
    let active = run(&["bluetoothctl", "devices", "Connected"])?;
    for line in run(&["bluetoothctl", "devices"])?.lines() {
        if let Some((addr, name)) = line.strip_prefix("Device ").and_then(|v| v.split_once(' ')) {
            let connected = active.contains(addr);
            let addr = addr.to_owned();
            job(
                &g,
                w,
                name,
                if connected {
                    "Connected  ·  Disconnect"
                } else {
                    "Connect"
                },
                move || {
                    simple(&[
                        "bluetoothctl",
                        if connected { "disconnect" } else { "connect" },
                        &addr,
                    ])
                },
            );
        }
    }
    Ok(())
}
fn session(w: &Win, page: &adw::PreferencesPage) {
    let g = group(page, "Session", &run(&["uptime", "-p"]).unwrap_or_default());
    for (title, args) in [
        ("Lock screen", vec!["hyprlock"]),
        ("Suspend", vec!["systemctl", "suspend"]),
        ("Log out", vec!["hyprctl", "dispatch", "hl.dsp.exit()"]),
        ("Restart", vec!["systemctl", "reboot"]),
        ("Power off", vec!["systemctl", "poweroff"]),
        (
            "Reboot to UEFI firmware",
            vec!["systemctl", "reboot", "--firmware-setup"],
        ),
    ] {
        let weak = w.downgrade();
        action(&g, title, "", move || {
            let w = weak.upgrade().context("Window closed")?;
            if args[0] == "hyprlock" || args[1] == "suspend" {
                spawn(&args)?;
                w.close();
                return Ok(());
            }
            let d = adw::AlertDialog::builder()
                .heading(format!("{title}?"))
                .body("Unsaved changes may be lost.")
                .close_response("cancel")
                .build();
            d.add_response("cancel", "Cancel");
            d.add_response("confirm", title);
            d.set_response_appearance("confirm", adw::ResponseAppearance::Destructive);
            let args = if has("hyprshutdown") {
                session_command(&args)
            } else {
                args.clone()
            };
            let weak = w.downgrade();
            d.connect_response(Some("confirm"), move |_, _| {
                report(spawn(&args));
                close(&weak)
            });
            d.present(Some(&w));
            Ok(())
        });
    }
}
fn calendar(w: &Win, page: &adw::PreferencesPage) -> Result<()> {
    group(page, "", "").add(&gtk::Calendar::new());
    let g = group(page, "Notifications", "");
    dnd(&g);
    let data: V = serde_json::from_str(&run(&["dunstctl", "history"])?)?;
    let items = list(&data["data"][0]);
    if items.is_empty() {
        row(&g, "No notifications", "");
        return Ok(());
    }
    job(&g, w, "Clear all", "", || {
        simple(&["dunstctl", "close-all"])?;
        simple(&["dunstctl", "history-clear"])
    });
    for item in items {
        let r = row(
            &g,
            text(&item["summary"]["data"]),
            &format!(
                "{}  ·  {}",
                text(&item["appname"]["data"]),
                text(&item["body"]["data"])
            ),
        );
        r.set_subtitle_lines(3);
        if let Some(id) = item["id"]["data"].as_u64() {
            let weak = w.downgrade();
            let b = icon("window-close-symbolic", "Remove", move || {
                simple(&["dunstctl", "history-rm", &id.to_string()])?;
                refresh(&weak);
                Ok(())
            });
            b.set_valign(gtk::Align::Center);
            r.add_suffix(&b);
        }
    }
    Ok(())
}
fn wallpaper(w: &Win, page: &adw::PreferencesPage) -> Result<()> {
    let grid = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(1)
        .max_children_per_line(3)
        .homogeneous(true)
        .build();
    let mut files = fs::read_dir(path("wallpapers"))?
        .flatten()
        .map(|f| f.path())
        .collect::<Vec<_>>();
    files.sort();
    let current = fs::read_to_string(path("hypr/wallpaper.conf")).unwrap_or_default();
    let mut jobs = Vec::new();
    for file in files {
        let Some(name) = file.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.contains(['\n', '\r', '#', '$', ',']) {
            continue;
        }
        let weak = w.downgrade();
        let cfg = format!("$wallpaper_hyprland = $HOME/.config/wallpapers/{name}\n");
        let b = button("", move || {
            atomic(&path("hypr/wallpaper.conf"), cfg.as_bytes())?;
            let _ = run(&["pkill", "-x", "-u", &run(&["id", "-u"])?, "hyprpaper"]);
            spawn(&["hyprpaper"])?;
            close(&weak);
            Ok(())
        });
        b.add_css_class("palette");
        if current.trim().ends_with(&format!("/{name}")) {
            b.add_css_class("selected")
        }
        let v = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let image = gtk::Picture::new();
        image.set_size_request(190, 110);
        image.set_content_fit(gtk::ContentFit::Cover);
        v.append(&image);
        let label = gtk::Label::new(file.file_stem().and_then(|s| s.to_str()));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        v.append(&label);
        b.set_child(Some(&v));
        b.set_sensitive(false);
        grid.insert(&b, -1);
        jobs.push((file, image.downgrade(), b.downgrade()));
    }
    group(page, "Choose a wallpaper", "").add(&grid);
    glib::spawn_future_local(async move {
        // One full-resolution decode at a time bounds peak memory.
        let cache = glib::user_cache_dir().join("aether/wallpapers");
        for (file, image, button) in jobs {
            if image.upgrade().is_none() {
                break;
            }
            let dir = cache.clone();
            let result = gio::spawn_blocking(move || thumbnail::load(&file, &dir)).await;
            let (Some(image), Some(button)) = (image.upgrade(), button.upgrade()) else {
                break;
            };
            if let Ok(Ok(pic)) = result {
                image.set_paintable(Some(&pic.texture()));
                button.set_sensitive(true);
            } else if let Some(parent) = button.parent() {
                parent.set_visible(false)
            }
        }
    });
    Ok(())
}
pub fn batteries() -> Vec<(u8, String)> {
    fs::read_dir("/sys/class/power_supply")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|d| d.file_name().to_string_lossy().starts_with("BAT"))
        .filter_map(|d| {
            let cap = fs::read_to_string(d.path().join("capacity"))
                .ok()?
                .trim()
                .parse()
                .ok()?;
            let status = fs::read_to_string(d.path().join("status")).unwrap_or_default();
            Some((cap, status.trim().into()))
        })
        .collect()
}
fn audio_devices(w: &Win, page: &adw::PreferencesPage) {
    let controls = group(page, "", "");
    let outputs = group(page, "Audio output", "");
    let controls = controls.downgrade();
    let outputs = outputs.downgrade();
    let window = w.downgrade();
    glib::spawn_future_local(async move {
        let mic = gio::spawn_blocking(|| run(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SOURCE@"]));
        let sinks = gio::spawn_blocking(|| -> Result<V> {
            Ok(serde_json::from_str(&run(&[
                "pactl", "-f", "json", "list", "sinks",
            ])?)?)
        });
        let default = gio::spawn_blocking(|| run(&["pactl", "get-default-sink"]));
        let mic = mic.await;
        let Some(g) = controls.upgrade() else { return };
        if let Ok(Ok(m)) = mic {
            switch(&g, "Mute microphone", m.contains("MUTED"), |on| {
                simple(&[
                    "wpctl",
                    "set-mute",
                    "@DEFAULT_AUDIO_SOURCE@",
                    if on { "1" } else { "0" },
                ])
            });
        }
        action(&g, "Advanced sound settings", "", || {
            menu::advanced("sound")
        });
        let result = (sinks.await, default.await);
        let (Some(g), Some(w)) = (outputs.upgrade(), window.upgrade()) else {
            return;
        };
        let (Ok(Ok(sinks)), Ok(Ok(default))) = result else {
            row(&g, "Audio outputs unavailable", "Check pactl.");
            return;
        };
        for s in list(&sinks) {
            let name = text(&s["name"]).to_owned();
            job(
                &g,
                &w,
                text(&s["description"]),
                if name == default { "Active" } else { "Select" },
                move || simple(&["pactl", "set-default-sink", &name]),
            );
        }
    });
}
pub fn show(w: &Win, page: &adw::PreferencesPage, mode: &str) -> Result<()> {
    match mode {
        "calendar" => calendar(w, page)?,
        "wifi" => wifi(w, page)?,
        "bluetooth" => bluetooth(w, page)?,
        "session" => session(w, page),
        "wallpaper" => wallpaper(w, page)?,
        "power" => {
            let g = group(page, "Battery", "");
            let batteries = batteries();
            if batteries.is_empty() {
                row(&g, "AC power", "No battery detected");
            }
            for (cap, status) in batteries {
                row(&g, &format!("{cap}%"), &status);
            }
            profiles(&g);
            brightness(&g);
            action(&g, "Power & notifications", "", || {
                launch(&["settings", "power"])
            });
        }
        "volume" => {
            mixer::show(page);
            audio_devices(w, page);
        }
        _ => bail!("Unknown applet"),
    }
    Ok(())
}

fn session_command<'a>(args: &[&'a str]) -> Vec<&'a str> {
    match args {
        ["hyprctl", "dispatch", "hl.dsp.exit()"] => {
            vec!["hyprshutdown", "--top-label", "Logging out…"]
        }
        ["systemctl", "reboot"] => vec![
            "hyprshutdown",
            "--top-label",
            "Restarting…",
            "--post-cmd",
            "systemctl reboot",
        ],
        ["systemctl", "reboot", "--firmware-setup"] => vec![
            "hyprshutdown",
            "--top-label",
            "Restarting…",
            "--post-cmd",
            "systemctl reboot --firmware-setup",
        ],
        ["systemctl", "poweroff"] => vec!["hyprshutdown", "--post-cmd", "systemctl poweroff"],
        _ => args.to_vec(),
    }
}
#[test]
fn shutdown_commands() {
    assert_eq!(
        session_command(&["systemctl", "poweroff"]),
        ["hyprshutdown", "--post-cmd", "systemctl poweroff"]
    );
    assert_eq!(
        session_command(&["systemctl", "reboot"]).last(),
        Some(&"systemctl reboot")
    );
    assert!(!session_command(&["hyprctl", "dispatch", "hl.dsp.exit()"]).contains(&"--post-cmd"));
}
