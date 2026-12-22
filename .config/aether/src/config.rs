use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};

type Prefs = BTreeMap<String, V>;
const HEADER: &str =
    "-- Managed by Aether Settings. Edit the base modules for custom rules.\nreturn {\n";
pub const LAYOUTS: [(&str, &str, &str); 5] = [
    ("Brazil + US", "br,us", "abnt2,intl"),
    ("US + Brazil", "us,br", "intl,abnt2"),
    ("Brazil (ABNT2)", "br", "abnt2"),
    ("US", "us", ""),
    ("Portugal", "pt", ""),
];

pub fn range(key: &str) -> Option<(f64, f64, f64)> {
    Some(match key {
        "general:gaps_in" => (0., 24., 1.),
        "general:gaps_out" => (0., 48., 1.),
        "general:border_size" => (0., 8., 1.),
        "decoration:rounding" => (0., 32., 1.),
        "input:sensitivity" | "touchpad_speed" => (-1., 1., 0.05),
        "touchpad_scroll" => (0.1, 2., 0.05),
        "input:repeat_delay" => (150., 1000., 25.),
        "input:repeat_rate" => (5., 60., 1.),
        "gestures:workspace_swipe_distance" => (100., 700., 10.),
        _ => return None,
    })
}
fn valid(k: &str, v: &V) -> bool {
    if let Some((min, max, step)) = range(k) {
        return v
            .as_f64()
            .is_some_and(|x| (min..=max).contains(&x) && (step < 1. || v.is_i64()));
    }
    match k {
        k if k.starts_with("bind:") => shortcuts::valid(k, v),
        "general:layout" => matches!(text(v), "master" | "dwindle"),
        "input:accel_profile" => matches!(text(v), "flat" | "adaptive"),
        "input:follow_mouse" => v.as_u64().is_some_and(|x| x <= 3),
        "input:kb_layout" => LAYOUTS.iter().any(|x| v == x.1),
        "input:kb_variant" => LAYOUTS.iter().any(|x| v == x.2),
        "decoration:blur:enabled"
        | "decoration:shadow:enabled"
        | "animations:enabled"
        | "general:resize_on_border"
        | "input:touchpad:natural_scroll"
        | "input:touchpad:tap_to_click"
        | "input:touchpad:disable_while_typing"
        | "gestures:workspace_swipe_create_new"
        | "gestures:workspace_swipe_invert" => v.is_boolean(),
        _ => {
            const SPEC: &str = r"^[0-9]+x[0-9]+@[0-9]+(?:\.[0-9]+)?,(?:-?[0-9]+x-?[0-9]+|auto(?:-(?:left|right|up|down))?),[0-4](?:\.[0-9]+)?$";
            k.starts_with("display:")
                && regex::Regex::new(r"^display:[a-zA-Z0-9_.-]+$")
                    .unwrap()
                    .is_match(k)
                && regex::Regex::new(SPEC).unwrap().is_match(text(v))
                && text(v)
                    .rsplit(',')
                    .next()
                    .and_then(|x| x.parse::<f64>().ok())
                    .is_some_and(|s| s >= 0.5)
        }
    }
}
fn render(p: &Prefs) -> Result<String> {
    let mut s = HEADER.to_owned();
    for (k, v) in p {
        ensure!(valid(k, v), "Invalid setting {k}");
        s += &format!("    [\"{k}\"] = {v},\n");
    }
    Ok(s + "}\n")
}
fn parse(s: &str) -> Result<Prefs> {
    let mut p = Prefs::new();
    for l in s.lines() {
        if let Some(l) = l.strip_prefix("    [\"").and_then(|x| x.strip_suffix(',')) {
            let (k, v) = l.split_once("\"] = ").context("Invalid preferences")?;
            p.insert(k.into(), serde_json::from_str(v)?);
        }
    }
    ensure!(
        render(&p)? == s,
        "preferences.lua has manual changes. Check the file before saving."
    );
    Ok(p)
}
pub fn read() -> Result<Prefs> {
    parse(&fs::read_to_string(path("hypr/preferences.lua"))?)
}
pub fn current(k: &str) -> Result<V> {
    if let Some(default) = match k {
        "touchpad_scroll" => Some(0.5),
        "touchpad_speed" => Some(-0.2),
        _ => None,
    } {
        return Ok(read()?.remove(k).unwrap_or(json!(default)));
    }
    let d: V = serde_json::from_str(&run(&["hyprctl", "-j", "getoption", k])?)?;
    option_value(k, &d)
}

fn option_value(k: &str, d: &V) -> Result<V> {
    if let Some(css) = d["css"].as_str() {
        return Ok(json!(
            css.split_whitespace()
                .next()
                .context("Empty gap")?
                .parse::<i64>()?
        ));
    }
    ["bool", "int", "str", "float"]
        .iter()
        .find_map(|f| d.get(*f).cloned())
        .with_context(|| format!("Unsupported option {k}"))
}
fn decode_batch(data: &str) -> Result<Prefs> {
    serde_json::Deserializer::from_str(data)
        .into_iter::<V>()
        .map(|entry| {
            let d = entry?;
            let k = d["option"].as_str().context("Missing option name")?;
            Ok((k.to_string(), option_value(k, &d)?))
        })
        .collect()
}

