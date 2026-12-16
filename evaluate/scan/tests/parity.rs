//! The Rust judging half against the PowerShell scanner, word for word
//! (RISKS R32; VALIDATION V13).
//!
//! - `cases.json`: one list of inputs. `origin: selftest` cases are the
//!   PowerShell `-SelfTest` cases under their own names; `corpus` cases are
//!   the machine recordings; `port` cases reach wording the self-test never
//!   reaches.
//! - `golden.json`: what the PowerShell scanner answers for each, written by
//!   `golden.ps1` (run by `./port-check.sh`).
//!
//! Two tests: the answers here equal the PowerShell's in full, and the
//! self-test's own expectations hold here without looking at the golden file.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use upgrade_scan::data::{Release, tables};
use upgrade_scan::facts::*;
use upgrade_scan::ps::{Stamp, Version};
use upgrade_scan::{Scan, hardware, parse, report, run, sbat, software, storage, system, verdict};

fn cases() -> Vec<Value> {
    serde_json::from_str(include_str!("cases.json")).unwrap()
}

fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> T {
    let v = args.get(name).cloned().unwrap_or(Value::Null);
    serde_json::from_value(v).unwrap_or_else(|e| panic!("argument {name}: {e}"))
}

fn opt_num(v: Option<f64>) -> Value {
    v.map_or(Value::Null, |x| json!(x))
}

