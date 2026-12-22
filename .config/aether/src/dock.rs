use super::*;
use gtk::Orientation::{Horizontal, Vertical};
use std::cell::Cell;
use std::rc::Rc;

fn config() -> Result<V> {
    Ok(serde_json::from_slice(&fs::read(path("dock/dock.json"))?)?)
}
fn pin(id: &str, pinned: bool) -> Result<()> {
    let mut cfg = config()?;
    let apps = cfg["pinned"]
        .as_array_mut()
        .context("Invalid dock configuration")?;
    apps.retain(|a| a != id);
    if pinned {
        apps.push(json!(id))
    }
    save(&cfg)
}
fn save(cfg: &V) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(&cfg)?;
    bytes.push(b'\n');
    atomic(&path("dock/dock.json"), &bytes)
}
pub fn identify(class: &str, apps: &[gio::AppInfo]) -> Option<gio::AppInfo> {
    let matches = |s: &str| s.trim_end_matches(".desktop").eq_ignore_ascii_case(class);
    apps.iter()
        .find(|a| {
            a.id().is_some_and(|s| matches(&s))
                || a.downcast_ref::<gio::DesktopAppInfo>()
                    .and_then(|d| d.startup_wm_class())
                    .is_some_and(|s| matches(&s))
                || a.commandline()
                    .and_then(|line| glib::shell_parse_argv(line).ok())
                    .and_then(|argv| argv.into_iter().next())
                    .is_some_and(|exe| {
                        Path::new(&exe)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .is_some_and(matches)
                    })
        })
        .cloned()
}
fn open(app: &Option<gio::AppInfo>) -> Result<()> {
    app.as_ref()
        .context("No desktop launcher found")?
        .launch(&[], None::<&gio::AppLaunchContext>)?;
    Ok(())
}
// Keep geometry, focus and workspace changes out of the button identity.
fn button_key(cfg: &V, clients: &V) -> V {
    let windows = list(clients)
        .iter()
        .filter(|c| {
            c["mapped"] == true
                && !text(&c["class"]).starts_with("io.aether.")
                && panels::address(text(&c["address"]))
        })
        .map(|c| json!([c["class"], c["address"]]))
        .collect::<Vec<_>>();
    json!([
        cfg["pinned"],
        cfg["icon_size"],
        cfg["show_launcher"],
        cfg["show_running"],
        windows
    ])
}
fn populate(bar: &gtk::Box, apps: &[gio::AppInfo], cfg: &V, clients: &V) {
    let size = cfg["icon_size"].as_i64().unwrap_or(34).clamp(16, 80) as i32;
    let mut entries = list(&cfg["pinned"])
        .iter()
        .filter_map(|v| v.as_str())
        .map(|id| {
            (
                id.to_string(),
                identify(id, apps),
                true,
                Vec::<String>::new(),
            )
        })
        .collect::<Vec<_>>();
    for c in list(clients) {
        let class = text(&c["class"]);
        let addr = text(&c["address"]);
        if c["mapped"] != true || class.starts_with("io.aether.") || !panels::address(addr) {
            continue;
        }
        let app = identify(class, apps);
        if let Some(item) = entries.iter_mut().find(|(id, a, _, _)| {
            id.eq_ignore_ascii_case(class)
                || a.as_ref()
                    .zip(app.as_ref())
                    .is_some_and(|(a, b)| a.equal(b))
        }) {
            item.3.push(addr.into());
        } else if cfg["show_running"] != false {
            let id = app.as_ref().and_then(|a| a.id()).map_or_else(
                || class.to_string(),
                |s| s.trim_end_matches(".desktop").to_owned(),
            );
            entries.push((id, app, false, vec![addr.into()]));
        }
    }
    while let Some(child) = bar.first_child() {
        if let Some(pop) = child.last_child().and_downcast::<gtk::Popover>() {
            pop.unparent();
        }
        bar.remove(&child)
    }
    if cfg["show_launcher"] != false {
        bar.append(&icon("view-app-grid-symbolic", "Applications", || {
            launch(&["launcher"])
        }))
    }
    for (id, app, pinned, windows) in entries {
        let primary = app.clone();
        let addresses = windows.clone();
        let b = button("", move || {
            if addresses.is_empty() {
                return open(&primary);
            }
            let active = query("activewindow")?;
            let i = addresses
                .iter()
                .position(|a| active["address"] == *a)
                .map_or(0, |i| (i + 1) % addresses.len());
            panels::focus(&addresses[i])
        });
        let image = app.as_ref().and_then(|a| a.icon()).map_or_else(
            || gtk::Image::from_icon_name("application-x-executable-symbolic"),
            |i| gtk::Image::from_gicon(&i),
        );
        image.set_pixel_size(size);
        b.set_child(Some(&image));
        b.add_css_class("flat");
        if !windows.is_empty() {
            b.add_css_class("running")
        }
        b.set_tooltip_text(Some(
            &app.as_ref()
                .map_or_else(|| id.clone(), |a| a.display_name().to_string()),
        ));
        let actions = gtk::Box::new(Vertical, 4);
        let pop = gtk::Popover::builder()
            .child(&actions)
            .position(gtk::PositionType::Top)
            .build();
        pop.set_parent(&b);
        let click = gtk::GestureClick::builder().button(3).build();
        click.connect_pressed(move |_, _, _, _| pop.popup());
        b.add_controller(click);
        b.connect_destroy(|b| {
            if let Some(pop) = b.last_child().and_downcast::<gtk::Popover>() {
                pop.unparent()
            }
        });
        if app.is_some() {
            actions.append(&button("New window", move || open(&app)))
        }
        actions.append(&button(if pinned { "Unpin" } else { "Pin" }, move || {
            pin(&id, !pinned)
        }));
        if !windows.is_empty() {
            actions.append(&button("Close windows", move || {
                for addr in &windows {
                    dispatch(&format!("window.close({{window=\"address:{addr}\"}})"))?;
                }
                Ok(())
            }))
        }
        bar.append(&b);
    }
}
// Keep the Wayland surface at its natural size. A collapsed dock only
// receives pointer events on the six logical pixels at the screen edge.
fn visibility(bar: &gtk::Box, shown: bool) {
    let Some(win) = bar.root().and_downcast::<Win>() else {
        return;
    };
    let Some(surface) = win.surface() else { return };
    bar.set_opacity(if shown { 1. } else { 0. });
    let h = if shown { surface.height() } else { 6 };
    let rect = gtk::cairo::RectangleInt::new(0, surface.height() - h, surface.width(), h);
    surface.set_input_region(&gtk::cairo::Region::create_rectangle(&rect));
}
fn align(bar: &gtk::Box, cfg: &V, clients: &V) -> Result<()> {
    let Some(c) = list(clients)
        .iter()
        .find(|c| c["class"] == "io.aether.Dock")
    else {
        return Ok(());
    };
    let monitors = query("monitors")?;
    let m = list(&monitors)
        .iter()
        .find(|m| m["id"] == c["monitor"])
        .context("Dock monitor")?;
    let dim =
        |k: &str| (m[k].as_f64().unwrap_or_default() / m["scale"].as_f64().unwrap_or(1.)) as i64;
    let width = c["size"][0].as_i64().unwrap_or_default();
    let height = c["size"][1].as_i64().unwrap_or_default();
    let occupied = list(clients).iter().any(|client| {
        client["mapped"] == true
            && client["hidden"] != true
            && client["class"] != "io.aether.Dock"
            && client["workspace"]["id"] == m["activeWorkspace"]["id"]
    });
    let hide = cfg["autohide"] == true && occupied;
    if hide {
        bar.add_css_class("autohide")
    } else {
        bar.remove_css_class("autohide")
    }
    visibility(bar, !hide || bar.has_css_class("hovered"));
    let x = m["x"].as_i64().unwrap_or_default() + (dim("width") - width) / 2;
    let y = m["y"].as_i64().unwrap_or_default() + dim("height") - height;
    let addr = text(&c["address"]);
    if panels::address(addr) && (c["at"][0] != x || c["at"][1] != y) {
        dispatch(&format!(
            "window.move({{x={x},y={y},window=\"address:{addr}\"}})"
        ))?;
    }
    Ok(())
}

