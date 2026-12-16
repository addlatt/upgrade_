//! Which USB stick may become a Windows installer: R16's refusals, on Linux
//! (RISKS R16, R30). Read-only.
//!
//! `collect` reads every block disk from sysfs, the udev database and the
//! mount table into plain JSON facts, so a real machine's list can be saved
//! and replayed in tests forever (rule #5). `judge` is a pure function over
//! those facts: every disk comes back with the rules it breaks, and only a
//! disk that breaks none is offered. `choose` is the one the writer uses:
//! the person's pick is found again by serial number from a fresh list, its
//! size must match to the byte, and the word they typed must be the one they
//! were shown. Disk names (sdb, sdc) are never accepted: they move.

use serde_json::{Value, json};

const DESKTOP_MEDIA: [&str; 2] = ["/run/media/", "/media/"];
const SYSTEM_MOUNTS: [&str; 7] = ["/", "/boot", "/boot/efi", "/efi", "/home", "/usr", "/var"];

fn read(p: &str) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// udev's properties for a block device (E:KEY=VALUE lines), by major:minor.
fn udev(root: &str, devnum: &str) -> std::collections::BTreeMap<String, String> {
    let mut m = std::collections::BTreeMap::new();
    if let Some(t) = read(&format!("{}/run/udev/data/b{}", root, devnum)) {
        for l in t.lines() {
            if let Some((k, v)) = l.strip_prefix("E:").and_then(|kv| kv.split_once('=')) {
                m.insert(k.to_string(), v.to_string());
            }
        }
    }
    m
}

/// Mount points by major:minor, from the kernel's own table.
fn mounts(root: &str) -> Vec<(String, String)> {
    read(&format!("{}/proc/self/mountinfo", root))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(' ').collect();
            Some((f.get(2)?.to_string(), f.get(4)?.replace("\\040", " ")))
        })
        .collect()
}

/// Facts about every whole disk. No judgement here.
pub fn collect(root: &str) -> Value {
    let r = root.trim_end_matches('/');
    let mounts = mounts(r);
    let swaps = read(&format!("{}/proc/swaps", r)).unwrap_or_default();
    let mut disks = Vec::new();
    let Ok(rd) = std::fs::read_dir(format!("{}/sys/block", r)) else { return json!([]) };
    let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    names.sort();
    for name in names {
        if ["loop", "ram", "zram", "dm-", "md", "sr", "nbd"].iter().any(|p| name.starts_with(p)) {
            continue;
        }
        let sys = format!("{}/sys/block/{}", r, name);
        let link = std::fs::read_link(&sys).map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let devnum = read(&format!("{}/dev", sys)).unwrap_or_default();
        let u = udev(r, &devnum);
        let mut parts = Vec::new();
        let mut all = vec![(name.clone(), devnum.clone(), sys.clone())];
        if let Ok(rd) = std::fs::read_dir(&sys) {
            let mut pn: Vec<String> =
                rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with(&name) && std::path::Path::new(&format!("{}/{}/partition", sys, n)).exists()).collect();
            pn.sort();
            for p in pn {
                let d = read(&format!("{}/{}/dev", sys, p)).unwrap_or_default();
                all.push((p.clone(), d, format!("{}/{}", sys, p)));
            }
        }
        for (i, (pname, d, psys)) in all.iter().enumerate() {
            let pu = udev(r, d);
            let holders = std::fs::read_dir(format!("{}/holders", psys)).map(|h| h.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect::<Vec<_>>()).unwrap_or_default();
            let mnt: Vec<&String> = mounts.iter().filter(|(dn, _)| dn == d).map(|(_, m)| m).collect();
            let entry = json!({
                "name": pname,
                "label": pu.get("ID_FS_LABEL"),
                "fs": pu.get("ID_FS_TYPE"),
                "mounted_at": mnt,
                "swap": swaps.lines().any(|l| l.starts_with(&format!("/dev/{} ", pname))),
                "holders": holders,
            });
            if i == 0 {
                // the whole disk itself may carry a file system or a holder
                if !mnt.is_empty() || !entry["holders"].as_array().unwrap().is_empty() || entry["swap"] == json!(true) || pu.contains_key("ID_FS_TYPE") {
                    parts.push(entry);
                }
            } else {
                parts.push(entry);
            }
        }
        let sectors = read(&format!("{}/size", sys)).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        disks.push(json!({
            "name": name,
            "devnum": devnum,
            "size_bytes": sectors * 512,
            "usb": link.contains("/usb"),
            "bus": u.get("ID_BUS"),
            "removable": read(&format!("{}/removable", sys)) == Some("1".into()),
            "rotational": read(&format!("{}/queue/rotational", sys)) == Some("1".into()),
            // whether the drive itself said how it spins (SCSI VPD page B1). Without
            // it, rotational=1 is only the kernel's default: the 16 GB stick on the
            // Aspire, 2026-09-29, while its real HDD and SSD both report it
            "rotation_reported": std::path::Path::new(&format!("{}/device/vpd_pgb1", sys)).exists(),
            "read_only": read(&format!("{}/ro", sys)) == Some("1".into()),
            "vendor": read(&format!("{}/device/vendor", sys)),
            "model": read(&format!("{}/device/model", sys)).or_else(|| u.get("ID_MODEL").cloned()),
            "serial": u.get("ID_SERIAL_SHORT").or(u.get("ID_SERIAL")),
            // the world-wide name (NAA / EUI): Hyper-V's disks have no serial in WinPE,
            // and Windows gives NVMe drives' EUI as their serial (R33, 2026-09-29)
            "wwn": u.get("ID_WWN_WITH_EXTENSION").or(u.get("ID_WWN")).cloned().or_else(|| read(&format!("{}/wwid", sys)).or_else(|| read(&format!("{}/device/wwid", sys)))),
            "partitions": parts,
        }));
    }
    Value::Array(disks)
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// May the upgrade_ stick itself become the Windows installer? Only on a
/// computer whose conversion erased Windows (decided 2026-11-15, the owner:
/// one stick is the whole kit, on the way back too). With Windows kept the
/// stick stays refused: it holds the snapshot the rollback restores from, and
/// may hold Windows' recovery key. Needs the conversion's own record saying
/// so; no record, or any other answer, keeps the refusal. Pure.
pub fn erased_outcome(outcome: &Value) -> bool {
    s(outcome, "status") == "completed" && s(outcome, "path_taken") == "clean-slate" && outcome.pointer("/windows/kept") == Some(&json!(false))
}

