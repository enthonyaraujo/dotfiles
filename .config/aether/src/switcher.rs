use super::*;
use gtk::Orientation::{Horizontal, Vertical};
use std::{cell::Cell, rc::Rc};

fn visible_range(index: usize, len: usize, width: usize) -> std::ops::Range<usize> {
    let start = index
        .saturating_sub(width / 2)
        .min(len.saturating_sub(width));
    start..(start + width).min(len)
}

fn preview(image: &gtk::Picture, id: &str) {
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return;
    }
    let image = image.downgrade();
    let id = id.to_owned();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || {
            Command::new("timeout")
                .args(["2", "grim", "-T", &id, "-s", "0.28", "-t", "jpeg", "-"])
                .output()
        })
        .await;
        if let Ok(Ok(out)) = result
            && out.status.success()
            && let Some(image) = image.upgrade()
            && let Ok(texture) = gdk::Texture::from_bytes(&glib::Bytes::from_owned(out.stdout))
        {
            image.set_paintable(Some(&texture));
        }
    });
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
        cards.push((
            button,
            picture,
            text(&c["stableId"]).to_owned(),
            Cell::new(false),
        ));
    }
    let cards = Rc::new(cards);
    let update = Rc::new({
        let cards = cards.clone();
        let idx = index.clone();
        move |next: usize| {
            idx.set(next);
            let visible = visible_range(next, len, slots);
            for (i, (b, image, id, requested)) in cards.iter().enumerate() {
                b.set_visible(visible.contains(&i));
                if i == next {
                    b.add_css_class("selected")
                } else {
                    b.remove_css_class("selected")
                }
                if visible.contains(&i) && !requested.replace(true) {
                    preview(image, id)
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
        move || cards[idx.get()].0.emit_clicked()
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
