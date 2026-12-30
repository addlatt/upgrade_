//! settle-in: the first startup of the new Linux system (architecture.md,
//! "Module 3: settle-in" and "It runs on any Linux", decided 2026-09-27).
//!
//! One self-contained program, the same file on every distribution. It
//! reads only the handoff folder the installer adapter filled
//! (/var/lib/upgrade_/: job.json, outcome.json, the Wi-Fi password files)
//! and works through kernel interfaces and file formats every desktop
//! distribution shares.
//!
//!   settle-in first-start [--root DIR] [--rtc DEVICE]
//!       Before the network, once: the clock, then Wi-Fi. Writes its report
//!       to /var/lib/upgrade_/settle-in/report.json (root-only) and a done
//!       marker. --root runs it against a copy of a system (tests); --rtc
//!       names the hardware clock device (default /dev/rtc0).
//!   settle-in summary [--root DIR] [--text]
//!       The screen, as JSON sections (the window) or as text (a console),
//!       from the public summary. No root needed; no secret in it.
//!   settle-in remove-old-boot-entry [--root DIR]
//!       The button (root, through pkexec): re-checks everything, then removes
//!       firmware entries that point at Windows on a partition that no longer
//!       exists. Prints what it did as JSON.
//!   settle-in go-back screen [--root DIR] [--text]
//!       "Go back to Windows": the first screen (the cost, which Windows it
//!       was, which one comes back), as JSON sections or text. No root.
//!   settle-in go-back sticks [--root DIR] [--min-bytes N] [--facts]
//!       Every disk, and the rules it breaks (R16 on Linux); only a disk
//!       that breaks none is offered. --facts prints the raw facts instead
//!       (a recording, replayable in tests). Read-only, no root.
//!   settle-in go-back walkaway plan [--root DIR] [--language xx-yy]
//!   settle-in go-back walkaway prepare --sentence S --account NAME --serial S --size N --typed MODEL
//!   settle-in go-back walkaway undo
//!       The walk-away way back after an erase (RISKS R33): the plan
//!       (read-only), then the one writer (root, through pkexec), which
//!       downloads Windows from Microsoft's catalog, writes the stick, reads
//!       it back and sets a one-time start from it; undo takes that start
//!       back. The guided stick (`go-back downloads`, `check`, `write`) left
//!       the product with roadmap item 20.
//!   settle-in rollback [--root DIR] [--stick DIR] [--dry-run]
//!       Windows first again on a computer converted with Windows kept (root,
//!       through pkexec; decided 2026-10-12, the owner: the rollback runs from
//!       the Linux side). Windows' loader back in its slot, the fallback loader
//!       back from the stick's snapshot, a marker for the guard in Windows, the
//!       firmware's order with Windows first. Deletes nothing. The kit stick
//!       must be in (--stick names its mount; else it is found by label).
//!       --dry-run prints the plan and changes nothing. The result as JSON.
//!   settle-in reclaim plan [--root DIR] [--windows-mount DIR]
//!       Reclaim (RISKS R41), the plan only: which partitions are Windows',
//!       where Linux moves, what is lost, or every reason to refuse. Reads
//!       the disk and the Windows partition (mounted read-only by the caller
//!       at DIR); writes nothing.
//!   settle-in reclaim words
//!       The window's first page, before anything is read. No root.
//!   settle-in reclaim check [--root DIR]
//!       The plan with Windows read (root: it mounts Windows read-only with
//!       ntfs-3g and unmounts it), and the words for it. Writes nothing.
//!   settle-in reclaim arm --typed SENTENCE [--root DIR]
//!   settle-in reclaim disarm [--root DIR]
//!       The arm (root, through pkexec): everything checked again, then the
//!       order and the marker onto the kit stick and a one-time start from
//!       it. Nothing on the internal disk changes; disarm takes it back.
//!       "Restart now" in the window is the commit line.
//!   settle-in reclaim run --stick DIR
//!       On the kit stick (its reclaim kickstart, upg.mode=reclaim): checks
//!       once more, commits, moves Linux, writes the table, grows /, puts the
//!       startup back without Windows, restarts. Resumes after a power cut.
//!   settle-in pull plan --windows-mount DIR --home DIR [--root DIR]
//!       Bring the files home (decided 2026-11-07, the owner), the plan only:
//!       the folder map walked on the Windows partition (mounted read-only by
//!       the caller at DIR), what is copied where into the person's home, what
//!       is not and why, or every reason to refuse. Writes nothing.
//!   settle-in pull check [--key-stdin]
//!       The plan (root, through pkexec), with Windows found, unlocked with
//!       the carried recovery key (or one typed, on stdin) and mounted
//!       read-only by us, then closed again; and the words for it.
//!   settle-in pull run [--key-stdin]
//!       The copy (root): the plan again, then every file copied into the
//!       person's folders and checked by its hash, resumable; then the
//!       recovery key deleted here and from the stick. Prints `progress`
//!       lines, then the result. Windows is never written.
//!   settle-in --version

