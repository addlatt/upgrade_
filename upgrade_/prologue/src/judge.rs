//! The decisions, one function per PowerShell function, in the script's
//! order and words.

use crate::val::{at, eq_ci, int, items, s, truthy};
use crate::{CONFIRM_EXPECTED, ERASE_STATEMENT, FILES_MARGIN, GRUB_FIRED_VAR, UPDATE_MAX_RESTARTS, WINDOWS_KEEP_FREE_BYTES};
use serde_json::{Value, json};
use upgrade_scan::ps::{Stamp, capture, matches};

const MIB: f64 = 1048576.0;
const GB: f64 = 1073741824.0;

/// ConvertFrom-PrologueManageBde: `on`, `off` or `unknown`.
pub fn manage_bde(lines: &[String]) -> String {
    capture(r"^\s*Protection Status:\s*Protection (On|Off)\s*$", "m", &lines.join("\n")).map_or("unknown".to_string(), |m| m.to_lowercase())
}

/// ConvertFrom-PrologueChkntfs: `scheduled`, `dirty`, `clean` or `unknown`.
pub fn chkntfs(lines: &[String]) -> &'static str {
    let t = lines.join("\n");
    if matches("has been scheduled manually to run on next reboot", &t) || matches("will be checked the next time the system restarts", &t) {
        return "scheduled";
    }
    if matches(r"^\s*[A-Z]:\s+is\s+dirty", &format!("{t}")) || upgrade_scan::ps::re(r"^\s*[A-Z]:\s+is\s+dirty", "m").find(&t).is_some() {
        return "dirty";
    }
    if upgrade_scan::ps::re(r"^\s*[A-Z]:\s+is\s+not\s+dirty", "m").find(&t).is_some() {
        return "clean";
    }
    "unknown"
}

/// ConvertFrom-PrologueUsnQuery: the journal's two sizes, or not active.
pub fn usn_query(lines: &[String]) -> Value {
    let t = lines.join("\n");
    let m = capture(r"^\s*Maximum Size\s*:\s*0x([0-9a-f]+)", "m", &t);
    let a = capture(r"^\s*Allocation Delta\s*:\s*0x([0-9a-f]+)", "m", &t);
    match (m, a) {
        (Some(m), Some(a)) => json!({"Active": true, "MaxBytes": i64::from_str_radix(m, 16).unwrap_or(0), "DeltaBytes": i64::from_str_radix(a, 16).unwrap_or(0)}),
        _ => json!({"Active": false, "MaxBytes": null, "DeltaBytes": null}),
    }
}

/// A round-trip time (`2026-09-13T19:16:48.1962215Z`, or any text whose
/// first 19 characters are a date and time) as seconds; nothing otherwise.
/// A time with no zone is read as UTC: the prologue's evidence always
/// carries the `Z`.
fn instant(text: &str) -> Option<i64> {
    let t = text.trim();
    if t.len() >= 19 {
        return Stamp::parse(&t[..19]).map(|st| st.seconds());
    }
    // a date alone ([DateTime]'2026-09-16')
    Stamp::parse(&format!("{t}T00:00:00")).map(|st| st.seconds())
}

/// Test-PrologueNtfs98Fresh: does NTFS's request still stand? Empty = none.
pub fn ntfs98_fresh(ntfs98: &str, last_check: &str) -> bool {
    if ntfs98.is_empty() {
        return false;
    }
    if last_check.is_empty() {
        return true;
    }
    match (instant(ntfs98), instant(last_check)) {
        (Some(a), Some(b)) => a > b,
        // a time that does not parse: the script throws; here the request is taken as standing (never a skip)
        _ => true,
    }
}

/// Test-PrologueRepairQueued: `{Queued, Why, Stale}`.
pub fn repair_queued(volume_status: &str, ntfs98: &str, last_check: &str) -> Value {
    let mut why = Vec::new();
    let mut stale = String::new();
    if matches("repair", volume_status) {
        why.push(format!("Get-Volume reports '{volume_status}'"));
    }
    if !ntfs98.is_empty() {
        if ntfs98_fresh(ntfs98, last_check) {
            why.push(format!("NTFS logged at {ntfs98} that C: needs a full chkdsk"));
        } else {
            stale = format!("NTFS asked for a full chkdsk at {ntfs98}; a boot-time check completed after it, at {last_check}");
        }
    }
    json!({"Queued": !why.is_empty(), "Why": why.join("; "), "Stale": stale})
}

