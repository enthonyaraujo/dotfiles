use anyhow::Result;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use std::{
    collections::HashSet,
    fmt, fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
};

const EXE: &str = env!("CARGO_BIN_EXE_hyprdots");
fn stub(file: &Path, cmd: &str) -> Result<()> {
    fs::write(file, format!("#!/bin/sh\n{cmd}\n"))?;
    fs::set_permissions(file, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[test]
fn rofi_theme_selection() -> Result<()> {
    let home = tempfile::tempdir()?;
    let bin = home.path().join(".config/bin");
    fs::create_dir_all(&bin)?;
    stub(
        &bin.join("rofi"),
        r#"case "$(cat)" in
 *"Catppuccin Mocha"*) echo 4 ;;
 *) exit 1 ;;
esac"#,
    )?;
    stub(
        &bin.join("switch-theme-mode.sh"),
        r#"echo "$1" > "$HOME/selected""#,
    )?;
    assert!(
        Command::new(EXE)
            .arg("themes")
            .env("HOME", home.path())
            .env("PATH", format!("{}:/usr/bin", bin.display()))
            .status()?
            .success()
    );
    assert_eq!(
        fs::read_to_string(home.path().join("selected"))?.trim(),
        "mocha"
    );
    Ok(())
}

#[test]
fn display_guard() -> Result<()> {
    let home = tempfile::tempdir()?;
    stub(
        &home.path().join("hyprctl"),
        r#"echo "$1" > "$HOME/action""#,
    )?;
    for confirmed in [true, false] {
        let mut guard = Command::new(EXE)
            .arg("display-guard")
            .env("HOME", home.path())
            .env("PATH", home.path())
            .stdin(Stdio::piped())
            .spawn()?;
        if confirmed {
            guard.stdin.take().unwrap().write_all(&[1])?;
        }
        assert!(guard.wait()?.success());
        assert_eq!(home.path().join("action").exists(), !confirmed);
    }
    assert_eq!(
        fs::read_to_string(home.path().join("action"))?.trim(),
        "reload"
    );
    Ok(())
}

#[test]
fn native_components() -> Result<()> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for dir in ["hypr", "waybar", "bin", "../scripts"] {
        for entry in fs::read_dir(config.join(dir))? {
            let p = entry?.path();
            if !p.is_file() {
                continue;
            }
            let ext = p.extension().and_then(|v| v.to_str());
            assert_ne!(ext, Some("py"), "{}", p.display());
            if matches!(ext, Some("lua" | "jsonc" | "sh")) || p.ends_with("desktop") {
                let text = fs::read_to_string(&p)?;
                assert!(
                    !text.contains("python3") && !text.contains(".py"),
                    "{}",
                    p.display()
                );
            }
        }
    }
    Ok(())
}

// serde_json::Value normally discards duplicate keys. Inspect each object first.
struct Unique;
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Unique)
    }
}
impl<'de> Visitor<'de> for Unique {
    type Value = Self;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("unique JSON keys")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self, A::Error> {
        let mut seen = HashSet::new();
        while let Some(k) = m.next_key::<String>()? {
            if !seen.insert(k.clone()) {
                return Err(A::Error::custom(format!("Duplicate key: {k}")));
            }
            m.next_value::<Self>()?;
        }
        Ok(self)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self, A::Error> {
        while seq.next_element::<Self>()?.is_some() {}
        Ok(self)
    }
    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }
}
#[test]
fn waybar_modules() -> Result<()> {
    let json = include_str!("../../waybar/config.jsonc")
        .lines()
        .map(|l| l.split("//").next().unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    serde_json::from_str::<Unique>(&json)?;
    let cfg: serde_json::Value = serde_json::from_str(&json)?;
    let modules = cfg["group/quick"]["modules"].as_array().unwrap();
    let right = cfg["modules-right"].as_array().unwrap();
    assert_eq!(right.last().unwrap(), "group/quick");
    for item in [
        "network",
        "wireplumber",
        "battery",
        "custom/power",
        "custom/settings",
    ] {
        assert!(modules.iter().any(|v| v == item));
        assert!(!right.iter().any(|v| v == item));
        assert_eq!(cfg[item]["on-click"], "$HOME/.config/bin/hyprdots quick");
    }
    assert!(serde_json::from_str::<Unique>(r#"{"foo":{"k":1,"k":2}}"#).is_err());
    Ok(())
}

#[test]
fn launcher_and_status_modules() -> Result<()> {
    let raw = include_str!("../../waybar/config.jsonc")
        .lines()
        .map(|l| l.split("//").next().unwrap())
        .collect::<String>();
    let cfg: serde_json::Value = serde_json::from_str(&raw)?;
    assert_eq!(
        cfg["custom/launcher"]["on-click"],
        "$HOME/.config/bin/hyprdots launcher"
    );
    for key in ["memory", "cpu", "custom/gpu"] {
        assert!(cfg.get(key).is_none());
        assert!(
            !cfg["modules-right"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m == key)
        );
    }
    Ok(())
}
