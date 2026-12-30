//! "You had these programs; here is the Linux version" (decided 2026-11-07,
//! the owner: a list that names a Linux or web version for each program;
//! settle-in installs nothing, architecture.md Module 3).
//!
//! The job's `harvest.software` (names only) is matched against
//! data/programs.json, compiled in. The table's store entries (Flathub ids,
//! Snap names) carry the date the store's own catalog confirmed them
//! (data/tools/check-programs.py). A program the table does not know is
//! listed as not known, never guessed.
//!
//! The owner, 2026-12-06 (roadmap item 28): a table, each program's state at
//! a glance, a link to download it where this Linux has a version, and "no
//! Ubuntu support, alternative required" (this Linux's name in it) where it
//! has not. The link is the one this system can use: a snap where snapd is
//! (Ubuntu has no Flatpak, so a Flathub link gives it nothing), a Flathub
//! page where Flatpak is, else the maker's own Linux page.

use serde_json::{Value, json};
use std::path::Path;
use std::sync::OnceLock;

const TABLE: &str = include_str!("../../data/programs.json");
const KINDS: [&str; 5] = ["same", "alternative", "web", "built-in", "not-needed"];

pub struct Rule {
    pattern: regress::Regex,
    kind: String,
    linux: String,
    flathub: String,
    snap: String,
    web: String,
    note: String,
}

fn parse(text: &str) -> Result<Vec<Rule>, String> {
    let t: Value = serde_json::from_str(text).map_err(|e| format!("data/programs.json is not JSON ({e})"))?;
    let list = t.get("Programs").and_then(Value::as_array).ok_or("data/programs.json has no Programs list")?;
    let s = |e: &Value, k: &str| e.get(k).and_then(Value::as_str).map(str::to_string).ok_or(format!("data/programs.json: an entry has no {k}"));
    list.iter()
        .map(|e| {
            let m = s(e, "Match")?;
            let kind = s(e, "Kind")?;
            if !KINDS.contains(&kind.as_str()) {
                return Err(format!("data/programs.json: {m}: Kind {kind} is not one of {KINDS:?}"));
            }
            let pattern = regress::Regex::with_flags(&m, "i").map_err(|x| format!("data/programs.json: the pattern {m} does not read ({x})"))?;
            Ok(Rule { pattern, kind, linux: s(e, "Linux")?, flathub: s(e, "Flathub")?, snap: s(e, "Snap")?, web: s(e, "Web")?, note: s(e, "Note")? })
        })
        .collect()
}

fn table() -> &'static [Rule] {
    static T: OnceLock<Vec<Rule>> = OnceLock::new();
    // the table is checked by the tests and by data/tools/check-programs.py; a
    // table that does not read lists every program as not known, never panics
    T.get_or_init(|| parse(TABLE).unwrap_or_default())
}

/// What the installed system can install from, and what it calls itself.
/// Read from the files, root-relative: snapd's own command, Flatpak's own
/// command (flathub.org's Install hands the desktop a .flatpakref that adds
/// Flathub by itself), and os-release's NAME ("Fedora Linux" reads "Fedora").
pub fn system(root: &str) -> Value {
    let r = root.trim_end_matches('/');
    let t = std::fs::read_to_string(format!("{r}/etc/os-release")).unwrap_or_default();
    let name =
        t.lines().find_map(|l| l.strip_prefix("NAME=")).map(|v| v.trim_matches('"').trim_end_matches(" Linux").trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| "Linux".to_string());
    json!({
        "name": name,
        "snap": Path::new(&format!("{r}/usr/bin/snap")).exists(),
        "flatpak": Path::new(&format!("{r}/usr/bin/flatpak")).exists(),
    })
}

/// The list for the public summary. Names only, as the job has them.
pub fn list(job: &Value, root: &str) -> Value {
    list_with(job, table(), &system(root))
}

/// The one link this system can use for a rule, and where it goes.
fn link(r: &Rule, sys: &Value) -> (String, &'static str) {
    if sys["snap"] == json!(true) && !r.snap.is_empty() {
        (format!("https://snapcraft.io/{}", r.snap), "snap")
    } else if sys["flatpak"] == json!(true) && !r.flathub.is_empty() {
        (format!("https://flathub.org/apps/{}", r.flathub), "flathub")
    } else if !r.web.is_empty() {
        (r.web.clone(), "web")
    } else {
        (String::new(), "")
    }
}