/// Get-PrologueVolumeTrigger: `dirty-flag`, `repair-queued`, `none` or `unreadable`.
pub fn volume_trigger(dirty: &str, repair_queued: bool) -> &'static str {
    if eq_ci(dirty, "dirty") {
        return "dirty-flag";
    }
    if eq_ci(dirty, "clean") {
        return if repair_queued { "repair-queued" } else { "none" };
    }
    "unreadable"
}

/// Get-PrologueRepairMethod (guardrail 3): `chkdsk-f`, `spot-fix` or `refuse`.
pub fn repair_method(scan: &str, log_verdict: &str, repair_needed: bool, ntfs_full_chkdsk: bool) -> &'static str {
    let t = scan.trim();
    if eq_ci(log_verdict, "found-problems") || repair_needed || ntfs_full_chkdsk || matches("^(ErrorsFound|ErrorsNotFixed)$", t) {
        return "chkdsk-f";
    }
    if matches("^(NoErrorsFound|ErrorsFixed)$", t) {
        return "spot-fix";
    }
    "refuse"
}

/// Test-PrologueDiskHealthGate (guardrail 2): `{Pass, Reason}`.
pub fn disk_health_gate(health: &str, bad_blocks: i64, acknowledged: bool) -> Value {
    let h = health.trim();
    let mut why = Vec::new();
    if !eq_ci(h, "Healthy") {
        why.push(format!("HealthStatus is '{h}', not Healthy"));
    }
    if bad_blocks > 0 {
        why.push(format!("Windows logged {bad_blocks} bad-block errors on this disk in the last 30 days"));
    }
    if why.is_empty() {
        return json!({"Pass": true, "Reason": "Healthy, no bad-block events"});
    }
    if acknowledged {
        return json!({"Pass": true, "Reason": format!("DATA LOSS ACCEPTED: {} - the person acknowledged the disk-health refusal", why.join("; "))});
    }
    json!({"Pass": false, "Reason": format!("{}; a repair on a failing drive can finish it off", why.join("; "))})
}

/// Compare-PrologueJob (step 1): every fact evaluate recorded that the live
/// machine can contradict. Empty means the job is this machine.
pub fn compare_job(job: &Value, f: &Value) -> Vec<String> {
    let mut m = Vec::new();
    fn cmp(m: &mut Vec<String>, name: &str, want: &Value, got: &Value) {
        if !eq_ci(&s(want), &s(got)) {
            m.push(format!("{name}: job says '{}', machine says '{}'", s(want), s(got)));
        }
    }
    cmp(&mut m, "system_disk.unique_id", at(job, "identity.system_disk.unique_id"), at(f, "Disk.UniqueId"));
    cmp(&mut m, "system_disk.serial_number", at(job, "identity.system_disk.serial_number"), at(f, "Disk.Serial"));
    cmp(&mut m, "system_disk.size_bytes", at(job, "identity.system_disk.size_bytes"), at(f, "Disk.Size"));
    cmp(&mut m, "bios_serial", at(job, "identity.bios_serial"), at(f, "BiosSerial"));
    cmp(&mut m, "system_uuid", at(job, "identity.system_uuid"), at(f, "Uuid"));
    cmp(&mut m, "firmware_mode", at(job, "identity.firmware_mode"), at(f, "Firmware"));
    cmp(&mut m, "secure_boot", at(job, "identity.secure_boot"), at(f, "SecureBoot"));
    cmp(&mut m, "os_build", at(job, "identity.os_build"), at(f, "OsBuild"));
    if truthy(at(f, "Stick")) {
        cmp(&mut m, "stick.unique_id", at(job, "stick.unique_id"), at(f, "Stick.UniqueId"));
        cmp(&mut m, "stick.size_bytes", at(job, "stick.size_bytes"), at(f, "Stick.Size"));
    } else {
        m.push(format!("stick: the stick's disk identity could not be read ({})", s(at(f, "StickError"))));
    }
    cmp(&mut m, "bitlocker.status", at(job, "harvest.bitlocker.status"), at(f, "BitLocker"));
    cmp(&mut m, "volume_health.dirty", at(job, "storage.volume_health.dirty"), at(f, "Dirty"));
    cmp(&mut m, "volume_health.repair_queued", &json!(truthy(at(job, "storage.volume_health.repair_queued"))), &json!(truthy(at(f, "RepairQueued"))));
    cmp(&mut m, "physical_disk.health_status", at(job, "storage.physical_disk.health_status"), at(f, "Health"));
    m
}

