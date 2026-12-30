//! Reclaim: delete the kept Windows and move Linux into the space (RISKS
//! R41, VALIDATION V15).
//!
//! Decided (2026-11-02, the owner): everything on Windows goes, the person's
//! files with it, after a typed sentence that names what is lost; Linux's
//! `/boot` and `/` are moved to the front of the freed space so `/` grows
//! into all of it. The commit line is the window's last click.
//!
//! This file holds the two halves that can be proven without a machine:
//!
//!   - `plan`: pure. From the job, the outcome, the disk's partition table
//!     and what was read on the Windows partition, either the exact plan or
//!     every reason to refuse. It refuses on anything it cannot read, on
//!     anything on the disk it does not recognise, and on any sign that the
//!     drive is failing (R23's sentence consented to the conversion, not to
//!     this).
//!   - `move_down`: the copy that moves a range of the disk towards its
//!     start, chunk by chunk, with its progress in a journal kept off the
//!     disk. Safe to resume after a power cut at any byte, because the shift
//!     is never less than a chunk (proven below by cutting it at every
//!     chunk and in the middle of one).
//!
//! The writing half (the arm in Linux, the run from the kit stick, the
//! grow, the startup entries) is `reclaimrun.rs`. The clock stays as it is
//! (local time, R36): whether reclaim switches it to UTC is a decision owed.

use crate::gpt::guid_text;
use crate::gpttable::{Entry, Table};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};

pub const ESP: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
pub const MSR: &str = "e3c9e316-0b5c-4db8-817d-f92df00215ae";
pub const MSDATA: &str = "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7";
pub const WINRE: &str = "de94bba4-06d1-4d40-a16a-bfd50179d6ac";
#[allow(dead_code)] // the tests name it; the plan keeps / and /boot by number
pub const LINUX_DATA: &str = "0fc63daf-8483-4772-8e79-3d69d8477de4";

/// The move's chunk: 64 MiB. The shift must be at least this (see `move_down`).
pub const CHUNK: u64 = 64 << 20;
const MIB: u64 = 1 << 20;

/// A draft (ROADMAP, decisions owed: the owner approves the words). Typed
/// verbatim; no shorter form is accepted (the same rule as R23's).
/// The data-loss sentence of the RED screen (RISKS R23), as `job.json` carries it.
pub const DATA_LOSS_SENTENCE: &str = "I confirm that I understand the risks and could lose data";

/// Did the person type the data-loss sentence, word for word, when this computer was converted?
pub fn data_loss_accepted(job: &Value) -> bool {
    job.pointer("/risk_acknowledgement/statement").and_then(Value::as_str) == Some(DATA_LOSS_SENTENCE)
}

pub const SENTENCE: &str = "I confirm that Windows and every file in it will be deleted for good, including the folders listed here";

/// What the live half read on the Windows partition, mounted read-only.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowsRead {
    pub has_system32: bool,
    /// The folder names under `Users/`, as found.
    pub users: Vec<String>,
}

pub struct Facts<'a> {
    pub job: &'a Value,
    pub outcome: &'a Value,
    /// The partition table of the disk that holds Linux's `/`.
    pub table: Result<Table, String>,
    /// Partition numbers on that disk mounted at `/` and `/boot`.
    pub root_number: Option<u32>,
    pub boot_number: Option<u32>,
    /// Another disk with a partition on it that is mounted, or any other
    /// disk holding a Windows partition: reclaim touches one disk only.
    pub other_disks_in_use: Vec<String>,
    pub windows: Result<WindowsRead, String>,
    /// `upgrade_/rolled-back.json` on the ESP: Windows was made first again.
    pub rolled_back: bool,
    /// `upgrade_/reclaimed.json` on the ESP: reclaim has already run here.
    pub reclaimed: bool,
    /// Each partition's file system label, by number, for the screen only.
    pub labels: Vec<(u32, String)>,
    /// The person's choice among the other partitions (`others` in the
    /// plan): the numbers to delete with Windows. None is the
    /// recommendation (decided 2026-12-12, the owner).
    pub delete_also: Option<Vec<u32>>,
}

/// GPT_ATTRIBUTE_PLATFORM_REQUIRED. Microsoft (PARTITION_INFORMATION_GPT,
/// read 2026-12-12): "the partition is required by a computer to function
/// properly", and it "must be set for OEM partitions"; Microsoft's partition
/// guide tells makers to set it on their utility partitions.
pub const ATTR_PLATFORM_REQUIRED: u64 = 0x1;

/// Whether a partition reclaim may offer is recommended for deletion with
/// Windows, and why, in the screen's words. The owner (2026-12-12): every
/// partition is up for the person's choice, and partitions that belong to
/// Windows go with it. A partition that may hold the person's files is
/// recommended kept. Pure.
pub fn recommend(type_guid: &str, attributes: u64) -> (bool, &'static str) {
    match type_guid {
        MSR => (true, "Windows' reserved space. Nothing of yours is in it."),
        WINRE => (true, "Windows' own recovery tools, or the computer maker's, marked the same way. Nothing of yours is in it."),
        MSDATA if attributes & ATTR_PLATFORM_REQUIRED != 0 => (true, "marked as the computer maker's own partition, which Windows does not show as a drive. Nothing of yours is in it."),
        MSDATA => (false, "a Windows drive that may hold files (D: or another letter). Keep it unless you know what is on it."),
        _ => (false, "not Windows': it may be another system or someone's files. Keep it unless you know what is on it."),
    }
}

fn s<'a>(v: &'a Value, p: &str) -> &'a str {
    v.pointer(p).and_then(Value::as_str).unwrap_or("")
}

fn ty(e: &Entry) -> String {
    guid_text(&e.type_guid)
}

/// Profile folders Windows makes for itself, never a person's.
fn system_profile(name: &str) -> bool {
    ["public", "default", "default user", "all users", "defaultapppool", "desktop.ini", "wdagutilityaccount"].contains(&name.to_lowercase().as_str())
}

