//! The Rust prologue's judging half against Invoke-Prologue.ps1 (RISKS R32;
//! VALIDATION V13). `cases.json` lists the calls: every case of the
//! PowerShell self-test under its own name, call by call with the same
//! inputs, plus more. `golden.json` is what the PowerShell returned for
//! each (written by `golden.ps1`). Every return must be equal in full.

use serde_json::{Value, json};
use upgrade_prologue::val::{int, items, s, truthy};
use upgrade_prologue::{FOLLOWS_PROLOGUE, judge, state};
use upgrade_scan::facts::DiskEvent;
use upgrade_scan::ps::Stamp;

const NOW_O: &str = "2026-10-07T12:00:00.0000000Z";
const NOW_Z: &str = "2026-10-07T12:00:00Z";

fn cases() -> Vec<Value> {
    serde_json::from_str(include_str!("cases.json")).unwrap()
}

fn lines(v: &Value) -> Vec<String> {
    items(v).into_iter().map(s).collect()
}

fn text(a: &Value, k: &str) -> String {
    a.get(k).map_or(String::new(), s)
}

fn flag(a: &Value, k: &str) -> bool {
    a.get(k).is_some_and(truthy)
}

fn opt_int(a: &Value, k: &str) -> Option<i64> {
    a.get(k).filter(|v| !v.is_null()).map(int)
}

/// The script's state with the case's edits laid over it, nested keys merged.
fn edited_state(edits: &Value) -> Value {
    let mut st = state::new_state("j", "s", "E:\\", FOLLOWS_PROLOGUE, NOW_O);
    for (k, v) in edits.as_object().into_iter().flatten() {
        match (st.get_mut(k), v) {
            (Some(Value::Object(have)), Value::Object(want)) => {
                for (kk, vv) in want {
                    have.insert(kk.clone(), vv.clone());
                }
            }
            _ => st[k.as_str()] = v.clone(),
        }
    }
    st
}

