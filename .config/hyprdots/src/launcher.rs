use super::*;
use gtk::Orientation::{Horizontal, Vertical};

fn matches(key: &str, query: &str) -> bool {
    query.split_whitespace().all(|word| key.contains(word))
}

enum Item {
    App(gio::AppInfo),
    Window(String, String),
    Theme(&'static str, String),
    Clip(String),
}
impl Item {
    fn title(&self) -> String {
        match self {
            Self::App(a) => a.display_name().into(),
            Self::Window(_, title) | Self::Theme(_, title) => title.clone(),
            Self::Clip(line) => line
                .split_once('\t')
                .map_or(line.as_str(), |(_, s)| s)
                .to_owned(),
        }
    }
    fn image(&self) -> gtk::Image {
        let icon = match self {
            Self::App(a) => {
                if let Some(i) = a.icon() {
                    return gtk::Image::from_gicon(&i);
                } else {
                    "application-x-executable-symbolic"
                }
            }
            Self::Window(..) => "focus-windows-symbolic",
            Self::Theme(..) => "applications-graphics-symbolic",
            Self::Clip(_) => "edit-paste-symbolic",
        };
        gtk::Image::from_icon_name(icon)
    }
    fn activate(&self, row: &gtk::ListBoxRow) -> Result<()> {
        match self {
            Self::App(a) => Ok(a.launch(&[], Some(&row.display().app_launch_context()))?),
            Self::Window(addr, _) => panels::focus(addr),
            Self::Theme(id, _) => menu::theme(id),
            Self::Clip(line) => menu::copy(line),
        }
    }
}
fn items(mode: &str) -> Result<Vec<Item>> {
    Ok(match mode {
        "themes" => {
            let current = menu::mode();
            menu::THEMES
                .into_iter()
                .map(|(id, title)| {
                    Item::Theme(
                        id,
                        format!("{}{}", title, if id == current { "   ✓" } else { "" }),
                    )
                })
                .collect()
        }
        "clipboard" => menu::entries()?.into_iter().map(Item::Clip).collect(),
        "switcher" => {
            let clients = query("clients")?;
            let mut windows = list(&clients)
                .iter()
                .filter(|c| {
                    c["mapped"] == true
                        && c["hidden"] != true
                        && panels::address(text(&c["address"]))
                        && c["class"] != "io.hyprdots.Dock"
                })
                .collect::<Vec<_>>();
            windows.sort_by_key(|c| c["focusHistoryID"].as_u64().unwrap_or(u64::MAX));
            windows
                .into_iter()
                .map(|c| {
                    Item::Window(
                        text(&c["address"]).into(),
                        format!("{}  ·  {}", text(&c["class"]), text(&c["title"])),
                    )
                })
                .collect()
        }
        _ => {
            let mut apps = gio::AppInfo::all();
            apps.retain(|a| a.should_show());
            apps.sort_by_cached_key(|a| a.display_name().to_lowercase());
            apps.into_iter().map(Item::App).collect()
        }
    })
}
pub fn show(w: &Win, mode: &str) -> Result<()> {
    let data = items(mode)?;
    let (placeholder, empty_label) = match mode {
        "clipboard" => ("Search clipboard…", "No clipboard items"),
        "themes" => ("Choose a theme…", "No matching themes"),
        "switcher" => ("Switch windows…", "No matching windows"),
        _ => ("Search applications…", "No matching applications"),
    };

    w.set_default_size(520, if mode == "themes" { 350 } else { 565 });
    w.add_css_class("launcher");
    let body = gtk::Box::new(Vertical, 12);
    body.add_css_class("app-picker");
    let search = gtk::SearchEntry::builder()
        .placeholder_text(placeholder)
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
    let empty = gtk::Label::new(Some(empty_label));
    empty.set_margin_top(35);
    list.set_placeholder(Some(&empty));
    let mut names = Vec::new();
    for item in &data {
        let title = item.title();
        let key = match item {
            Item::App(a) => format!(
                "{} {} {}",
                title,
                a.name(),
                a.id().unwrap_or_default().trim_end_matches(".desktop")
            ),
            _ => title.clone(),
        };
        names.push(key.to_lowercase());
        let line = gtk::Box::new(Horizontal, 14);
        let image = item.image();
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
    list.connect_row_activated(
        move |_, row| match data[row.index() as usize].activate(row) {
            Ok(()) => close(&weak),
            Err(e) => notify(e),
        },
    );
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
    list.select_row(
        list.row_at_index(if mode == "switcher" && count > 1 {
            1
        } else {
            0
        })
        .as_ref(),
    );
    if mode == "switcher" {
        let next = gio::SimpleAction::new("next", None);
        let rows = list.clone();
        next.connect_activate(move |_, _| {
            if let Some(r) = rows.selected_row() {
                for i in 1..=count {
                    if let Some(n) = rows.row_at_index((r.index() + i) % count)
                        && n.is_child_visible()
                    {
                        rows.select_row(Some(&n));
                        if let Some(p) = n.compute_bounds(&rows) {
                            let a = rows.adjustment();
                            if let Some(a) = a {
                                a.clamp_page(p.y() as f64, (p.y() + p.height()) as f64)
                            }
                        }
                        break;
                    }
                }
            }
        });
        w.add_action(&next);
    }
    let rows = list.clone();
    search.connect_activate(move |_| {
        if let Some(r) = rows.selected_row() {
            r.activate();
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = w.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        let step = match key {
            gdk::Key::Escape => {
                close(&weak);
                return glib::Propagation::Stop;
            }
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
    Ok(())
}

#[test]
fn search_words() {
    assert!(matches("visual studio code", "code vis"));
    assert!(!matches("visual studio code", "code other"));
    assert!(matches("firefox", ""));
}

#[test]
fn picker_data() {
    let clip = Item::Clip("42\tTest message".into());
    assert_eq!(clip.title(), "Test message");
    let themes = items("themes").unwrap();
    assert_eq!(themes.len(), 5);
    assert_eq!(
        themes.iter().filter(|i| i.title().ends_with('✓')).count(),
        1
    );
}

#[test]
#[ignore = "Requires a GTK session"]
fn escape_while_searching() -> Result<()> {
    gtk::test_synced(check_escape)
}
#[cfg(test)]
fn check_escape() -> Result<()> {
    adw::init()?;
    let w = Win::builder().build();
    show(&w, "launcher")?;
    let search = w
        .content()
        .unwrap()
        .first_child()
        .unwrap()
        .downcast::<gtk::SearchEntry>()
        .unwrap();
    search.set_text("test");
    let closed = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = closed.clone();
    w.connect_close_request(move |_| {
        flag.set(true);
        glib::Propagation::Proceed
    });
    w.present();
    let keys = w
        .observe_controllers()
        .iter::<glib::Object>()
        .filter_map(|v| v.ok()?.downcast::<gtk::EventControllerKey>().ok())
        .find(|c| c.propagation_phase() == gtk::PropagationPhase::Capture)
        .unwrap();
    assert!(keys.emit_by_name::<bool>(
        "key-pressed",
        &[&gdk::Key::Escape, &0u32, &gdk::ModifierType::empty()]
    ));
    assert!(closed.get());
    Ok(())
}