/// The plan, or every reason to refuse. Pure: no disk, no clock.
pub fn plan(f: &Facts) -> Value {
    let mut no: Vec<String> = Vec::new();
    let job = f.job;
    let out = f.outcome;

    // --- what kind of machine this is
    if s(job, "/schema") != "job/1" || s(out, "/schema") != "outcome/1" {
        no.push("the job or the outcome is not readable".into());
    }
    if !s(job, "/intent/path").eq_ignore_ascii_case("keep-windows") {
        no.push("this computer was not converted with Windows kept: there is nothing to reclaim".into());
    }
    if out.pointer("/windows/kept").and_then(Value::as_bool) != Some(true) {
        no.push("the install's record does not say Windows was kept".into());
    }
    if f.reclaimed {
        no.push("Windows' space was already given to Linux on this computer (reclaim has run)".into());
    }
    if f.rolled_back {
        no.push("Windows was made to start first again (the rollback): reclaim is for a person who stays in Linux".into());
    }
    // --- the drive: a move reads and writes every block of Linux
    // Decided (2026-11-19, the owner): the data-loss sentence, typed verbatim on the RED screen
    // (RISKS R23), covers reclaim too. A job that carries it is not refused for the drive's
    // health; the plan says so, and every screen after it says DATA LOSS ACCEPTED. Nothing
    // else is lifted, and a job without the sentence is refused as before.
    let accepted = data_loss_accepted(job);
    let health = s(job, "/storage/physical_disk/health_status");
    if job.get("risk_acknowledgement").is_some_and(|v| !v.is_null()) && !accepted {
        no.push("the job carries a data-loss acknowledgement that is not the sentence, word for word: it lifts nothing".into());
    }
    if health != "Healthy" && !accepted {
        no.push(format!(
            "the drive did not report itself healthy when it was scanned ({}): moving every block of Linux on it could lose Linux too",
            if health.is_empty() { "not recorded" } else { health }
        ));
    }
    // BitLocker on is no refusal by itself any more (the owner, 2026-12-12): what matters is that
    // Windows was read before anything of it is deleted. The check opens it with the recovery key
    // the conversion carried (this Linux's copy, else the stick's), never a typed one; a drive that
    // did not open is refused here and by the "could not be read" line below. A state the job did
    // not record stays a refusal.
    match s(job, "/harvest/bitlocker/status") {
        "off" => {}
        "on" if f.windows.is_ok() => {}
        "on" => no.push("Windows' drive is locked with BitLocker, and the recovery key carried on this computer and on the stick did not open it: what is on it cannot be read, so it cannot be shown before it is deleted".into()),
        _ => no.push("Windows' BitLocker state is not recorded: what is on it cannot be judged, so it is not deleted".into()),
    }
    if !f.other_disks_in_use.is_empty() {
        no.push(format!("another internal disk holds a Windows drive ({}): Windows' files may live there too, and reclaim works on one disk only", f.other_disks_in_use.join(", ")));
    }
    let off_c: Vec<&str> = job
        .pointer("/harvest/folders")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|x| x.get("exists") == Some(&json!(true)))
        .filter(|x| !x["path"].as_str().is_some_and(|p| p.to_ascii_lowercase().starts_with("c:\\")))
        .filter_map(|x| x["name"].as_str())
        .collect();
    if !off_c.is_empty() {
        no.push(format!("the person's {} folder is not on Windows' own drive (C:): what would be lost cannot be said truly", off_c.join(", ")));
    }
    // --- what is on the Windows partition
    match &f.windows {
        Err(e) => no.push(format!("the Windows partition could not be read ({}): nothing is deleted unseen", e)),
        Ok(w) => {
            if !w.has_system32 {
                no.push("the partition named as Windows holds no Windows folder: it may not be Windows".into());
            }
            let me = s(job, "/intent/account/windows_name").to_lowercase();
            let others: Vec<&String> = w.users.iter().filter(|u| !system_profile(u) && u.to_lowercase() != me).collect();
            if me.is_empty() {
                no.push("the job does not name the person's Windows account".into());
            } else if !others.is_empty() {
                no.push(format!("other people's accounts are on Windows ({}): their files would be deleted without them (RISKS R5)", others.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(", ")));
            }
        }
    }

    let t = match &f.table {
        Ok(t) => t,
        Err(e) => {
            no.push(format!("the disk's partition table is not whole ({})", e));
            return json!({ "result": "refused", "why": no });
        }
    };
    let sector = t.sector;
    let by_num = |n: Option<u32>| n.and_then(|n| t.entries.iter().find(|e| e.number() == n));
    let win_guid = s(out, "/windows/partition/guid").to_lowercase();
    let win = t.entries.iter().find(|e| !win_guid.is_empty() && guid_text(&e.unique) == win_guid);
    let (root, boot) = (by_num(f.root_number), by_num(f.boot_number));
    let mut delete: Vec<&Entry> = Vec::new();
    match win {
        None => no.push("the partition the install recorded as Windows is not on the disk Linux runs from".into()),
        Some(w) => {
            if ty(w) != MSDATA {
                no.push("the partition recorded as Windows is not a Windows data partition".into());
            }
            if out.pointer("/windows/partition/size_bytes").and_then(Value::as_u64) != Some(w.sectors() * sector) {
                no.push("the Windows partition is not the size the install recorded: it has changed since".into());
            }
        }
    }
    let (Some(root), Some(boot)) = (root, boot) else {
        no.push("Linux's / and /boot are not both on this disk as separate partitions".into());
        return json!({ "result": "refused", "why": no });
    };
    // Windows' own partition goes; the EFI system partition and Linux's two stay. Every other
    // partition is the person's choice (decided 2026-12-12, the owner), with a recommendation:
    // what belongs to Windows goes with it, what may hold files stays.
    let mut others: Vec<(&Entry, bool, &'static str)> = Vec::new();
    for e in &t.entries {
        if win.is_some_and(|w| w.index == e.index) {
            delete.push(e);
        } else if !(e.index == root.index || e.index == boot.index || ty(e) == ESP) {
            let (rec, why) = recommend(&ty(e), e.attributes);
            others.push((e, rec, why));
        }
    }
    let chosen: Vec<u32> = match &f.delete_also {
        None => others.iter().filter(|o| o.1).map(|o| o.0.number()).collect(),
        Some(c) => c.clone(),
    };
    for n in &chosen {
        if !others.iter().any(|o| o.0.number() == *n) {
            no.push(format!("partition {} cannot be chosen: it is not one of the other partitions on this disk", n));
        }
    }
    for o in &others {
        if chosen.contains(&o.0.number()) {
            delete.push(o.0);
        }
    }
    delete.sort_by_key(|e| e.index);
    if t.entries.iter().filter(|e| ty(e) == ESP).count() != 1 {
        no.push("the disk does not hold exactly one EFI system partition".into());
    }
    if !(boot.last_lba < root.first_lba) {
        no.push("/boot does not sit before / on the disk".into());
    }
    if let Some(w) = win
        && w.first_lba > boot.first_lba
    {
        no.push("Windows sits after Linux on the disk, not before it: this layout was not made by the converter".into());
    }
    // nothing kept may sit between the new start and /boot, or between / and its new end
    let kept_before: Vec<&Entry> = t.entries.iter().filter(|e| e.last_lba < boot.first_lba && !delete.iter().any(|d| d.index == e.index)).collect();
    let after: Vec<&Entry> = t.entries.iter().filter(|e| e.first_lba > root.last_lba && !delete.iter().any(|d| d.index == e.index)).collect();
    if t.entries.iter().any(|e| e.first_lba > boot.last_lba && e.last_lba < root.first_lba) {
        no.push("a partition sits between /boot and /".into());
    }
    let align = MIB / sector;
    let floor = kept_before.iter().map(|e| e.last_lba + 1).max().unwrap_or(t.first_usable);
    let new_start = floor.div_ceil(align) * align;
    let ceiling = after.iter().map(|e| e.first_lba - 1).min().unwrap_or(t.last_usable);
    let new_root_last = ((ceiling + 1) / align) * align - 1;
    let shift = boot.first_lba.saturating_sub(new_start);
    if shift * sector < CHUNK {
        no.push(format!("the space freed in front of Linux ({} MiB) is less than one move chunk ({} MiB): too little to move into safely", shift * sector / MIB, CHUNK / MIB));
    }
    if shift % align != 0 {
        no.push("Linux's partitions do not start on a 1 MiB boundary; the move would leave them misaligned".into());
    }
    if !no.is_empty() {
        return json!({ "result": "refused", "why": no });
    }

    // --- the plan
    let mut new = t.clone();
    new.entries.retain(|e| !delete.iter().any(|d| d.index == e.index));
    for e in new.entries.iter_mut() {
        if e.index == boot.index || e.index == root.index {
            e.first_lba -= shift;
            e.last_lba -= shift;
        }
        if e.index == root.index {
            e.last_lba = new_root_last;
        }
    }
    if let Err(e) = new.check() {
        return json!({ "result": "refused", "why": [format!("the new table would not be whole ({})", e)] });
    }
    let folders: Vec<Value> = job
        .pointer("/harvest/folders")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|x| x.get("exists") == Some(&json!(true)))
        .map(|x| json!({ "name": x["name"], "files": x["files"], "bytes": x["bytes"] }))
        .collect();
    let deleted_bytes: u64 = delete.iter().map(|e| e.sectors() * sector).sum();
    json!({
        "result": "plan",
        "sentence": SENTENCE,
        "data_loss_accepted": accepted,
        "folders_lost": folders,
        "delete": delete.iter().map(|e| json!({ "number": e.number(), "type": ty(e), "bytes": e.sectors() * sector })).collect::<Vec<_>>(),
        "deleted_bytes": deleted_bytes,
        "others": others.iter().map(|(e, rec, why)| json!({
            "number": e.number(), "type": ty(e), "bytes": e.sectors() * sector,
            "label": f.labels.iter().find(|(n, _)| *n == e.number()).map(|(_, l)| l.as_str()).unwrap_or(""),
            "recommended": if *rec { "delete" } else { "keep" }, "why": why, "delete": chosen.contains(&e.number()),
        })).collect::<Vec<_>>(),
        "move": {
            "from_lba": boot.first_lba,
            "to_lba": new_start,
            "sectors": root.last_lba - boot.first_lba + 1,
            "shift_sectors": shift,
            "sector": sector,
            "chunk_bytes": CHUNK,
        },
        "root_grows_to_bytes": (new_root_last - (root.first_lba - shift) + 1) * sector,
        "new_table": new.entries.iter().map(|e| json!({ "number": e.number(), "type": ty(e), "first_lba": e.first_lba, "last_lba": e.last_lba })).collect::<Vec<_>>(),
    })
}

