use super::*;
use gtk::Orientation::Vertical;

struct Stream {
    id: u64,
    name: String,
    icon: String,
    level: f64,
    muted: bool,
}
fn stream(input: &V) -> Option<Stream> {
    let props = &input["properties"];
    let name = [
        "application.name",
        "application.process.binary",
        "media.name",
    ]
    .iter()
    .map(|k| text(&props[*k]))
    .find(|v| !v.is_empty())
    .unwrap_or("Application");
    let value = input["volume"]
        .as_object()?
        .values()
        .filter_map(|v| v["value"].as_u64())
        .max()?;
    Some(Stream {
        id: input["index"].as_u64()?,
        name: name.to_string(),
        icon: text(&props["application.icon_name"]).to_owned(),
        level: (value as f64 * 100. / 65536.).round().min(100.),
        muted: input["mute"].as_bool().unwrap_or(false),
    })
}
fn streams() -> Result<Vec<Stream>> {
    let inputs: V = serde_json::from_str(&run(&["pactl", "-f", "json", "list", "sink-inputs"])?)?;
    Ok(list(&inputs).iter().filter_map(stream).collect())
}
fn control(
    id: Option<u64>,
    name: &str,
    level: f64,
    muted: bool,
    app: Option<gio::Icon>,
) -> gtk::Box {
    let b = gtk::Button::new();
    let display = |b: &gtk::Button, off: bool| {
        b.set_tooltip_text(Some(if off { "Unmute" } else { "Mute" }));
        b.set_icon_name(if off {
            "audio-volume-muted-symbolic"
        } else {
            "audio-volume-high-symbolic"
        });
    };
    display(&b, muted);
    let state = std::cell::Cell::new(muted);
    b.connect_clicked(move |button| {
        let off = !state.get();
        let result = match id {
            Some(i) => run(&[
                "pactl",
                "set-sink-input-mute",
                &i.to_string(),
                if off { "1" } else { "0" },
            ])
            .map(|_| ()),
            None => applets::mute(off),
        };
        match result {
            Ok(()) => {
                state.set(off);
                display(button, off)
            }
            Err(e) => notify(e),
        }
    });
    let scale = applets::scale(level, move |v| match id {
        Some(i) => run(&[
            "pactl",
            "set-sink-input-volume",
            &i.to_string(),
            &format!("{v}%"),
        ])
        .map(|_| ()),
        None => applets::set_volume(v),
    });
    let line = gtk::Box::new(Vertical, 0);
    line.add_css_class("mixer-track");
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    if let Some(icon) = app {
        header.append(&gtk::Image::from_gicon(&icon))
    }
    let label = gtk::Label::new(Some(name));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_single_line_mode(true);
    label.set_xalign(0.);
    label.set_hexpand(true);
    label.add_css_class("heading");
    header.append(&label);
    line.append(&header);
    line.append(&quick::level(&b, scale, name));
    line
}
pub fn show(page: &adw::PreferencesPage) {
    let g = group(page, "Volume mixer", "");
    if let Some((level, muted)) = applets::audio() {
        g.add(&control(None, "System volume", level, muted, None));
    }
    let tracks = gtk::Box::new(Vertical, 0);
    g.add(&tracks);
    let weak = tracks.downgrade();
    glib::spawn_future_local(async move {
        let mut previous = None;
        let apps = gio::AppInfo::all();
        loop {
            let Ok(result) = gio::spawn_blocking(streams).await else {
                return;
            };
            {
                let Some(tracks) = weak.upgrade() else { return };
                let Ok(inputs) = result else {
                    while let Some(child) = tracks.first_child() {
                        tracks.remove(&child)
                    }
                    tracks.append(&hint("App volume unavailable. Check pactl."));
                    return;
                };
                // Leave sliders intact while the user is dragging.
                let ids = inputs
                    .iter()
                    .map(|s| (s.id, s.name.clone()))
                    .collect::<Vec<_>>();
                if previous.as_ref() != Some(&ids) {
                    previous = Some(ids);
                    while let Some(child) = tracks.first_child() {
                        tracks.remove(&child)
                    }
                    if inputs.is_empty() {
                        tracks.append(&hint("Play audio to adjust app volumes."));
                    }
                    for s in inputs {
                        let icon = dock::identify(&s.name, &apps)
                            .and_then(|a| a.icon())
                            .unwrap_or_else(|| {
                                gio::ThemedIcon::new(if s.icon.is_empty() {
                                    "audio-x-generic-symbolic"
                                } else {
                                    &s.icon
                                })
                                .upcast()
                            });
                        tracks.append(&control(Some(s.id), &s.name, s.level, s.muted, Some(icon)));
                    }
                }
            }
            glib::timeout_future(Duration::from_secs(2)).await;
            if !weak.upgrade().is_some_and(|w| w.is_mapped()) {
                return;
            }
        }
    });
}
fn hint(s: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(s));
    label.add_css_class("dim-label");
    label.add_css_class("mixer-track");
    label.set_wrap(true);
    label
}
#[test]
fn reads_stream_levels() {
    let input = json!({"index":22,"mute":true,"volume":{"left":{"value":32768},"right":{"value":16384}},"properties":{"application.name":"Music"}});
    let s = stream(&input).unwrap();
    assert_eq!(
        (s.id, s.level, s.muted, s.name.as_str()),
        (22, 50., true, "Music")
    );
    assert!(stream(&json!({})).is_none());
}