/// Run one call of a case. Returns what the function returned (null for the
/// ones that only add checks) and, for a verdict call, the three answers.
fn run(scan: &mut Scan, fn_name: &str, a: &Value, extra: &mut Map<String, Value>) -> Value {
    match fn_name {
        "verdict" => {
            for c in a["Checks"].as_array().unwrap() {
                let text = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                let status = upgrade_scan::Status::parse(&text("Status")).expect("a known status");
                scan.add(&text("Section"), &text("Title"), status, text("Detail")).min_kernel(text("MinKernel"));
            }
            let kernel = verdict::required_kernel(scan);
            let v = verdict::verdict(scan);
            let groups: Vec<Value> = v.groups.iter().map(|g| json!({"Priority": g.priority, "Label": g.label, "Items": g.items})).collect();
            extra.insert("verdict".into(), json!({"Level": v.level.as_str(), "Summary": v.summary, "Groups": groups}));
            extra.insert("kernel".into(), kernel.map_or(Value::Null, |k| json!(k.to_string())));
            Value::Null
        }
        "scan" => {
            let mut m = a["Machine"].clone();
            if let Some(file) = m.get("Corpus").and_then(Value::as_str) {
                let cap: Value = serde_json::from_str(corpus_text(file).trim_start_matches('\u{feff}')).unwrap();
                let mut sys = cap["Sys"].clone();
                for (k, v) in m["Sys"].as_object().into_iter().flatten() {
                    sys[k.as_str()] = v.clone();
                }
                m["Sys"] = sys;
                m["Pnp"] = cap["Pnp"].clone();
            }
            let machine: Machine = serde_json::from_value(m).unwrap_or_else(|e| panic!("Machine: {e}"));
            let now = Stamp::parse(a["Now"].as_str().unwrap()).unwrap();
            let o = run::scan(&machine);
            let groups: Vec<Value> = o.verdict.groups.iter().map(|g| json!({"Priority": g.priority, "Label": g.label, "Items": g.items})).collect();
            extra.insert("lines".into(), json!(report::lines(&machine, &o, now, upgrade_scan::FOLLOWS_SCANNER)));
            extra.insert("verdict".into(), json!({"Level": o.verdict.level.as_str(), "Summary": o.verdict.summary, "Groups": groups}));
            extra.insert("kernel".into(), o.required_kernel.map_or(Value::Null, |k| json!(k.to_string())));
            extra.insert("releases".into(), json!(o.scan.releases));
            extra.insert("unmatchedIds".into(), json!(report::unmatched_sorted(&o.scan.unmatched)));
            *scan = o.scan;
            Value::Null
        }
        "corpus" => {
            let cap = capture(a["File"].as_str().unwrap());
            replay(scan, &cap);
            Value::Null
        }
        "release-kernels" => Value::Array(
            tables().releases.iter().map(|r| json!({"Name": r.name, "Kernel": r.installed_kernel().map(|(_, text)| text), "Parsed": r.installed_kernel().map(|(v, _)| v.to_string())})).collect(),
        ),
        "Test-UpgReleaseKernels" => {
            let table: Vec<Release> = if a["Table"] == "data" { tables().releases.clone() } else { arg(a, "Table") };
            sbat::judge_release_kernels(scan, Version::parse(a["Required"].as_str().unwrap_or("")), &table);
            Value::Null
        }
        "Test-UpgArchitecture" => {
            system::architecture(scan, &arg(a, "Sys"));
            Value::Null
        }
        "Test-UpgMemory" => {
            system::memory(scan, &arg(a, "Sys"));
            Value::Null
        }
        "Test-UpgFirmware" => {
            system::firmware(scan, &arg(a, "Sys"), arg(a, "SecureBoot"));
            Value::Null
        }
        "Test-UpgResume" => {
            system::resume(scan, arg::<Option<ResumeFacts>>(a, "Facts").as_ref());
            Value::Null
        }
        "Test-UpgWin11Context" => {
            system::current_os(scan, &arg(a, "Sys"));
            Value::Null
        }
        "Test-UpgSbat" => {
            sbat::judge_sbat(scan, arg(a, "SecureBoot"), &arg::<Vec<SbatSource>>(a, "Levels"), &arg::<Vec<KitBootFile>>(a, "Files"));
            Value::Null
        }
        "Test-UpgReleases" => {
            let level = sbat::parse(a["LevelText"].as_str().unwrap());
            let table: Vec<Release> = if a["Table"] == "data" { tables().releases.clone() } else { arg(a, "Table") };
            let db: Option<Vec<String>> = arg(a, "DbAuthorities");
            sbat::judge_releases(scan, arg(a, "SecureBoot"), &level, db.as_deref(), &table);
            Value::Null
        }
        "Test-UpgStorageMode" => {
            storage::storage_mode(scan, &arg::<Vec<Pnp>>(a, "Pnp"));
            Value::Null
        }
        "Test-UpgDisk" => {
            storage::disk(scan, &arg(a, "Facts"), arg(a, "IsAdmin"), arg::<Option<bool>>(a, "RepairQueued").unwrap_or(false));
            Value::Null
        }
        "Test-UpgPhysicalDisk" => {
            storage::physical_disk(scan, arg::<Option<PhysicalDiskFacts>>(a, "Facts").as_ref());
            Value::Null
        }
        "Test-UpgVolumeHealth" => {
            storage::volume_health(scan, arg(a, "IsAdmin"), arg::<Option<VolumeHealth>>(a, "Health").as_ref());
            Value::Null
        }
        "Test-UpgFastStartup" => {
            storage::fast_startup(scan, arg(a, "HiberbootEnabled"));
            Value::Null
        }
        "Test-UpgBitLocker" => {
            storage::bitlocker(scan, arg(a, "IsAdmin"), arg::<Option<BitLockerState>>(a, "State").as_ref());
            Value::Null
        }
        "Test-UpgEsp" => {
            storage::esp(scan, arg(a, "IsAdmin"), arg::<Option<EspFacts>>(a, "Facts").as_ref());
            Value::Null
        }
        "Test-UpgWifi" => {
            hardware::wifi(scan, &arg::<Vec<Pnp>>(a, "Pnp"));
            Value::Null
        }
        "Test-UpgGpu" => {
            hardware::gpu(scan, &arg::<Vec<Pnp>>(a, "Pnp"));
            Value::Null
        }
        "Test-UpgAudio" => {
            hardware::audio(scan, &arg::<Vec<Pnp>>(a, "Pnp"));
            Value::Null
        }
        "Test-UpgVendor" => {
            hardware::vendor(scan, &arg(a, "Sys"));
            Value::Null
        }
        "Test-UpgApps" => {
            software::apps(scan, &arg::<Vec<String>>(a, "Apps"));
            Value::Null
        }
        "ConvertFrom-UpgDiskpartQueryMax" => opt_num(parse::diskpart_query_max(&arg::<Vec<String>>(a, "Lines"))),
        "ConvertFrom-UpgFsutilDirty" => json!(parse::fsutil_dirty(&arg::<Vec<String>>(a, "Lines"))),
        "ConvertFrom-UpgChkdskEvent" => {
            let r = parse::chkdsk_event(a["Message"].as_str().unwrap());
            json!({"Verdict": r.verdict, "Records": r.records, "Queued": r.queued})
        }
        "ConvertFrom-UpgDefrag259" => json!(parse::defrag_259(a["Message"].as_str().unwrap())),
        "Test-UpgShrinkMitigable" => json!(parse::shrink_mitigable(a["LastUnmovable"].as_str().unwrap())),
        "Test-UpgRepairQueued" => json!(parse::repair_queued(arg::<Option<VolumeHealth>>(a, "Health").as_ref())),
        "ConvertFrom-UpgDiskEvents" => {
            let r = parse::disk_events(&arg::<Vec<DiskEvent>>(a, "Events"), arg(a, "DiskNumber"));
            json!({"BadBlock": r.bad_block, "Paging": r.paging, "Reset": r.reset, "First": r.first.map(|t| t.iso()), "Last": r.last.map(|t| t.iso()), "Days": 30})
        }
        "ConvertFrom-UpgSmartAttributes" => {
            let h = parse::smart_attributes(&arg::<Vec<u8>>(a, "Bytes"));
            Value::Object(h.into_iter().map(|(k, v)| (k.to_string(), json!(v))).collect())
        }
        other => panic!("cases.json names a function this test does not know: {other}"),
    }
}

