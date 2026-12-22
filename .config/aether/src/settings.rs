use super::*;
use gtk::Orientation::{Horizontal, Vertical};
use std::collections::HashMap;
const PAGES: &[(&str, &str, &str, &str)] = &[
    (
        "appearance",
        "Appearance",
        "preferences-desktop-wallpaper-symbolic",
        "dock autohide launcher running theme latte mocha dracula night light temperature hyprsunset wallpaper blur animation border rounding shadow",
    ),
    (
        "windows",
        "Tiling & Workspaces",
        "view-grid-symbolic",
        "gaps layout dwindle master focus gestures",
    ),
    (
        "displays",
        "Displays",
        "video-display-symbolic",
        "monitor resolution scale refresh position",
    ),
    (
        "input",
        "Mouse & Touchpad",
        "input-mouse-symbolic",
        "sensitivity acceleration scroll tap pointer",
    ),
    (
        "keyboard",
        "Keyboard",
        "input-keyboard-symbolic",
        "layout language typing repeat clipboard history paste",
    ),
    (
        "shortcuts",
        "Shortcuts",
        "preferences-desktop-keyboard-shortcuts-symbolic",
        "binds hotkeys gestures",
    ),
    (
        "devices",
        "Sound & Connections",
        "audio-volume-high-symbolic",
        "audio microphone volume network wifi wi-fi bluetooth",
    ),
    (
        "power",
        "Power & Notifications",
        "battery-good-symbolic",
        "battery profile do not disturb lock history brightness",
    ),
    (
        "apps",
        "Applications",
        "view-app-grid-symbolic",
        "default browser files startup terminal",
    ),
    (
        "welcome",
        "Getting Started",
        "help-browser-symbolic",
        "welcome tutorial help tips tiling gestures",
    ),
    (
        "advanced",
        "System",
        "emblem-system-symbolic",
        "advanced editor lua diagnostics programs update",
    ),
];