/// Was the kept Windows deleted since, by reclaim, on this conversion? Pure.
pub fn reclaimed(outcome: &Value, job: &Value, mark: &Value) -> bool {
    s(outcome, "status") == "completed"
        && outcome.pointer("/windows/kept") == Some(&json!(true))
        && s(mark, "schema") == "reclaimed/1"
        && !s(job, "job_id").is_empty()
        && s(mark, "job_id") == s(job, "job_id")
}

/// The same, read on this computer: the record itself (root reads it), else
/// the fact settle-in's first start left for the window (`windows_erased`).
pub fn kit_may_go(root: &str) -> bool {
    let root = root.trim_end_matches('/');
    let read = |p: String| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    if let Some(o) = read(format!("{}/var/lib/upgrade_/outcome.json", root)) {
        // Decided (2026-11-19, the owner): after reclaim too. Windows is deleted, so the stick's
        // rollback snapshot restores nothing any more. Reclaim's own mark on the EFI partition
        // says so, and it must be for this conversion.
        let job = read(format!("{}/var/lib/upgrade_/job.json", root)).unwrap_or(Value::Null);
        let mark = read(format!("{}/boot/efi/{}", root, crate::reclaimrun::ESP_DONE_REL)).unwrap_or(Value::Null);
        return erased_outcome(&o) || reclaimed(&o, &job, &mark);
    }
    read(format!("{}/{}/summary.json", root, crate::summary::PUBLIC_DIR)).map(|v| v["windows_erased"] == json!(true)).unwrap_or(false)
}

/// What the person is told when the upgrade_ stick is the one offered.
pub const KIT_NOTE: &str = "this is the upgrade_ stick: everything on it is erased, the Linux installer too, and it becomes the Windows installer";

/// Every rule this disk breaks, in plain words. Empty = may be offered. Pure.
/// The upgrade_ stick is never offered here; `refusals_kit` is the one that
/// may offer it.
#[cfg(test)]
pub fn refusals(d: &Value, all: &[Value], min_bytes: u64) -> Vec<String> {
    refusals_kit(d, all, min_bytes, false)
}

/// Is this the upgrade_ stick (a partition labelled UPG...)? Pure.
pub fn is_kit(d: &Value) -> bool {
    d["partitions"].as_array().map(|ps| ps.iter().any(|p| s(p, "label").to_ascii_uppercase().starts_with("UPG"))).unwrap_or(false)
}