struct Dock {
    apps: Vec<gio::AppInfo>,
    key: std::cell::RefCell<V>,
    pending: Cell<bool>,
}
impl Dock {
    fn refresh(&self, bar: &gtk::Box) -> Result<()> {
        let clients = query("clients")?;
        let cfg = config()?;
        let key = button_key(&cfg, &clients);
        if *self.key.borrow() != key {
            populate(bar, &self.apps, &cfg, &clients);
            self.key.replace(key);
        }
        align(bar, &cfg, &clients)
    }
    fn schedule(self: &Rc<Self>, bar: &gtk::Box) {
        if self.pending.replace(true) {
            return;
        }
        let dock = self.clone();
        let weak = bar.downgrade();
        glib::timeout_add_local_once(Duration::from_millis(130), move || {
            dock.pending.set(false);
            if let Some(bar) = weak.upgrade() {
                report(dock.refresh(&bar))
            }
        });
    }
}
#[test]
fn layout_does_not_rebuild_buttons() {
    let cfg = json!({"show_running":true});
    let mut clients = json!([{"class":"test","address":"0xabc","mapped":true}]);
    let key = button_key(&cfg, &clients);
    clients[0]["workspace"] = json!({"id":4});
    clients[0]["at"] = json!([10, 50]);
    assert_eq!(key, button_key(&cfg, &clients));
    clients[0]["mapped"] = json!(false);
    assert_ne!(key, button_key(&cfg, &clients));
}
pub fn show(w: &Win) -> Result<()> {
    w.set_decorated(false);
    w.set_default_size(1, 6);
    w.set_size_request(1, 1);
    w.set_resizable(false);
    w.add_css_class("dock");
    let bar = gtk::Box::new(Horizontal, 2);
    let dock = Rc::new(Dock {
        apps: gio::AppInfo::all(),
        key: Default::default(),
        pending: Cell::new(false),
    });
    dock.refresh(&bar)?;
    w.set_content(Some(&bar));
    {
        let motion = gtk::EventControllerMotion::new();
        let items = bar.downgrade();
        motion.connect_enter(move |_, _, _| {
            if let Some(items) = items.upgrade() {
                items.add_css_class("hovered");
                visibility(&items, true)
            }
        });
        let weak = motion.downgrade();
        let items = bar.downgrade();
        let collapse = move || {
            let items = items.clone();
            let weak = weak.clone();
            glib::timeout_add_local_once(Duration::from_millis(600), move || {
                if weak.upgrade().is_some_and(|m| !m.contains_pointer())
                    && let Some(items) = items.upgrade()
                {
                    items.remove_css_class("hovered");
                    visibility(&items, !items.has_css_class("autohide"))
                }
            });
        };
        collapse();
        motion.connect_leave(move |_| collapse());
        w.add_controller(motion);
    }
    // Window dimensions arrive after GTK lays out a changed set of buttons.
    let layout = dock.clone();
    let weak = bar.downgrade();
    w.connect_realize(move |w| {
        if let Some(surface) = w.surface() {
            let previous = Cell::new((0, 0));
            let weak = weak.clone();
            let layout = layout.clone();
            surface.connect_layout(move |_, width, height| {
                if previous.replace((width, height)) != (width, height)
                    && let Some(bar) = weak.upgrade()
                {
                    layout.schedule(&bar);
                }
            });
        }
    });
    for file in ["dock/dock.json", "theme.mode"] {
        let monitor = gio::File::for_path(path(file))
            .monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)?;
        let weak = w.downgrade();
        let bar = bar.clone();
        let dock = dock.clone();
        monitor.connect_changed(move |_, _, _, _| {
            if let Some(w) = weak.upgrade() {
                if file == "theme.mode" {
                    report(settings::style(&w));
                } else {
                    dock.schedule(&bar)
                }
            }
        });
        w.connect_destroy(move |_| {
            monitor.cancel();
        });
    }
    let socket = PathBuf::from(env::var("XDG_RUNTIME_DIR")?)
        .join("hypr")
        .join(env::var("HYPRLAND_INSTANCE_SIGNATURE")?)
        .join(".socket2.sock");
    let connection = gio::prelude::SocketClientExt::connect(
        &gio::SocketClient::new(),
        &gio::UnixSocketAddress::new(&socket),
        gio::Cancellable::NONE,
    )?;
    glib::spawn_future_local(async move {
        let input = gio::DataInputStream::new(&connection.input_stream());
        while let Ok(Some(line)) = input.read_line_future(glib::Priority::DEFAULT).await {
            if let Some(event) = line.split(|b| *b == b'>').next()
                && matches!(
                    event,
                    b"openwindow"
                        | b"closewindow"
                        | b"movewindow"
                        | b"workspace"
                        | b"monitoradded"
                        | b"monitorremoved"
                        | b"configreloaded"
                )
            {
                dock.schedule(&bar);
            }
        }
    });
    Ok(())
}

