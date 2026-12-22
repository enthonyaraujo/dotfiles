use super::*;

const MODS: [(u64, &str); 4] = [(64, "Super"), (4, "Ctrl"), (8, "Alt"), (1, "Shift")];
fn chord(mask: u64, key: &str) -> String {
    let mut parts = Vec::new();
    for (bit, label) in MODS {
        if mask & bit != 0 {
            parts.push(label)
        }
    }
    parts.push(key);
    parts.join(" + ")
}
fn current(b: &V) -> String {
    chord(b["modmask"].as_u64().unwrap_or(0), text(&b["key"]))
}
pub fn valid(id: &str, v: &V) -> bool {
    id[5..]
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || " -".contains(c))
        && text(v).split_once('|').is_some_and(|(base, value)| {
            [base, value].iter().all(|part| {
                let mut tokens = part.rsplit(" + ");
                let key = tokens.next().unwrap_or_default();
                !key.is_empty()
                    && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && tokens.all(|s| MODS.iter().any(|(_, m)| s == *m))
            })
        })
}
fn conflict<'a>(binds: &'a V, value: &str) -> Option<&'a str> {
    list(binds)
        .iter()
        .find(|b| current(b).eq_ignore_ascii_case(value))
        .map(|b| text(&b["description"]))
}
pub fn attach(w: &Win, r: &adw::ActionRow, title: &str, b: &V, index: usize) {
    let key = text(&b["key"]);
    if key.starts_with("mouse") || key.is_empty() {
        return;
    }
    let id = format!("bind:{title}-{index}");
    let value = current(b);
    let weak = w.downgrade();
    r.add_suffix(&gtk::Image::from_icon_name("document-edit-symbolic"));
    r.set_activatable(true);
    r.connect_activated(move |r| {
        let Some(w) = weak.upgrade() else { return };
        let saved = match config::read() {
            Ok(p) => p,
            Err(e) => {
                notify(e);
                return;
            }
        };
        let base = text(&saved.get(&id).cloned().unwrap_or_default())
            .split_once('|')
            .map_or_else(|| value.clone(), |(s, _)| s.to_owned());
        let d = adw::AlertDialog::builder()
            .heading(r.title())
            .body("Select modifiers, then press a single key in the field.")
            .close_response("cancel")
            .build();
        let col = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let buttons = MODS.map(|(_, label)| {
            let b = gtk::ToggleButton::with_label(label);
            b.set_active(value.split(" + ").any(|v| v == label));
            line.append(&b);
            b
        });
        col.append(&line);
        let entry = gtk::Entry::new();
        entry.set_text(value.rsplit(" + ").next().unwrap_or_default());
        entry.set_editable(false);
        entry.set_tooltip_text(Some("Press a key here"));
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let field = entry.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            if let Some(name) = key.name()
                && let Some(field) = field.upgrade()
                && !["Shift_", "Control_", "Alt_", "Super_", "Meta_"]
                    .iter()
                    .any(|p| name.starts_with(p))
            {
                field.set_text(&name);
            }
            glib::Propagation::Stop
        });
        entry.add_controller(keys);
        col.append(&entry);
        d.set_extra_child(Some(&col));
        d.add_response("cancel", "Cancel");
        d.add_response("reset", "Reset");
        d.add_response("save", "Save");
        d.set_response_enabled("reset", saved.contains_key(&id));
        d.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        let weak = w.downgrade();
        let id = id.clone();
        let value = value.clone();
        let field = entry.clone();
        d.connect_response(None, move |_, response| {
            if response == "cancel" {
                return;
            }
            report((|| {
                let mask = buttons
                    .iter()
                    .zip(MODS)
                    .filter(|(b, _)| b.is_active())
                    .map(|(_, (bit, _))| bit)
                    .sum();
                let key = entry.text();
                let next = if response == "reset" {
                    base.clone()
                } else {
                    chord(mask, &key)
                };
                if next.eq_ignore_ascii_case(&value) {
                    return Ok(());
                }
                ensure!(
                    response == "reset"
                        || (!key.starts_with("Super_") && (mask & 76 != 0 || key.len() > 1)),
                    "Use Super, Ctrl or Alt with a letter or number."
                );
                let live = query("binds")?;
                if let Some(other) = conflict(&live, &next) {
                    bail!("{next} is already assigned to {other}")
                }
                let pref = if next == base {
                    V::Null
                } else {
                    json!(format!("{base}|{next}"))
                };
                config::apply(&[(&id, pref)])?;
                if let Some(w) = weak.upgrade() {
                    settings::show(&w, "shortcuts")?;
                }
                Ok(())
            })())
        });
        d.present(Some(&w));
        field.grab_focus();
    });
}

#[test]
fn conflicts() {
    assert_eq!(
        conflict(
            &json!([{"description":"Terminal","key":"Q","modmask":64}]),
            "Super + q"
        ),
        Some("Terminal")
    );
    assert!(valid(
        "bind:Open applications-1",
        &json!("Super + Super_L|Ctrl + space")
    ));
    assert!(!valid("bind:bad\"", &json!("A|B")));
}

pub fn verify(id: &str, saved: &str) -> Result<()> {
    let (title, index) = id[5..].rsplit_once('-').context("Invalid shortcut")?;
    let index = index
        .parse::<usize>()?
        .checked_sub(1)
        .context("Invalid shortcut index")?;
    let (_, expected) = saved.split_once('|').context("Invalid shortcut value")?;
    let live = query("binds")?;
    let applied = list(&live)
        .iter()
        .filter(|b| text(&b["description"]) == title && text(&b["key"]) != "Super_R")
        .nth(index);
    ensure!(
        applied.is_some_and(|b| current(b).eq_ignore_ascii_case(expected)),
        "Hyprland did not apply {expected} to {title}"
    );
    Ok(())
}
