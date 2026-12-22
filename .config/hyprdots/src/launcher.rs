use super::*;
use gtk::Orientation::{Horizontal, Vertical};

fn matches(key: &str, query: &str) -> bool {
    query.split_whitespace().all(|word| key.contains(word))
}

pub fn show(w: &Win) {
    w.set_default_size(520, 565);
    w.add_css_class("launcher");
    let body = gtk::Box::new(Vertical, 12);
    body.add_css_class("app-picker");
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search applications…")
        .build();
    body.append(&search);
    let list = gtk::ListBox::new();
    list.set_focusable(false);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&list)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    body.append(&scroll);
    let empty = gtk::Label::new(Some("No matching applications"));
    empty.set_margin_top(35);
    list.set_placeholder(Some(&empty));
    let mut apps = gio::AppInfo::all();
    apps.retain(|a| a.should_show());
    apps.sort_by_cached_key(|a| a.display_name().to_lowercase());
    let mut names = Vec::new();
    for app in &apps {
        let title = app.display_name();
        names.push(
            format!(
                "{} {} {}",
                title,
                app.name(),
                app.id().unwrap_or_default().trim_end_matches(".desktop")
            )
            .to_lowercase(),
        );
        let line = gtk::Box::new(Horizontal, 14);
        let image = app.icon().map_or_else(
            || gtk::Image::from_icon_name("application-x-executable-symbolic"),
            |i| gtk::Image::from_gicon(&i),
        );
        image.set_pixel_size(30);
        line.append(&image);
        let label = gtk::Label::builder()
            .label(title)
            .xalign(0.)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        line.append(&label);
        list.append(&line);
    }
    let weak = w.downgrade();
    list.connect_row_activated(move |_, row| {
        let context = row.display().app_launch_context();
        match apps[row.index() as usize].launch(&[], Some(&context)) {
            Ok(()) => close(&weak),
            Err(e) => notify(e),
        }
    });
    let rows = list.clone();
    let names = std::rc::Rc::new(names);
    let count = names.len() as i32;
    let adj = scroll.vadjustment();
    let reset = adj.clone();
    search.connect_changed(move |s| {
        let q = s.text().to_lowercase();
        let keys = names.clone();
        rows.set_filter_func(move |r| matches(&keys[r.index() as usize], &q));
        rows.unselect_all();
        if let Some(first) = (0..count)
            .filter_map(|i| rows.row_at_index(i))
            .find(|r| r.is_child_visible())
        {
            rows.select_row(Some(&first));
        }
        reset.set_value(0.);
    });
    list.select_row(list.row_at_index(0).as_ref());
    let rows = list.clone();
    search.connect_activate(move |_| {
        if let Some(r) = rows.selected_row() {
            r.activate();
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| {
        let step = match key {
            gdk::Key::Up => -1,
            gdk::Key::Down => 1,
            _ => return glib::Propagation::Proceed,
        };
        if let Some(current) = list.selected_row() {
            let mut index = current.index() + step;
            while (0..count).contains(&index) {
                let Some(row) = list.row_at_index(index) else {
                    break;
                };
                if row.is_child_visible() {
                    list.select_row(Some(&row));
                    let Some(pos) = row.compute_bounds(&list) else {
                        break;
                    };
                    adj.clamp_page(pos.y() as f64, (pos.y() + pos.height()) as f64);
                    break;
                }
                index += step;
            }
        }
        glib::Propagation::Stop
    });
    w.add_controller(keys);
    w.set_content(Some(&body));
    search.grab_focus();
}

#[test]
fn search_words() {
    assert!(matches("visual studio code", "code vis"));
    assert!(!matches("visual studio code", "code other"));
    assert!(matches("firefox", ""));
}