/// Compare-PrologueEraseDisks: every drive an erase job names must still be
/// here, by unique id and exact size, the first the drive holding C:.
pub fn compare_erase_disks(job: &Value, f: &Value) -> Vec<String> {
    let mut m = Vec::new();
    let disks = items(at(job, "erase_consent.disks"));
    if disks.is_empty() {
        return vec!["erase_consent names no drives".to_string()];
    }
    let first = disks[0];
    if !eq_ci(&s(at(first, "role")), "system") || !eq_ci(&s(at(first, "unique_id")), &s(at(f, "Disk.UniqueId"))) || int(at(first, "size_bytes")) != int(at(f, "Disk.Size")) {
        m.push(format!("erase_consent.disks[0] is not the drive holding C: ({}, {} bytes)", s(at(f, "Disk.UniqueId")), s(at(f, "Disk.Size"))));
    }
    for d in disks.iter().skip(1) {
        let hit = items(at(f, "AllDisks")).into_iter().find(|x| eq_ci(&s(at(x, "UniqueId")), &s(at(d, "unique_id"))));
        match hit {
            None => m.push(format!("the {} drive the job names ({}, {}) is not attached", s(at(d, "role")), s(at(d, "friendly_name")), s(at(d, "unique_id")))),
            Some(x) if int(at(x, "Size")) != int(at(d, "size_bytes")) => {
                m.push(format!("the {} drive ({}) is {} bytes; the job says {}", s(at(d, "role")), s(at(d, "friendly_name")), s(at(x, "Size")), s(at(d, "size_bytes"))))
            }
            _ => {}
        }
    }
    m
}

/// Get-PrologueEraseStartRefusal: which start is allowed.
pub fn erase_start_refusal(job: &Value, confirm_word: &str, erase_consent: &str) -> Option<String> {
    if truthy(at(job, "erase_consent")) {
        if s(at(job, "erase_consent.statement")) != ERASE_STATEMENT {
            return Some("the job carries an erase consent whose sentence is not the one this prologue knows; refusing".to_string());
        }
        if erase_consent != ERASE_STATEMENT {
            return Some("this job erases every drive, but the erase sentence was not typed for this run (-EraseConsent); nothing was started".to_string());
        }
        return None;
    }
    if !erase_consent.is_empty() {
        return Some("an erase sentence was given but the job is not an erase job; use the normal launcher".to_string());
    }
    if confirm_word != CONFIRM_EXPECTED {
        return Some(format!("the confirmation word was not typed (expected {CONFIRM_EXPECTED}); nothing was started"));
    }
    None
}

/// Get-PrologueEraseReturn: Windows came back on the erase path; say why.
/// There is no countdown since upgrade-installer 0.2.0 (decided 2026-11-02,
/// the owner: the last click in the window is the commit line). The
/// installer writes `commit.json` once every refusal has passed, just
/// before the erase; with it on the stick, the drives may be partly erased.
pub fn erase_return(commit: &Value, verify: &Value) -> Value {
    if truthy(commit) {
        return json!({"StoppedAt": "install", "Reason": format!("the installer passed every check and started erasing ({}) but Windows started again: the install did not complete - the drives may be partly erased; read upgrade_/report on the stick", s(at(commit, "crossed_utc")))});
    }
    if truthy(verify) && eq_ci(&s(at(verify, "identity.result")), "fail") {
        return json!({"StoppedAt": "identity", "Reason": "the installer did not find the drives the job names, by identity and exact size; it refused before erasing anything and nothing was erased"});
    }
    if truthy(verify) && eq_ci(&s(at(verify, "payload.result")), "fail") {
        return json!({"StoppedAt": "verify-stick", "Reason": format!("the desktop image on the stick did not read back correctly ({}); the installer refused before erasing anything and nothing was erased", s(at(verify, "payload.detail")))});
    }
    json!({"StoppedAt": "install", "Reason": "Windows came back before the installer started erasing (it stopped, or the computer was restarted); nothing was erased - upgrade_/report/verify.log on the stick says where it stopped"})
}