pub fn enabled() -> Result<bool> {
    Ok(config()?["enabled"] == true)
}

pub fn startup() -> Result<()> {
    if enabled()? {
        launch(&["dock", "sync"])?;
    }
    Ok(())
}

fn update(key: &str, value: bool) -> Result<()> {
    let mut cfg = config()?;
    let previous = cfg[key].take();
    cfg[key] = json!(value);
    save(&cfg)?;
    if key == "enabled"
        && let Err(err) = launch(&["dock", "sync"])
    {
        cfg[key] = previous;
        save(&cfg)?;
        return Err(err);
    }
    Ok(())
}

pub fn controls(g: &adw::PreferencesGroup) -> Result<()> {
    let cfg = config()?;
    switch(g, "Enable dock", cfg["enabled"] == true, |on| {
        update("enabled", on)
    });
    combo(
        g,
        "Visibility",
        &["Always visible", "Hide when the workspace has windows"],
        usize::from(cfg["autohide"] == true),
        |i| update("autohide", i == 1),
    );
    switch(g, "Show running apps", cfg["show_running"] != false, |on| {
        update("show_running", on)
    });
    switch(
        g,
        "Show app launcher",
        cfg["show_launcher"] != false,
        |on| update("show_launcher", on),
    );
    Ok(())
}