// Page keys are static, never user input. Older compositors can fall back to individual reads.
pub fn snapshot(keys: &[&str]) -> Result<Prefs> {
    let batch = keys
        .iter()
        .filter(|k| !k.starts_with("touchpad_"))
        .map(|k| format!("j/getoption {k}"))
        .collect::<Vec<_>>()
        .join(" ; ");
    let mut values = Prefs::new();
    if !batch.is_empty() {
        values = run(&["hyprctl", "--batch", &batch])
            .and_then(|raw| decode_batch(&raw))
            .unwrap_or_default();
    }
    for &key in keys {
        if !values.contains_key(key) {
            values.insert(key.to_owned(), current(key)?);
        }
    }
    Ok(values)
}

#[test]
fn batch_keys_and_types() -> Result<()> {
    let data = decode_batch(
        r#"{"option":"general:gaps_in","css":"4 4 4 4"}

{"option":"animations:enabled","bool":false}"#,
    )?;
    assert_eq!(data["general:gaps_in"], 4);
    assert_eq!(data["animations:enabled"], false);
    assert!(decode_batch("unknown command").is_err());
    Ok(())
}

pub fn check() -> Result<()> {
    let e = run(&["hyprctl", "configerrors"])?;
    ensure!(e.is_empty(), "{e}");
    Ok(())
}
pub fn apply(changes: &[(&str, V)]) -> Result<()> {
    check()?;
    let mut reload = vec!["hyprctl", "reload"];
    if !changes.iter().any(|(k, _)| k.starts_with("display:")) {
        reload.push("config-only")
    }
    save_changes(
        &path("hypr/preferences.lua"),
        changes,
        || {
            run(&reload)?;
            check()
        },
        current,
    )
}
fn save_changes(
    file: &Path,
    changes: &[(&str, V)],
    reload: impl Fn() -> Result<()>,
    get: impl Fn(&str) -> Result<V>,
) -> Result<()> {
    let mut p = parse(&fs::read_to_string(file)?)?;
    let old = render(&p)?;
    for (k, v) in changes {
        if v.is_null() {
            p.remove(*k);
        } else {
            p.insert(k.to_string(), v.clone());
        }
    }
    let new = render(&p)?;
    if new == old {
        return Ok(());
    }
    atomic(file, new.as_bytes())?;
    let result = (|| -> Result<()> {
        reload()?;
        for (k, v) in changes {
            if k.starts_with("bind:") && !v.is_null() {
                shortcuts::verify(k, text(v))?;
            }
            if v.is_null()
                || k.starts_with("display:")
                || k.starts_with("bind:")
                || k.starts_with("touchpad_")
            {
                continue;
            }
            ensure!(get(k)? == *v, "Hyprland did not apply {k}");
        }
        Ok(())
    })();
    if result.is_err() {
        atomic(file, old.as_bytes())?;
        reload()?;
    }
    result
}