/// Get-PrologueShrinkPlan: the keep-windows shrink's arithmetic.
pub fn shrink_plan(part_size: i64, size_min: i64, free_bytes: i64, linux_min_gb: f64, files_bytes: i64) -> Value {
    let shrinkable = (part_size - size_min).max(0);
    // rounded up to a whole mebibyte, the partition alignment: Resize-Partition frees whole
    // sectors, so a byte-exact target came back 170 bytes short on the Aspire (2026-10-10)
    let target = ((linux_min_gb * GB + files_bytes as f64 * FILES_MARGIN) / MIB).ceil() as i64 * MIB as i64;
    let by_free = free_bytes - WINDOWS_KEEP_FREE_BYTES;
    let fits = target <= shrinkable && target <= by_free;
    let reason = if fits {
        "fits"
    } else if target > shrinkable {
        "immovable files cap the shrink below what Linux needs"
    } else {
        "Windows would be left with too little free space"
    };
    json!({"ShrinkableBytes": shrinkable, "TargetBytes": target, "MaxByFreeBytes": by_free, "Fits": fits, "RequestedBytes": if fits { json!(target) } else { Value::Null }, "Reason": reason})
}

/// Get-PrologueFork (RISKS R18): keep Windows when Linux fits, else stop.
/// Only the erase wipes, through its own stage and sentence; a clean-slate
/// job reaching here (the forced fallback, which left the product on
/// 2026-10-17, roadmap item 20) stops, Windows untouched.
pub fn fork(job_path: &str, fits: bool) -> &'static str {
    if !eq_ci(job_path, "clean-slate") && fits {
        return "keep-windows";
    }
    "stop"
}

/// Get-HandoffResult: the harness's classifier, unchanged.
pub fn handoff_result(fired: bool, sequence_cleared: bool, order_unchanged: bool) -> &'static str {
    if fired && sequence_cleared && order_unchanged {
        return "fired-once";
    }
    if fired && !sequence_cleared {
        return "persisted";
    }
    if !fired && order_unchanged {
        return "ignored";
    }
    if !order_unchanged {
        return "reordered";
    }
    "error"
}

/// New-GrubEnvBlock: a clean 1024-byte GRUB environment block.
pub fn grub_env_block() -> Vec<u8> {
    let mut b = vec![b'#'; 1024];
    let header = b"# GRUB Environment Block\n";
    b[..header.len()].copy_from_slice(header);
    b
}

/// Test-GrubEnvFired: does the block carry `upg_fired=1`?
pub fn grub_env_fired(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let text: String = bytes.iter().map(|b| if *b < 128 { *b as char } else { '?' }).collect();
    upgrade_scan::ps::re(&format!("^{}=1\\s*$", regex_escape(GRUB_FIRED_VAR)), "m").find(&text).is_some()
}

