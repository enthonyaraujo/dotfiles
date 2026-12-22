//! Quick Settings and all its detail views share one floating window.
use super::*;
use gtk::Orientation::{Horizontal, Vertical};

fn navigate(w: &Win, section: &'static str) -> impl Fn() -> Result<()> + 'static {
    let weak = w.downgrade();
    move || show(&weak.upgrade().context("Window closed")?, section)
}
fn round(ico: &str, tip: &str, action: impl Fn() -> Result<()> + 'static) -> gtk::Button {
    let b = icon(ico, tip, action);
    b.add_css_class("circular");
    b
}

fn header(w: &Win, battery: Option<&(u8, String)>) -> gtk::WindowHandle {
    let line = gtk::Box::new(Horizontal, 8);
    let (label, symbol) = match battery {
        Some((cap, state)) => (
            format!("{cap}%"),
            match state.as_str() {
                "Charging" => "battery-good-charging-symbolic",
                _ if *cap <= 15 => "battery-caution-symbolic",
                _ if *cap <= 35 => "battery-low-symbolic",
                _ if *cap >= 90 => "battery-full-symbolic",
                _ => "battery-good-symbolic",
            },
        ),
        None => ("Power".into(), "ac-adapter-symbolic"),
    };
    let power = button("", navigate(w, "power"));
    power.set_child(Some(
        &adw::ButtonContent::builder()
            .label(&label)
            .icon_name(symbol)
            .build(),
    ));
    power.set_tooltip_text(Some("Battery & power profile"));
    power.add_css_class("power-status");
    line.append(&power);
    let space = gtk::Box::new(Horizontal, 0);
    space.set_hexpand(true);
    line.append(&space);
    let weak = w.downgrade();
    line.append(&round(
        "emblem-system-symbolic",
        "All settings",
        move || {
            launch(&["settings"])?;
            close(&weak);
            Ok(())
        },
    ));
    let weak = w.downgrade();
    line.append(&round(
        "system-lock-screen-symbolic",
        "Lock screen",
        move || {
            spawn(&["hyprlock"])?;
            close(&weak);
            Ok(())
        },
    ));
    let session = round(
        "system-shutdown-symbolic",
        "Power off, restart or log out",
        navigate(w, "session"),
    );
    session.add_css_class("session");
    line.append(&session);
    let weak = w.downgrade();
    line.append(&round("window-close-symbolic", "Close", move || {
        close(&weak);
        Ok(())
    }));
    gtk::WindowHandle::builder().child(&line).build()
}

pub fn level(icon: &gtk::Button, scale: gtk::Scale, name: &str) -> gtk::Box {
    let line = gtk::Box::new(Horizontal, 10);
    icon.add_css_class("flat");
    line.append(icon);
    scale.set_tooltip_text(Some(name));
    scale.update_property(&[gtk::accessible::Property::Label(name)]);
    let percent = gtk::Label::builder().width_chars(4).xalign(1.).build();
    percent.add_css_class("numeric");
    percent.set_label(&format!("{:.0}%", scale.value()));
    let label = percent.clone();
    scale.connect_value_changed(move |s| label.set_label(&format!("{:.0}%", s.value())));
    line.append(&scale);
    line.append(&percent);
    line
}

fn levels(w: &Win, audio: Option<(f64, bool)>, brightness: Option<f64>) -> gtk::Box {
    let list = gtk::Box::new(Vertical, 4);
    if let Some((vol, muted)) = audio {
        let weak = w.downgrade();
        let b = round(
            if muted {
                "audio-volume-muted-symbolic"
            } else {
                "audio-volume-high-symbolic"
            },
            if muted {
                "Unmute speakers"
            } else {
                "Mute speakers"
            },
            move || {
                applets::mute(!muted)?;
                refresh(&weak);
                Ok(())
            },
        );
        let line = level(&b, applets::scale(vol, applets::set_volume), "Volume");
        let mixer = icon("go-next-symbolic", "Volume mixer", navigate(w, "volume"));
        mixer.add_css_class("flat");
        line.append(&mixer);
        list.append(&line);
    }
    if let Some(light) = brightness {
        let b = round(
            "display-brightness-symbolic",
            "Brightness & power settings",
            navigate(w, "power"),
        );
        list.append(&level(
            &b,
            applets::scale(light, applets::set_brightness),
            "Brightness",
        ));
    }
    list
}

fn tile(
    w: &Win,
    section: &'static str,
    title: &str,
    symbol: &str,
    status: &str,
    radio: Option<bool>,
) -> gtk::Box {
    let cell = gtk::Box::new(Horizontal, 0);
    cell.add_css_class("quick-tile");
    if radio == Some(true) {
        cell.add_css_class("enabled")
    }
    let content = gtk::Box::new(Horizontal, 10);
    let icon = gtk::Image::from_icon_name(symbol);
    icon.set_pixel_size(19);
    content.append(&icon);
    let lines = gtk::Box::new(Vertical, 1);
    lines.set_valign(gtk::Align::Center);
    lines.set_hexpand(true);
    for (text, style) in [(title, "heading"), (status, "caption")] {
        let l = gtk::Label::builder()
            .label(text)
            .xalign(0.)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        l.add_css_class(style);
        lines.append(&l);
    }
    content.append(&lines);
    let tip = format!("{title} settings");
    let main = if let Some(on) = radio {
        let weak = w.downgrade();
        let b = button("", move || {
            if let Some(w) = weak.upgrade() {
                background(&w, move || applets::set_wireless(section, !on))
            }
            Ok(())
        });
        b.set_tooltip_text(Some(&format!(
            "Turn {title} {}",
            if on { "off" } else { "on" }
        )));
        b
    } else {
        content.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        let b = button("", navigate(w, section));
        b.set_tooltip_text(Some(&tip));
        b
    };
    main.set_child(Some(&content));
    main.set_hexpand(true);
    cell.append(&main);
    if radio.is_some() {
        let details = super::icon("go-next-symbolic", &tip, navigate(w, section));
        details.add_css_class("details");
        cell.append(&details);
    }
    cell
}

fn home(w: &Win) -> gtk::ScrolledWindow {
    let outer = gtk::Box::new(Vertical, 16);
    outer.add_css_class("quick-content");
    let batteries = applets::batteries();
    outer.append(&header(w, batteries.first()));
    let spinner = gtk::Spinner::builder().spinning(true).vexpand(true).build();
    outer.append(&spinner);
    let weak = w.downgrade();
    let container = outer.downgrade();
    glib::spawn_future_local(async move {
        // Submit all independent reads before awaiting any of them.
        let audio = gio::spawn_blocking(applets::audio);
        let light = gio::spawn_blocking(applets::brightness_value);
        let wifi = gio::spawn_blocking(|| applets::wireless_state("wifi").ok());
        let bluetooth = gio::spawn_blocking(|| applets::wireless_state("bluetooth").ok());
        let profiles = gio::spawn_blocking(applets::profile_state);
        let dnd = gio::spawn_blocking(applets::dnd_state);
        let night = gio::spawn_blocking(night::quick_state);
        let audio = audio.await.ok().flatten();
        let light = light.await.ok().flatten();
        let radios = [wifi.await.ok().flatten(), bluetooth.await.ok().flatten()];
        let profiles = profiles.await.ok().flatten();
        let dnd = dnd.await.ok().flatten();
        let night = night.await.ok().flatten();
        let (Some(window), Some(outer)) = (weak.upgrade(), container.upgrade()) else {
            return;
        };
        let w = &window;
        outer.remove(&spinner);
        outer.append(&levels(w, audio, light));
        let grid = gtk::Grid::builder()
            .column_homogeneous(true)
            .row_homogeneous(true)
            .column_spacing(10)
            .row_spacing(10)
            .build();
        for (i, (kind, label, symbol)) in [
            ("wifi", "Wi-Fi", "network-wireless-symbolic"),
            ("bluetooth", "Bluetooth", "bluetooth-active-symbolic"),
        ]
        .into_iter()
        .enumerate()
        {
            let state = radios[i];
            let caption = match state {
                Some(true) => "On",
                Some(false) => "Off",
                None => "Unavailable",
            };
            grid.attach(
                &tile(w, kind, label, symbol, caption, state),
                i as i32,
                0,
                1,
                1,
            );
        }
        grid.attach(
            &tile(
                w,
                "volume",
                "Audio",
                "audio-speakers-symbolic",
                "Volume mixer",
                None,
            ),
            0,
            1,
            1,
            1,
        );
        let state = batteries.first().map_or("AC power", |(_, s)| s.as_str());
        grid.attach(
            &tile(w, "power", "Battery", "battery-good-symbolic", state, None),
            1,
            1,
            1,
            1,
        );
        outer.append(&grid);
        let prefs = adw::PreferencesGroup::new();
        applets::show_profiles(&prefs, profiles);
        applets::show_dnd(&prefs, dnd);
        if let Some(on) = night {
            night::quick_switch(&prefs, on)
        }
        outer.append(&prefs);
    });
    gtk::ScrolledWindow::builder()
        .child(&outer)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build()
}

pub fn show(w: &Win, section: &str) -> Result<()> {
    w.set_default_size(410, if has("hyprsunset") { 490 } else { 434 });
    w.set_size_request(340, 260);
    if section.is_empty() {
        w.set_widget_name("panel-quick");
        w.set_content(Some(&home(w)));
        return Ok(());
    }
    let title = match section {
        "wifi" => "Wi-Fi & Ethernet",
        "bluetooth" => "Bluetooth",
        "power" => "Battery & power",
        "volume" => "Audio",
        "session" => "Power & session",
        _ => bail!("Unknown Quick Settings page"),
    };
    w.set_widget_name(&format!("panel-quick-{section}"));
    let view = adw::ToolbarView::new();
    let head = adw::HeaderBar::new();
    head.set_show_start_title_buttons(false);
    head.set_show_end_title_buttons(false);
    head.set_title_widget(Some(&adw::WindowTitle::new(title, "")));
    head.pack_start(&icon(
        "go-previous-symbolic",
        "Back to Quick Settings",
        navigate(w, ""),
    ));
    let weak = w.downgrade();
    head.pack_end(&icon("view-refresh-symbolic", "Refresh", move || {
        refresh(&weak);
        Ok(())
    }));
    let weak = w.downgrade();
    head.pack_end(&icon("window-close-symbolic", "Close", move || {
        close(&weak);
        Ok(())
    }));
    view.add_top_bar(&head);
    let page = adw::PreferencesPage::new();
    view.set_content(Some(&page));
    w.set_content(Some(&view));
    if let Err(e) = applets::show(w, &page, section) {
        row(&group(&page, "Unavailable", ""), title, &e.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find_button(widget: &gtk::Widget, tip: &str) -> Option<gtk::Button> {
        if widget.tooltip_text().as_deref() == Some(tip) {
            return widget.clone().downcast::<gtk::Button>().ok();
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = find_button(&current, tip) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    #[test]
    #[ignore = "Requires a running GTK desktop with Aether themes"]
    fn navigate_quick_settings() -> Result<()> {
        gtk::test_synced(check_navigation)
    }
    fn check_navigation() -> Result<()> {
        adw::init()?;
        let w = Win::builder().build();
        settings::style(&w)?;
        show(&w, "")?;
        for (tip, section) in [
            ("Wi-Fi settings", "wifi"),
            ("Bluetooth settings", "bluetooth"),
            ("Audio settings", "volume"),
            ("Volume mixer", "volume"),
            ("Battery settings", "power"),
            ("Power off, restart or log out", "session"),
        ] {
            let click = |tip: &str| -> Result<()> {
                find_button(w.upcast_ref(), tip)
                    .with_context(|| format!("Missing control {tip}"))?
                    .emit_clicked();
                Ok(())
            };
            wait_until(|| find_button(w.upcast_ref(), tip).is_some())?;
            click(tip)?;
            assert_eq!(w.widget_name(), format!("panel-quick-{section}"));
            click("Refresh")?;
            assert_eq!(w.widget_name(), format!("panel-quick-{section}"));
            click("Back to Quick Settings")?;
            assert_eq!(w.widget_name(), "panel-quick");
        }
        w.close();
        Ok(())
    }

    #[test]
    #[ignore = "Requires GTK and an active audio sink"]
    fn mixer_loads_in_an_already_visible_window() -> Result<()> {
        gtk::test_synced(|| {
            adw::init()?;
            let w = Win::builder().build();
            settings::style(&w)?;
            show(&w, "")?;
            w.present();
            let click = |tip: &str| -> Result<()> {
                find_button(w.upcast_ref(), tip)
                    .context("Missing audio navigation button")?
                    .emit_clicked();
                Ok(())
            };
            for tip in ["Volume mixer", "Audio settings"] {
                wait_until(|| w.is_mapped() && find_button(w.upcast_ref(), tip).is_some())?;
                for action in [tip, "Refresh"] {
                    click(action)?;
                    wait_until(|| {
                        ["Mute", "Unmute"].iter().any(|label| {
                            find_button(w.upcast_ref(), label).is_some_and(|b| b.is_mapped())
                        })
                    })?;
                }
                click("Back to Quick Settings")?;
            }
            w.close();
            Ok(())
        })
    }

    fn wait_until(ready: impl Fn() -> bool) -> Result<()> {
        let start = std::time::Instant::now();
        while !ready() {
            ensure!(
                start.elapsed() < Duration::from_secs(3),
                "Timed out waiting for a visible control"
            );
            glib::MainContext::default().iteration(false);
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
}
