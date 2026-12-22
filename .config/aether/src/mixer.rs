use super::*;
use gtk::Orientation::Vertical;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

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
struct Track {
    widget: gtk::Box,
    sync: Box<dyn Fn(f64, bool)>,
    name: String,
}
fn control(id: Option<u64>, name: &str, level: f64, muted: bool, app: Option<gio::Icon>) -> Track {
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
    let current = Rc::new(Cell::new(muted));
    let state = current.clone();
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
    let (scale, update) = applets::synced_scale(level, move |v| match id {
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
    Track {
        widget: line,
        name: name.into(),
        sync: Box::new(move |vol, off| {
            update(vol);
            if current.replace(off) != off {
                display(&b, off)
            }
        }),
    }
}

fn relevant(event: &str) -> bool {
    event.contains(" on sink-input #")
        || event.contains(" on sink #")
        || event.contains(" on server #")
}
fn subscribe() -> Result<gio::Subprocess> {
    let launcher = gio::SubprocessLauncher::new(gio::SubprocessFlags::STDOUT_PIPE);
    launcher.setenv("LC_ALL", "C", true);
    Ok(launcher.spawn(&["pactl".as_ref(), "subscribe".as_ref()])?)
}

struct Mixer {
    container: glib::WeakRef<gtk::Box>,
    tracks: RefCell<BTreeMap<Option<u64>, Track>>,
    apps: std::cell::OnceCell<Vec<gio::AppInfo>>,
    status: gtk::Label,
    running: Cell<bool>,
    dirty: Cell<bool>,
}
impl Mixer {
    fn request(self: &Rc<Self>) {
        self.dirty.set(true);
        if self.running.replace(true) {
            return;
        }
        let mixer = self.clone();
        glib::spawn_future_local(async move {
            while mixer.dirty.replace(false) {
                let volume = gio::spawn_blocking(applets::audio);
                let inputs = gio::spawn_blocking(streams);
                let volume = volume.await.ok().flatten();
                let inputs = inputs
                    .await
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("Audio query failed")));
                let Some(container) = mixer.container.upgrade() else {
                    break;
                };
                mixer.render(&container, volume, inputs);
                // Merge bursts from dragging sliders without polling while idle.
                glib::timeout_future(Duration::from_millis(85)).await;
            }
            mixer.running.set(false);
        });
    }
    fn render(
        &self,
        container: &gtk::Box,
        volume: Option<(f64, bool)>,
        inputs: Result<Vec<Stream>>,
    ) {
        let mut tracks = self.tracks.borrow_mut();
        let mut active = Vec::new();
        let message = match &inputs {
            Err(_) => "App volume unavailable. Check pactl.",
            Ok(v) if v.is_empty() => "Play audio to adjust app volumes.",
            _ => "",
        };
        self.status.set_label(message);
        self.status.set_visible(!message.is_empty());
        let master = volume.map(|(level, muted)| {
            (
                None,
                Stream {
                    id: 0,
                    name: "System volume".into(),
                    icon: String::new(),
                    level,
                    muted,
                },
            )
        });
        let inputs = inputs
            .unwrap_or_default()
            .into_iter()
            .map(|s| (Some(s.id), s));
        for (id, s) in master.into_iter().chain(inputs) {
            active.push(id);
            if let Some(track) = tracks.get(&id)
                && track.name == s.name
            {
                (track.sync)(s.level, s.muted);
                continue;
            }
            let icon = id.map(|_| {
                dock::identify(&s.name, self.apps.get_or_init(gio::AppInfo::all))
                    .and_then(|a| a.icon())
                    .unwrap_or_else(|| {
                        gio::ThemedIcon::new(if s.icon.is_empty() {
                            "audio-x-generic-symbolic"
                        } else {
                            &s.icon
                        })
                        .upcast()
                    })
            });
            let track = control(id, &s.name, s.level, s.muted, icon);
            if id.is_none() {
                container.prepend(&track.widget)
            } else {
                container.append(&track.widget)
            }
            if let Some(old) = tracks.insert(id, track) {
                container.remove(&old.widget)
            }
        }
        tracks.retain(|id, t| {
            if active.contains(id) {
                true
            } else {
                container.remove(&t.widget);
                false
            }
        });
    }
}
pub fn show(page: &adw::PreferencesPage) {
    let g = group(page, "Volume mixer", "");
    let tracks = gtk::Box::new(Vertical, 0);
    let status = hint("Loading…");
    tracks.append(&status);
    let mixer = Rc::new(Mixer {
        container: tracks.downgrade(),
        tracks: RefCell::default(),
        apps: Default::default(),
        status,
        running: Cell::new(false),
        dirty: Cell::new(false),
    });
    let subscription = Rc::new(RefCell::new(None::<gio::Subprocess>));
    let active = subscription.clone();
    tracks.connect_map(move |_| {
        let process = subscribe();
        mixer.request();
        let Ok(process) = process else { return };
        let Some(stdout) = process.stdout_pipe() else {
            process.force_exit();
            return;
        };
        let input = gio::DataInputStream::new(&stdout);
        active.replace(Some(process));
        let weak = Rc::downgrade(&mixer);
        glib::spawn_future_local(async move {
            while let Ok(Some(line)) = input.read_line_future(glib::Priority::DEFAULT).await {
                let Some(m) = weak.upgrade() else { break };
                if relevant(&String::from_utf8_lossy(&line)) {
                    m.request()
                }
            }
        });
    });
    tracks.connect_unmap(move |_| {
        if let Some(p) = subscription.take()
            && p.identifier().is_some()
        {
            p.force_exit()
        }
    });
    // Quick Settings already has a mapped parent. Adding the child can
    // synchronously emit map, so both handlers must be registered first.
    g.add(&tracks);
}
#[test]
fn mixer_event_filter() {
    assert!(relevant("Event 'change' on sink-input #24"));
    assert!(relevant("Event 'new' on sink #2"));
    assert!(!relevant("Event 'new' on client #1"));
    assert!(!relevant("Event 'change' on source #1"));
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

#[test]
#[ignore = "Requires a GTK session"]
fn server_updates_do_not_write_back() {
    gtk::test_synced(|| {
        let writes = Rc::new(Cell::new(0));
        let count = writes.clone();
        let (slider, sync) = applets::synced_scale(10., move |level| {
            count.set(level);
            Ok(())
        });
        sync(50.);
        assert_eq!(slider.value(), 50.);
        let wait = || {
            glib::MainContext::default().block_on(glib::timeout_future(Duration::from_millis(110)))
        };
        wait();
        assert_eq!(writes.get(), 0);
        slider.set_value(70.);
        sync(20.);
        wait();
        assert_eq!(writes.get(), 70);
        assert_eq!(slider.value(), 70.);
    });
}