fn list_with(job: &Value, rules: &[Rule], sys: &Value) -> Value {
    let Some(sw) = job.pointer("/harvest/software").filter(|v| v.is_object()) else {
        return json!({ "result": "not-in-job" });
    };
    let mut names: Vec<String> = Vec::new();
    for k in ["desktop", "store"] {
        for p in sw.get(k).and_then(Value::as_array).cloned().unwrap_or_default() {
            if let Some(n) = p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) {
                if !names.iter().any(|x| x.eq_ignore_ascii_case(n)) {
                    names.push(n.to_string());
                }
            }
        }
    }
    let mut hits: Vec<(usize, Vec<String>)> = Vec::new();
    let mut unknown = Vec::new();
    let mut not_needed = 0;
    for n in &names {
        match rules.iter().position(|r| r.pattern.find(n).is_some()) {
            Some(i) if rules[i].kind == "not-needed" => not_needed += 1,
            Some(i) => match hits.iter_mut().find(|(j, _)| *j == i) {
                Some((_, had)) => had.push(n.clone()),
                None => hits.push((i, vec![n.clone()])),
            },
            None => unknown.push(n.clone()),
        }
    }
    // the same program first, then a different one, the web, what the desktop does already
    hits.sort_by_key(|(i, had)| (KINDS.iter().position(|k| *k == rules[*i].kind), had[0].to_lowercase()));
    unknown.sort_by_key(|n| n.to_lowercase());
    let items: Vec<Value> = hits
        .iter()
        .map(|(i, had)| {
            let r = &rules[*i];
            let (url, via) = link(r, sys);
            json!({ "had": had, "kind": r.kind, "linux": r.linux, "flathub": r.flathub, "snap": r.snap, "web": r.web, "note": r.note, "link": url, "via": via })
        })
        .collect();
    json!({
        "result": if names.is_empty() { "none" } else { "listed" },
        "system": sys,
        "truncated": sw.get("truncated") == Some(&json!(true)),
        "items": items,
        "unknown": unknown,
        "not_needed": not_needed,
    })
}

/// The name of the Linux in the words, and the link for an item. A summary
/// written by settle-in 0.16 or older has neither: it was written for a
/// system with Flatpak, and its words named "Linux".
fn name_of(p: &Value) -> String {
    p.pointer("/system/name").and_then(Value::as_str).unwrap_or("Linux").to_string()
}

/// "a Fedora version", "an Ubuntu version".
fn a(name: &str) -> String {
    let an = name.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c));
    format!("{} {name}", if an { "an" } else { "a" })
}

fn link_of(it: &Value) -> String {
    if let Some(l) = it.get("link").and_then(Value::as_str) {
        return l.to_string();
    }
    match (it["flathub"].as_str().unwrap_or(""), it["web"].as_str().unwrap_or("")) {
        ("", w) => w.to_string(),
        (f, _) => format!("https://flathub.org/apps/{f}"),
    }
}

