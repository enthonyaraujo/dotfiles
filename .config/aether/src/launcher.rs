use super::*;
use gtk::Orientation::{Horizontal, Vertical};

fn matches(key: &str, query: &str) -> bool {
    query.split_whitespace().all(|word| key.contains(word))
}

enum Item {
    App(gio::AppInfo),
    Theme(&'static str, String),
    Clip(String),
}
impl Item {
    fn title(&self) -> String {
        match self {
            Self::App(a) => a.display_name().into(),
            Self::Theme(_, title) => title.clone(),
            Self::Clip(line) => line
                .split_once('\t')
                .map_or(line.as_str(), |(_, s)| s)
                .to_owned(),
        }
    }
    fn set_image(&self, image: &gtk::Image) {
        let icon = match self {
            Self::App(a) => {
                if let Some(i) = a.icon() {
                    image.set_from_gicon(&i);
                    return;
                } else {
                    "application-x-executable-symbolic"
                }
            }
            Self::Theme(..) => "applications-graphics-symbolic",
            Self::Clip(_) => "edit-paste-symbolic",
        };
        image.set_icon_name(Some(icon))
    }
    fn activate(&self, row: &gtk::ListView) -> Result<()> {
        match self {
            Self::App(a) => Ok(a.launch(&[], Some(&row.display().app_launch_context()))?),
            Self::Theme(id, _) => menu::theme(id),
            Self::Clip(line) => menu::copy(line),
        }
    }
}
fn item_index(obj: &glib::Object) -> usize {
    *obj.downcast_ref::<glib::BoxedAnyObject>()
        .unwrap()
        .borrow::<usize>()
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
    // Keep only search keys and indices in the model. GTK binds widgets for visible rows.
    let data = std::rc::Rc::new(data);
    let names = data
        .iter()
        .map(|item| {
            match item {
                Item::App(a) => format!(
                    "{} {} {}",
                    a.display_name(),
                    a.name(),
                    a.id().unwrap_or_default().trim_end_matches(".desktop")
                ),
                _ => item.title(),
            }
            .to_lowercase()
        })
        .collect::<Vec<_>>();
    let model = gio::ListStore::new::<glib::BoxedAnyObject>();
    model.extend_from_slice(
        &(0..data.len())
            .map(glib::BoxedAnyObject::new)
            .collect::<Vec<_>>(),
    );
    let query = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let filter = gtk::CustomFilter::new({
        let query = query.clone();
        move |item| matches(&names[item_index(item)], &query.borrow())
    });
    let filtered = gtk::FilterListModel::new(Some(model), Some(filter.clone()));
    let selected = gtk::SingleSelection::new(Some(filtered));
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, obj| {
        let line = gtk::Box::new(Horizontal, 14);
        let image = gtk::Image::new();
        image.set_pixel_size(30);
        line.append(&image);
        line.append(
            &gtk::Label::builder()
                .xalign(0.)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build(),
        );
        obj.downcast_ref::<gtk::ListItem>()
            .unwrap()
            .set_child(Some(&line));
    });
    let entries = data.clone();
    factory.connect_bind(move |_, obj| {
        let row = obj.downcast_ref::<gtk::ListItem>().unwrap();
        let item = &entries[item_index(&row.item().unwrap())];
        let line = row.child().unwrap();
        let image = line.first_child().and_downcast::<gtk::Image>().unwrap();
        item.set_image(&image);
        line.last_child()
            .and_downcast::<gtk::Label>()
            .unwrap()
            .set_label(&item.title());
    });
    let list = gtk::ListView::new(Some(selected.clone()), Some(factory));
    list.set_single_click_activate(true);
    list.set_focusable(false);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&list)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    body.append(&scroll);
    let empty = gtk::Label::new(Some(empty_label));
    empty.set_visible(data.is_empty());
    empty.set_margin_bottom(24);
    body.append(&empty);
    let weak = w.downgrade();
    list.connect_activate(move |list, pos| {
        if let Some(item) = list.model().and_then(|m| m.item(pos)) {
            match data[item_index(&item)].activate(list) {
                Ok(()) => close(&weak),
                Err(e) => notify(e),
            }
        }
    });
    let selection = selected.clone();
    let adj = scroll.vadjustment();
    search.connect_changed(move |s| {
        *query.borrow_mut() = s.text().to_lowercase();
        filter.changed(gtk::FilterChange::Different);
        empty.set_visible(selection.n_items() == 0);
        selection.set_selected(0);
        adj.set_value(0.);
    });
    let selection = selected.clone();
    let rows = list.clone();
    search.connect_activate(move |_| {
        if selection.selected() != gtk::INVALID_LIST_POSITION {
            rows.emit_by_name::<()>("activate", &[&selection.selected()]);
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = w.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        let pos = match key {
            gdk::Key::Escape => {
                close(&weak);
                return glib::Propagation::Stop;
            }
            gdk::Key::Up => selected.selected().saturating_sub(1),
            gdk::Key::Down => selected.selected().saturating_add(1),
            _ => return glib::Propagation::Proceed,
        };
        if pos < selected.n_items() {
            selected.set_selected(pos);
            list.scroll_to(pos, gtk::ListScrollFlags::NONE, None);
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

#[test]
#[ignore = "Requires a GTK session"]
fn filtered_selection_tracks_original_item() -> Result<()> {
    gtk::test_synced(|| {
        adw::init()?;
        let w = Win::builder().build();
        show(&w, "themes")?;
        let search = w
            .content()
            .unwrap()
            .first_child()
            .and_downcast::<gtk::SearchEntry>()
            .unwrap();
        let list = search
            .next_sibling()
            .and_downcast::<gtk::ScrolledWindow>()
            .unwrap()
            .child()
            .and_downcast::<gtk::ListView>()
            .unwrap();
        let model = list.model().and_downcast::<gtk::SingleSelection>().unwrap();
        let total = model.n_items();
        search.set_text("nothing-matches-this");
        assert!(model.selected_item().is_none());
        search.set_text("mocha");
        assert_eq!(model.n_items(), 1);
        let item = model.selected_item().unwrap();
        assert!(
            items("themes")?[item_index(&item)]
                .title()
                .contains("Mocha")
        );
        search.set_text("");
        assert_eq!(model.n_items(), total);
        assert_eq!(model.selected(), 0);
        w.close();
        Ok(())
    })
}