mod awake;
mod bookmarks;
mod bootentry;
mod civil;
mod clock;
mod console_hook;
mod efi;
mod goback;
mod gpt;
mod graphics;
mod walkaway;
// Reclaim's writers (the table writer, the move, the run from the stick):
// built and tested on images; not yet held on the rig (RISKS R41, V15).
mod gpttable;
mod hw;
mod ntfsread;
mod power;
mod programs;
mod pull;
mod pullrun;
mod reclaim;
mod reclaimrun;
mod rollback;
mod ssh;
mod sticks;
mod stickwrite;
mod summary;
mod wifi;
mod zone;

use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const HANDOFF: &str = "var/lib/upgrade_";

pub(crate) fn read_json(path: &str) -> Result<Value, String> {
    let t = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    serde_json::from_str(&t).map_err(|e| format!("{} is not JSON ({})", path, e))
}

/// Root-only, whole or not at all.
fn save(path: &str, v: &Value) -> Result<(), String> {
    let tmp = format!("{}.part", path);
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).map_err(|e| format!("{}: {}", tmp, e))?;
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())? + "\n";
    f.write_all(text.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| format!("{}: {}", tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {}", path, e))
}

/// The public summary: readable by the person's window, holds no secret.
fn save_public(root: &str, v: &Value) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let dir = format!("{}/{}", root.trim_end_matches('/'), summary::PUBLIC_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir, e))?;
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
    let path = format!("{}/summary.json", dir);
    let tmp = format!("{}.part", path);
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(&tmp).map_err(|e| format!("{}: {}", tmp, e))?;
    f.write_all((serde_json::to_string_pretty(v).map_err(|e| e.to_string())? + "\n").as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {}", path, e))
}

/// The pull's result in the public summary: counts and folders, no file
/// names (the window shows the names from the run itself).
pub(crate) fn record_pull(r: &str, out: &Value) -> Result<(), String> {
    let root = if r.is_empty() { "/" } else { r };
    let mut s = public_summary(root)?;
    let folders: Vec<Value> = out["folders"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|f| {
            json!({
                "name": f["name"], "to": f["to"],
                "copied": f["copied"].as_u64().unwrap_or(0) + f["already_copied"].as_u64().unwrap_or(0),
                "bytes": f["bytes"], "failed": f["failed"].as_array().map_or(0, Vec::len),
                "renamed": f["renamed"].as_array().map_or(0, Vec::len), "in_onedrive": f["in_onedrive"],
            })
        })
        .collect();
    let bookmarks: Vec<Value> = out["bookmarks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|b| json!({ "browser": b["browser"], "result": b["result"], "bookmarks": b["bookmarks"], "why": b["why"], "file_name": b["file"].as_str().and_then(|f| f.rsplit('/').next()) }))
        .collect();
    s["files"] = json!({ "result": out["result"], "chosen": out["chosen"], "why": out["why"], "folders": folders, "bytes": out["bytes"], "key": out["key"], "bookmarks": bookmarks });
    save_public(root, &s)
}

pub(crate) fn public_summary(root: &str) -> Result<Value, String> {
    read_json(&format!("{}/{}/summary.json", root.trim_end_matches('/'), summary::PUBLIC_DIR))
}

fn remove_old_boot_entry(root: &str) -> i32 {
    // SAFETY: geteuid has no preconditions.
    if root == "/" && unsafe { libc::geteuid() } != 0 {
        eprintln!("settle-in: removing a startup entry needs administrator rights (run it through pkexec)");
        return 1;
    }
    let handoff = format!("{}/{}", root.trim_end_matches('/'), HANDOFF);
    let job = match read_json(&format!("{}/job.json", handoff)) {
        Ok(j) if j.get("schema") == Some(&json!("job/1")) => j,
        Ok(_) | Err(_) => {
            println!("{}", json!({ "result": "refused", "why": "the job is not readable, so whether Windows was kept is not known" }));
            return 1;
        }
    };
    let out = bootentry::remove(root, &job);
    let report_path = format!("{}/settle-in/report.json", handoff);
    if let Ok(mut rep) = read_json(&report_path) {
        rep["old_boot_entry_removal"] = json!({ "at_utc": now_iso(), "outcome": out.clone() });
        let _ = save(&report_path, &rep);
    }
    if let Ok(mut s) = public_summary(root) {
        if out["result"] == "removed" || out["result"] == "nothing-to-remove" {
            s["old_boot_entry"] = json!({ "offered": false, "removed": out.get("removed").cloned().unwrap_or(json!([])) });
        } else {
            s["old_boot_entry"]["last_attempt"] = out.clone();
        }
        let _ = save_public(root, &s);
    }
    println!("{}", out);
    if out["result"] == "removed" || out["result"] == "nothing-to-remove" { 0 } else { 1 }
}

fn now_iso() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    civil::iso_utc(t)
}