pub fn guard() -> Result<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = [0];
        let ok = std::io::stdin().read_exact(&mut b).is_ok() && b == [1];
        let _ = tx.send(ok);
    });
    if !rx.recv_timeout(Duration::from_secs(17)).unwrap_or(false) {
        run(&["hyprctl", "reload"])?;
    }
    Ok(())
}
pub fn preview(win: &Win, output: &str, spec: String) -> Result<()> {
    let key = format!("display:{output}");
    ensure!(valid(&key, &json!(spec)), "Invalid monitor settings");
    let parts = spec.split(',').collect::<Vec<_>>();
    let lua = format!(
        "hl.monitor({{output=\"{output}\",mode=\"{}\",position=\"{}\",scale={}}})",
        parts[0], parts[1], parts[2]
    );
    check()?;
    // The installer may have replaced the binary while Settings was open.
    let mut child = Command::new("/proc/self/exe")
        .arg("display-guard")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .context("Could not start the display rollback guard")?;
    let pipe = std::cell::RefCell::new(child.stdin.take());
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    ensure!(
        run(&["hyprctl", "eval", &lua])? == "ok",
        "Display rejected this mode"
    );
    let dialog = adw::AlertDialog::builder()
        .heading("Keep these display settings?")
        .body("Reverting in 15 seconds.")
        .close_response("undo")
        .build();
    dialog.add_response("undo", "Revert");
    dialog.add_response("keep", "Keep changes");
    dialog.set_response_appearance("keep", adw::ResponseAppearance::Suggested);
    let start = std::time::Instant::now();
    let weak = dialog.downgrade();
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let Some(d) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let left = 15u64.saturating_sub(start.elapsed().as_secs());
        if left == 0 {
            d.close();
            return glib::ControlFlow::Break;
        }
        d.set_body(&format!("Reverting in {left} seconds."));
        glib::ControlFlow::Continue
    });
    let parent = win.downgrade();
    dialog.connect_response(None, move |_, id| {
        if let Some(mut writer) = pipe.take()
            && id == "keep"
            && start.elapsed().as_secs() < 15
        {
            report(apply(&[(&key, json!(spec))]).and_then(|_| Ok(writer.write_all(&[1])?)));
        }
        let parent = parent.clone();
        glib::timeout_add_local_once(Duration::from_millis(450), move || {
            if let Some(w) = parent.upgrade() {
                report(settings::show(&w, "displays"))
            }
        });
    });
    dialog.present(Some(win));
    Ok(())
}
pub fn entries() -> Result<BTreeSet<String>> {
    let f = path("hypr/startup.json");
    if !f.exists() {
        return Ok(BTreeSet::new());
    }
    Ok(serde_json::from_slice(&fs::read(f)?)?)
}
pub fn enable(id: &str, on: bool) -> Result<()> {
    update_startup(&path("hypr/startup.json"), entries()?, id, on)
}
fn update_startup(file: &Path, mut set: BTreeSet<String>, id: &str, on: bool) -> Result<()> {
    ensure!(
        id.ends_with(".desktop") && !id.contains(['/', '\0']),
        "Invalid desktop identifier"
    );
    if on {
        set.insert(id.into());
    } else {
        set.remove(id);
    }
    atomic(file, &serde_json::to_vec_pretty(&set)?)
}
pub fn startup() -> Result<()> {
    report(dock::startup());
    for id in entries()? {
        if id.ends_with(".desktop")
            && !id.contains(['/', '\0'])
            && let Some(app) = gio::DesktopAppInfo::new(&id)
        {
            report(
                app.launch(&[], None::<&gio::AppLaunchContext>)
                    .map_err(Into::into),
            );
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let p = Prefs::from([
            ("animations:enabled".into(), json!(false)),
            ("general:gaps_in".into(), json!(12)),
            (
                "display:eDP-1".into(),
                json!("1920x1080@144.15,556x1296,1.25"),
            ),
        ]);
        assert_eq!(parse(&render(&p).unwrap()).unwrap(), p);
    }
    #[test]
    fn reject() {
        for (k, v) in [
            ("animations:enabled", json!(1)),
            ("general:gaps_in", json!(-1)),
            ("display:eDP-1", json!("bad\"")),
            ("invalid", json!(true)),
        ] {
            assert!(!valid(k, &v))
        }
        assert!(parse("-- user edit").is_err())
    }

    #[test]
    fn persist_reset_and_rollback() -> Result<()> {
        let dir = env::temp_dir().join(format!("aether-test-{}", glib::uuid_string_random()));
        fs::create_dir(&dir)?;
        let file = dir.join("prefs.lua");
        let original = render(&Prefs::new())?;
        fs::write(&file, &original)?;
        let calls = std::cell::Cell::new(0);
        let reload = || {
            calls.set(calls.get() + 1);
            Ok(())
        };
        let key = "general:gaps_in";
        assert!(save_changes(&file, &[(key, json!(12))], reload, |_| Ok(json!(4))).is_err());
        assert_eq!(calls.get(), 2);
        assert_eq!(fs::read_to_string(&file)?, original);
        save_changes(&file, &[(key, json!(12))], reload, |_| Ok(json!(12)))?;
        assert_eq!(parse(&fs::read_to_string(&file)?)?[key], 12);
        save_changes(&file, &[(key, V::Null)], reload, |_| unreachable!())?;
        assert_eq!(fs::read_to_string(&file)?, original);
        fs::write(&file, "-- custom")?;
        assert!(save_changes(&file, &[(key, json!(1))], reload, |_| unreachable!()).is_err());
        assert_eq!(fs::read_to_string(&file)?, "-- custom");
        fs::remove_file(file)?;
        fs::remove_dir(dir)?;
        Ok(())
    }

    #[test]
    fn startup_entries() -> Result<()> {
        let dir = env::temp_dir().join(format!("aether-test-{}", glib::uuid_string_random()));
        fs::create_dir(&dir)?;
        let file = dir.join("startup.json");
        let id = "example.desktop";
        assert!(update_startup(&file, BTreeSet::new(), "../other.desktop", true).is_err());
        update_startup(&file, BTreeSet::new(), id, true)?;
        let apps: BTreeSet<String> = serde_json::from_slice(&fs::read(&file)?)?;
        assert!(apps.contains(id));
        update_startup(&file, apps, id, false)?;
        assert_eq!(fs::read_to_string(&file)?, "[]");
        fs::remove_file(file)?;
        fs::remove_dir(dir)?;
        Ok(())
    }
}
