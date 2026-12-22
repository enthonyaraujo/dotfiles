//! Portable deployment. Keep the snapshot format readable across upgrades.
use super::*;
use std::{
    collections::BTreeMap,
    io::{ErrorKind, Read},
    os::unix::fs::{DirBuilderExt, MetadataExt, symlink},
    path::Component,
};

const COMPONENTS: &[&str] = &[
    "bin",
    "btop",
    "dock",
    "dunst",
    "hypr",
    "kitty",
    "swappy",
    "wallpapers",
    "waybar",
];
const LAUNCHER: &str = "bin/hyprdots";
const WELCOME: &str = "hypr/.hyprdots-welcome";
type Manifest = BTreeMap<String, (Option<String>, String)>;

fn check() -> Result<()> {
    let missing = |tools: &str| {
        tools
            .split_whitespace()
            .filter(|tool| {
                !has(tool)
                    && !(*tool == "hyprpolkitagent"
                        && [
                            "/usr/libexec/hyprpolkitagent",
                            "/usr/lib/hyprpolkitagent/hyprpolkitagent",
                        ]
                        .iter()
                        .any(|p| Path::new(p).is_file()))
            })
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let mut required = missing(
        "git Hyprland hyprctl waybar kitty hyprpaper hypridle hyprlock dunst dunstctl notify-send wpctl cargo rustc pkg-config",
    );
    let optional = missing(
        "hyprpwcenter hyprsunset hyprshutdown pavucontrol nm-connection-editor blueman-manager gnome-control-center hyprpolkitagent nmcli bluetoothctl busctl pactl upower brightnessctl playerctl grim slurp swappy cliphist wl-copy wl-paste nautilus btop fastfetch",
    );
    if has("pkg-config") {
        for (pkg, min) in [("gtk4", "4.12"), ("libadwaita-1", "1.6")] {
            if run(&["pkg-config", &format!("--atleast-version={min}"), pkg]).is_err() {
                required.push(format!("{pkg} >= {min} development files"))
            }
        }
    }
    if has("Hyprland") {
        let out = cmd(&["Hyprland", "--help"]).output()?;
        if ![out.stdout, out.stderr]
            .iter()
            .any(|v| String::from_utf8_lossy(v).contains("--verify-config"))
        {
            required.push("Hyprland with Lua support".into())
        }
    }
    for (label, items) in [
        ("Required tools missing", &required),
        ("Optional tools not found in PATH", &optional),
    ] {
        println!(
            "{label}: {}",
            if items.is_empty() {
                "none".into()
            } else {
                items.join(", ")
            }
        );
    }
    ensure!(required.is_empty(), "Missing desktop requirements");
    Ok(())
}

fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match path.symlink_metadata() {
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
// Refuse symlinked parents before creating, replacing or removing any file.
fn target(base: &Path, name: &str) -> Result<PathBuf> {
    let rel = Path::new(name);
    ensure!(
        rel.components().all(|c| matches!(c, Component::Normal(_)))
            && (COMPONENTS.iter().any(|dir| rel.starts_with(dir))
                || rel.starts_with("rofi")
                || name == "gtk-3.0/applets.css")
            && rel.components().count() >= 2,
        "Invalid desktop path: {name}"
    );
    let file = base.join(rel);
    for dir in file.ancestors().skip(1).take_while(|p| p.starts_with(base)) {
        if let Some(m) = metadata(dir)? {
            ensure!(m.is_dir(), "Unsafe parent: {}", dir.display());
        }
    }
    Ok(file)
}

fn fingerprint(file: &Path) -> Result<Option<String>> {
    let Some(meta) = metadata(file)? else {
        return Ok(None);
    };
    if meta.is_symlink() {
        return Ok(Some(format!(
            "link:{}",
            file.read_link()?.to_str().context("Non-UTF8 link")?
        )));
    }
    ensure!(meta.is_file(), "Not a regular file: {}", file.display());
    let mut digest =
        glib::Checksum::new(glib::ChecksumType::Sha256).context("SHA-256 unavailable")?;
    let mut input = fs::File::open(file)?;
    let mut buffer = [0u8; 65536];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(Some(format!(
        "{}:{:#o}",
        digest.string().context("Checksum failed")?,
        meta.mode()
    )))
}

fn copy(source: &Path, dest: &Path, expected: &str) -> Result<()> {
    let dir = dest.parent().context("Missing directory")?;
    fs::create_dir_all(dir)?;
    let tmp = tempfile::tempdir_in(dir)?;
    let staged = tmp.path().join("file");
    if source.is_symlink() {
        symlink(source.read_link()?, &staged)?;
    } else {
        fs::copy(source, &staged)?;
    }
    ensure!(
        fingerprint(&staged)?.as_deref() == Some(expected),
        "Source changed: {}",
        source.display()
    );
    fs::rename(staged, dest)?;
    Ok(())
}

fn restore(base: &Path, backup: &Path) -> Result<usize> {
    ensure!(
        backup.symlink_metadata()?.is_dir(),
        "Invalid snapshot directory"
    );
    let manifest: Manifest = serde_json::from_slice(&fs::read(backup.join("files.json"))?)?;
    let mut skipped = 0;
    for (name, (before, installed)) in manifest {
        let dest = target(base, &name)?;
        let current = fingerprint(&dest)?;
        if current == before {
            continue;
        }
        if current.as_ref() != Some(&installed) {
            println!("Kept later edits: {name}");
            skipped += 1;
            continue;
        }
        if let Some(original) = before {
            copy(&target(backup, &name)?, &dest, &original)?
        } else {
            fs::remove_file(dest)?
        }
    }
    println!("Restore complete. Kept {skipped} changed paths.");
    Ok(skipped)
}

fn tracked(src: &Path) -> Result<Vec<String>> {
    let out = Command::new("git")
        .current_dir(src)
        .args(["ls-files", "-z", "--"])
        .args(COMPONENTS)
        .output()?;
    ensure!(
        out.status.success(),
        "Could not list tracked desktop components"
    );
    let names = String::from_utf8(out.stdout)?
        .split_terminator('\0')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    ensure!(!names.is_empty(), "No tracked desktop files found");
    Ok(names)
}

fn install(src: &Path, base: &Path, state: &Path, exe: &Path) -> Result<PathBuf> {
    ensure!(
        src != base,
        "This checkout is already active. Use scripts/build-desktop.sh instead."
    );
    let fresh = metadata(&target(base, "hypr/hyprland.lua")?)?.is_none();
    let mut items = tracked(src)?;
    items.push(LAUNCHER.into());
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(state)?;
    let tmp = tempfile::Builder::new()
        .prefix("snapshot-")
        .tempdir_in(state)?;
    let mut manifest = Manifest::new();
    let mut sources = BTreeMap::new();
    for name in items {
        let dest = target(base, &name)?;
        let source = if name == LAUNCHER {
            exe.to_owned()
        } else {
            target(src, &name)?
        };
        if source.is_symlink() {
            ensure!(
                !source.read_link()?.is_absolute() && source.canonicalize()?.starts_with(src),
                "External link: {name}"
            )
        }
        let before = fingerprint(&dest)?;
        let after =
            fingerprint(&source)?.with_context(|| format!("Missing tracked file: {name}"))?;
        if before.as_ref() == Some(&after) || (name == "hypr/preferences.lua" && before.is_some()) {
            continue;
        }
        if let Some(hash) = &before {
            copy(&dest, &target(tmp.path(), &name)?, hash)?
        }
        sources.insert(name.clone(), source);
        manifest.insert(name, (before, after));
    }
    if fresh && metadata(&target(base, WELCOME)?)?.is_none() {
        let marker = tmp.path().join("welcome");
        fs::File::create_new(&marker)?;
        manifest.insert(
            WELCOME.into(),
            (
                None,
                fingerprint(&marker)?.context("Missing welcome marker")?,
            ),
        );
    }
    fs::write(
        tmp.path().join("files.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    let backup = tmp.keep();
    println!("Backup: {}", backup.display());
    println!(
        "To restore, run ./scripts/desktop restore {}",
        backup.file_name().unwrap().to_string_lossy()
    );
    sources.insert(WELCOME.into(), backup.join("welcome"));
    for (name, (before, after)) in &manifest {
        let deploy = || -> Result<()> {
            let dest = target(base, name)?;
            ensure!(
                fingerprint(&dest)? == *before,
                "Changed during setup: {name}"
            );
            copy(&sources[name], &dest, after)
        };
        if let Err(e) = deploy() {
            restore(base, &backup).with_context(|| format!("Rollback failed after {e}"))?;
            return Err(e);
        }
    }
    println!(
        "Deployed {} files. Sign into Hyprland and press Super + comma.",
        manifest.len()
    );
    Ok(backup)
}

pub fn execute(args: &[String]) -> Result<()> {
    let base = path("");
    let state = glib::home_dir().join(".local/state/hyprdots");
    match args {
        [cmd] if cmd == "check" => check(),
        [cmd] if cmd == "install" => {
            let src = env::current_dir()?.join(".config").canonicalize()?;
            ensure!(
                src.join("hyprdots/Cargo.toml").is_file(),
                "Run from the HyprDots checkout"
            );
            check()?;
            install(&src, &base, &state, &env::current_exe()?)?;
            Ok(())
        }
        [cmd, name] if cmd == "restore" => {
            ensure!(
                name.strip_prefix("snapshot-")
                    .is_some_and(|s| !s.is_empty()
                        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')),
                "Invalid snapshot name"
            );
            restore(&base, &state.join(name))?;
            Ok(())
        }
        _ => bail!("Usage: ./scripts/desktop check | install | restore snapshot-NAME"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_and_restore() -> Result<()> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for fresh in [true, false] {
            let home = tempfile::tempdir()?;
            let base = home.path().join(".config");
            let state = home.path().join("backups");
            let main = base.join("hypr/hyprland.lua");
            fs::create_dir_all(main.parent().unwrap())?;
            if !fresh {
                fs::write(&main, "original")?;
                fs::write(base.join("hypr/preferences.lua"), "local")?;
            }
            let backup = install(src, &base, &state, &env::current_exe()?)?;
            assert_ne!(base.join(LAUNCHER).metadata()?.mode() & 0o111, 0);
            assert!(base.join("waybar/current-theme.css").is_symlink());
            assert!(!base.join("gtk-3.0/bookmarks").exists());
            assert_eq!(base.join(WELCOME).exists(), fresh);
            if !fresh {
                assert_eq!(
                    fs::read_to_string(base.join("hypr/preferences.lua"))?,
                    "local"
                );
            }
            fs::write(base.join("hypr/monitors.lua"), "custom")?;
            assert_eq!(restore(&base, &backup)?, 1);
            assert!(!base.join(LAUNCHER).exists() && !base.join(WELCOME).exists());
            assert_eq!(
                fs::read_to_string(base.join("hypr/monitors.lua"))?,
                "custom"
            );
            assert_eq!(main.exists(), !fresh);
            if !fresh {
                assert_eq!(fs::read_to_string(main)?, "original");
            }
        }
        Ok(())
    }
    #[test]
    fn protect_paths_and_support_old_fingerprints() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir()?;
        let base = root.path();
        for bad in [
            "bin/../../elsewhere",
            "/bin/other",
            "other/item",
            "hypr",
            "bin/../hypr/a",
        ] {
            assert!(target(base, bad).is_err())
        }
        symlink("/tmp", base.join("bin"))?;
        assert!(target(base, "bin/bad").is_err());
        let file = base.join("test");
        fs::write(&file, "abc")?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644))?;
        assert_eq!(
            fingerprint(&file)?.unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad:0o100644"
        );
        Ok(())
    }
}