/// `refusals`, with the upgrade_ stick let through when `kit_may_go` (see
/// `erased_outcome`). Every other rule holds for it as for any stick.
pub fn refusals_kit(d: &Value, all: &[Value], min_bytes: u64, kit_may_go: bool) -> Vec<String> {
    let mut why = Vec::new();
    if d["usb"] != json!(true) {
        why.push("it is not a USB device".to_string());
    }
    if d["removable"] != json!(true) {
        why.push("it does not call itself removable (USB hard drives and SSDs usually don't; they are somebody's backup)".to_string());
    }
    // a hard drive only when the drive says so; an older recording without the
    // field keeps the old, stricter reading
    if d["rotational"] == json!(true) && d["rotation_reported"] != json!(false) {
        why.push("it is a hard drive, not a stick".to_string());
    }
    if d["read_only"] == json!(true) {
        why.push("it is read-only".to_string());
    }
    let size = d["size_bytes"].as_u64().unwrap_or(0);
    if size < min_bytes {
        why.push(format!("it is too small ({:.1} GB; the installer needs {:.1} GB)", size as f64 / 1e9, min_bytes as f64 / 1e9));
    }
    let serial = s(d, "serial");
    if serial.is_empty() {
        why.push("it has no serial number, so it cannot be found again for certain".to_string());
    } else if all.iter().filter(|o| s(o, "serial") == serial).count() > 1 {
        why.push("another disk has the same serial number, so which is which is not certain".to_string());
    }
    for p in d["partitions"].as_array().cloned().unwrap_or_default() {
        let pn = s(&p, "name");
        for m in p["mounted_at"].as_array().cloned().unwrap_or_default() {
            let m = m.as_str().unwrap_or("");
            if SYSTEM_MOUNTS.contains(&m) {
                why.push(format!("it holds part of the running system ({} is {})", pn, m));
            } else if !DESKTOP_MEDIA.iter().any(|dm| m.starts_with(dm)) {
                why.push(format!("{} is in use at {}", pn, m));
            }
        }
        if p["swap"] == json!(true) {
            why.push(format!("{} is this system's swap space", pn));
        }
        if !p["holders"].as_array().map(|h| h.is_empty()).unwrap_or(true) {
            why.push(format!("{} is used by the system (encryption, LVM or RAID)", pn));
        }
        let label = s(&p, "label").to_ascii_uppercase();
        if label.starts_with("UPG") && !kit_may_go {
            why.push(format!("it is the upgrade_ stick ({} is labelled {}); keep it", pn, s(&p, "label")));
        }
    }
    why.dedup();
    why
}

/// The word the person types to name the stick: the model as the stick
/// reports it (a label changes when the stick is formatted; the model does
/// not). Never "yes".
pub fn confirm_word(d: &Value) -> String {
    let m = s(d, "model").trim().to_string();
    if m.is_empty() { s(d, "vendor").trim().to_string() } else { m }
}

/// The list the person is shown. Pure.
#[cfg(test)]
pub fn judge(disks: &Value, min_bytes: u64) -> Value {
    judge_kit(disks, min_bytes, false)
}

/// `judge`, where the upgrade_ stick may be offered (`refusals_kit`); an
/// offered upgrade_ stick carries `note`, the words the person must see.
pub fn judge_kit(disks: &Value, min_bytes: u64, kit_may_go: bool) -> Value {
    let all = disks.as_array().cloned().unwrap_or_default();
    Value::Array(
        all.iter()
            .map(|d| {
                let why = refusals_kit(d, &all, min_bytes, kit_may_go);
                json!({
                    "upgrade_stick": is_kit(d),
                    "note": if is_kit(d) && why.is_empty() { json!(KIT_NOTE) } else { Value::Null },
                    "name": d["name"], "serial": d["serial"], "size_bytes": d["size_bytes"],
                    "shown_as": format!("{} {} ({:.1} GB)", s(d, "vendor"), s(d, "model"), d["size_bytes"].as_u64().unwrap_or(0) as f64 / 1e9).trim().to_string(),
                    "confirm_word": confirm_word(d),
                    "offered": why.is_empty(),
                    "refused_because": why,
                })
            })
            .collect(),
    )
}

