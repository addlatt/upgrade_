//! The charger (decided 2026-12-12, the owner): converting, reclaiming and
//! going back to Windows need it. A long write cut short by a flat battery
//! is the one way these can hurt a computer that refused nothing.
//!
//! The same three steps everywhere: a window shows `PLUG_IN`, highlighted,
//! and keeps its next button off until the charger is seen (it looks every
//! second); a program run by hand refuses with `REFUSED`; and what runs from
//! the stick, where nobody can click, waits on screen for the charger and
//! refuses only if it never comes, before anything is changed.
//!
//! A computer with no battery (a desktop) is never on battery.

/// What a window shows while the computer is on its battery.
pub const PLUG_IN: &str = "Plug in the charger to continue. This computer is running on its battery, and what comes next must not stop halfway.";

/// The refusal, for a program run by hand and for a run that waited in vain.
pub const REFUSED: &str = "the computer is running on its battery: plug in the charger, then start again";

/// What the stick's run says while it waits.
pub const WAITING: &str = "This computer is running on its battery. Plug in the charger: this carries on by itself as soon as it is in. Nothing has been changed.";

/// What the stick's run says when the charger arrives.
pub const ARRIVED: &str = "The charger is in. Carrying on.";

/// How long the stick's run waits for the charger before it refuses.
pub const WAIT_SECS: u64 = 15 * 60;

fn read(p: &str) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// A battery is present and no charger is online. `root` is "" on the
/// computer itself, or a folder that holds a recorded `sys/` (the tests).
pub fn on_battery(root: &str) -> bool {
    let Ok(rd) = std::fs::read_dir(format!("{}/sys/class/power_supply", root)) else { return false };
    let (mut battery, mut mains_online) = (false, false);
    for e in rd.flatten() {
        let d = e.path().to_string_lossy().to_string();
        match read(&format!("{}/type", d)).as_deref() {
            Some("Battery") => battery = true,
            Some("Mains") | Some("USB") => mains_online |= read(&format!("{}/online", d)).as_deref() == Some("1"),
            _ => {}
        }
    }
    battery && !mains_online
}

/// Wait for the charger, saying so once. True when it is in (at once, or
/// within `secs`); false if it never came. Looks every `every`.
pub fn wait_for_charger(root: &str, secs: u64, every: std::time::Duration, mut say: impl FnMut(&str)) -> bool {
    if !on_battery(root) {
        return true;
    }
    say(WAITING);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    while std::time::Instant::now() < until {
        std::thread::sleep(every);
        if !on_battery(root) {
            say(ARRIVED);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(root: &std::path::Path, name: &str, kind: &str, online: Option<&str>) {
        let d = root.join("sys/class/power_supply").join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("type"), format!("{}\n", kind)).unwrap();
        if let Some(o) = online {
            std::fs::write(d.join("online"), format!("{}\n", o)).unwrap();
        }
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("settle-in-power-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_battery_with_no_charger_online_is_on_battery() {
        // the G16, 2026-12-12: ACAD (Mains) offline, two USB-C sources offline, BAT1
        let r = tmp("g16");
        supply(&r, "ACAD", "Mains", Some("0"));
        supply(&r, "BAT1", "Battery", None);
        supply(&r, "ucsi-source-psy-USBC000:001", "USB", Some("0"));
        let root = r.to_string_lossy().to_string();
        assert!(on_battery(&root));
        // the barrel charger in
        supply(&r, "ACAD", "Mains", Some("1"));
        assert!(!on_battery(&root));
        // or a USB-C charger instead
        supply(&r, "ACAD", "Mains", Some("0"));
        supply(&r, "ucsi-source-psy-USBC000:001", "USB", Some("1"));
        assert!(!on_battery(&root));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn a_desktop_with_no_battery_is_never_on_battery() {
        let r = tmp("desktop");
        supply(&r, "ACAD", "Mains", Some("0"));
        assert!(!on_battery(&r.to_string_lossy()));
        assert!(!on_battery("/nonexistent-root"));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn the_wait_says_so_once_and_gives_up_when_the_charger_never_comes() {
        let r = tmp("wait");
        supply(&r, "ACAD", "Mains", Some("0"));
        supply(&r, "BAT1", "Battery", None);
        let root = r.to_string_lossy().to_string();
        let mut said = Vec::new();
        assert!(!wait_for_charger(&root, 0, std::time::Duration::from_millis(1), |l| said.push(l.to_string())));
        assert_eq!(said, vec![WAITING.to_string()]);
        supply(&r, "ACAD", "Mains", Some("1"));
        let mut said = Vec::new();
        assert!(wait_for_charger(&root, 0, std::time::Duration::from_millis(1), |l| said.push(l.to_string())));
        assert!(said.is_empty(), "plugged in from the start: nothing to say");
        let _ = std::fs::remove_dir_all(&r);
    }
}