/// Where the move's progress lives: off the disk being moved (the kit stick).
/// `save` must be durable before it returns.
pub trait Journal {
    fn load(&mut self) -> Result<Option<Value>, String>;
    fn save(&mut self, v: &Value) -> Result<(), String>;
}

/// One move, as the journal names it. A journal for another move is refused.
pub fn move_id(src: u64, len: u64, shift: u64, disk_guid: &[u8; 16]) -> String {
    format!("{}:{}:{}:{}", guid_text(disk_guid), src, len, shift)
}

fn hash_range<D: Read + Seek>(d: &mut D, at: u64, len: u64, chunk: u64) -> Result<String, String> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; chunk as usize];
    let mut pos = 0;
    d.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
    while pos < len {
        let n = chunk.min(len - pos) as usize;
        d.read_exact(&mut buf[..n]).map_err(|e| format!("read at byte {}: {}", at + pos, e))?;
        h.update(&buf[..n]);
        pos += n as u64;
    }
    Ok(format!("{:x}", h.finalize()))
}

/// Move `len` bytes at `src` down by `shift` bytes. Copies in ascending
/// order, `chunk` at a time, flushing the disk and then the journal after
/// each chunk.
///
/// Why a cut at any byte can be resumed: the chunk being copied when the
/// power went is copied again from the start. Its source is
/// `[src+p, src+p+chunk)`; every write so far reached at most
/// `src+p+chunk-shift`, which is at or below `src+p` because
/// `shift >= chunk`. So the source of the chunk being redone is untouched.
///
/// Before the first chunk the whole range is hashed into the journal; after
/// the last, the moved range is hashed again and must match.
pub fn move_down<D: Read + Write + Seek>(
    d: &mut D,
    id: &str,
    src: u64,
    len: u64,
    shift: u64,
    chunk: u64,
    j: &mut dyn Journal,
    sync: &mut dyn FnMut(&mut D) -> Result<(), String>,
) -> Result<Value, String> {
    if shift < chunk || chunk == 0 || shift > src {
        return Err(format!("a shift of {} bytes is less than a chunk ({}): not resumable, refused", shift, chunk));
    }
    let mut state = match j.load()? {
        Some(v) => {
            if v["id"] != json!(id) {
                return Err(format!("the journal is for another move ({}), refused", v["id"]));
            }
            v
        }
        None => {
            let before = hash_range(d, src, len, chunk)?;
            let v = json!({ "schema": "reclaim-move/1", "id": id, "sha256_before": before, "done": 0, "finished": false });
            j.save(&v)?;
            v
        }
    };
    if state["finished"] == json!(true) {
        return Ok(state);
    }
    let mut pos = state["done"].as_u64().ok_or("the journal's progress is not a number")?;
    if pos > len {
        return Err("the journal says more was moved than the move holds".into());
    }
    let mut buf = vec![0u8; chunk as usize];
    while pos < len {
        let n = chunk.min(len - pos) as usize;
        d.seek(SeekFrom::Start(src + pos)).map_err(|e| e.to_string())?;
        d.read_exact(&mut buf[..n]).map_err(|e| format!("read at byte {}: {}", src + pos, e))?;
        d.seek(SeekFrom::Start(src - shift + pos)).map_err(|e| e.to_string())?;
        d.write_all(&buf[..n]).map_err(|e| format!("write at byte {}: {}", src - shift + pos, e))?;
        sync(d)?;
        pos += n as u64;
        state["done"] = json!(pos);
        j.save(&state)?;
    }
    let after = hash_range(d, src - shift, len, chunk)?;
    if json!(after) != state["sha256_before"] {
        return Err("the moved data does not match what was there before the move: the drive returned something else".into());
    }
    state["sha256_after"] = json!(after);
    state["finished"] = json!(true);
    j.save(&state)?;
    Ok(state)
}