/// One row of the table: the program as Windows named it, its state on this
/// Linux, and the one link (or none). The owner's words, 2026-12-06.
fn row(it: &Value, linux_name: &str) -> Value {
    let had = it["had"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let use_ = it["linux"].as_str().unwrap_or("");
    let url = link_of(it);
    let (state, plain) = match it["kind"].as_str() {
        Some("same") if url.is_empty() => ("Runs on Linux".to_string(), format!("no {linux_name} download checked yet")),
        Some("same") => (format!("Runs on {linux_name}"), String::new()),
        Some("alternative") | Some("web") => (format!("No {linux_name} support, alternative required: use {use_}"), String::new()),
        _ => (format!("Not needed: {use_} does this already"), String::new()),
    };
    json!({ "program": had, "state": state, "link": url, "plain": plain, "note": it["note"] })
}

/// The table for the window: one row per known program, the unknown ones
/// folded under one line, and what is left as notes under it.
pub fn table_of(p: &Value) -> Option<Value> {
    if p["result"] != "listed" {
        return None;
    }
    let n = name_of(p);
    let rows: Vec<Value> = p["items"].as_array().cloned().unwrap_or_default().iter().map(|it| row(it, &n)).collect();
    let unknown: Vec<Value> = p["unknown"].as_array().cloned().unwrap_or_default();
    Some(json!({
        "columns": ["Your program on Windows", format!("On {n}"), "Get it"],
        "rows": rows,
        "fold": if unknown.is_empty() { Value::Null } else {
            json!({ "title": format!("{} more we do not know {} version of yet", unknown.len(), a(&n)), "lines": unknown })
        },
        "notes": notes(p),
    }))
}

fn notes(p: &Value) -> Vec<String> {
    let mut l = Vec::new();
    match p["not_needed"].as_u64().unwrap_or(0) {
        0 => {}
        1 => l.push(format!("One more was a driver, a maker's tool or a part of Windows; {} does not need it.", name_of(p))),
        n => l.push(format!("{n} more were drivers, the maker's tools or parts of Windows; {} needs none of them.", name_of(p))),
    }
    if p["truncated"] == json!(true) {
        l.push("Windows' list of programs was cut short, so some may be missing here.".into());
    }
    l
}

/// The section's lines, for the text console (the window draws the table).
pub fn lines(p: &Value) -> Vec<String> {
    let mut l = Vec::new();
    match p["result"].as_str() {
        Some("listed") => {}
        Some("none") => return vec!["Windows listed no programs of yours.".into()],
        _ => return vec!["The list of your Windows programs did not come across, so there is nothing to show here.".into()],
    }
    let n = name_of(p);
    let items = p["items"].as_array().cloned().unwrap_or_default();
    if !items.is_empty() {
        l.push(format!("Windows had these programs. Here is what to use on {n}:"));
    }
    for it in &items {
        let r = row(it, &n);
        let mut line = format!("  {}: {}.", r["program"].as_str().unwrap_or(""), r["state"].as_str().unwrap_or(""));
        match (r["link"].as_str().unwrap_or(""), r["plain"].as_str().unwrap_or("")) {
            ("", "") => {}
            ("", plain) => line.push_str(&format!(" {}{}.", plain[..1].to_uppercase(), &plain[1..])),
            (url, _) => line.push_str(&format!(" Get it at {}.", url.trim_start_matches("https://"))),
        }
        if let Some(note) = it["note"].as_str().filter(|x| !x.is_empty()) {
            line.push(' ');
            line.push_str(note);
        }
        l.push(line);
    }
    let unknown = p["unknown"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>()).unwrap_or_default();
    if !unknown.is_empty() {
        l.push(format!("We do not know {} version of these yet:", a(&n)));
        l.push(format!("  {}", unknown.join(", ")));
    }
    l.extend(notes(p));
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(desktop: &[&str], store: &[&str]) -> Value {
        let d: Vec<Value> = desktop.iter().map(|n| json!({ "name": n })).collect();
        let s: Vec<Value> = store.iter().map(|n| json!({ "name": n })).collect();
        json!({ "harvest": { "software": { "desktop": d, "store": s, "truncated": false } } })
    }

    fn ubuntu() -> Value {
        json!({ "name": "Ubuntu", "snap": true, "flatpak": false })
    }

    fn fedora() -> Value {
        json!({ "name": "Fedora", "snap": false, "flatpak": true })
    }

    #[test]
    fn the_table_reads() {
        let t = parse(TABLE).expect("data/programs.json must read");
        assert!(t.len() > 30, "{}", t.len());
        for r in &t {
            assert!(r.kind == "not-needed" || !r.linux.is_empty());
            assert!(r.kind != "web" || r.web.starts_with("https://"));
        }
        assert!(t.iter().any(|r| r.snap == "spotify"), "the verified snaps are in the table");
    }

    #[test]
    fn a_bad_table_is_refused() {
        assert!(parse(r#"{"Programs":[{"Match":"(","Kind":"same","Linux":"x","Flathub":"","Snap":"","Web":"","Note":""}]}"#).is_err());
        assert!(parse(r#"{"Programs":[{"Match":"x","Kind":"maybe","Linux":"x","Flathub":"","Snap":"","Web":"","Note":""}]}"#).is_err());
        assert!(parse(r#"{"Programs":[{"Match":"x","Kind":"same","Linux":"x","Flathub":"","Web":"","Note":""}]}"#).is_err(), "an entry with no Snap field");
    }

    #[test]
    fn the_system_is_read_from_its_files() {
        let d = std::env::temp_dir().join(format!("settle-in-programs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("etc")).unwrap();
        std::fs::create_dir_all(d.join("usr/bin")).unwrap();
        std::fs::write(d.join("etc/os-release"), "PRETTY_NAME=\"Fedora Linux 45 (Workstation Edition)\"\nNAME=\"Fedora Linux\"\n").unwrap();
        std::fs::write(d.join("usr/bin/flatpak"), "").unwrap();
        let s = system(d.to_str().unwrap());
        assert_eq!(s, json!({ "name": "Fedora", "snap": false, "flatpak": true }));
        std::fs::write(d.join("etc/os-release"), "NAME=\"Ubuntu\"\n").unwrap();
        std::fs::remove_file(d.join("usr/bin/flatpak")).unwrap();
        std::fs::write(d.join("usr/bin/snap"), "").unwrap();
        assert_eq!(system(d.to_str().unwrap()), ubuntu());
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(system("/nowhere-at-all")["name"], "Linux");
    }

    #[test]
    fn matches_sorts_and_counts() {
        let j = job(
            &[
                "Google Chrome",
                "Microsoft Visual C++ 2015-2022 Redistributable (x64)",
                "Microsoft Edge WebView2 Runtime",
                "Microsoft Edge",
                "Zoom Workplace",
                "7-Zip 24.08 (x64)",
                "MyASUS",
                "Microsoft Teams",
                "Some Tool 1.0",
            ],
            &["WhatsApp", "Spotify Music"],
        );
        let p = list_with(&j, table(), &fedora());
        assert_eq!(p["result"], "listed");
        assert_eq!(p["not_needed"], 3, "the runtime, WebView2 and the maker's tool, not the Edge browser");
        assert_eq!(p["unknown"], json!(["Some Tool 1.0"]));
        let kinds: Vec<&str> = p["items"].as_array().unwrap().iter().map(|i| i["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["same", "same", "same", "same", "web", "web", "built-in"]);
        let t = lines(&p).join("\n");
        assert!(t.contains("Here is what to use on Fedora:"), "{t}");
        assert!(t.contains("  Google Chrome: Runs on Fedora. Get it at flathub.org/apps/com.google.Chrome."), "{t}");
        assert!(t.contains("  Microsoft Teams: No Fedora support, alternative required: use Teams in the browser. Get it at teams.microsoft.com."), "{t}");
        assert!(t.contains("  7-Zip 24.08 (x64): Not needed: the desktop's file manager does this already."), "{t}");
        assert!(t.contains("We do not know a Fedora version of these yet:\n  Some Tool 1.0"), "{t}");
        assert!(t.contains("3 more were drivers, the maker's tools or parts of Windows; Fedora needs none of them."), "{t}");
    }

    #[test]
    fn on_ubuntu_the_link_is_a_snap_or_nothing_from_flathub() {
        // the G16, 2026-12-06: Ubuntu 26.04 has snapd and no Flatpak
        let p = list_with(&job(&["Spotify", "Google Chrome", "Mullvad VPN 2025.14.0", "paint.net", "CapCut"], &[]), table(), &ubuntu());
        let t = table_of(&p).unwrap();
        assert_eq!(t["columns"], json!(["Your program on Windows", "On Ubuntu", "Get it"]));
        let by = |name: &str| t["rows"].as_array().unwrap().iter().find(|r| r["program"] == name).cloned().unwrap();
        assert_eq!(by("Spotify")["state"], "Runs on Ubuntu");
        assert_eq!(by("Spotify")["link"], "https://snapcraft.io/spotify");
        // Chrome runs on Linux, but no verified snap: no link that cannot work, and no "no support" that is not true
        assert_eq!(by("Google Chrome")["state"], "Runs on Linux");
        assert_eq!(by("Google Chrome")["link"], "");
        assert_eq!(by("Google Chrome")["plain"], "no Ubuntu download checked yet");
        // the maker's own Linux page works anywhere
        assert_eq!(by("Mullvad VPN 2025.14.0")["link"], "https://mullvad.net/download/vpn/linux");
        assert_eq!(by("paint.net")["state"], "No Ubuntu support, alternative required: use Pinta");
        assert_eq!(by("CapCut")["state"], "No Ubuntu support, alternative required: use CapCut on the web");
        assert_eq!(by("CapCut")["link"], "https://www.capcut.com");
        assert!(!t.to_string().contains("flathub.org"), "nothing on Ubuntu points at Flathub: {t}");
    }

    #[test]
    fn the_unknown_fold_and_the_notes() {
        let p = list_with(&job(&["Some Tool", "Other Tool", "Microsoft Visual C++ 2015"], &[]), table(), &ubuntu());
        let t = table_of(&p).unwrap();
        assert_eq!(t["rows"], json!([]));
        assert_eq!(t["fold"]["title"], "2 more we do not know an Ubuntu version of yet");
        assert_eq!(t["fold"]["lines"], json!(["Other Tool", "Some Tool"]));
        assert_eq!(t["notes"], json!(["One more was a driver, a maker's tool or a part of Windows; Ubuntu does not need it."]));
        assert!(table_of(&list_with(&job(&[], &[]), table(), &ubuntu())).is_none());
    }

    #[test]
    fn the_g16s_store_names_and_windows_parts() {
        // names from the G16's own inventory (2026-12-06): Store package ids and the names the Store gives
        let p = list_with(
            &job(
                &[],
                &[
                    "Visual Studio Code",
                    "OneDrive",
                    "Outlook for Windows",
                    "Microsoft.WindowsNotepad",
                    "Microsoft.BingNews",
                    "WinAppRuntime.Main.1.8",
                    "B9ECED6F.ASUSPCAssistant",
                    "Dolby Access",
                    "Game Bar",
                    "MicrosoftCorporationII.WindowsSubsystemForLinux",
                    "Claude",
                ],
            ),
            table(),
            &ubuntu(),
        );
        assert_eq!(p["unknown"], json!(["Claude"]));
        assert_eq!(p["not_needed"], 6);
        let linux: Vec<&str> = p["items"].as_array().unwrap().iter().map(|i| i["linux"].as_str().unwrap()).collect();
        assert_eq!(linux, ["Visual Studio Code", "OneDrive in the browser", "Outlook on the web", "the Text Editor"]);
        assert_eq!(p["items"][0]["link"], "https://snapcraft.io/code");
    }

    #[test]
    fn a_summary_from_before_the_table_still_reads() {
        // settle-in 0.16 wrote no system and no link: the words name Linux and keep the Flathub page
        let old = json!({ "result": "listed", "truncated": false, "not_needed": 0, "unknown": [],
            "items": [{ "had": ["Spotify"], "kind": "same", "linux": "Spotify", "flathub": "com.spotify.Client", "web": "", "note": "" }] });
        let t = table_of(&old).unwrap();
        assert_eq!(t["rows"][0]["state"], "Runs on Linux");
        assert_eq!(t["rows"][0]["link"], "https://flathub.org/apps/com.spotify.Client");
    }

    #[test]
    fn two_names_one_program_is_one_line() {
        let p = list_with(&job(&["Zoom", "Zoom Workplace"], &[]), table(), &fedora());
        assert_eq!(p["items"].as_array().unwrap().len(), 1);
        assert!(lines(&p)[1].starts_with("  Zoom, Zoom Workplace: Runs on Fedora."));
    }

    #[test]
    fn nothing_and_old_jobs_and_cut_short() {
        assert_eq!(lines(&list_with(&json!({ "harvest": {} }), table(), &ubuntu()))[0], "The list of your Windows programs did not come across, so there is nothing to show here.");
        assert_eq!(lines(&list_with(&job(&[], &[]), table(), &ubuntu()))[0], "Windows listed no programs of yours.");
        let mut j = job(&["Some Tool"], &[]);
        j["harvest"]["software"]["truncated"] = json!(true);
        assert!(lines(&list_with(&j, table(), &ubuntu())).last().unwrap().contains("cut short"));
    }
}
