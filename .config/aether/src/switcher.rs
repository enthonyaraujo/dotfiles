use super::*;
use gtk::Orientation::{Horizontal, Vertical};
use std::{cell::Cell, rc::Rc};

fn visible_range(index: usize, len: usize, width: usize) -> std::ops::Range<usize> {
    let start = index
        .saturating_sub(width / 2)
        .min(len.saturating_sub(width));
    start..(start + width).min(len)
}

// grim emits a fixed P6 header. Share the raw RGB buffer with GDK instead
// of encoding a JPEG in grim and decoding it on GTK's main thread.
fn pixels(data: &[u8]) -> Option<(i32, i32, usize)> {
    let mut parts = data.splitn(4, |b| *b == b'\n');
    if parts.next()? != b"P6" {
        return None;
    }
    let dimensions = std::str::from_utf8(parts.next()?).ok()?;
    let (w, h) = dimensions.split_once(' ')?;
    let (w, h) = (w.parse::<i32>().ok()?, h.parse::<i32>().ok()?);
    if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) || parts.next()? != b"255" {
        return None;
    }
    let bytes = parts.next()?;
    (bytes.len() == (w * h * 3) as usize).then_some((w, h, data.len() - bytes.len()))
}
fn preview(card: &gtk::Button, image: &gtk::Picture, id: &str) {
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return;
    }
    let id = id.to_owned();
    let image = image.downgrade();
    let pending = Rc::new(std::cell::RefCell::new(None::<gio::Subprocess>));
    let active = pending.clone();
    card.connect_unmap(move |_| {
        if let Some(p) = active.take()
            && p.identifier().is_some()
        {
            p.force_exit()
        }
    });
    card.connect_map(move |card| {
        let card = card.downgrade();
        let image = image.clone();
        let id = id.clone();
        let pending = pending.clone();
        glib::spawn_future_local(async move {
            // Skip captures on a quick Alt+Tab tap.
            glib::timeout_future(Duration::from_millis(55)).await;
            if !card.upgrade().is_some_and(|c| c.is_mapped())
                || pending.borrow().is_some()
                || !image.upgrade().is_some_and(|i| i.paintable().is_none())
            {
                return;
            }
            let argv = ["grim", "-T", &id, "-s", "0.28", "-t", "ppm", "-"];
            let Ok(process) = gio::Subprocess::newv(
                &argv.map(std::ffi::OsStr::new),
                gio::SubprocessFlags::STDOUT_PIPE,
            ) else {
                return;
            };
            pending.replace(Some(process.clone()));
            let weak = process.downgrade();
            let timeout = glib::timeout_add_local_once(Duration::from_secs(2), move || {
                if let Some(p) = weak.upgrade()
                    && p.identifier().is_some()
                {
                    p.force_exit()
                }
            });
            let result = process.communicate_future(None).await;
            if glib::MainContext::default()
                .find_source_by_id(&timeout)
                .is_some()
            {
                timeout.remove()
            }
            if pending.borrow().as_ref() != Some(&process) {
                return;
            }
            pending.take();
            if let Ok((Some(data), _)) = result
                && process.is_successful()
                && let Some((w, h, start)) = pixels(&data)
                && let Some(image) = image.upgrade()
            {
                let rgb = glib::Bytes::from_bytes(&data, start..);
                image.set_paintable(Some(&gdk::MemoryTexture::new(
                    w,
                    h,
                    gdk::MemoryFormat::R8g8b8,
                    &rgb,
                    w as usize * 3,
                )));
            }
        });
    });
}

#[test]
fn validates_grim_rgb() {
    assert_eq!(pixels(b"P6\n1 1\n255\n\n\x00\xff"), Some((1, 1, 11)));
    assert_eq!(pixels(b"P6\n1 1\n255\n\x00"), None);
    assert_eq!(pixels(b"P6\n0 1\n255\n"), None);
}