fn regex_escape(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars() {
        if "\\^$.|?*+()[]{}".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Find-StickRoot: the stick's root under whatever letter it has now.
pub fn find_stick_root(volumes: &Value, unique_id: &str) -> Option<String> {
    items(volumes).into_iter().find(|v| eq_ci(&s(at(v, "UniqueId")), unique_id) && truthy(at(v, "DriveLetter"))).map(|v| format!("{}:\\", s(at(v, "DriveLetter"))))
}

/// Get-ResumeContext: who runs this resume, and is there a screen.
pub fn resume_context(user_name: &str, user_interactive: bool, session_id: i64, explorer_running: bool) -> Value {
    json!({"RunAs": user_name, "Interactive": user_interactive, "SessionId": session_id, "ExplorerRunning": explorer_running, "Unattended": !user_interactive || session_id == 0})
}

/// ConvertTo-ResumeEvidence: SYSTEM or user, never the raw account name.
pub fn resume_evidence(r: &Value) -> Value {
    let run_as = if matches(r"(^|\\)SYSTEM$", &s(at(r, "RunAs"))) { "SYSTEM" } else { "user" };
    let wait = at(r, "StickWaitSeconds");
    json!({"utc": s(at(r, "Utc")), "run_as": run_as, "session_id": int(at(r, "SessionId")), "unattended": truthy(at(r, "Unattended")), "stick_wait_seconds": if wait.is_null() { Value::Null } else { json!(int(wait)) }})
}

/// Get-ProbeResult: the probe's verdict from its own facts.
pub fn probe_result(unattended: bool, stick_found: bool, task_removed: bool) -> &'static str {
    if !stick_found {
        return "stick-not-found";
    }
    if !unattended {
        return "resumed-attended";
    }
    if !task_removed {
        return "task-not-removed";
    }
    "resumed-unattended"
}

/// ConvertTo-ProbeCsvLine: every field quoted, quotes doubled, no newlines.
pub fn probe_csv_line(fields: &[Value]) -> String {
    fields
        .iter()
        .map(|f| {
            // runs of line ends become one space
            let (mut flat, mut in_break) = (String::new(), false);
            for c in s(f).chars() {
                if c == '\r' || c == '\n' {
                    if !in_break {
                        flat.push(' ');
                    }
                    in_break = true;
                } else {
                    flat.push(c);
                    in_break = false;
                }
            }
            format!("\"{}\"", flat.replace('"', "\"\""))
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// New-NoticeCommand: the RunOnce value.
pub fn notice_command(script_path: &str, state: &str) -> String {
    format!("powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{script_path}\" -Notify -StateDir \"{state}\"")
}

/// Get-DriveRoot: `e` is `E:\`; a path is refused.
pub fn drive_root(letter: &str) -> Result<String, String> {
    let l = letter.trim_end_matches([':', '\\']).to_uppercase();
    if l.chars().count() != 1 {
        return Err(format!("StickDrive must be a single drive letter, got '{letter}'."));
    }
    Ok(format!("{l}:\\"))
}

/// Test-PrologueUpdatePending (RISKS R25): any one marker counts.
pub fn update_pending(u: &Value) -> bool {
    truthy(at(u, "CbsRebootPending")) || truthy(at(u, "CbsRebootInProgress")) || truthy(at(u, "WuRebootRequired"))
}

/// Get-PrologueUpdateStep: `clear`, `restart` or `stop`.
pub fn update_step(pending: bool, restarts: i64, where_: &str, max: Option<i64>) -> &'static str {
    if !pending {
        return "clear";
    }
    if eq_ci(where_, "before-arm") {
        return "stop";
    }
    if restarts < max.unwrap_or(UPDATE_MAX_RESTARTS) {
        return "restart";
    }
    "stop"
}

/// Get-PrologueRestorePointVerdict: what the counts say happened.
pub fn restore_point_verdict(before: Option<i64>, after: Option<i64>) -> &'static str {
    let (Some(b), Some(a)) = (before, after) else { return "unknown" };
    if b == 0 {
        return "none-there";
    }
    if a == 0 {
        return "deleted-all";
    }
    if a < b {
        return "deleted-some";
    }
    "deleted-none"
}

/// Format-PrologueRestorePoints: the log line for a restore-point attempt.
pub fn format_restore_points(r: &Value) -> String {
    let what = match s(at(r, "Verdict")).as_str() {
        "deleted-all" => format!("deleted all {}", s(at(r, "Before"))),
        "deleted-some" => format!("deleted {} of {} - {} remain", s(at(r, "Deleted")), s(at(r, "Before")), s(at(r, "After"))),
        "deleted-none" => format!("deleted NONE of {}", s(at(r, "Before"))),
        "none-there" => "there were none to delete".to_string(),
        _ => "the count could not be read, so it is not known whether any were deleted".to_string(),
    };
    let exit = at(r, "VssadminExit");
    let mut how = format!("vssadmin exit {}", if exit.is_null() { "unknown".to_string() } else { s(exit) });
    let text = s(at(r, "Text"));
    if !text.is_empty() {
        how.push_str(&format!(": {}", text.split('\n').next_back().unwrap_or("").trim()));
    }
    let w: Vec<String> = items(at(r, "Wmi")).into_iter().map(s).filter(|x| !x.is_empty()).collect();
    if !w.is_empty() {
        how.push_str(&format!("; then one by one: {}", w.join("; ")));
    }
    format!("restore points: {what} ({how})")
}

/// Test-PrologueShadowStorageFile: System Restore's storage, as Defrag 259 names it.
pub fn shadow_storage_file(last_unmovable: &str) -> bool {
    matches(r"^\\?System Volume Information\\[^\\]*\{3808876b-c176-4e48-b7ae-04046e6cc752\}", last_unmovable)
}

/// Get-PrologueRestorePointStep (R18): `none`, `already-done`, `no-consent` or `delete`.
pub fn restore_point_step(fits: bool, last_unmovable: &str, consented: bool, already_done: bool) -> &'static str {
    if fits || !shadow_storage_file(last_unmovable) {
        return "none";
    }
    if already_done {
        return "already-done";
    }
    if !consented {
        return "no-consent";
    }
    "delete"
}

/// Test-PrologueUsnJournalFile: NTFS's change journal, as Defrag 259 names it.
pub fn usn_journal_file(last_unmovable: &str) -> bool {
    matches(r"^\\?\$Extend\\\$UsnJrnl(:\$J)?(:\$DATA|::\$DATA)?$", last_unmovable)
}

/// Get-PrologueUsnJournalStep (R18).
pub fn usn_journal_step(fits: bool, last_unmovable: &str, consented: bool, done_this_boot: bool) -> &'static str {
    if fits || !usn_journal_file(last_unmovable) {
        return "none";
    }
    if done_this_boot {
        return "already-done";
    }
    if !consented {
        return "no-consent";
    }
    "delete"
}