fn run(fn_name: &str, a: &Value) -> Value {
    let null = Value::Null;
    let arg = |k: &str| a.get(k).unwrap_or(&null);
    match fn_name {
        "Test-PrologueUpdatePending" => json!(judge::update_pending(arg("U"))),
        "Get-PrologueUpdateStep" => json!(judge::update_step(flag(a, "Pending"), int(arg("Restarts")), &text(a, "Where"), None)),
        "Get-PrologueRestorePointVerdict" => json!(judge::restore_point_verdict(opt_int(a, "Before"), opt_int(a, "After"))),
        "Format-PrologueRestorePoints" => json!(judge::format_restore_points(arg("R"))),
        "Test-PrologueUsnJournalFile" => json!(judge::usn_journal_file(&text(a, "LastUnmovable"))),
        "Get-PrologueUsnJournalStep" => json!(judge::usn_journal_step(flag(a, "Fits"), &text(a, "LastUnmovable"), flag(a, "Consented"), flag(a, "DoneThisBoot"))),
        "ConvertFrom-PrologueUsnQuery" => judge::usn_query(&lines(arg("Lines"))),
        "Get-PrologueRestorePlan" => json!(judge::restore_plan(arg("Shrink"), flag(a, "KeepHibernationOff"))),
        "Test-PrologueShadowStorageFile" => json!(judge::shadow_storage_file(&text(a, "LastUnmovable"))),
        "Get-PrologueRestorePointStep" => json!(judge::restore_point_step(flag(a, "Fits"), &text(a, "LastUnmovable"), flag(a, "Consented"), flag(a, "AlreadyDone"))),
        "Get-PrologueStopSentence" => json!(judge::stop_sentence(&lines(arg("Restored")))),
        "Compare-PrologueJob" => json!(judge::compare_job(arg("Job"), arg("F"))),
        "Get-PrologueVolumeTrigger" => json!(judge::volume_trigger(&text(a, "Dirty"), flag(a, "RepairQueued"))),
        "Test-PrologueRepairQueued" => judge::repair_queued(&text(a, "VolumeStatus"), &text(a, "NtfsFullChkdsk"), &text(a, "LastCheck")),
        "Test-PrologueNtfs98Fresh" => {
            // a {date} argument is a DateTime in the recorder: its date and time
            let when = |k: &str| match arg(k) {
                Value::Object(o) => s(&o["date"]),
                other => s(other),
            };
            json!(judge::ntfs98_fresh(&when("Ntfs98"), &when("LastCheck")))
        }
        "trigger-of-queued" => {
            let q = judge::repair_queued(&text(a, "VolumeStatus"), &text(a, "NtfsFullChkdsk"), &text(a, "LastCheck"));
            json!(judge::volume_trigger(&text(a, "Dirty"), truthy(&q["Queued"])))
        }
        "ConvertFrom-PrologueDefrag259" => json!(upgrade_scan::parse::defrag_259(&text(a, "Message"))),
        "Get-PrologueRepairMethod" => json!(judge::repair_method(&text(a, "Scan"), &text(a, "LogVerdict"), flag(a, "RepairNeeded"), flag(a, "NtfsFullChkdsk"))),
        "ConvertFrom-PrologueChkdskEvent" => {
            let r = upgrade_scan::parse::chkdsk_event(&text(a, "Message"));
            json!({"Verdict": r.verdict, "Records": r.records, "Queued": r.queued})
        }
        "ConvertFrom-PrologueDiskEvents" => {
            let events: Vec<DiskEvent> = items(arg("Events"))
                .into_iter()
                .map(|e| DiskEvent { id: int(&e["Id"]), time_created: Stamp::parse(e["TimeCreated"]["date"].as_str().unwrap()).unwrap(), message: Some(s(&e["Message"])) })
                .collect();
            let r = upgrade_scan::parse::disk_events(&events, int(arg("DiskNumber")));
            json!({"BadBlock": r.bad_block, "Paging": r.paging, "Reset": r.reset, "First": r.first.map(|t| t.iso()), "Last": r.last.map(|t| t.iso())})
        }
        "Test-PrologueDiskHealthGate" => judge::disk_health_gate(&text(a, "Health"), int(arg("BadBlocks")), flag(a, "Acknowledged")),
        "Format-PrologueScan" => json!(judge::format_scan(&text(a, "Cmdlet"), arg("Ev"))),
        "ConvertFrom-PrologueChkntfs" => json!(judge::chkntfs(&lines(arg("Lines")))),
        "ConvertFrom-PrologueFsutilDirty" => json!(upgrade_scan::parse::fsutil_dirty(&lines(arg("Lines")))),
        "ConvertFrom-PrologueDiskpartQueryMax" => json!(upgrade_scan::parse::diskpart_query_max(&lines(arg("Lines")))),
        "ConvertFrom-PrologueManageBde" => json!(judge::manage_bde(&lines(arg("Lines")))),
        "Get-PrologueShrinkPlan" => judge::shrink_plan(int(arg("PartSize")), int(arg("SizeMin")), int(arg("FreeBytes")), arg("LinuxMinGB").as_f64().unwrap_or(0.0), int(arg("FilesBytes"))),
        "Get-PrologueFork" => json!(judge::fork(&text(a, "JobPath"), flag(a, "Fits"))),
        "Get-PrologueEraseStartRefusal" => json!(judge::erase_start_refusal(arg("Job"), &text(a, "ConfirmWord"), &text(a, "EraseConsent"))),
        "Compare-PrologueEraseDisks" => json!(judge::compare_erase_disks(arg("Job"), arg("F"))),
        "Get-PrologueEraseReturn" => judge::erase_return(arg("Commit"), arg("Verify")),
        "Get-HandoffResult" => json!(judge::handoff_result(flag(a, "Fired"), flag(a, "SequenceCleared"), flag(a, "OrderUnchanged"))),
        "grubenv-clean" => {
            let b = judge::grub_env_block();
            json!({"Length": b.len(), "Fired": judge::grub_env_fired(&b)})
        }
        "Test-GrubEnvFired" => json!(judge::grub_env_fired(text(a, "Text").as_bytes())),
        "Find-StickRoot" => json!(judge::find_stick_root(arg("Volumes"), &text(a, "UniqueId"))),
        "block" => {
            let st = edited_state(arg("State"));
            // the round trip through the state file is the identity here
            state::block(&st)
        }
        "stopped" => {
            state::stopped_outcome(arg("Job"), &edited_state(arg("State")), &text(a, "StoppedAt"), &text(a, "Reason"), arg("WindowsPartition"), &format!("prologue {FOLLOWS_PROLOGUE}"), NOW_Z)
        }
        "state" => {
            let st = state::new_state("j", "s", "E:\\", FOLLOWS_PROLOGUE, NOW_O);
            let mut old = st.clone();
            old.as_object_mut().unwrap().shift_remove("Resumes");
            json!({"Resumes": items(&st["Resumes"]).len(), "OldContains": old.get("Resumes").is_some(), "Json": serde_json::to_string_pretty(&st).unwrap()})
        }
        "Get-ResumeContext" => judge::resume_context(&text(a, "UserName"), flag(a, "UserInteractive"), int(arg("SessionId")), flag(a, "ExplorerRunning")),
        "New-NoticeCommand" => json!(judge::notice_command(&text(a, "ScriptPath"), &text(a, "State"))),
        "Get-ProbeResult" => json!(judge::probe_result(flag(a, "Unattended"), flag(a, "StickFound"), flag(a, "TaskRemoved"))),
        "ConvertTo-ProbeCsvLine" => json!(judge::probe_csv_line(&items(arg("Fields")).into_iter().cloned().collect::<Vec<_>>())),
        "filesystem-only" => json!("filesystem-only"),
        "Get-DriveRoot" => match judge::drive_root(&text(a, "Letter")) {
            Ok(r) => json!(r),
            Err(e) => json!({"threw": e}),
        },
        other => panic!("cases.json names a function this test does not know: {other}"),
    }
}