/// The writer's pick, from a FRESH collect: by serial, exact size, the typed
/// word. Any doubt is a refusal. Pure.
#[cfg(test)]
pub fn choose(disks: &Value, serial: &str, size_bytes: u64, typed: &str, min_bytes: u64) -> Result<Value, Vec<String>> {
    choose_kit(disks, serial, size_bytes, typed, min_bytes, false)
}

/// `choose`, where the upgrade_ stick may be the pick (`refusals_kit`).
pub fn choose_kit(disks: &Value, serial: &str, size_bytes: u64, typed: &str, min_bytes: u64, kit_may_go: bool) -> Result<Value, Vec<String>> {
    let all = disks.as_array().cloned().unwrap_or_default();
    let hits: Vec<&Value> = all.iter().filter(|d| !serial.is_empty() && s(d, "serial") == serial).collect();
    let d = match hits.len() {
        0 => return Err(vec!["that stick is not plugged in any more".to_string()]),
        1 => hits[0],
        _ => return Err(vec!["more than one disk has that serial number".to_string()]),
    };
    let mut why = refusals_kit(d, &all, min_bytes, kit_may_go);
    if d["size_bytes"].as_u64() != Some(size_bytes) {
        why.push(format!("its size is not the size you were shown ({} bytes now, {} shown)", d["size_bytes"], size_bytes));
    }
    let word = confirm_word(d);
    if word.is_empty() || typed.trim() != word {
        why.push(format!("the name typed does not match the stick (type {} exactly)", if word.is_empty() { "its name".to_string() } else { format!("\"{}\"", word) }));
    }
    if why.is_empty() { Ok(d.clone()) } else { Err(why) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    fn stick(name: &str, serial: &str, size: u64) -> Value {
        json!({ "name": name, "size_bytes": size, "usb": true, "removable": true, "rotational": false, "read_only": false,
                "vendor": "SanDisk", "model": "Cruzer Blade", "serial": serial,
                "partitions": [{ "name": format!("{}1", name), "label": "MYSTICK", "fs": "vfat", "mounted_at": ["/run/media/pat/MYSTICK"], "swap": false, "holders": [] }] })
    }

    fn system() -> Value {
        json!({ "name": "sda", "size_bytes": 256 * GB, "usb": false, "removable": false, "rotational": false, "read_only": false,
                "vendor": "ATA", "model": "SK hynix SC311", "serial": "EI8AN0001",
                "partitions": [{ "name": "sda1", "mounted_at": ["/boot/efi"], "swap": false, "holders": [] },
                               { "name": "sda3", "mounted_at": ["/"], "swap": false, "holders": [] }] })
    }

    fn one(d: &Value) -> Vec<String> {
        refusals(d, std::slice::from_ref(d), 8 * GB)
    }

    /// The Aspire's kit stick as `go-back sticks` saw it on 2026-11-15 (a
    /// serial-less General UDisk, UPGV0 and UPGDATA, the desktop's own mount).
    fn kit_stick() -> Value {
        json!({ "name": "sdc", "size_bytes": 15_728_640_000u64, "usb": true, "removable": true, "rotational": false, "read_only": false,
                "vendor": "General", "model": "UDisk", "serial": "General_UDisk-0:0",
                "partitions": [{ "name": "sdc1", "label": "UPGV0", "fs": "vfat", "mounted_at": ["/run/media/pat/UPGV0"], "swap": false, "holders": [] },
                               { "name": "sdc2", "label": "UPGDATA", "fs": "exfat", "mounted_at": [], "swap": false, "holders": [] }] })
    }

    #[test]
    fn the_upgrade_stick_may_go_only_after_an_erase() {
        let erased = json!({ "status": "completed", "path_taken": "clean-slate", "windows": { "kept": false, "partition": null } });
        assert!(erased_outcome(&erased));
        // after reclaim (decided 2026-11-19, the owner): only with reclaim's own mark for this conversion
        let kept = json!({ "status": "completed", "path_taken": "keep-windows", "windows": { "kept": true } });
        let job = json!({ "job_id": "j1" });
        assert!(reclaimed(&kept, &job, &json!({ "schema": "reclaimed/1", "job_id": "j1" })));
        assert!(!reclaimed(&kept, &job, &Value::Null));
        assert!(!reclaimed(&kept, &job, &json!({ "schema": "reclaimed/1", "job_id": "another" })));
        assert!(!reclaimed(&kept, &json!({}), &json!({ "schema": "reclaimed/1" })));
        // Windows kept, a stopped conversion, a record that does not say, no record: the stick stays
        for o in [
            json!({ "status": "completed", "path_taken": "keep-windows", "windows": { "kept": true } }),
            json!({ "status": "completed", "path_taken": "clean-slate", "windows": { "kept": true } }),
            json!({ "status": "stopped", "path_taken": "clean-slate", "windows": { "kept": false } }),
            json!({ "status": "completed", "path_taken": "clean-slate" }),
            json!({ "status": "completed", "windows": { "kept": false } }),
            json!({}),
            Value::Null,
        ] {
            assert!(!erased_outcome(&o), "{o}");
        }
        let d = kit_stick();
        let all = [d.clone(), system()];
        // kept as it was: never offered without the erase
        assert_eq!(refusals(&d, &all, 14 * GB).len(), 2);
        assert!(refusals(&d, &all, 14 * GB).iter().all(|w| w.contains("it is the upgrade_ stick")));
        assert!(choose(&json!(all), "General_UDisk-0:0", 15_728_640_000, "UDisk", 14 * GB).is_err());
        // after an erase: offered, with the words that say what is lost; found again by the writer
        assert!(refusals_kit(&d, &all, 14 * GB, true).is_empty());
        let j = judge_kit(&json!(all), 14 * GB, true);
        assert_eq!((&j[0]["offered"], &j[0]["upgrade_stick"], &j[0]["note"]), (&json!(true), &json!(true), &json!(KIT_NOTE)));
        assert_eq!((&j[1]["offered"], &j[1]["upgrade_stick"], &j[1]["note"]), (&json!(false), &json!(false), &Value::Null));
        assert_eq!(choose_kit(&json!(all), "General_UDisk-0:0", 15_728_640_000, "UDisk", 14 * GB, true).unwrap()["name"], "sdc");
        // every other rule still holds for it: the wrong word, too small, in use somewhere that is not the desktop's
        assert!(choose_kit(&json!(all), "General_UDisk-0:0", 15_728_640_000, "yes", 14 * GB, true).is_err());
        assert!(!refusals_kit(&d, &all, 32 * GB, true).is_empty());
        let mut busy = d.clone();
        busy["partitions"][0]["mounted_at"] = json!(["/mnt/somewhere"]);
        assert_eq!(refusals_kit(&busy, &[busy.clone()], 14 * GB, true), vec!["sdc1 is in use at /mnt/somewhere".to_string()]);
        // the system drive is not let through by it
        assert!(!refusals_kit(&system(), &all, 8 * GB, true).is_empty());
        // an ordinary stick's line carries no note
        let plain = judge_kit(&json!([stick("sdd", "4C53", 16 * GB)]), 8 * GB, true);
        assert_eq!((&plain[0]["offered"], &plain[0]["note"]), (&json!(true), &Value::Null));
    }

    #[test]
    fn a_stick_the_kernel_only_guesses_spins_is_still_a_stick() {
        // the Aspire, 2026-09-29: a 16 GB "General UDisk" with rotational=1 and no
        // VPD page B1; its real HDD reported rotational=1 WITH page B1
        let mut d = stick("sdc", "General_UDisk-0:0", 15_664_676_864);
        d["rotational"] = json!(true);
        d["rotation_reported"] = json!(false);
        assert!(refusals(&d, &[d.clone()], 14_000_000_000).is_empty());
        d["rotation_reported"] = json!(true);
        assert!(refusals(&d, &[d.clone()], 14_000_000_000).contains(&"it is a hard drive, not a stick".to_string()));
        d.as_object_mut().unwrap().remove("rotation_reported");
        assert!(refusals(&d, &[d.clone()], 14_000_000_000).contains(&"it is a hard drive, not a stick".to_string()));
    }

    #[test]
    fn a_plain_stick_is_offered() {
        assert!(one(&stick("sdc", "4C530001", 16 * GB)).is_empty());
    }

    #[test]
    fn the_system_disk_is_refused_many_ways() {
        let w = one(&system());
        assert!(w.iter().any(|x| x.contains("not a USB")));
        assert!(w.iter().any(|x| x.contains("running system (sda3 is /)")));
        assert!(w.iter().any(|x| x.contains("sda1 is /boot/efi")));
    }

    #[test]
    fn a_usb_ssd_or_hard_drive_is_refused() {
        let mut d = stick("sdd", "S1", 1000 * GB);
        d["removable"] = json!(false);
        assert!(one(&d).iter().any(|x| x.contains("somebody's backup")));
        d["rotational"] = json!(true);
        assert!(one(&d).iter().any(|x| x.contains("hard drive")));
    }

    #[test]
    fn the_upgrade_stick_is_refused() {
        let mut d = stick("sdc", "S1", 16 * GB);
        d["partitions"][0]["label"] = json!("UPGRADE");
        assert!(one(&d).iter().any(|x| x.contains("the upgrade_ stick")));
        d["partitions"][0]["label"] = json!("UPGDATA");
        assert!(!one(&d).is_empty());
    }

    #[test]
    fn too_small_read_only_no_serial_are_refused() {
        let mut d = stick("sdc", "", 4 * GB);
        d["read_only"] = json!(true);
        let w = one(&d);
        assert!(w.iter().any(|x| x.contains("too small")));
        assert!(w.iter().any(|x| x.contains("read-only")));
        assert!(w.iter().any(|x| x.contains("no serial")));
    }

    #[test]
    fn mounted_elsewhere_or_in_use_is_refused() {
        let mut d = stick("sdc", "S1", 16 * GB);
        d["partitions"][0]["mounted_at"] = json!(["/mnt/backup"]);
        assert!(one(&d).iter().any(|x| x.contains("in use at /mnt/backup")));
        let mut d = stick("sdc", "S1", 16 * GB);
        d["partitions"][0]["holders"] = json!(["dm-0"]);
        assert!(one(&d).iter().any(|x| x.contains("encryption, LVM or RAID")));
        let mut d = stick("sdc", "S1", 16 * GB);
        d["partitions"][0]["swap"] = json!(true);
        assert!(!one(&d).is_empty());
    }

    #[test]
    fn two_disks_with_one_serial_are_both_refused() {
        let all = json!([stick("sdc", "SAME", 16 * GB), stick("sdd", "SAME", 16 * GB)]);
        let j = judge(&all, 8 * GB);
        assert_eq!(j[0]["offered"], false);
        assert_eq!(j[1]["offered"], false);
        assert!(choose(&all, "SAME", 16 * GB, "Cruzer Blade", 8 * GB).is_err());
    }

    #[test]
    fn choose_needs_serial_size_and_the_typed_word() {
        let all = json!([system(), stick("sdc", "4C530001", 16 * GB)]);
        assert_eq!(choose(&all, "4C530001", 16 * GB, "Cruzer Blade", 8 * GB).unwrap()["name"], "sdc");
        assert!(choose(&all, "4C530001", 16 * GB, "yes", 8 * GB).is_err());
        assert!(choose(&all, "4C530001", 16 * GB + 512, "Cruzer Blade", 8 * GB).is_err());
        assert!(choose(&all, "GONE", 16 * GB, "Cruzer Blade", 8 * GB).unwrap_err()[0].contains("not plugged in"));
        // pointing at the system disk by its serial is still refused
        assert!(choose(&all, "EI8AN0001", 256 * GB, "SK hynix SC311", 8 * GB).is_err());
        assert!(choose(&all, "", 16 * GB, "Cruzer Blade", 8 * GB).is_err());
    }

    #[test]
    fn a_swapped_stick_under_the_same_name_is_not_written() {
        // the person picked sdc; it was pulled and another stick became sdc
        let now = json!([stick("sdc", "OTHER", 16 * GB)]);
        assert!(choose(&now, "4C530001", 16 * GB, "Cruzer Blade", 8 * GB).is_err());
    }
}

#[cfg(test)]
mod recordings {
    use super::*;

    /// A real machine's disk list, recorded with `go-back sticks --facts`.
    /// Ground truth for that machine, forever (rule #5).
    #[test]
    fn the_aspire_under_fedora_offers_nothing() {
        let facts: Value = serde_json::from_str(include_str!("../tests/corpus/acer-aspire-a515-51g-fedora-2026-09-27.json")).unwrap();
        let j = judge(&facts, 8_000_000_000);
        let j = j.as_array().unwrap();
        assert_eq!(j.len(), 2);
        assert!(j.iter().all(|d| d["offered"] == false));
        let ssd = j.iter().find(|d| d["name"] == "sdb").unwrap();
        assert!(ssd["refused_because"].to_string().contains("sdb3 is /"));
        let hdd = j.iter().find(|d| d["name"] == "sda").unwrap();
        assert!(hdd["refused_because"].to_string().contains("sda1 is /home"));
    }
}