/// Whether hibernation was on before this run touched it. The registry value
/// decides when it is there; when it is not (the G16, 2026-12-06: hibernation
/// on, no `HibernateEnabled` value), the hibernation file itself does.
pub fn hibernate_before(registry: Option<i64>, hiberfil_exists: bool) -> bool {
    match registry {
        Some(v) => v != 0,
        None => hiberfil_exists,
    }
}

/// Whether the pagefile is really set to go at the next restart: Windows,
/// asked again after the change, manages none by itself and holds none set
/// by hand. Only that reading counts. The write's own answer does not: the
/// G16 (2026-12-06) answered "failed" to a change it had made, and a bare
/// "ok" proves nothing either. Anything else, an unreadable answer included,
/// is "not off" (rule #1): a restart is only taken for a change known made.
pub fn pagefile_off_confirmed(now: Option<(bool, usize)>) -> bool {
    now == Some((false, 0))
}

/// Why the pagefile is not off, for the log and the record: what Windows
/// holds now, and what it answered to the write when it answered an error.
pub fn pagefile_not_off_reason(write_said: Option<&str>, now: Result<(bool, usize), &str>) -> String {
    let held = match now {
        Err(e) => format!("Windows could not be asked what it holds now ({e})"),
        Ok((auto, n)) => format!("Windows still holds: managed by itself {auto}, {n} set by hand"),
    };
    match write_said {
        Some(e) => format!("{held}; the write said: {e}"),
        None => format!("{held}; the write reported no error"),
    }
}

/// What became of a stop's notice sent to the signed-in person's screen:
/// `shown` only when that person answered it (1 = OK). Nobody signed in, a
/// box Windows would not show, or one nobody answered in time all leave it
/// queued for the next sign-in.
pub fn notice_after_session(answer: Option<i64>) -> &'static str {
    match answer {
        Some(1) => "shown",
        _ => "queued",
    }
}

/// Get-PrologueRestorePlan: what a stop (or the return after an install)
/// puts back. Only what this run turned off, and only to what it was.
pub fn restore_plan(shrink: &Value, keep_hibernation_off: bool) -> Vec<&'static str> {
    let mut plan = Vec::new();
    if !truthy(shrink) {
        return plan;
    }
    let uj = at(shrink, "UsnJournal");
    if truthy(uj) && int(at(uj, "Deletions")) > 0 && !truthy(at(uj, "Recreated")) && truthy(at(uj, "Before")) && truthy(at(uj, "Before.Active")) {
        plan.push("usn-journal");
    }
    let b = at(shrink, "Before");
    if truthy(at(shrink, "HibernationDisabled")) && !keep_hibernation_off {
        if truthy(b) && at(b, "HibernateEnabled") == &Value::Bool(true) {
            plan.push("hibernation-on");
        } else if !truthy(b) || at(b, "HibernateEnabled").is_null() {
            plan.push("hibernation-unknown");
        }
    }
    if truthy(at(shrink, "PagefileDisabled")) {
        let auto_false = truthy(b) && at(b, "AutoPagefile") == &Value::Bool(false);
        if auto_false && !items(at(b, "PagefileSettings")).is_empty() {
            plan.push("pagefile-settings");
        } else if auto_false {
            // it had none before; it has none now
        } else {
            plan.push("pagefile-auto");
        }
    }
    plan
}