/// The first place two values differ. Numbers compare as numbers; `Json`
/// (the state's own text, whose form each program chooses) by its parsed
/// value.
fn first_difference(path: &str, want: &Value, got: &Value) -> Option<String> {
    match (want, got) {
        (Value::Number(a), Value::Number(b)) if a.as_f64() == b.as_f64() => None,
        (Value::String(a), Value::String(b)) if path.ends_with("/Json") => {
            let (pa, pb): (Result<Value, _>, Result<Value, _>) = (serde_json::from_str(a), serde_json::from_str(b));
            match (pa, pb) {
                (Ok(x), Ok(y)) => first_difference(path, &x, &y),
                _ => Some(format!("{path}: not both JSON")),
            }
        }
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

/// The names of an object's fields, in order, all the way down.
fn key_order(v: &Value, path: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            out.push(format!("{path}: {}", m.keys().cloned().collect::<Vec<_>>().join(",")));
            for (k, x) in m {
                key_order(x, &format!("{path}/{k}"), out);
            }
        }
        Value::Array(l) => l.iter().enumerate().for_each(|(i, x)| key_order(x, &format!("{path}/{i}"), out)),
        _ => {}
    }
}

#[test]
fn every_call_matches_powershell() {
    let golden: Value = serde_json::from_str(include_str!("golden.json")).unwrap();
    let cases = cases();
    assert_eq!(golden.as_object().unwrap().len(), cases.len(), "golden.json is stale: run ./port-check.sh --record");
    let (mut wrong, mut calls) = (Vec::new(), 0);
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let want_all = golden.get(name).unwrap_or_else(|| panic!("golden.json has no '{name}': run ./port-check.sh --record"));
        for (i, call) in case["calls"].as_array().unwrap().iter().enumerate() {
            calls += 1;
            let fn_name = call["fn"].as_str().unwrap();
            let got = run(fn_name, &call["args"]);
            let want = &want_all[i];
            if let Some(d) = first_difference("", want, &got) {
                wrong.push(format!("FAIL  {name} (call {i}, {fn_name})\n{d}"));
            } else if matches!(fn_name, "block" | "stopped") {
                // a record's fields come in the PowerShell's order too
                let (mut a, mut b) = (Vec::new(), Vec::new());
                key_order(want, "", &mut a);
                key_order(&got, "", &mut b);
                if let Some((x, y)) = a.iter().zip(&b).find(|(x, y)| x != y) {
                    wrong.push(format!("FAIL  {name} (call {i}): the record's fields are in another order\n  PowerShell: {x}\n  Rust:       {y}"));
                }
            }
        }
    }
    assert!(calls > 200, "{calls} calls");
    wrong.truncate(12);
    assert!(wrong.is_empty(), "differences from Invoke-Prologue.ps1 (first {}):\n\n{}", wrong.len(), wrong.join("\n\n"));
}

