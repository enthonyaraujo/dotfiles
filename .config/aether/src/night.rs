use super::*;
const MODES: [&str; 5] = [
    "Off",
    "On",
    "18:00 – 06:00",
    "20:00 – 07:00",
    "22:00 – 08:00",
];
const HOURS: [(u8, u8); 5] = [(0, 0), (0, 0), (18, 6), (20, 7), (22, 8)];
const TEMPS: [u16; 5] = [3000, 3500, 4000, 4500, 5000];

fn render(mode: usize, temp: usize) -> String {
    let (start, end) = HOURS[mode];
    let mut s = format!("# Aether night light {mode} {temp}\n");
    if mode != 1 {
        s += &format!("profile {{\n    time = {end:02}:00\n    identity = true\n}}\n");
    }
    if mode != 0 {
        s += &format!(
            "profile {{\n    time = {start:02}:00\n    temperature = {}\n}}\n",
            TEMPS[temp]
        );
    }
    s
}
fn read() -> Result<(usize, usize)> {
    let file = path("hypr/hyprsunset.conf");
    if !file.try_exists()? {
        return Ok((0, 3));
    }
    let s = fs::read_to_string(file)?;
    for m in 0..MODES.len() {
        for t in 0..TEMPS.len() {
            if s == render(m, t) {
                return Ok((m, t));
            }
        }
    }
    bail!("Custom hyprsunset.conf detected. Edit it directly.")
}
fn active(mode: usize, hour: u8) -> bool {
    let (start, end) = HOURS[mode];
    mode == 1 || (mode > 1 && (hour >= start || hour < end))
}
fn save(mode: Option<usize>, temp: Option<usize>) -> Result<()> {
    let (m, t) = read()?;
    let file = path("hypr/hyprsunset.conf");
    let old = fs::read(&file).ok();
    let next = mode.unwrap_or(m);
    atomic(&file, render(next, temp.unwrap_or(t)).as_bytes())?;
    let op = if next == 0 { "stop" } else { "restart" };
    if let Err(e) = run(&["systemctl", "--user", op, "hyprsunset.service"]) {
        if let Some(bytes) = old {
            atomic(&file, &bytes)?;
        } else {
            fs::remove_file(file)?;
        }
        if m != 0 {
            let _ = run(&["systemctl", "--user", "restart", "hyprsunset.service"]);
        }
        return Err(e);
    }
    Ok(())
}
pub fn quick_state() -> Option<bool> {
    if !has("hyprsunset") || !has("systemctl") {
        return None;
    }
    let (mode, _) = read().ok()?;
    let hour = glib::DateTime::now_local().map_or(0, |d| d.hour() as u8);
    Some(
        active(mode, hour)
            && run(&["systemctl", "--user", "is-active", "--quiet", "hyprsunset"]).is_ok(),
    )
}
pub fn quick_switch(g: &adw::PreferencesGroup, on: bool) {
    switch(g, "Night light", on, |b| save(Some(b as usize), None));
}
pub fn controls(g: &adw::PreferencesGroup) {
    if !has("hyprsunset") || !has("systemctl") {
        return;
    }
    let (mode, temp) = match read() {
        Ok(v) => v,
        Err(e) => {
            row(g, "Night light", &e.to_string());
            return;
        }
    };
    combo(g, "Night light", &MODES, mode, |i| save(Some(i), None));
    combo(
        g,
        "Color temperature",
        &["3000 K", "3500 K", "4000 K", "4500 K", "5000 K"],
        temp,
        |i| save(None, Some(i)),
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overnight() {
        assert!(active(3, 20) && active(3, 0) && active(3, 6));
        assert!(!active(3, 7) && !active(3, 19));
        assert!(!active(0, 23) && active(1, 12));
        assert!(render(3, 3).contains("temperature = 4500"));
    }
}