fn corpus_text(file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../windows/corpus").join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn capture(file: &str) -> Capture {
    serde_json::from_str(corpus_text(file).trim_start_matches('\u{feff}')).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The checks a recording can replay: the ones that read only the
/// enumeration (the same seven the PowerShell self-test replays).
fn replay(scan: &mut Scan, cap: &Capture) {
    system::architecture(scan, &cap.sys);
    system::memory(scan, &cap.sys);
    storage::storage_mode(scan, &cap.pnp);
    hardware::wifi(scan, &cap.pnp);
    hardware::gpu(scan, &cap.pnp);
    hardware::audio(scan, &cap.pnp);
    hardware::vendor(scan, &cap.sys);
}

fn run_case(case: &Value) -> (Scan, Value) {
    let mut scan = Scan::new();
    let mut extra = Map::new();
    let mut returns = Vec::new();
    for call in case["calls"].as_array().unwrap() {
        returns.push(run(&mut scan, call["fn"].as_str().unwrap(), &call["args"], &mut extra));
    }
    let checks: Vec<Value> = scan
        .checks
        .iter()
        .map(|c| json!({"Section": c.section, "Title": c.title, "Status": c.status.as_str(), "Detail": c.detail, "Note": c.note, "MinKernel": c.min_kernel, "Remedy": c.remedy}))
        .collect();
    let mut out = extra;
    out.insert("checks".into(), Value::Array(checks));
    out.insert("unmatched".into(), json!(scan.unmatched));
    out.insert("releases".into(), serde_json::to_value(&scan.releases).unwrap());
    out.insert("returns".into(), Value::Array(returns));
    (scan, Value::Object(out))
}

/// The first place two JSON values differ, or nothing. Numbers compare as
/// numbers (17 equals 17.0); everything else exactly.
fn first_difference(path: &str, want: &Value, got: &Value) -> Option<String> {
    match (want, got) {
        (Value::Number(a), Value::Number(b)) if a.as_f64() == b.as_f64() => None,
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: PowerShell has {} items, Rust has {}\n  PowerShell: {want}\n  Rust:       {got}", a.len(), b.len()));
            }
            a.iter().zip(b).enumerate().find_map(|(i, (x, y))| first_difference(&format!("{path}/{i}"), x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
            keys.sort();
            keys.dedup();
            keys.into_iter().find_map(|k| match (a.get(k), b.get(k)) {
                (Some(x), Some(y)) => first_difference(&format!("{path}/{k}"), x, y),
                (x, y) => Some(format!("{path}/{k}: PowerShell {x:?}, Rust {y:?}")),
            })
        }
        _ if want == got => None,
        _ => Some(format!("{path}:\n  PowerShell: {want}\n  Rust:       {got}")),
    }
}

/// The differences kept on purpose (docs/archive/RUST-PORT.md): where the Rust is
/// stricter than scanner 0.5.0, by case name. Each one checks both sides:
/// the PowerShell still gives its softer answer (when it stops doing so, the
/// exception is stale and must go), and the Rust gives exactly the stricter
/// one. Nothing here is skipped: the rest of the case still has to match.
fn stricter_on_purpose(name: &str, want: &Value, got: &Value) -> Option<Result<(), String>> {
    let scan_name = |suffix: &str| {
        // "port: volume health - Windows 11 names: clean flag, <Name> (stricter..."
        name.split("clean flag, ").nth(1).and_then(|r| r.split(' ').next()).map(|n| format!("{n}{suffix}"))
    };
    if name.starts_with("port: volume health - Windows 11 names: clean flag, ") {
        let word = scan_name("")?;
        let (p, r) = (&want["checks"][0], &got["checks"][0]);
        let check = || -> Result<(), String> {
            if p["Status"] != "ok" || p["Detail"] != json!(format!("no disk check pending; online scan: {word}")) {
                return Err(format!("the PowerShell no longer says ok for '{word}': drop this exception and compare word for word\n  PowerShell: {p}"));
            }
            if r["Status"] != "warn" || r["Detail"] != json!(format!("online scan reported: {word}")) {
                return Err(format!("the Rust must warn with 'online scan reported: {word}'\n  Rust: {r}"));
            }
            // the rest of the case: one check on each side, nothing else
            let (mut w, mut g) = (want.clone(), got.clone());
            w["checks"] = json!([]);
            g["checks"] = json!([]);
            first_difference("", &w, &g).map_or(Ok(()), Err)
        };
        return Some(check());
    }
    if name.starts_with("port: volume health - Windows 11 names: dirty, ScanNoErrorsFound, the log found problems") {
        const CLAUSE: &str = " - which its own log contradicts; the log decides";
        let (p, r) = (&want["checks"][0], &got["checks"][0]);
        let check = || -> Result<(), String> {
            let (pn, rn) = (p["Note"].as_str().unwrap_or(""), r["Note"].as_str().unwrap_or(""));
            if pn.contains(CLAUSE) {
                return Err("the PowerShell now names the contradiction for ScanNoErrorsFound: drop this exception".to_string());
            }
            if !rn.contains(CLAUSE) {
                return Err(format!("the Rust must name the contradiction\n  Rust: {rn}"));
            }
            let mut g = got.clone();
            g["checks"][0]["Note"] = json!(rn.replace(CLAUSE, ""));
            first_difference("", want, &g).map_or(Ok(()), Err)
        };
        return Some(check());
    }
    None
}

#[test]
fn every_case_matches_powershell() {
    let golden: Value = serde_json::from_str(include_str!("golden.json")).unwrap();
    let cases = cases();
    assert_eq!(golden.as_object().unwrap().len(), cases.len(), "golden.json is stale: run ./port-check.sh --record");
    let mut changed = serde_json::Map::new();
    let (mut wrong, mut stricter) = (Vec::new(), 0);
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let want = golden.get(name).unwrap_or_else(|| panic!("golden.json has no '{name}': run ./port-check.sh --record"));
        let (_, got) = run_case(case);
        if let Some(result) = stricter_on_purpose(name, want, &got) {
            stricter += 1;
            if let Err(d) = result {
                wrong.push(format!("FAIL  {name}\n{d}"));
            }
            continue;
        }
        if let Some(d) = first_difference("", want, &got) {
            wrong.push(format!("FAIL  {name}\n{d}"));
            changed.insert(name.to_string(), got);
        }
    }
    // A golden changes only on purpose, from the Rust's own output (CLAUDE.md): with
    // UPG_RECORD_GOLDEN=<file> the cases that differ are written there, for
    // tests/record-golden.py to put into golden.json and for a person to read as a diff.
    if let Ok(out) = std::env::var("UPG_RECORD_GOLDEN") {
        std::fs::write(&out, serde_json::to_string(&Value::Object(changed)).unwrap()).unwrap();
    }
    assert_eq!(stricter, 4, "the four Windows 11 scan-name cases are the only differences kept on purpose in this crate");
    assert!(wrong.is_empty(), "{} of {} cases differ from the PowerShell scanner:\n\n{}", wrong.len(), cases.len(), wrong.join("\n\n"));
}

