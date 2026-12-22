use super::*;
use std::io::Write;
const GROUPS: &[(&str, &[&str])] = &[
    ("debian ubuntu linuxmint", &["apt", "apt-get"]),
    (
        "fedora rhel centos rocky almalinux",
        &["dnf", "dnf5", "yum"],
    ),
    ("arch manjaro endeavouros", &["pacman"]),
    ("opensuse opensuse-leap suse sles", &["zypper"]),
    ("alpine", &["apk"]),
    ("void", &["xbps-install"]),
    ("gentoo", &["emerge"]),
    ("solus", &["eopkg"]),
    ("mageia", &["urpmi"]),
    ("clear-linux-os", &["swupd"]),
];
fn select(ids: &str, found: impl Fn(&str) -> bool) -> Result<&'static str> {
    for id in ids.split_whitespace() {
        if let Some((_, tools)) = GROUPS
            .iter()
            .find(|(names, _)| names.split_whitespace().any(|x| x == id))
        {
            return tools
                .iter()
                .copied()
                .find(|s| found(s))
                .context("Missing package manager");
        }
    }
    if found("pkcon") {
        return Ok("pkcon");
    }
    let possible: Vec<_> = GROUPS
        .iter()
        .filter_map(|(_, tools)| tools.iter().copied().find(|s| found(s)))
        .collect();
    ensure!(possible.len() == 1, "Cannot identify a unique updater");
    Ok(possible[0])
}
fn commands(id: &str, like: &str) -> Result<&'static str> {
    if Path::new("/run/ostree-booted").exists() {
        return Ok(if !has("rpm-ostree") && has("bootc") {
            "bootc upgrade"
        } else {
            "rpm-ostree upgrade"
        });
    }
    Ok(match id {
        "opensuse-microos" | "opensuse-aeon" | "opensuse-kalpa" => "transactional-update dup",
        "opensuse-tumbleweed" | "opensuse-slowroll" => "zypper dup",
        "nixos" => {
            ensure!(
                !Path::new("/etc/nixos/flake.nix").exists(),
                "Use your configured NixOS flake inputs."
            );
            "nixos-rebuild switch --upgrade"
        }
        _ => match select(&format!("{id} {like}"), has)? {
            "apt" => "apt update;apt upgrade",
            "apt-get" => "apt-get update;apt-get upgrade",
            "dnf" => "dnf upgrade --refresh",
            "dnf5" => "dnf5 upgrade --refresh",
            "yum" => "yum update",
            "pacman" => "pacman -Syu",
            "zypper" => "zypper update",
            "apk" => "apk update;apk upgrade",
            "xbps-install" => "xbps-install -Su",
            "emerge" => "emerge --sync;emerge --ask --update --deep --newuse @world",
            "eopkg" => "eopkg upgrade",
            "urpmi" => "urpmi.update -a;urpmi --auto-select",
            "swupd" => "swupd update",
            "pkcon" => "pkcon refresh;pkcon update",
            _ => bail!("Unsupported system"),
        },
    })
}
pub fn execute(dry: bool) -> Result<()> {
    let os = fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();
    let get = |key: &str| {
        os.lines()
            .find_map(|l| l.strip_prefix(key))
            .unwrap_or("")
            .trim_matches(['\'', '"'])
    };
    let plan = commands(get("ID="), get("ID_LIKE="))?;
    let mut steps = Vec::new();
    for line in plan.split(';') {
        let mut args: Vec<_> = line.split_whitespace().collect();
        ensure!(has(args[0]), "Missing {}", args[0]);
        if !matches!(args[0], "pkcon" | "rpm-ostree") && run(&["id", "-u"])? != "0" {
            args.insert(
                0,
                ["sudo", "doas"]
                    .into_iter()
                    .find(|a| has(a))
                    .context("Requires sudo or doas")?,
            );
        }
        steps.push(args);
    }
    println!(
        "{}\n{}",
        get("PRETTY_NAME="),
        steps
            .iter()
            .map(|s| s.join(" "))
            .collect::<Vec<_>>()
            .join(" && ")
    );
    if dry {
        return Ok(());
    }
    print!("Start system update? [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    if matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        for args in steps {
            ensure!(cmd(&args).status()?.success(), "Update failed")
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distro() {
        assert_eq!(select("fedora", |_| true).unwrap(), "dnf");
        assert_eq!(select("pop ubuntu", |x| x == "apt-get").unwrap(), "apt-get");
        assert!(select("other", |x| x == "apt" || x == "dnf").is_err());
        assert!(select("arch", |_| false).is_err());
    }
}
