use super::*;
use gtk::Orientation::{Horizontal, Vertical};
pub fn render(w: &Win, mode: &str) -> Result<()> {
    let (title, width, height) = match mode {
        "overview" => ("Workspaces", 950, 580),
        "quick" => ("Quick Settings", 410, 532),
        "calendar" => ("Calendar", 430, 620),
        "power" => ("Power", 390, 380),
        "wifi" => ("Wi-Fi", 410, 510),
        "bluetooth" => ("Bluetooth", 400, 470),
        "session" => ("System", 380, 470),
        "volume" => ("Sound", 410, 450),
        "wallpaper" => ("Wallpaper", 800, 520),
        _ => bail!("Unknown panel"),
    };
    w.set_default_size(width, height);
    w.set_size_request(320, 230);
    let view = adw::ToolbarView::new();
    let head = adw::HeaderBar::new();
    head.set_title_widget(Some(&adw::WindowTitle::new(title, "")));
    view.add_top_bar(&head);
    w.set_content(Some(&view));
    let weak = w.downgrade();
    head.pack_end(&icon("view-refresh-symbolic", "Refresh", move || {
        refresh(&weak);
        Ok(())
    }));
    if mode == "overview" {
        return overview(w, &head, &view);
    }
    let page = adw::PreferencesPage::new();
    view.set_content(Some(&page));
    if mode == "quick" {
        let weak = w.downgrade();
        head.pack_start(&icon("emblem-system-symbolic", "All settings", move || {
            launch(&["settings"])?;
            close(&weak);
            Ok(())
        }));
        let g = group(&page, "", "");
        applets::volume(&g);
        applets::brightness(&g);
        let grid = gtk::Grid::builder()
            .column_spacing(10)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();
        for (i, (label, ico, command)) in [
            ("Wi-Fi", "network-wireless-symbolic", "wifi"),
            ("Bluetooth", "bluetooth-active-symbolic", "bluetooth"),
            ("Audio", "audio-volume-high-symbolic", "volume"),
            ("Battery", "battery-good-symbolic", "power"),
        ]
        .into_iter()
        .enumerate()
        {
            let weak = w.downgrade();
            let b = button("", move || {
                launch(&[command])?;
                close(&weak);
                Ok(())
            });
            b.set_child(Some(
                &adw::ButtonContent::builder()
                    .label(label)
                    .icon_name(ico)
                    .build(),
            ));
            b.set_height_request(46);
            grid.attach(&b, i as i32 % 2, i as i32 / 2, 1, 1);
        }
        group(&page, "", "").add(&grid);
        let g = group(&page, "", "");
        applets::profiles(&g);
        applets::dnd(&g);
    } else if let Err(e) = applets::show(w, &page, mode) {
        row(&group(&page, "Unavailable", ""), title, &e.to_string());
    }
    Ok(())
}
pub fn address(s: &str) -> bool {
    s.strip_prefix("0x")
        .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_hexdigit()))
}
pub fn focus(addr: &str) -> Result<()> {
    ensure!(address(addr), "Invalid address");
    dispatch(&format!("focus({{window=\"address:{addr}\"}})"))
}
fn transfer(addr: &str, wid: i64) -> Result<()> {
    ensure!(address(addr) && wid > 0, "Invalid move");
    dispatch(&format!(
        "window.move({{window=\"address:{addr}\",workspace={wid},follow=false}})"
    ))
}
fn window_row(w: &Win, c: &V, n: usize) -> gtk::Box {
    let line = gtk::Box::new(Horizontal, 4);
    let addr = text(&c["address"]).to_owned();
    let a = addr.clone();
    let weak = w.downgrade();
    let b = button("", move || {
        focus(&a)?;
        close(&weak);
        Ok(())
    });
    b.add_css_class("flat");
    b.set_hexpand(true);
    let title = c["title"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(text(&c["class"]));
    b.set_tooltip_text(Some(title));
    b.set_child(Some(
        &gtk::Label::builder()
            .label(format!("{n}   {title}"))
            .max_width_chars(17)
            .xalign(0.)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build(),
    ));
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .content(&gdk::ContentProvider::for_value(&addr.to_value()))
        .build();
    b.add_controller(source);
    line.append(&b);
    let actions = gtk::Box::new(Vertical, 4);
    let pop = gtk::Popover::builder().child(&actions).build();
    let menu = gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text("Window actions")
        .popover(&pop)
        .build();
    menu.add_css_class("flat");
    for (label, op) in [
        (
            if c["floating"] == true {
                "Tile"
            } else {
                "Float"
            },
            "float",
        ),
        (if c["pinned"] == true { "Unpin" } else { "Pin" }, "pin"),
        ("Close window", "close"),
    ] {
        if op == "pin" && c["floating"] != true {
            continue;
        }
        let a = addr.clone();
        let weak = w.downgrade();
        actions.append(&button(label, move || {
            dispatch(&format!("window.{op}({{window=\"address:{a}\"}})"))?;
            close(&weak);
            Ok(())
        }));
    }
    let dest = gtk::SpinButton::with_range(1., 99., 1.);
    dest.set_value(c["workspace"]["id"].as_f64().unwrap_or(1.));
    actions.append(&dest);
    let weak = w.downgrade();
    actions.append(&button("Move to workspace", move || {
        transfer(&addr, dest.value_as_int() as i64)?;
        refresh(&weak);
        Ok(())
    }));
    line.append(&menu);
    line
}
fn diagram(clients: &[&V], monitors: &V) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .height_request(115)
        .width_request(210)
        .build();
    let mut rects = vec![];
    for c in clients {
        let Some(m) = list(monitors).iter().find(|m| m["id"] == c["monitor"]) else {
            continue;
        };
        let val = |v: &V| v.as_f64().unwrap_or_default();
        let scale = val(&m["scale"]);
        let x = scale / val(&m["width"]);
        let y = scale / val(&m["height"]);
        rects.push((
            (val(&c["at"][0]) - val(&m["x"])) * x,
            (val(&c["at"][1]) - val(&m["y"])) * y,
            val(&c["size"][0]) * x,
            val(&c["size"][1]) * y,
        ));
    }
    area.set_draw_func(move |area, cr, width, height| {
        let color = area.color();
        let (r, g, b) = (
            color.red() as f64,
            color.green() as f64,
            color.blue() as f64,
        );
        let (w, h) = (width as f64, height as f64);
        cr.set_source_rgba(r, g, b, 0.08);
        let _ = cr.paint();
        cr.set_font_size(13.);
        for (i, (x, y, dx, dy)) in rects.iter().enumerate() {
            cr.rectangle(x * w + 1., y * h + 1., dx * w - 2., dy * h - 2.);
            cr.set_source_rgba(r, g, b, 0.17);
            let _ = cr.fill_preserve();
            cr.set_source_rgb(r, g, b);
            cr.set_line_width(1.);
            let _ = cr.stroke();
            cr.move_to((x + dx / 2.) * w - 4., (y + dy / 2.) * h + 5.);
            let _ = cr.show_text(&(i + 1).to_string());
        }
    });
    area
}
fn overview(w: &Win, head: &adw::HeaderBar, view: &adw::ToolbarView) -> Result<()> {
    let weak = w.downgrade();
    head.pack_start(&button("Applications", move || {
        spawn(&["rofi", "-show", "drun"])?;
        close(&weak);
        Ok(())
    }));
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Find a window")
        .width_chars(16)
        .build();
    head.set_title_widget(Some(&search));
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    view.set_content(Some(&scroll));
    view.add_bottom_bar(
        &gtk::Label::builder()
            .label("Drag a window title to another workspace or use its menu.")
            .wrap(true)
            .margin_bottom(16)
            .build(),
    );
    let monitors = query("monitors")?;
    let clients = list(&query("clients")?)
        .iter()
        .filter(|c| {
            c["mapped"] == true
                && c["workspace"]["id"].as_i64().unwrap_or_default() > 0
                && c["class"] != "io.hyprdots.Overview"
                && address(text(&c["address"]))
        })
        .cloned()
        .collect::<Vec<_>>();
    let active = query("activeworkspace")?["id"].clone();
    let mut ids = list(&query("workspaces")?)
        .iter()
        .filter_map(|v| v["id"].as_i64())
        .filter(|i| *i > 0)
        .collect::<Vec<_>>();
    ids.sort_unstable();
    let new = (1..).find(|i| !ids.contains(i)).unwrap();
    ids.push(new);
    let weak = w.downgrade();
    let first = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
    let selected = first.clone();
    let parent = w.downgrade();
    search.connect_activate(move |_| {
        if let Some(a) = selected.borrow().as_ref() {
            report(focus(a));
            close(&parent)
        }
    });
    let draw = move |s: &gtk::SearchEntry| {
        let Some(w) = weak.upgrade() else { return };
        let q = s.text().to_lowercase();
        first.take();
        let grid = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .min_children_per_line(1)
            .max_children_per_line(3)
            .row_spacing(10)
            .column_spacing(10)
            .margin_start(16)
            .margin_end(16)
            .margin_bottom(16)
            .margin_top(10)
            .valign(gtk::Align::Start)
            .build();
        for &id in &ids {
            let windows = clients
                .iter()
                .filter(|c| {
                    c["workspace"]["id"] == id
                        && ["class", "title"]
                            .iter()
                            .any(|k| text(&c[k]).to_lowercase().contains(&q))
                })
                .collect::<Vec<_>>();
            if !q.is_empty() && windows.is_empty() && id != new {
                continue;
            }
            let card = gtk::Box::new(Vertical, 5);
            card.add_css_class("card");
            let weak = w.downgrade();
            let label = if id == new {
                format!("+ New workspace {id}")
            } else {
                format!("Workspace {id}")
            };
            let title = button(&label, move || {
                dispatch(&format!("focus({{workspace={id}}})"))?;
                close(&weak);
                Ok(())
            });
            title.add_css_class(if active == id {
                "suggested-action"
            } else {
                "flat"
            });
            card.append(&title);
            card.append(&diagram(&windows, &monitors));
            for (i, c) in windows.iter().enumerate() {
                first
                    .borrow_mut()
                    .get_or_insert_with(|| text(&c["address"]).into());
                card.append(&window_row(&w, c, i + 1));
            }
            let drop = gtk::DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
            let allowed = clients
                .iter()
                .map(|c| text(&c["address"]).to_string())
                .collect::<Vec<_>>();
            let weak = w.downgrade();
            drop.connect_drop(move |_, v, _, _| {
                if let Ok(addr) = v.get::<String>()
                    && allowed.contains(&addr)
                {
                    report(transfer(&addr, id));
                    let weak = weak.clone();
                    glib::idle_add_local_once(move || refresh(&weak));
                    return true;
                }
                false
            });
            card.add_controller(drop);
            grid.insert(&card, -1);
        }
        scroll.set_child(Some(&grid));
    };
    draw(&search);
    search.connect_search_changed(draw);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_hyprland_addresses() {
        assert!(address("0xab09"));
        for s in ["0x", "0x11\"})", "hello", "0x-1"] {
            assert!(!address(s));
        }
    }
}