fn exists(p: &str) -> bool {
    std::path::Path::new(p).exists()
}

fn first_start(root: &str, rtc: &str) -> i32 {
    let r = root.trim_end_matches('/');
    let handoff = format!("{}/{}", r, HANDOFF);
    let state = format!("{}/settle-in", handoff);
    let done = format!("{}/first-start.done", state);
    let report_path = format!("{}/report.json", state);
    if !exists(&format!("{}/job.json", handoff)) {
        println!("settle-in: no handoff folder ({}); this system was not installed by upgrade_, nothing to do", handoff);
        return 0;
    }
    if exists(&done) {
        println!("settle-in: first startup already done ({})", done);
        return 0;
    }
    // a reader that meets a version it does not understand refuses, not guesses
    let job = match read_json(&format!("{}/job.json", handoff)) {
        Ok(j) if j.get("schema") == Some(&json!("job/1")) => j,
        Ok(j) => {
            eprintln!("settle-in: job schema {} is not job/1; refusing", j.get("schema").unwrap_or(&Value::Null));
            return 2;
        }
        Err(e) => {
            eprintln!("settle-in: {}", e);
            return 2;
        }
    };
    let outcome = match read_json(&format!("{}/outcome.json", handoff)) {
        Ok(o) if o.get("schema") == Some(&json!("outcome/1")) => o,
        Ok(o) => {
            eprintln!("settle-in: outcome schema {} is not outcome/1; refusing", o.get("schema").unwrap_or(&Value::Null));
            return 2;
        }
        Err(e) => {
            eprintln!("settle-in: {}", e);
            return 2;
        }
    };
    if let Err(e) = std::fs::create_dir_all(&state) {
        eprintln!("settle-in: {}: {}", state, e);
        return 2;
    }
    let earlier = read_json(&report_path).ok();
    let iana = job.pointer("/harvest/clock/iana").and_then(Value::as_str).unwrap_or("").to_string();
    let zone = zone::Zone::load(root, &iana);
    let mut report = json!({
        "schema": "settle-in-report/1",
        "settle_in_version": VERSION,
        "job_id": job.get("job_id"),
        "started_utc": now_iso(),
        "floor": {
            "uefi": exists(&format!("{}/sys/firmware/efi", r)),
            "systemd": exists(&format!("{}/run/systemd/system", r)),
            "networkmanager": wifi::has_networkmanager(root),
            "virtual_machine": clock::is_virtual(root),
            "zone_rules": match &zone { Ok(_) => json!(iana), Err(e) => json!(format!("missing: {}", e)) },
        },
    });

    // --- the clock, first: before anything time-sensitive, before the network
    let clock_before = earlier.as_ref().and_then(|e| e.pointer("/clock/result")).and_then(Value::as_str).map(str::to_string);
    report["clock"] = if clock_before.as_deref() == Some("attempting") {
        // a crash or power cut in the middle: never correct twice
        json!({ "result": "left-alone", "why": "an earlier attempt was interrupted; the clock is not corrected twice" })
    } else {
        match clock::evidence(&job, &outcome, clock::is_virtual(root)) {
            Err(why) => json!({ "result": "left-alone", "why": why }),
            Ok(ev) => {
                report["clock"] = json!({ "result": "attempting" });
                if let Err(e) = save(&report_path, &report) {
                    eprintln!("settle-in: cannot record the attempt, so the clock is not touched: {}", e);
                    json!({ "result": "left-alone", "why": format!("the attempt could not be recorded first ({})", e) })
                } else {
                    let created = job.get("created_utc").and_then(Value::as_str).and_then(civil::parse_iso_utc).unwrap_or(0);
                    let mut m = hw::Real { rtc_path: rtc.to_string() };
                    // R36 (decided 2026-10-10): on the keep-Windows path the hardware clock stays local time
                    let keep_windows = job.pointer("/intent/path").and_then(Value::as_str) == Some("keep-windows");
                    clock::run(&mut m, root, &ev, zone.as_ref().ok(), created, &outcome, keep_windows)
                }
            }
        }
    };
    println!("settle-in: clock: {} {}", report["clock"]["result"], report["clock"].get("why").map(|w| w.to_string()).unwrap_or_default());

    // --- Wi-Fi
    report["wifi"] = wifi::run(root, &handoff, &job);
    println!("settle-in: wifi: {} ({} created)", report["wifi"]["result"], report["wifi"].get("created").unwrap_or(&json!(0)));
    // remote access, only if Windows had it on (decided 2026-10-04)
    report["ssh"] = ssh::run(root, &job);
    println!("settle-in: ssh: {} {}", report["ssh"]["result"], report["ssh"].get("why").map(|w| w.to_string()).unwrap_or_default());

    // --- our own one-time entry: removed automatically (the owner, 2026-09-27)
    report["own_boot_entry"] = bootentry::remove_ours(root, &outcome);
    println!("settle-in: own boot entry: {}", report["own_boot_entry"]["result"]);

    // --- the old boot entry: only looked at here; removing is the person's button
    report["old_boot_entry"] = bootentry::describe(&bootentry::plan(&bootentry::facts(root, &job)));
    println!("settle-in: old boot entry offered: {} {}", report["old_boot_entry"]["offered"], report["old_boot_entry"]["why_not"]);

    // --- reclaim (RISKS R41): its app entry, on the keep-Windows path only.
    // Placed here, not by the installer, so the installer's golden stays as it is.
    report["reclaim_entry"] = json!(reclaim_entry(root, &job));
    println!("settle-in: reclaim entry: {}", report["reclaim_entry"]);
    // --- the graphics card: which driver an NVIDIA card is on (R47). Read only, and last:
    // it may wait for a driver to attach (graphics::WAIT_S), and nothing above should wait with it.
    report["graphics"] = graphics::run(root);
    println!("settle-in: graphics: {} {}", report["graphics"]["result"], report["graphics"]["cards"]);
    if let Err(e) = save_public(root, &summary::build(root, &report, &job)) {
        eprintln!("settle-in: the summary for the window could not be written: {}", e);
    }

    report["finished_utc"] = json!(now_iso());
    if let Err(e) = save(&report_path, &report) {
        eprintln!("settle-in: {}", e);
        return 2;
    }
    if let Err(e) = std::fs::write(&done, format!("{}\n", now_iso())) {
        eprintln!("settle-in: {}: {}", done, e);
        return 2;
    }
    println!("settle-in: report written: {}", report_path);
    0
}