/// The live half: reads only. sysfs, the kernel's mount table, the disk's
/// own table, and the Windows partition where the caller mounted it
/// read-only. Every fact it cannot read becomes a refusal in `plan`.
pub mod live {
    use super::*;

    pub(crate) fn read(p: &str) -> Option<String> {
        std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
    }

    /// (major:minor, mount point, options, source) for every mount.
    pub(crate) fn mounts(r: &str) -> Vec<(String, String, String, String)> {
        read(&format!("{}/proc/self/mountinfo", r))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split(' ').collect();
                let dash = f.iter().position(|x| *x == "-")?;
                Some((f.get(2)?.to_string(), f.get(4)?.replace("\\040", " "), f.get(5)?.to_string(), f.get(dash + 2).unwrap_or(&"").to_string()))
            })
            .collect()
    }

    /// major:minor -> (disk, partition number), from /sys/dev/block.
    pub(crate) fn part_of(r: &str, devnum: &str) -> Option<(String, u32)> {
        let link = std::fs::read_link(format!("{}/sys/dev/block/{}", r, devnum)).ok()?;
        let n: u32 = read(&format!("{}/sys/dev/block/{}/partition", r, devnum))?.parse().ok()?;
        let disk = link.parent()?.file_name()?.to_string_lossy().to_string();
        Some((disk, n))
    }

    pub(crate) fn devnum_of_partition(r: &str, disk: &str, number: u32) -> Option<String> {
        for e in std::fs::read_dir(format!("{}/sys/block/{}", r, disk)).ok()?.flatten() {
            let p = e.path();
            if read(&p.join("partition").to_string_lossy()).as_deref() == Some(&number.to_string()) {
                return read(&p.join("dev").to_string_lossy());
            }
        }
        None
    }

    /// (major:minor, options, source) of what is mounted at `at`.
    pub(crate) fn mount_of(r: &str, at: &str) -> Option<(String, String, String)> {
        mounts(r).into_iter().rev().find(|(_, m, _, _)| m == at).map(|(d, _, o, src)| (d, o, src))
    }

    /// The one partition a device-mapper device (`/dev/mapper/x`) sits on, as
    /// `/dev/sda3`: what the kernel itself lists under the mapping's `slaves`.
    /// None when it is not a mapping, or sits on more than one device.
    pub(crate) fn mapping_of(r: &str, src: &str) -> Option<String> {
        if !src.starts_with("/dev/mapper/") {
            return None;
        }
        let dm = std::fs::canonicalize(format!("{}{}", r, src)).ok()?.file_name()?.to_string_lossy().to_string();
        let slaves: Vec<String> = std::fs::read_dir(format!("{}/sys/block/{}/slaves", r, dm)).ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        match slaves.as_slice() {
            [one] => Some(format!("/dev/{}", one)),
            _ => None,
        }
    }

    /// The kernel's name of a partition (`sda3`, `nvme0n1p3`) from its major:minor.
    pub(crate) fn name_of(r: &str, devnum: &str) -> Option<String> {
        let link = std::fs::read_link(format!("{}/sys/dev/block/{}", r, devnum)).ok()?;
        Some(link.file_name()?.to_string_lossy().to_string())
    }

    /// Other internal disks that carry a Windows data partition, or that
    /// could not be read (`skip`: disks that are not candidates, such as the
    /// one Linux runs from and the kit stick).
    pub(crate) fn other_windows_disks(r: &str, skip: &[String]) -> Vec<String> {
        let mut other = Vec::new();
        if let Ok(rd) = std::fs::read_dir(format!("{}/sys/block", r)) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if skip.contains(&n) || ["loop", "ram", "zram", "dm-", "sr", "md"].iter().any(|p| n.starts_with(p)) {
                    continue;
                }
                if read(&format!("{}/sys/block/{}/removable", r, n)).as_deref() == Some("1") {
                    continue;
                }
                let sector = read(&format!("{}/sys/block/{}/queue/logical_block_size", r, n)).and_then(|s| s.parse().ok()).unwrap_or(512);
                match std::fs::File::open(format!("{}/dev/{}", r, n)).map_err(|e| e.to_string()).and_then(|mut f| crate::gpt::read_disk(&n, &mut f, sector)) {
                    Ok(parts) if parts.iter().any(|p| guid_text(&p.type_guid) == MSDATA) => other.push(n),
                    Ok(_) => {}
                    Err(e) => other.push(format!("{} (unreadable: {})", n, e)),
                }
            }
        }
        other.sort();
        other
    }

    /// The Windows partition the install recorded, as /dev/NAME, on `disk`.
    pub(crate) fn windows_device(r: &str, disk: &str, t: &Table, outcome: &Value) -> Option<String> {
        let win_guid = s(outcome, "/windows/partition/guid").to_lowercase();
        let e = t.entries.iter().find(|e| !win_guid.is_empty() && guid_text(&e.unique) == win_guid)?;
        let devnum = devnum_of_partition(r, disk, e.number())?;
        Some(format!("/dev/{}", name_of(r, &devnum)?))
    }

    /// The disk Linux's / is on, its / and /boot partition numbers.
    pub(crate) fn linux_disk(r: &str) -> (Option<String>, Option<u32>, Option<u32>) {
        let rootm = mount_of(r, "/").and_then(|(d, _, _)| part_of(r, &d));
        let bootm = mount_of(r, "/boot").and_then(|(d, _, _)| part_of(r, &d));
        let disk = rootm.as_ref().map(|(d, _)| d.clone());
        let pick = |m: &Option<(String, u32)>| m.as_ref().filter(|(d, _)| Some(d) == disk.as_ref()).map(|(_, n)| *n);
        (disk.clone(), pick(&rootm), pick(&bootm))
    }

    /// The table of a disk by its kernel name, read whole.
    pub(crate) fn disk_table(r: &str, d: &str) -> Result<Table, String> {
        let sector: u64 = read(&format!("{}/sys/block/{}/queue/logical_block_size", r, d)).and_then(|s| s.parse().ok()).ok_or("its sector size is not readable")?;
        let size: u64 = read(&format!("{}/sys/block/{}/size", r, d)).and_then(|s| s.parse().ok()).ok_or("its size is not readable")?;
        let mut f = std::fs::File::open(format!("{}/dev/{}", r, d)).map_err(|e| format!("/dev/{}: {}", d, e))?;
        crate::gpttable::read(&mut f, sector, size * 512)
    }

    pub fn run(root: &str, windows_mount: Option<&str>, delete_also: Option<Vec<u32>>) -> Value {
        plan_with(root, windows_mount, delete_also).0
    }

    /// Each partition's file system label on `disk`, by number (udev's ID_FS_LABEL).
    fn labels(r: &str, disk: &str) -> Vec<(u32, String)> {
        let Ok(rd) = std::fs::read_dir(format!("{}/sys/block/{}", r, disk)) else { return vec![] };
        rd.flatten()
            .filter_map(|e| {
                let p = e.path();
                let n: u32 = read(&format!("{}/partition", p.display()))?.parse().ok()?;
                let devnum = read(&format!("{}/dev", p.display()))?;
                let label = crate::rollback::live::udev(r, &devnum).get("ID_FS_LABEL").cloned()?;
                Some((n, label))
            })
            .collect()
    }

    /// The plan, and the facts it was made from that the arm records.
    pub(crate) fn plan_with(root: &str, windows_mount: Option<&str>, delete_also: Option<Vec<u32>>) -> (Value, Value) {
        let r = root.trim_end_matches('/');
        let handoff = format!("{}/{}", r, crate::HANDOFF);
        let job = crate::read_json(&format!("{}/job.json", handoff)).unwrap_or(Value::Null);
        let outcome = crate::read_json(&format!("{}/outcome.json", handoff)).unwrap_or(Value::Null);
        let (disk, root_number, boot_number) = linux_disk(r);
        let table = match &disk {
            None => Err("the disk Linux runs from is not known".to_string()),
            Some(d) => disk_table(r, d),
        };
        let other = other_windows_disks(r, &disk.iter().cloned().collect::<Vec<_>>());
        // the Windows partition, where the caller mounted it, and only if it is that partition
        let windows = match (windows_mount, &disk, &table) {
            (None, _, _) => Err("it is not mounted (mount it read-only and name it with --windows-mount)".to_string()),
            (Some(m), Some(d), Ok(t)) => {
                let want = windows_device(r, d, t, &outcome);
                let want_num = want.as_ref().and_then(|w| read(&format!("{}/sys/class/block/{}/dev", r, w.trim_start_matches("/dev/"))));
                match mount_of(r, m.trim_end_matches('/')) {
                    None => Err(format!("{} is not a mount point", m)),
                    // ntfs-3g is a FUSE mount: its own number is not the partition's, its source is
                    // a drive BitLocker keeps unlocked is read through our own read-only mapping of that partition
                    Some((dev, _, src)) if Some(&dev) != want_num.as_ref() && Some(&src) != want.as_ref() && mapping_of(r, &src) != want => {
                        Err(format!("{} is not the Windows partition the install recorded", m))
                    }
                    Some((_, opts, _)) if !opts.split(',').any(|o| o == "ro") => Err(format!("{} is mounted read-write; reclaim reads Windows only read-only", m)),
                    Some(_) => {
                        let base = format!("{}{}", r, m.trim_end_matches('/'));
                        let users =
                            std::fs::read_dir(format!("{}/Users", base)).map(|rd| rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect::<Vec<_>>());
                        match users {
                            Err(e) => Err(format!("its Users folder: {}", e)),
                            Ok(mut users) => {
                                users.sort();
                                Ok(WindowsRead { has_system32: std::path::Path::new(&format!("{}/Windows/System32", base)).is_dir(), users })
                            }
                        }
                    }
                }
            }
            _ => Err("the disk is not readable".to_string()),
        };
        let rolled_back = std::path::Path::new(&format!("{}/boot/efi/upgrade_/rolled-back.json", r)).exists();
        let reclaimed = std::path::Path::new(&format!("{}/boot/efi/{}", r, crate::reclaimrun::ESP_DONE_REL)).exists();
        let f = Facts {
            job: &job,
            outcome: &outcome,
            table: table.clone(),
            root_number,
            boot_number,
            other_disks_in_use: other.clone(),
            windows: windows.clone(),
            rolled_back,
            reclaimed,
            labels: disk.as_deref().map(|d| labels(r, d)).unwrap_or_default(),
            delete_also,
        };
        let p = plan(&f);
        let facts = json!({
            "disk": disk,
            "root_number": root_number,
            "boot_number": boot_number,
            "table": table.as_ref().ok().map(crate::reclaimrun::table_json),
            "windows": windows.as_ref().ok().map(|w| json!({ "has_system32": w.has_system32, "users": w.users })),
            "job": job,
            "outcome": outcome,
        });
        (p, facts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpttable::tests::{entry, image, table};
    use std::io::Cursor;

    #[test]
    fn a_mapping_names_the_one_partition_under_it() {
        // the Aspire, 2026-11-19: a drive BitLocker keeps unlocked is read through /dev/mapper/..., and
        // the plan must know that mapping sits on the Windows partition the install recorded, or refuse
        let d = std::env::temp_dir().join(format!("upg-mapping-{}", std::process::id()));
        let r = d.to_string_lossy().to_string();
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("dev/mapper")).unwrap();
        std::fs::write(d.join("dev/dm-3"), b"").unwrap();
        std::os::unix::fs::symlink("../dm-3", d.join("dev/mapper/x")).unwrap();
        std::fs::create_dir_all(d.join("sys/block/dm-3/slaves/sdb3")).unwrap();
        assert_eq!(live::mapping_of(&r, "/dev/mapper/x"), Some("/dev/sdb3".to_string()));
        assert_eq!(live::mapping_of(&r, "/dev/sdb3"), None, "a plain partition is no mapping");
        assert_eq!(live::mapping_of(&r, "/dev/mapper/missing"), None);
        std::fs::create_dir_all(d.join("sys/block/dm-3/slaves/sdc1")).unwrap();
        assert_eq!(live::mapping_of(&r, "/dev/mapper/x"), None, "a mapping over two devices is not one partition");
        let _ = std::fs::remove_dir_all(&d);
    }

    struct Mem(Option<Value>);
    impl Journal for Mem {
        fn load(&mut self) -> Result<Option<Value>, String> {
            Ok(self.0.clone())
        }
        fn save(&mut self, v: &Value) -> Result<(), String> {
            self.0 = Some(v.clone());
            Ok(())
        }
    }

    /// A disk that loses power after `left` more bytes are written: the
    /// write that crosses the line lands only in part.
    struct Cut {
        inner: Cursor<Vec<u8>>,
        left: Option<u64>,
    }
    impl Read for Cut {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.inner.read(b)
        }
    }
    impl Seek for Cut {
        fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(p)
        }
    }
    impl Write for Cut {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            match self.left {
                Some(0) => Err(std::io::Error::other("power cut")),
                Some(l) if (b.len() as u64) > l => {
                    let n = l as usize;
                    self.inner.write_all(&b[..n])?;
                    self.left = Some(0);
                    Ok(n)
                }
                Some(l) => {
                    self.left = Some(l - b.len() as u64);
                    self.inner.write(b)
                }
                None => self.inner.write(b),
            }
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn pattern(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 31 % 251) as u8 ^ (i >> 10) as u8).collect()
    }

    #[test]
    fn a_move_cut_anywhere_resumes_to_the_same_bytes() {
        let chunk = 4096u64;
        let (src, len, shift) = (5 * chunk, 7 * chunk + 100, chunk); // the tightest shift allowed
        let mut disk = vec![0xEEu8; (src + len + chunk) as usize];
        let data = pattern(len as usize);
        disk[src as usize..(src + len) as usize].copy_from_slice(&data);
        let mut expect = disk.clone();
        expect[(src - shift) as usize..(src - shift + len) as usize].copy_from_slice(&data);
        // every cut point: each chunk boundary and the middle of each chunk
        let mut cuts: Vec<u64> = (0..=len / chunk + 1).flat_map(|k| [k * chunk, k * chunk + chunk / 2]).collect();
        cuts.push(1);
        for cut in cuts {
            let mut d = Cut { inner: Cursor::new(disk.clone()), left: Some(cut) };
            let mut j = Mem(None);
            let first = move_down(&mut d, "m", src, len, shift, chunk, &mut j, &mut |_| Ok(()));
            d.left = None; // power back
            let r = match first {
                Ok(v) => v,
                Err(_) => move_down(&mut d, "m", src, len, shift, chunk, &mut j, &mut |_| Ok(())).unwrap(),
            };
            assert_eq!(r["finished"], json!(true), "cut at {}", cut);
            let got = d.inner.into_inner();
            assert_eq!(&got[(src - shift) as usize..(src - shift + len) as usize], &data[..], "cut at {}", cut);
            assert_eq!(&got[..(src - shift) as usize], &expect[..(src - shift) as usize], "nothing below the target touched, cut at {}", cut);
        }
    }

    #[test]
    fn refuses_a_shift_under_a_chunk_and_a_strange_journal() {
        let mut d = Cursor::new(vec![0u8; 1 << 16]);
        assert!(move_down(&mut d, "m", 8192, 4096, 2048, 4096, &mut Mem(None), &mut |_| Ok(())).unwrap_err().contains("not resumable"));
        let mut j = Mem(Some(json!({ "id": "another", "done": 0 })));
        assert!(move_down(&mut d, "m", 8192, 4096, 4096, 4096, &mut j, &mut |_| Ok(())).unwrap_err().contains("another move"));
    }

    #[test]
    fn a_drive_that_returns_other_bytes_is_caught() {
        // a disk whose writes to one sector are silently lost
        struct Liar(Cursor<Vec<u8>>);
        impl Read for Liar {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                self.0.read(b)
            }
        }
        impl Seek for Liar {
            fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
                self.0.seek(p)
            }
        }
        impl Write for Liar {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                if self.0.position() == 4096 {
                    self.0.seek(SeekFrom::Current(b.len() as i64))?;
                    return Ok(b.len());
                }
                self.0.write(b)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut v = vec![0u8; 1 << 16];
        v[8192..16384].copy_from_slice(&pattern(8192));
        let mut d = Liar(Cursor::new(v));
        let e = move_down(&mut d, "m", 8192, 8192, 4096, 4096, &mut Mem(None), &mut |_| Ok(())).unwrap_err();
        assert!(e.contains("does not match"), "{}", e);
    }

    // --- the plan, on made-up tables (sectors of 512 bytes; 1 MiB = 2048)

    const M: u64 = 2048;
    const WIN_GUID: u8 = 0x33;

    /// ESP, MSR, Windows (shrunk), /boot, /, WinRE: the converter's layout.
    fn layout() -> Vec<Entry> {
        vec![
            entry(0, ESP, 0x11, M, 101 * M - 1),
            entry(1, MSR, 0x22, 101 * M, 117 * M - 1),
            entry(2, MSDATA, WIN_GUID, 117 * M, 1117 * M - 1),
            entry(4, LINUX_DATA, 0x55, 1117 * M, 2141 * M - 1),
            entry(5, LINUX_DATA, 0x66, 2141 * M, 5000 * M - 1),
            entry(3, WINRE, 0x44, 5000 * M, 5700 * M - 1),
        ]
    }

    fn job() -> Value {
        json!({
            "schema": "job/1",
            "intent": { "path": "keep-windows", "account": { "windows_name": "Sam" } },
            "storage": { "physical_disk": { "health_status": "Healthy" } },
            "harvest": {
                "bitlocker": { "status": "off" },
                "folders": [
                    { "name": "Pictures", "path": "C:\\Users\\Sam\\Pictures", "exists": true, "files": 812, "bytes": 3_100_000_000u64 },
                    { "name": "Music", "path": null, "exists": false, "files": 0, "bytes": 0 },
                ],
            },
        })
    }

    fn outcome() -> Value {
        json!({ "schema": "outcome/1", "windows": { "kept": true, "partition": { "guid": guid_text(&[WIN_GUID; 16]), "size_bytes": 1000 * M * 512 } } })
    }

    fn facts<'a>(job: &'a Value, out: &'a Value, entries: Vec<Entry>) -> Facts<'a> {
        let t = table(5800 * M, entries);
        Facts {
            job,
            outcome: out,
            table: Ok(t),
            root_number: Some(6),
            boot_number: Some(5),
            other_disks_in_use: vec![],
            windows: Ok(WindowsRead { has_system32: true, users: vec!["Sam".into(), "Public".into(), "Default".into()] }),
            rolled_back: false,
            reclaimed: false,
            labels: vec![],
            delete_also: None,
        }
    }

    #[test]
    fn plans_the_converters_layout() {
        let (j, o) = (job(), outcome());
        let p = plan(&facts(&j, &o, layout()));
        assert_eq!(p["result"], "plan", "{}", p);
        assert_eq!(p["move"]["to_lba"], json!(101 * M)); // right after the ESP
        assert_eq!(p["move"]["shift_sectors"], json!(1016 * M));
        let dels: Vec<u64> = p["delete"].as_array().unwrap().iter().map(|d| d["number"].as_u64().unwrap()).collect();
        assert_eq!(dels, vec![2, 3, 4]); // MSR, Windows, WinRE
        let nt = p["new_table"].as_array().unwrap();
        assert_eq!(nt.len(), 3);
        let root = nt.iter().find(|e| e["number"] == 6).unwrap();
        // / now reaches the last whole MiB before the backup table
        assert!(root["last_lba"].as_u64().unwrap() > 5700 * M);
        assert_eq!(p["folders_lost"].as_array().unwrap().len(), 1);
        assert_eq!(p["sentence"], SENTENCE);
    }

    /// The others are the person's choice (decided 2026-12-12, the owner): Windows' own and the
    /// maker's go by default, a D: drive and another Linux stay by default, and any can be flipped.
    #[test]
    fn the_other_partitions_are_a_choice() {
        let (j, o) = (job(), outcome());
        let numbers = |p: &Value, k: &str| -> Vec<u64> { p[k].as_array().unwrap().iter().map(|d| d["number"].as_u64().unwrap()).collect() };
        let rec = |p: &Value, n: u64| p["others"].as_array().unwrap().iter().find(|x| x["number"] == n).unwrap()["recommended"].clone();
        // the G16's layout, 2026-12-12: WinRE, then the maker's RESTORE and MYASUS after Linux,
        // both marked platform-required (0x8000000000000001)
        let mut l = layout();
        let mut restore = entry(6, MSDATA, 0x77, 5700 * M, 5750 * M - 1);
        restore.attributes = 0x8000_0000_0000_0001;
        let mut myasus = entry(7, WINRE, 0x88, 5750 * M, 5760 * M - 1);
        myasus.attributes = 0x8000_0000_0000_0001;
        l.push(restore);
        l.push(myasus);
        let mut f = facts(&j, &o, l.clone());
        f.labels = vec![(7, "RESTORE".into()), (8, "MYASUS".into())];
        let p = plan(&f);
        assert_eq!(p["result"], "plan", "{}", p);
        assert_eq!(numbers(&p, "others"), vec![2, 4, 7, 8]);
        assert_eq!(numbers(&p, "delete"), vec![2, 3, 4, 7, 8], "Windows' and the maker's go by default");
        assert_eq!(p["others"][2]["label"], "RESTORE");
        // kept, RESTORE caps where / may grow; deleted, / reaches the end
        let mut f = facts(&j, &o, l.clone());
        f.delete_also = Some(vec![2, 4]);
        let kept = plan(&f);
        assert_eq!(kept["result"], "plan", "{}", kept);
        assert_eq!(numbers(&kept, "delete"), vec![2, 3, 4]);
        assert!(kept["root_grows_to_bytes"].as_u64() < p["root_grows_to_bytes"].as_u64());
        assert_eq!(kept["others"][2]["delete"], false);
        // a D: drive (a data partition with no maker's mark) and another Linux: offered, kept by default
        let mut l = layout();
        l[5] = entry(3, MSDATA, 0x44, 5000 * M, 5700 * M - 1);
        l.push(entry(6, LINUX_DATA, 0x77, 5700 * M, 5750 * M - 1));
        let p = plan(&facts(&j, &o, l.clone()));
        assert_eq!(p["result"], "plan", "{}", p);
        assert_eq!((rec(&p, 4), rec(&p, 7)), (json!("keep"), json!("keep")));
        assert_eq!(numbers(&p, "delete"), vec![2, 3]);
        let mut f = facts(&j, &o, l);
        f.delete_also = Some(vec![2, 4, 7]);
        assert_eq!(numbers(&plan(&f), "delete"), vec![2, 3, 4, 7], "the person may choose them");
        // the recommendation itself
        assert!(recommend(MSR, 0).0 && recommend(WINRE, 0).0 && recommend(MSDATA, 1).0);
        assert!(!recommend(MSDATA, 0x8000_0000_0000_0000).0, "no drive letter alone is no maker's mark");
        assert!(!recommend(LINUX_DATA, 1).0);
    }

    fn refused_for(p: &Value, needle: &str) -> bool {
        p["result"] == "refused" && p["why"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains(needle))
    }

    #[test]
    fn every_planted_fault_is_refused() {
        let (j, o) = (job(), outcome());
        // the recorded GUID is on no partition here
        let mut o2 = o.clone();
        o2["windows"]["partition"]["guid"] = json!(guid_text(&[0x99; 16]));
        assert!(refused_for(&plan(&facts(&j, &o2, layout())), "not on the disk Linux runs from"));
        // a chosen partition that is not one of the others is refused
        let mut f = facts(&j, &o, layout());
        f.delete_also = Some(vec![3]); // Windows itself is not a choice
        assert!(refused_for(&plan(&f), "cannot be chosen"));
        // other people's accounts
        let mut f = facts(&j, &o, layout());
        f.windows = Ok(WindowsRead { has_system32: true, users: vec!["Sam".into(), "Alex".into(), "Public".into()] });
        assert!(refused_for(&plan(&f), "Alex"));
        // not Windows at all
        let mut f = facts(&j, &o, layout());
        f.windows = Ok(WindowsRead { has_system32: false, users: vec!["Sam".into()] });
        assert!(refused_for(&plan(&f), "may not be Windows"));
        // unreadable
        let mut f = facts(&j, &o, layout());
        f.windows = Err("mount failed".into());
        assert!(refused_for(&plan(&f), "nothing is deleted unseen"));
        // BitLocker
        // BitLocker on (the owner, 2026-12-12): a plan when the check read Windows with the carried key,
        // refused when it did not; a state not recorded is refused either way
        let mut j2 = j.clone();
        j2["harvest"]["bitlocker"]["status"] = json!("on");
        assert_eq!(plan(&facts(&j2, &o, layout()))["result"], "plan");
        let mut f = facts(&j2, &o, layout());
        f.windows = Err("locked".into());
        let p = plan(&f);
        assert!(refused_for(&p, "BitLocker") && refused_for(&p, "nothing is deleted unseen"));
        for state in ["unknown", ""] {
            let mut j6 = j.clone();
            j6["harvest"]["bitlocker"]["status"] = json!(state);
            assert!(refused_for(&plan(&facts(&j6, &o, layout())), "BitLocker state is not recorded"));
        }
        // the drive: not healthy is refused
        let mut j2 = j.clone();
        j2["storage"]["physical_disk"]["health_status"] = json!("Warning");
        assert!(refused_for(&plan(&facts(&j2, &o, layout())), "healthy"));
        // the data-loss sentence covers reclaim (decided 2026-11-19, the owner): a plan, and it says so
        assert_eq!(plan(&facts(&j, &o, layout()))["data_loss_accepted"], false);
        let ack = json!({ "statement": DATA_LOSS_SENTENCE, "accepted_utc": "2026-11-19T00:00:00Z", "overrides": ["disk-health"] });
        let mut j3 = j2.clone();
        j3["risk_acknowledgement"] = ack.clone();
        let p3 = plan(&facts(&j3, &o, layout()));
        assert_eq!((p3["result"].as_str(), p3["data_loss_accepted"].as_bool()), (Some("plan"), Some(true)), "{}", p3);
        // nothing shorter than the sentence, and nothing else is lifted by it
        let mut j4 = j2.clone();
        j4["risk_acknowledgement"] = json!({ "statement": "I confirm" });
        let p4 = plan(&facts(&j4, &o, layout()));
        assert!(refused_for(&p4, "word for word") && refused_for(&p4, "healthy"));
        let mut j5 = j3.clone();
        j5["harvest"]["bitlocker"]["status"] = json!("on");
        let mut f = facts(&j5, &o, layout());
        f.windows = Err("locked".into());
        assert!(refused_for(&plan(&f), "BitLocker"));
        // Windows' size changed since the install
        let mut o2 = o.clone();
        o2["windows"]["partition"]["size_bytes"] = json!(5);
        assert!(refused_for(&plan(&facts(&j, &o2, layout())), "changed since"));
        // a second disk in use
        let mut f = facts(&j, &o, layout());
        f.other_disks_in_use = vec!["sdb".into()];
        assert!(refused_for(&plan(&f), "one disk only"));
        // a folder moved to another drive
        let mut j2 = j.clone();
        j2["harvest"]["folders"][0]["path"] = json!("D:\\Photos");
        assert!(refused_for(&plan(&facts(&j2, &o, layout())), "not on Windows' own drive"));
        // the rollback was taken
        let mut f = facts(&j, &o, layout());
        f.rolled_back = true;
        assert!(refused_for(&plan(&f), "rollback"));
        // reclaim has already run
        let mut f = facts(&j, &o, layout());
        f.reclaimed = true;
        assert!(refused_for(&plan(&f), "already given to Linux"));
        // an erase-path job
        let mut j2 = j.clone();
        j2["intent"]["path"] = json!("clean-slate");
        assert!(refused_for(&plan(&facts(&j2, &o, layout())), "nothing to reclaim"));
        // a damaged table
        let mut f = facts(&j, &o, layout());
        f.table = Err("the backup table's header fails its check (CRC)".into());
        assert!(refused_for(&plan(&f), "not whole"));
        // too little room to move safely: Windows of 32 MiB
        let l = vec![
            entry(0, ESP, 0x11, M, 101 * M - 1),
            entry(2, MSDATA, WIN_GUID, 101 * M, 133 * M - 1),
            entry(4, LINUX_DATA, 0x55, 133 * M, 1157 * M - 1),
            entry(5, LINUX_DATA, 0x66, 1157 * M, 5000 * M - 1),
        ];
        let mut o2 = o.clone();
        o2["windows"]["partition"]["size_bytes"] = json!(32 * M * 512);
        assert!(refused_for(&plan(&facts(&j, &o2, l)), "less than one move chunk"));
    }

    /// The move and the new table together on a small image: Windows gone,
    /// Linux's two partitions moved down, / grown to the end, and both hold
    /// exactly what they held, under their own ids.
    #[test]
    fn move_then_table_on_an_image() {
        let sec = 512u64;
        let (mut img, t) = image(4096, vec![entry(0, ESP, 0x11, 64, 127), entry(2, MSDATA, WIN_GUID, 128, 1151), entry(4, LINUX_DATA, 0x55, 1152, 1663), entry(5, LINUX_DATA, 0x66, 1664, 3999)]);
        let data = pattern(((3999 - 1152 + 1) * sec) as usize);
        img.seek(SeekFrom::Start(1152 * sec)).unwrap();
        img.write_all(&data).unwrap();
        let shift = (1152 - 128) * sec;
        let id = move_id(1152 * sec, data.len() as u64, shift, &t.disk_guid);
        let r = move_down(&mut img, &id, 1152 * sec, data.len() as u64, shift, 64 * 1024, &mut Mem(None), &mut |_| Ok(())).unwrap();
        assert_eq!(r["finished"], json!(true));
        let mut nt = t.clone();
        nt.entries.retain(|e| e.index != 2);
        for e in nt.entries.iter_mut().filter(|e| e.index >= 4) {
            e.first_lba -= 1024;
            e.last_lba -= 1024;
        }
        nt.entries.iter_mut().find(|e| e.index == 5).unwrap().last_lba = nt.last_usable;
        crate::gpttable::write(&mut img, &nt, &mut |_| Ok(())).unwrap();
        let back = crate::gpttable::read(&mut img, sec, 4096 * sec).unwrap();
        let boot = back.entries.iter().find(|e| e.index == 4).unwrap();
        assert_eq!(boot.first_lba, 128);
        assert_eq!(boot.unique, [0x55; 16]); // the partition keeps its own id
        let mut got = vec![0u8; data.len()];
        img.seek(SeekFrom::Start(128 * sec)).unwrap();
        img.read_exact(&mut got).unwrap();
        assert_eq!(got, data);
    }
}