pub fn palette(mode: &str) -> Result<HashMap<String, String>> {
    let name = if mode == "white" { "light" } else { mode };
    let mut colors = HashMap::new();
    for line in fs::read_to_string(path(&format!("waybar/{name}.css")))?.lines() {
        let mut f = line.trim_end_matches(';').split_whitespace();
        if let (Some("@define-color"), Some(k), Some(v)) = (f.next(), f.next(), f.next())
            && v.starts_with('#')
            && v.len() == 7
            && v[1..].bytes().all(|x| x.is_ascii_hexdigit())
        {
            colors.insert(k.to_string(), v.to_string());
        }
    }
    for key in [
        "base", "text", "mantle", "surface0", "surface1", "sky", "blue", "mauve", "peach", "green",
    ] {
        ensure!(colors.contains_key(key), "Missing {key} in {name} theme");
    }
    Ok(colors)
}
pub fn style(_win: &Win) -> Result<()> {
    let mode = menu::mode();
    let light = matches!(mode.as_str(), "white" | "latte");
    adw::StyleManager::default().set_color_scheme(if light {
        adw::ColorScheme::ForceLight
    } else {
        adw::ColorScheme::ForceDark
    });
    let p = palette(&mode)?;
    let mut css =
        include_str!("style.css").replace("%(accent)s", &p[if light { "blue" } else { "sky" }]);
    for (k, v) in p {
        css = css.replace(&format!("%({k})s"), &v);
    }
    thread_local! {static PROVIDER:gtk::CssProvider={
    let provider=gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(&gdk::Display::default().unwrap(),&provider,700);provider
    };}
    PROVIDER.with(|p| p.load_from_string(&css));
    Ok(())
}
fn theme_grid(win: &Win, g: &adw::PreferencesGroup) -> Result<()> {
    let grid = gtk::FlowBox::builder()
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(5)
        .selection_mode(gtk::SelectionMode::None)
        .row_spacing(4)
        .column_spacing(4)
        .build();
    for (id, label) in menu::THEMES {
        let p = palette(id)?;
        let tile = gtk::Button::new();
        tile.add_css_class("palette");
        let selected = id == menu::mode();
        if selected {
            tile.add_css_class("selected")
        }
        let v = gtk::Box::new(Vertical, 6);
        let area = gtk::DrawingArea::builder()
            .content_width(64)
            .content_height(64)
            .build();
        area.set_draw_func(move |_, cr, w, h| {
            let w = w as f64;
            let h = h as f64;
            let rect = |x, y, a, b, k: &str| {
                if let Ok(c) = gdk::RGBA::parse(&p[k]) {
                    cr.set_source_rgb(c.red() as f64, c.green() as f64, c.blue() as f64);
                    cr.rectangle(x, y, a, b);
                    let _ = cr.fill();
                }
            };
            rect(0., 0., w, h, "base");
            rect(5., 5., w - 10., 9., "mantle");
            rect(8., 8., 10., 3., "sky");
            rect(w - 22., 8., 13., 2., "text");
            let x = (w * 0.55).floor();
            rect(5., 18., x - 7., h - 23., "sky");
            rect(7., 20., x - 11., h - 27., "surface0");
            for (i, k) in ["mauve", "text", "green"].iter().enumerate() {
                rect(
                    10.,
                    26. + i as f64 * 6.,
                    (x - 18.) * if i == 1 { 0.9 } else { 0.6 },
                    2.,
                    k,
                );
            }
            rect(x + 2., 18., w - x - 7., 17., "surface1");
            rect(x + 2., 39., w - x - 7., h - 44., "surface0");
            rect(x + 6., 44., w - x - 16., 3., "peach");
        });
        v.append(&area);
        v.append(&gtk::Label::new(Some(&format!(
            "{}{label}",
            if selected { "✓ " } else { "" }
        ))));
        tile.set_child(Some(&v));
        let weak = win.downgrade();
        tile.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                report(
                    menu::theme(id)
                        .and_then(|_| style(&w))
                        .and_then(|_| show(&w, "appearance")),
                )
            }
        });
        grid.append(&tile);
    }
    g.add(&grid);
    Ok(())
}
pub fn show(win: &Win, key: &str) -> Result<()> {
    if win.widget_name() == "display-popup" && key == "displays" {
        return displays::popup(win);
    }
    let key = PAGES.iter().find(|p| p.0 == key).unwrap_or(&PAGES[0]).0;
    if let Some(action) = win.lookup_action("page") {
        action.activate(Some(&key.to_variant()));
        return Ok(());
    }
    win.set_default_size(990, 700);
    win.set_size_request(350, 360);
    let split = adw::OverlaySplitView::builder()
        .min_sidebar_width(224.)
        .max_sidebar_width(244.)
        .sidebar_width_fraction(0.26)
        .build();
    win.set_content(Some(&split));
    let side = adw::ToolbarView::new();
    let head = adw::HeaderBar::new();
    head.set_title_widget(Some(&adw::WindowTitle::new("Settings", "")));
    side.add_top_bar(&head);
    let v = gtk::Box::new(Vertical, 8);
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Find a setting")
        .margin_start(12)
        .margin_end(12)
        .margin_top(8)
        .build();
    v.append(&search);
    let nav = gtk::ListBox::new();
    nav.add_css_class("navigation-sidebar");
    for (_, label, ico, _) in PAGES {
        let line = gtk::Box::new(Horizontal, 12);
        line.set_height_request(42);
        line.set_margin_start(8);
        line.set_margin_end(8);
        line.append(&gtk::Image::from_icon_name(ico));
        line.append(&gtk::Label::new(Some(label)));
        nav.append(&line);
    }
    nav.set_placeholder(Some(&gtk::Label::new(Some("No matching settings"))));
    let scroll = gtk::ScrolledWindow::builder()
        .child(&nav)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    v.append(&scroll);
    side.set_content(Some(&v));
    split.set_sidebar(Some(&side));
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new("", "");
    header.set_title_widget(Some(&title));
    let weak = split.downgrade();
    let reveal = icon("adw-sidebar-symbolic", "Show settings", move || {
        if let Some(s) = weak.upgrade() {
            s.set_show_sidebar(true)
        }
        Ok(())
    });
    reveal.set_visible(false);
    header.pack_start(&reveal);
    let reset = gtk::Button::from_icon_name("edit-undo-symbolic");
    reset.set_tooltip_text(Some("Restore this section"));
    header.pack_end(&reset);
    toolbar.add_top_bar(&header);
    split.set_content(Some(&toolbar));
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 699px")?);
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    bp.add_setter(&reveal, "visible", Some(&true.to_value()));
    win.add_breakpoint(bp);
    let goto = gio::SimpleAction::new("page", Some(glib::VariantTy::STRING));
    let weak = win.downgrade();
    nav.connect_row_activated(move |_, row| {
        if let Some(w) = weak.upgrade() {
            report(show(&w, PAGES[row.index() as usize].0))
        }
    });
    let n = nav.clone();
    search.connect_search_changed(move |s| {
        let term = s.text().to_lowercase();
        n.set_filter_func(move |r| {
            let p = PAGES[r.index() as usize];
            format!("{} {}", p.1, p.3).to_lowercase().contains(&term)
        });
    });
    let n = nav.clone();
    search.connect_activate(move |_| {
        if let Some(row) = (0..PAGES.len())
            .filter_map(|i| n.row_at_index(i as i32))
            .find(|r| r.is_child_visible())
        {
            row.activate();
        }
    });
    let keys = gtk::EventControllerKey::new();
    let weak = split.downgrade();
    keys.connect_key_pressed(move |_, key, _, state| {
        if state.contains(gdk::ModifierType::CONTROL_MASK) && key == gdk::Key::f {
            if let Some(s) = weak.upgrade() {
                s.set_show_sidebar(true)
            }
            search.grab_focus();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.add_controller(keys);
    let weak = win.downgrade();
    let selected = std::rc::Rc::new(std::cell::Cell::new("appearance"));
    let current = selected.clone();
    reset.connect_clicked(move |_| {
        if let Some(w) = weak.upgrade() {
            let section = current.get();
            let ops: Vec<_> = keys_for(section).iter().map(|k| (*k, V::Null)).collect();
            report(config::apply(&ops).and_then(|_| show(&w, section)));
        }
    });
    let weak = win.downgrade();
    goto.connect_activate(move |_, v| {
        let Some(w) = weak.upgrade() else { return };
        let Some(index) = PAGES
            .iter()
            .position(|p| Some(p.0) == v.and_then(|x| x.str()))
        else {
            return;
        };
        let (id, name, _, _) = PAGES[index];
        selected.set(id);
        nav.select_row(nav.row_at_index(index as i32).as_ref());
        title.set_title(name);
        if split.is_collapsed() {
            split.set_show_sidebar(false)
        }
        let page = adw::PreferencesPage::new();
        toolbar.set_content(Some(&page));
        reset.set_visible(!keys_for(id).is_empty());
        if let Err(e) = build(&w, &page, id) {
            eprintln!("Could not load {id}: {e}");
            row(
                &group(&page, "Could not load settings", ""),
                "Check your session",
                &e.to_string(),
            );
        }
    });
    win.add_action(&goto);
    goto.activate(Some(&key.to_variant()));
    Ok(())
}
fn keys_for(id: &str) -> &'static [&'static str] {
    match id {
        "appearance" => &[
            "decoration:rounding",
            "general:border_size",
            "decoration:blur:enabled",
            "decoration:shadow:enabled",
            "animations:enabled",
        ],
        "windows" => &[
            "general:layout",
            "general:gaps_in",
            "general:gaps_out",
            "general:resize_on_border",
            "input:follow_mouse",
            "gestures:workspace_swipe_invert",
            "gestures:workspace_swipe_create_new",
            "gestures:workspace_swipe_distance",
        ],
        "input" => &[
            "input:sensitivity",
            "input:accel_profile",
            "touchpad_speed",
            "touchpad_scroll",
            "input:touchpad:natural_scroll",
            "input:touchpad:tap_to_click",
            "input:touchpad:disable_while_typing",
        ],
        "keyboard" => &[
            "input:kb_layout",
            "input:kb_variant",
            "input:repeat_delay",
            "input:repeat_rate",
        ],
        _ => &[],
    }
}
fn controls(
    values: &std::collections::BTreeMap<String, V>,
    g: &adw::PreferencesGroup,
    id: &str,
    start: usize,
    names: &[&str],
) -> Result<()> {
    for (&key, name) in keys_for(id)[start..].iter().zip(names) {
        let val = values[key].clone();
        if let Some(v) = val.as_bool() {
            switch(g, name, v, move |v| config::apply(&[(key, json!(v))]));
            continue;
        }
        if let Some((low, high, step)) = config::range(key) {
            let r = adw::SpinRow::with_range(low, high, step);
            r.set_title(name);
            r.set_digits(if step < 1. { 2 } else { 0 });
            r.set_value(val.as_f64().context("Not a number")?);
            let previous = std::cell::Cell::new(r.value());
            r.connect_value_notify(move |r| {
                if r.value() == previous.get() {
                    return;
                }
                let v = if step < 1. {
                    json!((r.value() * 100.).round() / 100.)
                } else {
                    json!(r.value() as i64)
                };
                match config::apply(&[(key, v)]) {
                    Ok(()) => previous.set(r.value()),
                    Err(e) => {
                        r.set_value(previous.get());
                        notify(e)
                    }
                }
            });
            g.add(&r);
        } else {
            let (labels, values) = match key {
                "general:layout" => (vec!["Dwindle", "Master"], json!(["dwindle", "master"])),
                "input:follow_mouse" => (
                    vec![
                        "Click to focus",
                        "Follow pointer",
                        "Separate keyboard focus",
                        "Click without moving pointer",
                    ],
                    json!([0, 1, 2, 3]),
                ),
                _ => (vec!["Flat", "Adaptive"], json!(["flat", "adaptive"])),
            };
            let idx = list(&values)
                .iter()
                .position(|v| v == &val)
                .unwrap_or(usize::MAX);
            combo(g, name, &labels, idx, move |i| {
                config::apply(&[(key, values[i].clone())])
            });
        }
    }
    Ok(())
}
fn link(w: &Win, g: &adw::PreferencesGroup, label: &str, sub: &str, key: &'static str) {
    let weak = w.downgrade();
    action(g, label, sub, move || {
        show(&weak.upgrade().context("Window closed")?, key)
    });
}
fn edit(g: &adw::PreferencesGroup, title: &str, file: &'static str) {
    action(g, title, file, move || {
        let editor = ["nvim", "nano", "vi"]
            .into_iter()
            .find(|s| has(s))
            .context("Missing text editor")?;
        spawn(&[
            "kitty",
            "-e",
            editor,
            &path(&format!("hypr/{file}")).to_string_lossy(),
        ])
    });
}
fn build(w: &Win, page: &adw::PreferencesPage, id: &str) -> Result<()> {
    let values = config::snapshot(keys_for(id))?;
    match id {
        "appearance" => {
            theme_grid(
                w,
                &group(
                    page,
                    "Color scheme",
                    "Applies to the bar, menus, terminal, notifications and window borders.",
                ),
            )?;
            action(
                &group(page, "", ""),
                "Wallpaper",
                "Choose a background for your desktop",
                || launch(&["wallpaper"]),
            );
            dock::controls(&group(
                page,
                "Dock",
                "When hidden, move the pointer to the bottom center to reveal the dock.",
            ))?;
            if has("hyprsunset") {
                night::controls(&group(
                    page,
                    "Display color",
                    "Schedules use local time. The Quick Settings switch selects manual On or Off.",
                ));
            }
            controls(
                &values,
                &group(page, "Window style", ""),
                id,
                0,
                &[
                    "Corner radius",
                    "Border width",
                    "Blur",
                    "Shadows",
                    "Animations",
                ],
            )?;
        }
        "windows" => {
            controls(
                &values,
                &group(
                    page,
                    "Tiling",
                    "New windows share the screen automatically.",
                ),
                id,
                0,
                &[
                    "Layout",
                    "Gap between windows",
                    "Gap at screen edges",
                    "Resize from window borders",
                    "Pointer focus",
                ],
            )?;
            let g = group(
                page,
                "Workspaces",
                "Swipe horizontally with three fingers. Use Super + 1–0 to jump directly.",
            );
            controls(
                &values,
                &g,
                id,
                5,
                &[
                    "Swipe left to go right",
                    "Create workspaces by swiping",
                    "Swipe distance",
                ],
            )?;
            link(w, &g, "Keyboard shortcuts", "", "shortcuts");
        }
        "input" => {
            controls(
                &values,
                &group(page, "Mouse", ""),
                id,
                0,
                &["Pointer speed", "Acceleration"],
            )?;
            let g = group(page, "Touchpad", "");
            if list(&query("devices")?["mice"])
                .iter()
                .any(|d| d["name"] == "pixa3848:00-093a:3848-touchpad")
            {
                controls(&values, &g, id, 2, &["Touchpad speed", "Scrolling speed"])?;
            }
            controls(
                &values,
                &g,
                id,
                4,
                &["Natural scrolling", "Tap to click", "Disable while typing"],
            )?;
        }
        "keyboard" => {
            let g = group(
                page,
                "Input",
                "Press Super + Space to cycle through enabled layouts.",
            );
            let current = values["input:kb_layout"].clone();
            combo(
                &g,
                "Keyboard layout",
                &config::LAYOUTS.map(|x| x.0),
                config::LAYOUTS
                    .iter()
                    .position(|x| current == x.1)
                    .unwrap_or(usize::MAX),
                |i| {
                    let (_, layout, variant) = config::LAYOUTS[i];
                    config::apply(&[
                        ("input:kb_layout", json!(layout)),
                        ("input:kb_variant", json!(variant)),
                    ])
                },
            );
            controls(
                &values,
                &g,
                id,
                2,
                &["Repeat delay (ms)", "Repeat rate (keys/s)"],
            )?;
            link(w, &g, "Keyboard shortcuts", "", "shortcuts");
            let g = group(
                page,
                "Clipboard",
                "Super + Shift + V opens recent text. Copied passwords can be included. Turning history off or ending the session clears this list.",
            );
            if menu::supported() {
                switch(
                    &g,
                    "Keep the last 50 text items this session",
                    menu::active(),
                    menu::enable,
                )
            } else {
                row(&g, "Requires systemd, wl-clipboard, and cliphist", "");
            }
        }
        "devices" => {
            let g = group(page, "Sound", "");
            action(
                &g,
                "Volume & devices",
                "Output, microphone and mute",
                || launch(&["volume"]),
            );
            action(&g, "Advanced sound settings", "", || {
                menu::advanced("sound")
            });
            let g = group(page, "Connections", "");
            for (name, panel) in [("Wi-Fi", "wifi"), ("Bluetooth", "bluetooth")] {
                action(&g, name, "", move || launch(&[panel]));
                action(&g, &format!("Advanced {name} settings"), "", move || {
                    menu::advanced(panel)
                });
            }
        }
        "power" => {
            let g = group(page, "Power", "");
            applets::profiles(&g);
            applets::brightness(&g);
            action(&g, "Battery status", "", || launch(&["power"]));
            let g = group(page, "Notifications", "");
            applets::dnd(&g);
            action(&g, "Calendar & history", "", || launch(&["calendar"]));
            let g = group(page, "Lock & sleep", "");
            action(&g, "Lock screen", "", || spawn(&["hyprlock"]));
            edit(&g, "Edit idle timers", "hypridle.conf");
        }
        "welcome" => {
            let g = group(
                page,
                "Welcome to Aether",
                "Windows tile automatically. Open two apps to try a split, then hold Super and drag with the left button to move or the right button to resize.",
            );
            action(&g, "Open applications", "Super + D", || {
                launch(&["launcher"])
            });
            link(w, &g, "Pick a color scheme", "", "appearance");
            link(w, &g, "Set up your displays", "Super + P", "displays");
            link(w, &g, "Choose your keyboard layout", "", "keyboard");
            let g = group(
                page,
                "Moving around",
                "Swipe left or right with three fingers to switch workspaces. Swipe up to see open windows and down to dismiss the overview.",
            );
            action(&g, "See your workspaces", "Super + Tab", || {
                launch(&["overview"])
            });
            action(&g, "Open Quick Settings", "Super + A", || {
                launch(&["quick"])
            });
            link(w, &g, "Explore shortcuts", "Super + /", "shortcuts");
            action(&g, "Hyprland Wiki", "", || {
                spawn(&["xdg-open", "https://wiki.hypr.land"])
            });
            let _ = fs::remove_file(path("hypr/.aether-welcome"));
        }
        "advanced" => {
            let g = group(page, "System", "");
            if !has("hyprpolkitagent")
                && !Path::new("/usr/lib/hyprpolkitagent/hyprpolkitagent").exists()
                && !Path::new("/usr/libexec/hyprpolkitagent").exists()
            {
                row(
                    &g,
                    "Hyprpolkitagent not found",
                    "Administrative prompts require a graphical authentication agent.",
                );
            }
            action(&g, "Update system", "", menu::terminal_update);
            action(&g, "System monitor", "", || spawn(&["kitty", "-e", "btop"]));
            action(&g, "About this system", "", || {
                spawn(&["kitty", "--hold", "-e", "fastfetch"])
            });
            let g = group(page, "Session", "");
            for (name, unit) in [
                ("Desktop portal", "xdg-desktop-portal"),
                ("Screen sharing", "xdg-desktop-portal-hyprland"),
                ("Audio", "pipewire"),
            ] {
                row(
                    &g,
                    name,
                    if run(&["systemctl", "--user", "is-active", "--quiet", unit]).is_ok() {
                        "Active"
                    } else {
                        "Not running"
                    },
                );
            }
            action(&g, "Check Hyprland configuration", "", || {
                config::check()?;
                spawn(&["notify-send", "Aether", "Configuration OK"])
            });
            let g = group(
                page,
                "Advanced",
                "Open the Lua source in your terminal editor. Settings overrides take priority.",
            );
            for (file, name) in [
                ("lookandfell.lua", "Appearance"),
                ("monitors.lua", "Displays"),
                ("input_keybinds.lua", "Input & shortcuts"),
                ("window_workspace.lua", "Window rules"),
                ("my_programs.lua", "Programs"),
                ("environmentvariables.lua", "Environment variables"),
            ] {
                edit(&g, name, file)
            }
        }
        "apps" => apps(page)?,
        "shortcuts" => shortcuts(w, page)?,
        "displays" => displays(w, page)?,
        _ => bail!("Unknown page"),
    }
    Ok(())
}

fn search_rows(g: &adw::PreferencesGroup, rows: Vec<(String, gtk::Widget)>) {
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search…")
        .build();
    search.connect_search_changed(move |s| {
        let q = s.text().to_lowercase();
        for (key, r) in &rows {
            r.set_visible(key.to_lowercase().contains(&q))
        }
    });
    g.set_header_suffix(Some(&search));
}
fn apps(page: &adw::PreferencesPage) -> Result<()> {
    let g = group(page, "Default applications", "");
    for (title, types) in [
        (
            "Web browser",
            vec![
                "x-scheme-handler/https",
                "x-scheme-handler/http",
                "text/html",
            ],
        ),
        ("Folders", vec!["inode/directory"]),
        ("Text files", vec!["text/plain"]),
        ("PDF documents", vec!["application/pdf"]),
    ] {
        let apps = gio::AppInfo::all_for_type(types[0]);
        if apps.is_empty() {
            continue;
        }
        let current = gio::AppInfo::default_for_type(types[0], false)
            .and_then(|a| apps.iter().position(|b| b.equal(&a)))
            .unwrap_or(usize::MAX);
        let names: Vec<_> = apps.iter().map(|a| a.display_name()).collect();
        combo(
            &g,
            title,
            &names.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            current,
            move |i| {
                for t in &types {
                    apps[i].set_as_default_for_type(t)?;
                }
                Ok(())
            },
        );
    }
    let g = group(
        page,
        "Start at login",
        "Launch these applications when Hyprland starts.",
    );
    let enabled = config::entries()?;
    let mut apps = gio::AppInfo::all();
    apps.sort_by_key(|a| a.display_name().to_lowercase());
    let mut rows = vec![];
    for app in apps {
        let Some(id) = app.id() else { continue };
        let on = enabled.contains(id.as_str());
        if !app.should_show() && !on {
            continue;
        }
        let r = adw::SwitchRow::new();
        r.set_use_markup(false);
        r.set_title(&app.display_name());
        r.set_active(on);
        if let Some(icon) = app.icon() {
            r.add_prefix(&gtk::Image::from_gicon(&icon))
        }
        rows.push((format!("{} {}", app.display_name(), id), r.clone().upcast()));
        r.connect_active_notify(move |r| {
            if let Err(e) = config::enable(&id, r.is_active()) {
                notify(e);
                r.set_active(on)
            }
        });
        g.add(&r);
    }
    search_rows(&g, rows);
    Ok(())
}
fn shortcuts(w: &Win, page: &adw::PreferencesPage) -> Result<()> {
    let g = group(
        page,
        "Keyboard shortcuts",
        "Select a keyboard shortcut to edit or reset it.",
    );
    let mut rows = vec![];
    let mut counts = HashMap::<String, usize>::new();
    for b in list(&query("binds")?) {
        let title = text(&b["description"]);
        let key = text(&b["key"]);
        if title.is_empty() || key == "Super_R" {
            continue;
        }
        let mask = b["modmask"].as_u64().unwrap_or_default();
        let mut parts = vec![];
        for (bit, label) in [(64, "Super"), (4, "Ctrl"), (8, "Alt"), (1, "Shift")] {
            if mask & bit != 0 {
                parts.push(label)
            }
        }
        if key != "Super_L" {
            parts.push(key)
        }
        let label = parts.join(" + ");
        let r = row(&g, title, "");
        let index = counts.entry(title.into()).or_default();
        *index += 1;
        shortcuts::attach(w, &r, title, b, *index);
        let k = gtk::Label::new(Some(&label));
        k.add_css_class("keycap");
        k.set_valign(gtk::Align::Center);
        r.add_suffix(&k);
        rows.push((format!("{title} {label}"), r.upcast()));
    }
    search_rows(&g, rows);
    Ok(())
}
pub fn displays(w: &Win, page: &adw::PreferencesPage) -> Result<()> {
    let monitors = query("monitors")?;
    displays::map(w, page, &monitors);
    for m in list(&monitors) {
        let output = text(&m["name"]).to_string();
        let g = group(page, &output, text(&m["description"]));
        let current = format!(
            "{}x{}@{:.2}",
            m["width"],
            m["height"],
            m["refreshRate"].as_f64().context("Refresh rate")?
        );
        let mut modes = vec![current.clone()];
        for mode in list(&m["availableModes"]) {
            let s = text(mode).trim_end_matches("Hz");
            if s != current {
                modes.push(s.to_owned())
            }
        }
        let mode = combo(
            &g,
            "Resolution & refresh rate",
            &modes.iter().map(String::as_str).collect::<Vec<_>>(),
            0,
            |_| Ok(()),
        );
        let active = m["scale"].as_f64().unwrap_or(1.);
        let mut scales = vec![1., 1.25, 1.5, 1.75, 2.];
        if !scales.contains(&active) {
            scales.push(active)
        }
        let names = scales
            .iter()
            .map(|v| format!("{}%", v * 100.))
            .collect::<Vec<_>>();
        let scale = combo(
            &g,
            "Scale",
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
            scales.iter().position(|s| *s == active).unwrap_or(0),
            |_| Ok(()),
        );
        let positions = [
            format!("{}x{}", m["x"], m["y"]),
            "auto-left".into(),
            "auto-right".into(),
            "auto-up".into(),
            "auto-down".into(),
        ];
        let pos = combo(
            &g,
            "Position",
            &["Current", "Left", "Right", "Above", "Below"],
            0,
            |_| Ok(()),
        );
        pos.set_visible(list(&monitors).len() > 1);
        let weak = w.downgrade();
        action(
            &g,
            "Test display settings",
            "Reverts automatically after 15 seconds",
            move || {
                let spec = format!(
                    "{},{},{}",
                    modes[mode.selected() as usize],
                    positions[pos.selected() as usize],
                    scales[scale.selected() as usize]
                );
                config::preview(&weak.upgrade().context("Window closed")?, &output, spec)
            },
        );
    }
    let g = group(page, "Configuration", "");
    link(w, &g, "Refresh displays", "", "displays");
    edit(&g, "Edit monitor configuration", "monitors.lua");
    Ok(())
}