fn statuses(scan: &Scan, title: &str) -> Vec<String> {
    let mut got: Vec<String> = scan.checks.iter().filter(|c| c.title == title).map(|c| c.status.as_str().to_string()).collect();
    got.sort();
    got
}

fn text_of(scan: &Scan, title: &str) -> String {
    scan.checks.iter().filter(|c| c.title == title).map(|c| format!("{} {} {}", c.detail, c.note, c.remedy)).collect::<Vec<_>>().join(" ")
}

/// The PowerShell self-test's own assertions, held here directly: the
/// expected statuses, the phrases that must and must not appear, the values
/// the parsers return, the verdict and the kernel.
#[test]
fn the_self_test_expectations_hold() {
    let mut wrong = Vec::new();
    let mut counted = 0;
    for case in cases().iter().filter(|c| c["origin"] != "port") {
        let name = case["name"].as_str().unwrap();
        let (scan, out) = run_case(case);
        counted += 1;
        let mut errors = Vec::new();
        let mut expect: Map<String, Value> = case.get("expect").and_then(Value::as_object).cloned().unwrap_or_default();
        if case["origin"] == "corpus" {
            let cap = capture(case["calls"][0]["args"]["File"].as_str().unwrap());
            if cap.expected.is_empty() {
                errors.push("capture has an empty Expected block - curate it before it lands in corpus/".to_string());
            }
            expect = cap.expected;
        }
        for (title, want) in &expect {
            let mut want: Vec<String> = match want {
                Value::Array(l) => l.iter().map(|x| x.as_str().unwrap().to_string()).collect(),
                x => vec![x.as_str().unwrap().to_string()],
            };
            want.sort();
            let got = statuses(&scan, title);
            if want != got {
                errors.push(format!("'{title}' was [{}], expected [{}]", got.join(","), want.join(",")));
            }
        }
        for (title, phrase) in case.get("match").and_then(Value::as_object).into_iter().flatten() {
            if !text_of(&scan, title).contains(phrase.as_str().unwrap()) {
                errors.push(format!("'{title}' text lacks '{}'", phrase.as_str().unwrap()));
            }
        }
        for (title, phrase) in case.get("notmatch").and_then(Value::as_object).into_iter().flatten() {
            if text_of(&scan, title).contains(phrase.as_str().unwrap()) {
                errors.push(format!("'{title}' text must not contain '{}'", phrase.as_str().unwrap()));
            }
        }
        for (i, call) in case["calls"].as_array().unwrap().iter().enumerate() {
            if let Some(want) = call.get("returns") {
                if let Some(d) = first_difference(&format!("call {i} ({})", call["fn"].as_str().unwrap()), want, &out["returns"][i]) {
                    errors.push(d);
                }
            }
        }
        if let Some(level) = case.get("expect_verdict").and_then(Value::as_str) {
            if out["verdict"]["Level"] != level {
                errors.push(format!("verdict was {}, expected {level}", out["verdict"]["Level"]));
            }
            if let Some(k) = case.get("expect_kernel").filter(|k| !k.is_null()) {
                if &out["kernel"] != k {
                    errors.push(format!("kernel was {}, expected {k}", out["kernel"]));
                }
            }
            // a RED verdict must list its reasons
            if level == "RED" && out["verdict"]["Groups"].as_array().unwrap().is_empty() {
                errors.push("RED verdict listed no reasons".to_string());
            }
        }
        if name == "release table: every installed kernel reads" {
            for d in out["returns"][0].as_array().unwrap() {
                if d["Parsed"].is_null() {
                    errors.push(format!("release table: {} has no installed kernel that reads ({})", d["Name"], d["Kernel"]));
                }
            }
        }
        if !errors.is_empty() {
            wrong.push(format!("FAIL  {name}\n      {}", errors.join("\n      ")));
        }
    }
    // 99 self-test cases, the release table check, 3 recordings (scanner 0.5.0)
    assert!(counted >= 103, "only {counted} self-test and corpus cases in cases.json");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_recording_in_the_corpus_is_a_case() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../windows/corpus");
    let listed: Vec<String> = cases().iter().filter(|c| c["origin"] == "corpus").map(|c| c["calls"][0]["args"]["File"].as_str().unwrap().to_string()).collect();
    for entry in std::fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        if name.ends_with(".json") {
            assert!(listed.contains(&name), "corpus/{name} is not replayed: add it to tests/cases.json and run ./port-check.sh --record");
        }
    }
}