/// Get-PrologueStopSentence: "as it was" only when that is true.
pub fn stop_sentence(restored: &[String]) -> String {
    let r: Vec<&String> = restored.iter().filter(|x| !x.is_empty()).collect();
    let bad: Vec<String> = r.iter().filter(|x| x.starts_with('!')).map(|x| x.trim_start_matches(['!', ' ']).to_string()).collect();
    if !bad.is_empty() {
        return format!("Windows was NOT fully put back: {}.", bad.join("; "));
    }
    if r.iter().any(|x| x.to_lowercase().contains("next restart")) {
        return "Windows is as it was, once it has restarted: the pagefile returns at the next restart.".to_string();
    }
    "Windows is as it was.".to_string()
}

/// Format-PrologueScan: the cmdlet's answer and the evidence in one line.
pub fn format_scan(cmdlet: &str, ev: &Value) -> String {
    let mut parts = vec![format!("cmdlet: {cmdlet}")];
    if truthy(ev) {
        let mut log = format!("log: {}", s(at(ev, "LogVerdict")));
        if int(at(ev, "LogRecords")) > 0 {
            log.push_str(&format!(" ({} corruption records", int(at(ev, "LogRecords"))));
            if int(at(ev, "LogQueued")) > 0 {
                log.push_str(&format!(", {} queued for offline repair", int(at(ev, "LogQueued"))));
            }
            log.push(')');
        }
        parts.push(log);
        if truthy(at(ev, "VolumeStatus")) {
            parts.push(format!("volume: {}", s(at(ev, "VolumeStatus"))));
        }
        if truthy(at(ev, "NtfsFullChkdsk")) {
            parts.push(format!("ntfs98: {}", s(at(ev, "NtfsFullChkdsk"))));
        }
    }
    parts.join("; ")
}

/// Is the installer's answer file on the stick, and the right one? Fedora's
/// is the kickstart the generator wrote. Ubuntu's installer is started with
/// `autoinstall`, so it asks nothing and does what `autoinstall.yaml` at the
/// stick's root says: that file must be, to the byte, the one this kit
/// writes, which names a disk that does not exist and only starts the early
/// check (RISKS R45). Any other text there is refused, not read.
pub fn answer_file_refusal(distro: &str, kickstart_there: bool, autoinstall: Option<&str>) -> Option<String> {
    if distro == "ubuntu" {
        return match autoinstall {
            None => Some("no answer file on the stick (autoinstall.yaml) - run the job writer first".into()),
            Some(t) if t.replace("\r\n", "\n") == upgrade_autoinstall::the_stick_file() => None,
            Some(_) => Some("autoinstall.yaml on the stick is not the file this kit writes (the one that names no disk); Ubuntu's installer is not started with it".into()),
        };
    }
    if !kickstart_there {
        return Some("no kickstart on the stick (upgrade_\\ks.cfg) - run the generator first".into());
    }
    None
}

#[cfg(test)]
mod answer_file_tests {
    use super::answer_file_refusal;

    #[test]
    fn the_answer_file_must_be_there_and_ubuntus_must_be_the_kits_own() {
        let ours = upgrade_autoinstall::the_stick_file();
        assert_eq!(answer_file_refusal("fedora", true, None), None);
        assert!(answer_file_refusal("fedora", false, Some(&ours)).unwrap().contains("no kickstart"));
        assert!(answer_file_refusal("", false, None).unwrap().contains("no kickstart"), "a job from before the name was written is Fedora's");
        assert_eq!(answer_file_refusal("ubuntu", false, Some(&ours)), None);
        assert_eq!(answer_file_refusal("ubuntu", false, Some(&ours.replace('\n', "\r\n"))), None, "Windows line ends are the same file");
        assert!(answer_file_refusal("ubuntu", true, None).unwrap().contains("no answer file"), "a kickstart does not stand in for it");
        // a file that would let the installer choose a disk, or one edited by a single character
        let theirs = "autoinstall:\n  version: 1\n  storage:\n    layout:\n      name: direct\n";
        assert!(answer_file_refusal("ubuntu", true, Some(theirs)).unwrap().contains("not the file this kit writes"));
        assert!(answer_file_refusal("ubuntu", true, Some(&ours.replace(upgrade_autoinstall::NO_DISK, "S3YJNX0K"))).unwrap().contains("not the file this kit writes"));
        assert!(answer_file_refusal("ubuntu", true, Some(&format!("{ours}  late-commands: [x]\n"))).unwrap().contains("not the file this kit writes"));
    }
}