#[test]
fn the_self_test_is_all_here() {
    let n = cases().iter().filter(|c| c["origin"] == "selftest").count();
    // 144 until 2026-10-17, when the seven of the forced clean slate, its
    // staging and the staging time estimate left with them (roadmap item 20);
    // 137 until 2026-11-02, when the key in the countdown left with the
    // countdown (the owner: the last click in the window is the commit line)
    assert!(n >= 136, "only {n} self-test cases in cases.json");
}

/// Every stopped outcome this code writes from real-shaped inputs passes
/// the contract. Two self-test cases feed inputs that are made up on
/// purpose (a job id "j" with an empty erase list; a keep-windows stop with
/// no partition) and are left out here: the PowerShell writes those too,
/// and the parity test above holds the Rust to the same text.
#[test]
fn stopped_outcomes_pass_the_contract() {
    const MADE_UP: [&str; 2] = ["erase: a stopped outcome carries the erase consent", "stopped outcome: a stop after the keep-windows fork keeps scrub_after settle-in-pull"];
    let (mut checked, mut wrong) = (0, Vec::new());
    for case in cases() {
        if MADE_UP.contains(&case["name"].as_str().unwrap()) {
            continue;
        }
        for call in case["calls"].as_array().unwrap().iter().filter(|c| c["fn"] == "stopped") {
            let o = run("stopped", &call["args"]);
            checked += 1;
            if let Err(e) = upgrade_schema::Outcome::from_value(o) {
                wrong.push(format!("{}: {e}", case["name"]));
            }
        }
    }
    assert!(checked >= 4, "{checked} outcomes checked");
    assert!(wrong.is_empty(), "{} stopped outcomes do not pass the contract:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_crossed_commit_never_says_nothing_was_erased() {
    // upgrade-installer 0.2.0 writes commit.json just before the erase (2026-11-02)
    let crossed =
        judge::erase_return(&json!({"schema": "commit/1", "by": "the-window", "crossed_utc": "2026-11-02T12:00:00Z"}), &json!({"identity": {"result": "pass"}, "payload": {"result": "pass"}}));
    assert_eq!(s(&crossed["StoppedAt"]), "install");
    assert!(s(&crossed["Reason"]).contains("may be partly erased"), "{crossed}");
    assert!(!s(&crossed["Reason"]).contains("nothing was erased"), "{crossed}");
    let none = judge::erase_return(&Value::Null, &Value::Null);
    assert!(s(&none["Reason"]).contains("nothing was erased"), "{none}");
}

/// The scanner tells a person what the converter will do about the file in
/// the way of the shrink. Its names for the rungs must be this crate's own,
/// or its words promise a step the ladder does not take.
#[test]
fn the_scanner_names_the_ladders_rungs() {
    use upgrade_scan::parse::{ShrinkBlocker, shrink_blocker};
    for name in [
        r"\$Extend\$UsnJrnl:$J:$DATA",
        r"\$Extend\$UsnJrnl:$J",
        r"$Extend\$UsnJrnl",
        r"\$Extend\$UsnJrnl::$DATA",
        r"\$Extend\$UsnJrnl:$Max",
        r"\System Volume Information\{9a1b2c3d-0000-0000-0000-000000000000}{3808876b-c176-4e48-b7ae-04046e6cc752}",
        r"\System Volume Information\tracking.log",
        r"\hiberfil.sys",
        r"\pagefile.sys",
        r"\swapfile.sys",
        r"\$Mft::$BITMAP",
        r"\$Mft",
        r"\Users\someone\big.iso",
        "",
    ] {
        let said = shrink_blocker(name);
        assert_eq!(said == ShrinkBlocker::ChangeJournal, judge::usn_journal_file(name), "the change journal: '{name}'");
        assert_eq!(said == ShrinkBlocker::RestorePoints, judge::shadow_storage_file(name), "the restore points: '{name}'");
        assert_eq!(said == ShrinkBlocker::TurnedOff, upgrade_scan::parse::shrink_mitigable(name), "the files turned off: '{name}'");
    }
}

/// The G16's stop of 2026-12-06, as cases. The pagefile was never turned off,
/// the restart went ahead anyway, hibernation could not be put back, and the
/// stop's notice waited for a sign-in that had already happened.
#[test]
fn a_restart_is_only_taken_for_a_pagefile_that_is_known_to_be_off() {
    // Windows, asked again after the change, holds no pagefile of either kind
    assert!(judge::pagefile_off_confirmed(Some((false, 0))));
    // the G16's conversion: Windows still managed the pagefile by itself, and the restart was taken anyway
    assert!(!judge::pagefile_off_confirmed(Some((true, 0))));
    // every other reading, and no reading at all, is not off
    for now in [Some((false, 1)), Some((true, 2)), None] {
        assert!(!judge::pagefile_off_confirmed(now), "{now:?} is not off");
    }
    // the reason says what Windows holds and what the write answered, for the log and the record
    assert_eq!(
        judge::pagefile_not_off_reason(Some("AutomaticManagedPagefile = false: WMI error 0x8004100f"), Ok((true, 0))),
        "Windows still holds: managed by itself true, 0 set by hand; the write said: AutomaticManagedPagefile = false: WMI error 0x8004100f"
    );
    assert_eq!(judge::pagefile_not_off_reason(None, Ok((false, 1))), "Windows still holds: managed by itself false, 1 set by hand; the write reported no error");
    assert_eq!(judge::pagefile_not_off_reason(None, Err("WMI: gone")), "Windows could not be asked what it holds now (WMI: gone); the write reported no error");
}

#[test]
fn hibernation_is_recorded_even_when_the_registry_has_no_value() {
    // the registry value decides when it is there
    assert!(judge::hibernate_before(Some(1), false));
    assert!(!judge::hibernate_before(Some(0), true));
    // the G16: no value at all, hibernation on; the file is the witness
    assert!(judge::hibernate_before(None, true));
    assert!(!judge::hibernate_before(None, false));
    // and so a stop puts it back, where before it said "no record of how it was set"
    let shrink = |before: bool| json!({"HibernationDisabled": true, "Before": {"HibernateEnabled": before, "AutoPagefile": true, "PagefileSettings": []}});
    assert_eq!(judge::restore_plan(&shrink(judge::hibernate_before(None, true)), false), ["hibernation-on"]);
    assert!(judge::restore_plan(&shrink(judge::hibernate_before(None, false)), false).is_empty());
}

#[test]
fn a_stops_notice_leaves_the_queue_only_when_the_person_answered_it() {
    assert_eq!(judge::notice_after_session(Some(1)), "shown");
    // nobody signed in, nobody answered in time, or any other answer: still queued for the next sign-in
    for a in [None, Some(32000), Some(0), Some(2), Some(7)] {
        assert_eq!(judge::notice_after_session(a), "queued", "{a:?}");
    }
}