pub fn show(w: &Win, held: bool) -> Result<()> {
    let clients = query("clients")?;
    let mut windows = list(&clients)
        .iter()
        .filter(|c| {
            c["mapped"] == true
                && c["hidden"] != true
                && c["class"] != "io.aether.Dock"
                && c["class"] != "io.aether.Switcher"
                && panels::address(text(&c["address"]))
        })
        .collect::<Vec<_>>();
    windows.sort_by_key(|c| c["focusHistoryID"].as_u64().unwrap_or(u64::MAX));
    let len = windows.len();
    if len < 2 {
        let weak = w.downgrade();
        glib::idle_add_local_once(move || close(&weak));
        return Ok(());
    }
    let monitors = query("monitors")?;
    let width = list(&monitors)
        .iter()
        .find(|m| m["focused"] == true)
        .map_or(1200, |m| {
            (m["width"].as_f64().unwrap_or(1200.) / m["scale"].as_f64().unwrap_or(1.)) as i32
        });
    let slots = ((width - 90) / 280).clamp(1, 3) as usize;
    let size = ((width - 90) / slots as i32 - 36).clamp(160, 360);
    w.set_decorated(false);
    w.set_resizable(false);
    w.add_css_class("switcher");
    let strip = gtk::Box::new(Horizontal, 12);
    strip.add_css_class("switch-strip");
    w.set_content(Some(&strip));
    let apps = gio::AppInfo::all();
    let mut cards = Vec::new();
    let index = Rc::new(Cell::new(1usize));
    for c in windows {
        let class = text(&c["class"]);
        let title = text(&c["title"]);
        let button = gtk::Button::new();
        button.set_focusable(false);
        let body = gtk::Box::new(Vertical, 9);
        let header = gtk::Box::new(Horizontal, 8);
        let fallback = match class {
            "io.aether.Settings" | "io.aether.Quick" => "preferences-system-symbolic",
            "io.aether.Launcher" => "view-app-grid-symbolic",
            "io.aether.Themes" => "applications-graphics-symbolic",
            "io.aether.Wallpaper" => "preferences-desktop-wallpaper-symbolic",
            _ => "application-x-executable",
        };
        let app_icon = dock::identify(class, &apps)
            .and_then(|a| a.icon())
            .unwrap_or_else(|| gio::ThemedIcon::new(fallback).upcast());
        let icon = gtk::Image::from_gicon(&app_icon);
        icon.set_pixel_size(19);
        header.append(&icon);
        let name = gtk::Label::new(Some(if title.is_empty() { class } else { title }));
        name.set_single_line_mode(true);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name.set_max_width_chars(1);
        name.set_hexpand(true);
        name.set_xalign(0.);
        header.append(&name);
        body.append(&header);
        let picture = gtk::Picture::new();
        picture.set_size_request(size, size * 9 / 16);
        picture.set_content_fit(gtk::ContentFit::Contain);
        let frame = gtk::Overlay::new();
        let placeholder = gtk::Image::from_gicon(&app_icon);
        placeholder.set_pixel_size(64);
        placeholder.set_size_request(size, size * 9 / 16);
        frame.set_child(Some(&placeholder));
        frame.add_overlay(&picture);
        picture.set_visible(false);
        picture.connect_paintable_notify(|p| p.set_visible(true));
        body.append(&frame);
        button.set_child(Some(&body));
        let weak = w.downgrade();
        let addr = text(&c["address"]).to_owned();
        button.connect_clicked(move |_| {
            close(&weak);
            report(panels::focus(&addr))
        });
        strip.append(&button);
        preview(&button, &picture, text(&c["stableId"]));
        cards.push(button);
    }
    let cards = Rc::new(cards);
    let update = Rc::new({
        let cards = cards.clone();
        let idx = index.clone();
        move |next: usize| {
            idx.set(next);
            let visible = visible_range(next, len, slots);
            for (i, b) in cards.iter().enumerate() {
                b.set_visible(visible.contains(&i));
                if i == next {
                    b.add_css_class("selected")
                } else {
                    b.remove_css_class("selected")
                }
            }
        }
    });
    update(1);
    let next = gio::SimpleAction::new("next", None);
    let advance = update.clone();
    let idx = index.clone();
    next.connect_activate(move |_, _| advance((idx.get() + 1) % len));
    w.add_action(&next);
    let accept = Rc::new({
        let idx = index.clone();
        move || cards[idx.get()].emit_clicked()
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let enter = accept.clone();
    keys.connect_key_pressed(move |_, key, _, mods| {
        use gdk::Key;
        match key {
            Key::Left | Key::ISO_Left_Tab => update((index.get() + len - 1) % len),
            Key::Tab if mods.contains(gdk::ModifierType::SHIFT_MASK) => {
                update((index.get() + len - 1) % len)
            }
            Key::Tab | Key::Right => update((index.get() + 1) % len),
            Key::Return | Key::KP_Enter => enter(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    if held {
        let release = accept.clone();
        keys.connect_key_released(move |_, key, _, _| {
            if matches!(key, gdk::Key::Alt_L | gdk::Key::Alt_R) {
                release()
            }
        });
        // A quick tap may release Alt before this window receives keyboard focus.
        w.connect_is_active_notify(move |win| {
            if win.is_active() {
                let weak = win.downgrade();
                let accept = accept.clone();
                glib::timeout_add_local_once(Duration::from_millis(35), move || {
                    if let Some(w) = weak.upgrade()
                        && w.is_active()
                        && let Some(k) = gtk::prelude::WidgetExt::display(&w)
                            .default_seat()
                            .and_then(|s| s.keyboard())
                        && !k.modifier_state().contains(gdk::ModifierType::ALT_MASK)
                    {
                        accept()
                    }
                });
            }
        });
    }
    w.add_controller(keys);
    Ok(())
}

#[test]
fn selection_stays_visible() {
    assert_eq!(visible_range(1, 2, 3), 0..2);
    assert_eq!(visible_range(3, 6, 3), 2..5);
    assert_eq!(visible_range(5, 6, 3), 3..6);
}