const RECLAIM_DESKTOP: &str = include_str!("../linux/upgrade_-reclaim.desktop");

/// "Free up Windows' space" in the app menu, when Windows was kept.
fn reclaim_entry(root: &str, job: &Value) -> &'static str {
    use std::os::unix::fs::PermissionsExt;
    if !job.pointer("/intent/path").and_then(Value::as_str).is_some_and(|p| p.eq_ignore_ascii_case("keep-windows")) {
        return "not offered: Windows was not kept";
    }
    let dir = format!("{}/usr/share/applications", root.trim_end_matches('/'));
    let path = format!("{}/upgrade_-reclaim.desktop", dir);
    let ok = std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, RECLAIM_DESKTOP).is_ok() && std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).is_ok();
    if ok { "placed" } else { "could not be placed" }
}

fn go_back(args: &[String], root: &str) -> i32 {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    match args.first().map(String::as_str) {
        Some("screen") => {
            let summary = public_summary(root).ok();
            let before = goback::windows_before(summary.as_ref());
            // a kept Windows: the way back is the rollback (decided 2026-10-12, the owner)
            if summary.as_ref().and_then(|s| s.get("windows_kept")) == Some(&json!(true)) {
                let s = goback::kept_screen(&before);
                if args.iter().any(|a| a == "--text") {
                    print!("{}", summary::text(&s));
                } else {
                    println!("{}", s);
                }
                return 0;
            }
            let pc = goback::this_computer(root);
            let off = goback::offer(&before, &pc);
            let mut s = goback::screen(&before, &pc, &off);
            if args.iter().any(|a| a == "--text") {
                print!("{}", summary::text(&s));
            } else {
                s["facts"] = json!({ "before": before, "this_computer": pc, "offer": off });
                println!("{}", s);
            }
            0
        }
        Some("walkaway") => walkaway_cmd(&args[1..], root),
        Some("sticks") => {
            let facts = sticks::collect(root);
            if args.iter().any(|a| a == "--facts") {
                println!("{}", serde_json::to_string_pretty(&facts).unwrap_or_default());
            } else {
                let min = opt("--min-bytes").and_then(|m| m.parse().ok()).unwrap_or(8_000_000_000u64);
                println!("{}", sticks::judge_kit(&facts, min, sticks::kit_may_go(root)));
            }
            0
        }
        _ => {
            eprintln!("usage: settle-in go-back screen [--root DIR] [--text] | sticks [--root DIR] [--min-bytes N] [--facts] | walkaway plan|prepare|undo");
            64
        }
    }
}