/// A machine with room on the disk and one file near its end (2026-12-04, the
/// G16: 132 GB free, 1.6 GB shrinkable behind the change journal). The words
/// must say what the converter does about that file, never "too little room"
/// or "empty the Recycle Bin" for a file freeing space cannot move.
#[test]
fn a_blocker_near_the_end_of_a_roomy_disk_is_named_for_what_it_is() {
    let disk = |last: &str, free_gb: f64, shrink: f64| {
        let case = json!({"calls": [{"fn": "Test-UpgDisk", "args": {"IsAdmin": true, "Facts": {
            "Disks": [{"Number": 0, "FriendlyName": "Test NVMe", "Size": 1024209543168u64, "PartitionStyle": "GPT", "BusType": "NVMe"}],
            "SysVolume": {"Size": 992137445376u64, "SizeRemaining": free_gb * 1073741824.0},
            "ShrinkGB": shrink, "Disk0PartCount": 4, "ShrinkSource": "storage-api", "LastUnmovable": last}}}]});
        let (scan, _) = run_case(&case);
        (statuses(&scan, "Room to keep Windows"), text_of(&scan, "Room to keep Windows"))
    };
    const BIN: &str = "Recycle Bin";
    const TOO_LITTLE: &str = "Too little room";

    // the G16's own answer: the journal, as Defrag 259 names it
    let (st, text) = disk(r"\$Extend\$UsnJrnl:$J:$DATA", 132.0, 1.6);
    assert_eq!(st, ["warn"], "a second number nobody knows yet is never ok or info");
    for must in ["1.6 GB can be freed as things stand", "change journal is the file in the way", "132 GB are free", "decided on that second number", "stops before it shrinks or installs anything"] {
        assert!(text.contains(must), "the journal's words lack '{must}':\n{text}");
    }
    assert!(!text.contains(BIN) && !text.contains(TOO_LITTLE) && !text.contains("erasing everything"), "the journal's words steer toward the erase:\n{text}");

    // System Restore's storage
    let (st, text) = disk(r"\System Volume Information\{9a1b2c3d-0000-0000-0000-000000000000}{3808876b-c176-4e48-b7ae-04046e6cc752}", 60.0, 7.2);
    assert_eq!(st, ["warn"]);
    for must in ["restore points are in the way", "cannot be undone", "decided on that second number"] {
        assert!(text.contains(must), "the restore points' words lack '{must}':\n{text}");
    }
    assert!(!text.contains(BIN) && !text.contains(TOO_LITTLE));

    // a file the converter has no step for, on a roomy disk (the Aspire's run 7)
    let (st, text) = disk(r"\$Mft::$BITMAP", 60.0, 7.2);
    assert_eq!(st, ["warn"]);
    for must in ["60 GB are free", r"\$Mft::$BITMAP", "has no step for that file", "erasing everything, which keeps no files", "Freeing more space does not move this file"] {
        assert!(text.contains(must), "the unhandled file's words lack '{must}':\n{text}");
    }
    assert!(!text.contains(BIN));

    // a full disk is still a full disk, whatever file is last
    let (st, text) = disk(r"\$Mft::$BITMAP", 12.0, 7.2);
    assert_eq!(st, ["warn"]);
    assert!(text.contains(TOO_LITTLE) && text.contains(BIN));

    // the files turned off without asking keep their words, and enough room is ok
    let (st, text) = disk(r"\pagefile.sys", 132.0, 1.6);
    assert_eq!(st, ["info"]);
    assert!(text.contains("the converter handles this itself"));
    let (st, _) = disk(r"\$Extend\$UsnJrnl:$J:$DATA", 132.0, 40.0);
    assert_eq!(st, ["ok"]);
}
