use adw::prelude::*;
use anyhow::{Context, Result, bail, ensure};
use gtk::{gdk, gio, glib};
use serde_json::{Value as V, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
mod applets;
mod config;
mod displays;
mod dock;
mod launcher;
mod menu;
mod mixer;
mod night;
mod panels;
mod quick;
mod settings;
mod setup;
mod shortcuts;
mod switcher;
mod thumbnail;
mod update;

fn path(name: &str) -> PathBuf {
    glib::home_dir().join(".config").join(name)
}
fn cmd(args: &[&str]) -> Command {
    let mut c = Command::new(args[0]);
    c.args(&args[1..]);
    c
}
fn run(args: &[&str]) -> Result<String> {
    let o = cmd(args)
        .env("LC_ALL", "C.UTF-8")
        .output()
        .with_context(|| format!("Cannot run {}", args[0]))?;
    ensure!(
        o.status.success(),
        "{} failed: {}",
        args[0],
        if args[0] == "bluetoothctl" && o.stderr.iter().all(u8::is_ascii_whitespace) {
            String::from_utf8_lossy(&o.stdout).trim().to_owned()
        } else {
            String::from_utf8_lossy(&o.stderr).trim().to_owned()
        }
    );
    Ok(String::from_utf8(o.stdout)?.trim().to_owned())
}
fn spawn(args: &[&str]) -> Result<()> {
    let mut child = cmd(args)
        .spawn()
        .with_context(|| format!("Cannot start {}", args[0]))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
fn launch(args: &[&str]) -> Result<()> {
    let exe = env::current_exe()?;
    let mut v = vec![exe.to_str().context("Invalid path")?];
    v.extend_from_slice(args);
    spawn(&v)
}
fn notify(e: impl std::fmt::Display) {
    eprintln!("{e}");
    let _ = spawn(&["notify-send", "-u", "critical", "Aether", &e.to_string()]);
}
fn report(r: Result<()>) {
    if let Err(e) = r {
        notify(e)
    }
}
fn has(tool: &str) -> bool {
    glib::find_program_in_path(tool).is_some()
}
fn query(what: &str) -> Result<V> {
    Ok(serde_json::from_str(&run(&["hyprctl", "-j", what])?)?)
}
fn list(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn dispatch(s: &str) -> Result<()> {
    let out = run(&["hyprctl", "dispatch", &format!("hl.dsp.{s}")])?;
    ensure!(out == "ok", "{out}");
    Ok(())
}
fn atomic(file: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&tmp)?;
    let result = f.write_all(bytes).and_then(|_| fs::rename(&tmp, file));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    Ok(result?)
}
fn button(name: &str, f: impl Fn() -> Result<()> + 'static) -> gtk::Button {
    let b = gtk::Button::with_label(name);
    b.connect_clicked(move |_| report(f()));
    b
}
fn icon(name: &str, tip: &str, f: impl Fn() -> Result<()> + 'static) -> gtk::Button {
    let b = button("", f);
    b.set_icon_name(name);
    b.set_tooltip_text(Some(tip));
    b
}
fn row(group: &adw::PreferencesGroup, title: &str, sub: &str) -> adw::ActionRow {
    let r = adw::ActionRow::new();
    r.set_use_markup(false);
    r.set_title(title);
    r.set_subtitle(sub);
    group.add(&r);
    r
}
fn action(
    group: &adw::PreferencesGroup,
    title: &str,
    sub: &str,
    f: impl Fn() -> Result<()> + 'static,
) {
    let r = row(group, title, sub);
    r.set_activatable(true);
    r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    r.connect_activated(move |_| report(f()));
}
fn group(page: &adw::PreferencesPage, title: &str, desc: &str) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(title))
        .description(glib::markup_escape_text(desc))
        .build();
    page.add(&g);
    g
}
fn switch(
    g: &adw::PreferencesGroup,
    name: &str,
    value: bool,
    cb: impl Fn(bool) -> Result<()> + 'static,
) {
    let r = adw::SwitchRow::builder().title(name).active(value).build();
    let busy = std::cell::Cell::new(false);
    r.connect_active_notify(move |r| {
        if !busy.replace(true) {
            if let Err(e) = cb(r.is_active()) {
                r.set_active(!r.is_active());
                notify(e)
            }
            busy.set(false);
        }
    });
    g.add(&r)
}
fn combo(
    g: &adw::PreferencesGroup,
    title: &str,
    items: &[&str],
    index: usize,
    cb: impl Fn(usize) -> Result<()> + 'static,
) -> adw::ComboRow {
    let r = adw::ComboRow::builder()
        .title(glib::markup_escape_text(title))
        .model(&gtk::StringList::new(items))
        .selected(index as u32)
        .build();
    let previous = std::cell::Cell::new(index as u32);
    r.connect_selected_notify(move |r| {
        let i = r.selected();
        if i != previous.get() && i != gtk::INVALID_LIST_POSITION {
            match cb(i as usize) {
                Ok(()) => previous.set(i),
                Err(e) => {
                    r.set_selected(previous.get());
                    notify(e)
                }
            }
        }
    });
    g.add(&r);
    r
}
type Win = adw::ApplicationWindow;
fn close(win: &glib::WeakRef<Win>) {
    if let Some(w) = win.upgrade() {
        w.close()
    }
}
fn refresh(win: &glib::WeakRef<Win>) {
    if let Some(w) = win.upgrade()
        && let Some(name) = w.widget_name().strip_prefix("panel-")
    {
        report(panels::render(&w, name));
    }
}
fn background(win: &Win, job: impl FnOnce() -> Result<()> + Send + 'static) {
    win.set_sensitive(false);
    win.set_cursor_from_name(Some("wait"));
    let weak = win.downgrade();
    glib::spawn_future_local(async move {
        if let Ok(r) = gio::spawn_blocking(job).await {
            report(r);
        }
        if let Some(w) = weak.upgrade() {
            w.set_sensitive(true);
            w.set_cursor_from_name(None)
        }
        refresh(&weak);
    });
}
fn gui(mode: &str) -> Result<()> {
    if env::var_os("GSK_RENDERER").is_none() {
        use std::os::unix::process::CommandExt;
        return Err(Command::new(env::current_exe()?)
            .args(env::args_os().skip(1))
            .env("GSK_RENDERER", "cairo")
            .exec()
            .into());
    }
    let id = match mode {
        "launcher" | "menu" => "Launcher",
        "themes" => "Themes",
        "clipboard" => "Clipboard",
        "switcher" => "Switcher",
        "settings" => "Settings",
        "displays" => "Displays",
        "overview" => "Overview",
        "quick" => "Quick",
        "dock" => "Dock",
        "volume" => "Volume",
        "power" => "Power",
        "wifi" => "Wifi",
        "bluetooth" => "Bluetooth",
        "calendar" => "Calendar",
        "session" => "Session",
        "wallpaper" => "Wallpaper",
        _ => bail!("Unknown component: {mode}"),
    };
    let app = adw::Application::builder()
        .application_id(format!("io.aether.{id}"))
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.connect_startup(|app| {
        let quit = gio::SimpleAction::new("close", None);
        let weak = app.downgrade();
        quit.connect_activate(move |_, _| {
            if let Some(app) = weak.upgrade() {
                if let Some(win) = app.active_window() {
                    win.close();
                } else {
                    app.quit();
                }
            }
        });
        app.add_action(&quit);
        if let Some(display) = gdk::Display::default()
            && !gtk::IconTheme::for_display(&display).has_icon("input-keyboard-symbolic")
        {
            gtk::Settings::for_display(&display).set_gtk_icon_theme_name(Some("Adwaita"));
        }
    });
    app.connect_command_line(move |app, cli| {
        let args = cli.arguments();
        let page = args.get(2).and_then(|s| s.to_str()).unwrap_or("appearance");
        let result = (|| -> Result<()> {
            if id == "Dock" && page == "sync" {
                let enabled = dock::enabled()?;
                if let Some(w) = app.active_window() {
                    if !enabled {
                        w.close();
                    }
                    return Ok(());
                }
                if !enabled {
                    return Ok(());
                }
            }
            let win = if let Some(w) = app.active_window() {
                if id == "Switcher" {
                    gio::prelude::ActionGroupExt::activate_action(
                        &w.downcast::<Win>().unwrap(),
                        "next",
                        None,
                    );
                    return Ok(());
                }
                if id != "Settings" && id != "Displays" {
                    w.close();
                    return Ok(());
                }
                w.downcast::<Win>()
                    .map_err(|_| anyhow::anyhow!("Unexpected window"))?
            } else {
                let w = Win::builder()
                    .application(app)
                    .title(format!("Aether {id}"))
                    .build();
                let keys = gtk::EventControllerKey::new();
                let weak = w.downgrade();
                keys.connect_key_pressed(move |_, key, _, _| {
                    if key == gdk::Key::Escape {
                        if let Some(w) = weak.upgrade()
                            && w.widget_name().starts_with("panel-quick-")
                        {
                            report(quick::show(&w, ""));
                        } else {
                            close(&weak);
                        }
                        return glib::Propagation::Stop;
                    }
                    glib::Propagation::Proceed
                });
                w.add_controller(keys);
                w
            };
            let mode = id.to_ascii_lowercase();
            settings::style(&win)?;
            if id == "Displays" {
                win.set_widget_name("display-popup");
                displays::popup(&win)?
            } else if id == "Settings" {
                settings::show(&win, page)?
            } else if id == "Switcher" {
                switcher::show(&win, page == "held")?;
            } else if matches!(id, "Launcher" | "Themes" | "Clipboard") {
                launcher::show(&win, &mode)?;
            } else if id == "Dock" {
                dock::show(&win)?
            } else {
                win.set_widget_name(&format!("panel-{mode}"));
                panels::render(&win, &mode)?;
            }
            win.present();
            Ok(())
        })();
        if let Err(e) = result {
            notify(e);
            return glib::ExitCode::FAILURE;
        }
        glib::ExitCode::SUCCESS
    });
    let args = env::args().collect::<Vec<_>>();
    ensure!(
        app.run_with_args(&args) == glib::ExitCode::SUCCESS,
        "Aether {id} could not open"
    );
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("settings");
    match mode {
        "check" | "install" | "restore" => setup::execute(&args),
        "update" => update::execute(args.get(1).is_some_and(|x| x == "--dry-run")),
        "display-guard" => config::guard(),
        "startup" => config::startup(),
        "clipboard" if !menu::active() => launch(&["settings", "keyboard"]),
        "system" | "store" | "session-pid" | "advanced" => {
            menu::execute(mode, args.get(1).map(String::as_str).unwrap_or(""))
        }
        _ => gui(mode),
    }
}