/// "xx-yy" from LANG ("en_US.UTF-8" -> "en-us"), for Microsoft's catalog.
fn catalog_language(opt: Option<String>) -> String {
    let l = opt.or_else(|| std::env::var("LANG").ok()).unwrap_or_default();
    let l = l.split('.').next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    if l.len() == 5 { l } else { "en-us".into() }
}

/// The walk-away way back (RISKS R33): `plan` (read-only) and `prepare` (root).
fn walkaway_cmd(args: &[String], root: &str) -> i32 {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let before = goback::windows_before(public_summary(root).ok().as_ref());
    let pc = goback::this_computer(root);
    let off = goback::offer(&before, &pc);
    let edition = walkaway::catalog_edition(&before);
    let language = catalog_language(opt("--language"));
    let facts = sticks::collect(root);
    let drives = walkaway::drives(root, &facts);
    match args.first().map(String::as_str) {
        Some("plan") => {
            let mut plan = json!({
                "before": before, "this_computer": pc, "offer": off, "edition": edition, "language": language,
                "drives": match &drives { Ok(d) => json!(d), Err(e) => json!({ "refused": e }) },
                "sentence": walkaway::SENTENCE,
            });
            plan["words"] = walkaway::words(&plan);
            println!("{}", plan);
            0
        }
        Some("undo") => {
            // SAFETY: geteuid has no preconditions.
            if unsafe { libc::geteuid() } != 0 {
                println!("{}", json!({ "result": "stopped", "why": "undoing the one-time start needs administrator rights (run it through pkexec)" }));
                return 1;
            }
            match walkaway::undo() {
                Ok(v) => {
                    println!("{}", v);
                    0
                }
                Err(e) => {
                    println!("{}", json!({ "result": "stopped", "why": e }));
                    1
                }
            }
        }
        Some("prepare") => {
            let started = now_iso();
            let mut steps: Vec<Value> = Vec::new();
            let finish = |steps: &mut Vec<Value>, result: Value| -> i32 {
                let ok = result["result"] == "ready";
                // SAFETY: geteuid has no preconditions.
                if unsafe { libc::geteuid() } == 0 {
                    let dir = format!("{}/var/lib/upgrade_-go-back", root.trim_end_matches('/'));
                    let rec = json!({ "schema": "go-back-walkaway/1", "settle_in_version": VERSION, "started_utc": started, "finished_utc": now_iso(), "steps": steps, "result": result });
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
                    let _ = save(&format!("{}/walkaway-{}.json", dir, started.replace(':', "")), &rec);
                }
                println!("{}", result);
                if ok { 0 } else { 1 }
            };
            let stop = |steps: &mut Vec<Value>, step: &str, why: String| -> i32 {
                eprintln!("{}", json!({ "step": step, "ok": false, "why": why }));
                steps.push(json!({ "step": step, "ok": false, "why": why }));
                finish(steps, json!({ "result": "stopped", "stopped_at": step, "why": why, "computer_changed": false }))
            };
            macro_rules! ok {
                ($step:expr, $detail:expr) => {{
                    eprintln!("{}", json!({ "step": $step, "ok": true }));
                    steps.push(json!({ "step": $step, "ok": true, "detail": $detail }));
                }};
            }
            // each step says when it starts, so the window can name it and show
            // that it is working even where there is no percentage (2026-10-03)
            let begin = |step: &str| eprintln!("{}", json!({ "step": step, "start": true }));
            // no sleep from here to the end of prepare (item 16, R33: GNOME slept 15 minutes in on
            // 2026-10-04, KDE 45 minutes in on 2026-10-28); what was held goes in the record
            // the charger (decided 2026-12-12, the owner): the way back writes Windows to the
            // stick and then reinstalls it; the window waited for the charger before this
            if root == "/" && power::on_battery("") {
                return finish(&mut steps, json!({ "result": "refused", "why": power::REFUSED, "computer_changed": false }));
            }
            let mut awake = awake::hold("preparing the way back to Windows");
            steps.push(json!({ "step": "awake", "ok": awake.held(), "detail": { "what": awake.what(), "words": awake.words() } }));
            // SAFETY: geteuid has no preconditions.
            if unsafe { libc::geteuid() } != 0 {
                return stop(&mut steps, "rights", "preparing the way back needs administrator rights (run it through pkexec)".into());
            }
            // 1. the person's decision, exactly
            if opt("--sentence").as_deref() != Some(walkaway::SENTENCE) {
                return stop(&mut steps, "consent", "the sentence was not typed exactly".into());
            }
            let account = opt("--account").unwrap_or_default();
            if !walkaway::account_ok(&account) {
                return stop(&mut steps, "consent", format!("\"{}\" cannot be a Windows account name", account));
            }
            let Some(windows) = off["windows"].as_str().map(str::to_string) else {
                return stop(&mut steps, "which-windows", off["why"].as_str().unwrap_or("no Windows fits this computer").to_string());
            };
            ok!("consent", json!({ "windows": windows, "edition": edition, "language": language, "account": account }));
            // 2. the drives to erase, named now; the gate finds them again
            begin("drives");
            let drives = match drives {
                Ok(d) => d,
                Err(e) => return stop(&mut steps, "drives", e),
            };
            ok!("drives", json!(drives));
            // 3. room to work
            let cache = opt("--cache").unwrap_or_else(|| format!("{}/var/cache/upgrade_-go-back", root.trim_end_matches('/')));
            if let Err(e) = std::fs::create_dir_all(&cache) {
                return stop(&mut steps, "room", format!("{}: {}", cache, e));
            }
            let _ = std::fs::set_permissions(&cache, std::os::unix::fs::PermissionsExt::from_mode(0o700));
            begin("room");
            let free = walkaway::free_bytes(&cache);
            if free < 14_000_000_000 {
                return stop(&mut steps, "room", format!("this computer needs 14 GB free to prepare Windows; it has {:.1} GB", free as f64 / 1e9));
            }
            // 4. Microsoft's catalog, then its file
            let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_string_lossy().to_string())).unwrap_or_default();
            let tool = |n: &str| opt(&format!("--{}", n)).unwrap_or_else(|| format!("{}/{}", exe_dir, n));
            begin("catalog");
            let xml = match walkaway::fetch_catalog(&windows, &cache, &tool("cabextract")) {
                Ok(x) => x,
                Err(e) => return stop(&mut steps, "catalog", e),
            };
            let entry = match walkaway::pick(&xml, &language, edition).or_else(|_| walkaway::pick(&xml, "en-us", edition)) {
                Ok(e) => e,
                Err(e) => return stop(&mut steps, "catalog", e),
            };
            ok!("catalog", entry.clone());
            begin("download");
            let esd = match walkaway::download(&entry, &cache) {
                Ok(p) => p,
                Err(e) => return stop(&mut steps, "download", e),
            };
            ok!("download", json!({ "file": esd, "sha1": entry["sha1"], "size": entry["size"] }));
            // 5. the stick's files
            let tree = format!("{}/stick-{}", cache, started.replace(':', ""));
            begin("build");
            let built = match walkaway::build_tree(&esd, edition, &account, &tree, &tool("upgrade-gate.exe"), &tool("wimlib-imagex")) {
                Ok(b) => b,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&tree);
                    return stop(&mut steps, "build", e);
                }
            };
            // Wi-Fi comes along (decided 2026-10-02): profiles onto the stick, names into the job
            begin("wifi");
            let wifi = match walkaway::carry_wifi(root, &tree) {
                Ok(w) => w,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&tree);
                    return stop(&mut steps, "wifi", e);
                }
            };
            ok!("wifi", json!(wifi));
            // the clock and remote access come along too (decided 2026-10-04)
            let forward = read_json(&format!("{}/var/lib/upgrade_/job.json", root.trim_end_matches('/'))).ok();
            let clock = walkaway::clock(root, forward.as_ref());
            ok!("clock", clock.clone());
            let ssh = match walkaway::carry_ssh(root, &opt("--linux-user").or_else(|| walkaway::person(root)).unwrap_or_default(), &tree) {
                Ok(s) => s,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&tree);
                    return stop(&mut steps, "ssh", e);
                }
            };
            ok!("ssh", ssh.clone());
            let edition_name = goback::edition_name(&before, Some(&windows)).unwrap_or_else(|| format!("Windows {}", windows));
            let job_id = format!("go-back-{}", started.replace([':', '-'], ""));
            let job =
                walkaway::job(&job_id, &started, walkaway::SENTENCE, &windows, edition, &edition_name, &entry["language"].as_str().unwrap_or("en-us").to_string(), &account, &drives, &entry, &wifi);
            let mut job = job;
            job["clock"] = clock;
            job["ssh"] = ssh;
            let job_path = format!("{}/upgrade_/go-back.json", tree);
            if let Err(e) = std::fs::write(&job_path, serde_json::to_string_pretty(&job).unwrap_or_default()) {
                let _ = std::fs::remove_dir_all(&tree);
                return stop(&mut steps, "build", format!("{}: {}", job_path, e));
            }
            ok!("build", json!({ "tree": tree, "built": built, "job_id": job_id }));
            // 6. the stick (R16's rules, in stickwrite)
            let req = stickwrite::Request {
                tree: tree.clone(),
                want: Some(windows.clone()),
                serial: opt("--serial").unwrap_or_default(),
                size_bytes: opt("--size").and_then(|v| v.parse().ok()).unwrap_or(0),
                typed: opt("--typed").unwrap_or_default(),
                image: opt("--image"),
                wimlib: tool("wimlib-imagex"),
                root: root.to_string(),
            };
            begin("stick");
            let w = stickwrite::write(&req);
            let _ = std::fs::remove_dir_all(&tree);
            if w["result"] != "written" {
                steps.push(json!({ "step": "stick", "ok": false, "detail": w }));
                return finish(&mut steps, json!({ "result": "stopped", "stopped_at": "stick", "why": w["why"], "stick_changed": w["stick_changed"], "computer_changed": false }));
            }
            let stick_name = w["steps"].as_array().into_iter().flatten().find(|s| s["step"] == "find-stick").and_then(|s| s["detail"]["name"].as_str()).unwrap_or("").to_string();
            ok!("stick", json!({ "name": stick_name, "steps": w["steps"] }));
            // 7. start from the stick once, at the next restart
            if req.image.is_some() || args.iter().any(|a| a == "--no-boot-entry") {
                return finish(&mut steps, json!({ "result": "ready", "job_id": job_id, "boot_once": null, "note": "no boot entry: a test image, or asked not to" }));
            }
            begin("boot-once");
            let usb_disks = sticks::collect(root).as_array().map(|a| a.iter().filter(|d| d["usb"] == json!(true)).count()).unwrap_or(0);
            match walkaway::boot_once(&stick_name, usb_disks) {
                Ok(b) => {
                    ok!("boot-once", b.clone());
                    finish(&mut steps, json!({ "result": "ready", "job_id": job_id, "boot_once": b }))
                }
                Err(e) => stop(&mut steps, "boot-once", format!("the computer could not be told to start from the stick once ({}); the stick is ready, nothing on this computer changed", e)),
            }
        }
        _ => {
            eprintln!(
                "usage: settle-in go-back walkaway plan [--language xx-yy] | prepare --sentence S --account NAME --serial S --size N --typed MODEL [--language xx-yy] [--cache DIR] [--image NEWFILE] [--no-boot-entry]"
            );
            64
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str, default: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| default.to_string());
    match args.first().map(String::as_str) {
        Some("--version") => println!("settle-in {}", VERSION),
        Some("first-start") => std::process::exit(first_start(&opt("--root", "/"), &opt("--rtc", "/dev/rtc0"))),
        Some("summary") => match public_summary(&opt("--root", "/")) {
            Ok(s) => {
                let sec = summary::sections(&s);
                if args.iter().any(|a| a == "--text") { print!("{}", summary::text(&sec)) } else { println!("{}", sec) }
            }
            Err(e) => {
                eprintln!("settle-in: no summary yet ({})", e);
                std::process::exit(1);
            }
        },
        Some("go-back") => std::process::exit(go_back(&args[1..], &opt("--root", "/"))),
        Some("remove-old-boot-entry") => std::process::exit(remove_old_boot_entry(&opt("--root", "/"))),
        Some("console-hook") => std::process::exit(console_hook::run(&opt("--root", "/"))),
        // the bench's handle on the sleep lock (roadmap item 16, R33): take the product's own lock,
        // say what was held, keep it for N seconds, give it back. It does nothing else.
        Some("awake") => {
            let secs: u64 = opt("--for", "60").parse().unwrap_or(60);
            let mut a = awake::hold("a test of the sleep lock");
            println!("{}", json!({ "held": a.held(), "what": a.what(), "words": a.words(), "seconds": secs }));
            std::thread::sleep(std::time::Duration::from_secs(secs));
            let still = a.held();
            drop(a);
            println!("{}", json!({ "held_to_the_end": still }));
            std::process::exit(if still { 0 } else { 1 });
        }
        Some("reclaim") => {
            let root = opt("--root", "/");
            // the other partitions to delete with Windows (decided 2026-12-12, the owner): absent is
            // the recommendation, "none" is none, else their numbers ("2,4,7")
            let also = match args.iter().position(|a| a == "--delete-also").and_then(|i| args.get(i + 1)) {
                None => None,
                Some(v) if v == "none" => Some(vec![]),
                Some(v) => match v.split(',').map(|n| n.trim().parse::<u32>()).collect::<Result<Vec<_>, _>>() {
                    Ok(l) => Some(l),
                    Err(_) => {
                        eprintln!("--delete-also takes partition numbers, like 2,4,7, or none");
                        std::process::exit(64);
                    }
                },
            };
            let r = match args.get(1).map(String::as_str) {
                Some("plan") => {
                    let wm = args.iter().position(|a| a == "--windows-mount").and_then(|i| args.get(i + 1)).cloned();
                    let mut r = reclaim::live::run(&root, wm.as_deref(), also.clone());
                    r["writes"] = json!("none: this is the plan only");
                    r
                }
                Some("words") => reclaimrun::words(&Value::Null),
                Some("check") => reclaimrun::live::check(&root, also),
                Some("arm") => reclaimrun::live::arm(&root, &opt("--typed", ""), also, &now_iso()),
                Some("disarm") => reclaimrun::live::disarm(&root),
                Some("run") => std::process::exit(reclaimrun::live::onstick(&opt("--stick", "/run/install/repo"), &now_iso())),
                _ => {
                    eprintln!(
                        "usage: settle-in reclaim plan [--windows-mount DIR] [--delete-also N,N|none] | words | check [--delete-also N,N|none] | arm --typed SENTENCE [--delete-also N,N|none] | disarm | run --stick DIR"
                    );
                    std::process::exit(64);
                }
            };
            println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            std::process::exit(match r["result"].as_str() {
                Some("plan") | Some("ready") | Some("undone") => 0,
                None => 0,
                Some("refused") => 1,
                _ => 2,
            });
        }
        Some("pull") => {
            // the file pull (decided 2026-11-07, the owner)
            let root = opt("--root", "/");
            // a recovery key the person typed comes on stdin, never on the command line
            let typed = args.iter().any(|a| a == "--key-stdin").then(|| {
                let mut l = String::new();
                let _ = std::io::stdin().read_line(&mut l);
                l.trim().to_string()
            });
            // what the person chose to bring (2026-11-23): one line of JSON on stdin, after the key's
            let only = args.iter().any(|a| a == "--only-stdin").then(|| {
                let mut l = String::new();
                let _ = std::io::stdin().read_line(&mut l);
                // a line that is not JSON becomes a choice the plan refuses
                serde_json::from_str::<Value>(l.trim()).unwrap_or(Value::Bool(false))
            });
            let r = match args.get(1).map(String::as_str) {
                Some("plan") if args.iter().any(|a| a == "--windows-mount") && args.iter().any(|a| a == "--home") => {
                    let mut r = pull::live::plan_at(&root, &opt("--windows-mount", ""), &opt("--home", ""));
                    r["writes"] = json!("none: this is the plan only");
                    r
                }
                Some("check") => {
                    let mut r = pullrun::live::check(&root, typed.as_deref());
                    r["words"] = summary::pull_words(&r);
                    r
                }
                Some("run") => {
                    let mut r = pullrun::live::run_pull(&root, typed.as_deref(), only.as_ref());
                    r["words"] = summary::pull_done_words(&r);
                    r
                }
                _ => {
                    eprintln!("usage: settle-in pull plan --windows-mount DIR --home DIR [--root DIR] | check [--key-stdin] | run [--key-stdin] [--only-stdin]");
                    std::process::exit(64);
                }
            };
            println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            std::process::exit(match r["result"].as_str() {
                Some("plan") | Some("nothing-to-do") | Some("done") => 0,
                Some("refused") => 1,
                _ => 2,
            });
        }
        Some("rollback") => {
            let root = opt("--root", "/");
            // SAFETY: geteuid has no preconditions.
            if root == "/" && unsafe { libc::geteuid() } != 0 {
                eprintln!("settle-in: the rollback changes the startup files and order; it needs administrator rights (run it through pkexec)");
                std::process::exit(1);
            }
            let stick = args.iter().position(|a| a == "--stick").and_then(|i| args.get(i + 1)).cloned();
            let dry = args.iter().any(|a| a == "--dry-run");
            // the charger (decided 2026-12-12, the owner); a dry run changes nothing
            if root == "/" && !dry && power::on_battery("") {
                println!("{}", json!({ "result": "refused", "why": [power::REFUSED] }));
                std::process::exit(1);
            }
            let r = rollback::live::run(&root, stick.as_deref(), dry, &now_iso());
            println!("{}", r);
            std::process::exit(match r["result"].as_str() {
                Some("done") | Some("plan") => 0,
                Some("refused") => 1,
                _ => 2,
            });
        }
        _ => {
            eprintln!("usage: settle-in first-start [--root DIR] [--rtc DEVICE] | summary [--root DIR] [--text] | remove-old-boot-entry [--root DIR] | console-hook [--root DIR] | --version");
            std::process::exit(64);
        }
    }
}
