//! Bring the files home: the plan (architecture.md, Module 3, step 2;
//! decided 2026-11-07, the owner: the keep-Windows path only).
//!
//! This half reads and never writes. It walks the folder map from
//! `job.json` on the kept Windows partition (mounted read-only through
//! ntfs-3g, RISKS R19), sorts every entry into what will be copied and what
//! will not, and refuses when the folders are not what `evaluate` counted.
//! The rules it follows, each from a rig finding or a decision:
//!
//! - `lstat` first, and only regular files are opened: Windows' empty
//!   system files show up as pipes under ntfs-3g, and opening one waits
//!   forever (log 2026-09-01, V3).
//! - A OneDrive placeholder is never copied (decided 2026-09-26, R8). It is
//!   recognised by the harvest's own rule, its attributes, read through
//!   ntfs-3g's `system.ntfs_attrib` (and the reparse tag, through
//!   `system.ntfs_reparse_data`). How a
//!   placeholder actually looks through ntfs-3g has never been seen (V8's
//!   residue), so a regular file with bytes but no space on disk is not
//!   copied either, and the count of placeholders must match the job's.
//! - Links and junctions are not followed, as the harvest did not follow
//!   them (log 2026-09-26): a link to another tree is not the person's folder.
//! - Inside a OneDrive folder, which ntfs-3g cannot read (R43), our own
//!   read-only reader (`ntfsread`) reads the same volume instead, and only
//!   a file wholly on the disk is copied (decided 2026-11-07, the owner):
//!   one only in the cloud, partly downloaded, or compressed there is listed.
//! - Every file not copied is listed with its reason. Nothing is left out
//!   silently (R20's worst kind of failure).
//!
//! The live half (unlock, mount, the person's home, free space) is in `live`.

use serde_json::{Value, json};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The folders the harvest maps, and the XDG name each lands in.
pub const FOLDERS: [(&str, &str); 6] = [("Desktop", "DESKTOP"), ("Documents", "DOCUMENTS"), ("Pictures", "PICTURES"), ("Music", "MUSIC"), ("Videos", "VIDEOS"), ("Downloads", "DOWNLOAD")];

/// Room left on the home drive after the copy.
pub const MARGIN: u64 = 2 << 30;

// NTFS file attributes (Microsoft's FILE_ATTRIBUTE_* values)
const ATTR_DIRECTORY: u32 = 0x10;
const ATTR_OFFLINE: u32 = 0x1000;
const ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x400000;
// the two folder links the harvest does not walk (evaluate/harvest/src/folders.rs)
const TAG_MOUNT_POINT: u32 = 0xA000_0003;
const TAG_SYMLINK: u32 = 0xA000_000C;

/// A reparse tag of the cloud-files family (IO_REPARSE_TAG_CLOUD to _CLOUD_F,
/// 0x9000001A with any value in bits 12 to 15).
pub fn is_cloud_tag(tag: u32) -> bool {
    tag & 0xFFFF_0FFF == 0x9000_001A
}

/// What ntfs-3g says about an entry beyond `lstat`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Ntfs {
    pub reparse_tag: Option<u32>,
    pub attrib: Option<u32>,
}

pub trait Probe {
    fn ntfs(&self, p: &Path) -> Ntfs;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    File,
    Dir,
    Link,
    /// A pipe or a device: how ntfs-3g shows Windows' empty system files.
    Other,
}

/// One entry, as either reader sees it: ntfs-3g (`lstat` and its extended
/// attributes) or our own reader inside a OneDrive folder (`ntfsread`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub kind: Kind,
    pub len: u64,
    /// Bytes of it on the disk (not holes), or `None` when not known.
    pub on_disk: Option<u64>,
    pub ntfs: Ntfs,
    /// Windows compressed or encrypted it, and the reader that saw it does not unpack that.
    pub packed: bool,
}

impl Seen {
    /// What ntfs-3g shows (it unpacks compressed files itself).
    pub fn of(md: &std::fs::Metadata, n: Ntfs) -> Seen {
        let ft = md.file_type();
        let kind = if ft.is_symlink() {
            Kind::Link
        } else if ft.is_dir() {
            Kind::Dir
        } else if ft.is_file() {
            Kind::File
        } else {
            Kind::Other
        };
        Seen { kind, len: md.len(), on_disk: Some(md.blocks().saturating_mul(512)), ntfs: n, packed: false }
    }

    /// What our own reader shows. A junction or a folder symlink is a link,
    /// as ntfs-3g shows them.
    pub fn of_raw(e: &crate::ntfsread::Entry) -> Seen {
        let link = e.reparse_tag.is_some_and(|t| t == TAG_MOUNT_POINT || t == TAG_SYMLINK);
        let kind = if link {
            Kind::Link
        } else if e.dir {
            Kind::Dir
        } else {
            Kind::File
        };
        Seen { kind, len: e.len, on_disk: e.on_disk, ntfs: Ntfs { reparse_tag: e.reparse_tag, attrib: Some(e.attrib) }, packed: e.packed }
    }
}

/// How one entry is sorted.
#[derive(Debug, PartialEq)]
pub enum Sort {
    Copy(u64),
    Placeholder,
    /// Not copied: why, and whether the harvest counted it as a file.
    Skip(&'static str, bool),
    /// A file that may be only in OneDrive and cannot be told: the plan refuses.
    Unsure(&'static str),
    Walk,
}

/// The rule for one entry. It counts and recognises exactly as the harvest
/// did on Windows, so the counts can be held against each other: every
/// entry that is not a folder is a file; every folder is walked except a
/// junction or a folder symlink; a placeholder is a file with the
/// recall-on-data-access or offline bit (`evaluate/harvest/src/cloud.rs`).
/// A OneDrive file already downloaded keeps its cloud reparse tag but loses
/// those bits (log 2026-09-08, `0x80420`), and is copied like any other, but
/// only when all of it is on the disk (decided 2026-11-07, the owner: only
/// fully downloaded files come over).
pub fn sort(name: &str, s: &Seen) -> Sort {
    let n = s.ntfs;
    let folder_link = n.reparse_tag.is_some_and(|t| t == TAG_MOUNT_POINT || t == TAG_SYMLINK);
    let cloud_tag = n.reparse_tag.is_some_and(is_cloud_tag);
    // a cloud entry ntfs-3g shows as something other than a file or a folder is not guessed at (review, 2026-11-07);
    // with our own reader there (R43) this does not happen
    if cloud_tag && s.kind != Kind::File && s.kind != Kind::Dir {
        return Sort::Unsure("a OneDrive file this Linux cannot read the kind of");
    }
    if s.kind == Kind::Link {
        // junctions and symlinks show as links; the folder bit says which kind the harvest saw
        let is_folder = n.attrib.is_some_and(|a| a & ATTR_DIRECTORY != 0);
        return Sort::Skip(if is_folder { "a link to another folder (not followed)" } else { "a link to somewhere else (not followed)" }, !is_folder);
    }
    if s.kind == Kind::Dir {
        return if folder_link { Sort::Skip("a link to another folder (not followed)", false) } else { Sort::Walk };
    }
    if s.kind == Kind::Other {
        return Sort::Skip("a Windows system file, not a document", true);
    }
    match n.attrib {
        Some(a) if a & (ATTR_OFFLINE | ATTR_RECALL_ON_DATA_ACCESS) != 0 => return Sort::Placeholder,
        // a cloud file whose attributes cannot be read cannot be told apart from a placeholder
        None if cloud_tag => return Sort::Unsure("it could not be told whether it is only in OneDrive"),
        _ => {}
    }
    if n.reparse_tag.is_some_and(|t| !is_cloud_tag(t)) {
        return Sort::Skip("a special Windows file (a reparse point)", true);
    }
    if s.packed {
        return Sort::Skip("Windows compressed or encrypted it inside a OneDrive folder, and this Linux cannot unpack it there yet", true);
    }
    match s.on_disk {
        // a OneDrive file partly downloaded has less on the disk than its length: the rest would read as zeros
        Some(d) if cloud_tag && s.len > 1024 && d < s.len => return Sort::Skip("only part of it is on this computer; the rest is in OneDrive", true),
        None if cloud_tag => return Sort::Skip("it could not be told whether all of it is on this computer", true),
        // a file with bytes and no space on disk is not trusted to read back its bytes
        Some(0) if s.len > 1024 => return Sort::Skip("it has no data on the disk (perhaps only in the cloud)", true),
        _ => {}
    }
    if name.eq_ignore_ascii_case("desktop.ini") || name.eq_ignore_ascii_case("thumbs.db") {
        return Sort::Skip("Windows' own folder settings", true);
    }
    Sort::Copy(s.len)
}

#[derive(Debug, Default)]
pub struct Walked {
    /// Relative paths and sizes to copy.
    pub copy: Vec<(String, u64)>,
    /// The ones among them read through our own reader (inside a OneDrive folder).
    pub raw: std::collections::HashSet<String>,
    pub placeholders: u64,
    /// Relative path, why, whether the harvest counted it as a file.
    pub skipped: Vec<(String, &'static str, bool)>,
    /// Folders that could not be read: a refusal.
    pub unreadable: Vec<String>,
    /// Files that may be only in OneDrive and cannot be told: a refusal.
    pub unsure: Vec<(String, &'static str)>,
}

impl Walked {
    pub fn files(&self) -> u64 {
        // what the harvest counted: every file, whatever its kind (not the folders or links)
        self.copy.len() as u64 + self.placeholders + self.unsure.len() as u64 + self.skipped.iter().filter(|s| s.2).count() as u64
    }
    pub fn bytes(&self) -> u64 {
        self.copy.iter().map(|(_, b)| b).sum()
    }
}

/// One folder's entries: the name, what it is (or why it could not be
/// seen), and whether our own reader saw it.
pub type Listing = Vec<(String, Result<(Seen, bool), String>)>;

/// A tree to walk, by volume-relative paths (`Users/Ann/Documents`).
pub trait Tree {
    fn list(&self, rel: &str) -> Result<Listing, String>;
}

/// Windows as it is read: through ntfs-3g at `root`, and, where ntfs-3g
/// cannot read (a folder with a Cloud Files tag, or anything under one),
/// through our own reader on the same volume (R43). Without our reader
/// (`raw: None`) a OneDrive folder is unsure, and the plan refuses.
pub struct Mounted<'a> {
    pub root: PathBuf,
    pub probe: &'a dyn Probe,
    pub raw: Option<&'a crate::ntfsread::Volume>,
    /// Folders already known to be in OneDrive or not, so each is looked up once.
    cloud: std::cell::RefCell<std::collections::HashMap<String, bool>>,
}

impl<'a> Mounted<'a> {
    pub fn new(root: PathBuf, probe: &'a dyn Probe, raw: Option<&'a crate::ntfsread::Volume>) -> Mounted<'a> {
        Mounted { root, probe, raw, cloud: Default::default() }
    }

    /// The folder, or one above it, carries a Cloud Files tag.
    fn in_cloud(&self, v: &crate::ntfsread::Volume, rel: &str) -> Result<bool, String> {
        if rel.is_empty() {
            return Ok(false);
        }
        if let Some(b) = self.cloud.borrow().get(rel) {
            return Ok(*b);
        }
        let parent = rel.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        let b = self.in_cloud(v, parent)? || v.stat(rel)?.reparse_tag.is_some_and(is_cloud_tag);
        self.cloud.borrow_mut().insert(rel.to_string(), b);
        Ok(b)
    }
}

fn join(rel: &str, name: &str) -> String {
    match (rel.is_empty(), name.is_empty()) {
        (true, _) => name.to_string(),
        (_, true) => rel.to_string(),
        _ => format!("{}/{}", rel, name),
    }
}

impl Tree for Mounted<'_> {
    fn list(&self, rel: &str) -> Result<Listing, String> {
        if let Some(v) = self.raw
            && self.in_cloud(v, rel)?
        {
            return Ok(v.list(rel)?.into_iter().map(|e| (e.name.clone(), Ok((Seen::of_raw(&e), true)))).collect());
        }
        let dir = self.root.join(rel);
        let names = std::fs::read_dir(&dir).and_then(|rd| rd.map(|e| e.map(|e| e.file_name())).collect::<Result<Vec<_>, _>>()).map_err(|e| e.to_string())?;
        Ok(names
            .into_iter()
            .map(|n| {
                let name = n.to_string_lossy().to_string();
                let p = dir.join(&n);
                let seen = std::fs::symlink_metadata(&p).map_err(|e| e.to_string()).and_then(|md| {
                    let s = Seen::of(&md, self.probe.ntfs(&p));
                    match self.raw {
                        // a OneDrive entry is read by our reader, whatever ntfs-3g made of it
                        Some(v) if s.ntfs.reparse_tag.is_some_and(is_cloud_tag) => v.stat(&join(rel, &name)).map(|e| (Seen::of_raw(&e), true)),
                        _ => Ok((s, false)),
                    }
                });
                (name, seen)
            })
            .collect())
    }
}

/// Walk one folder (volume-relative), depth first, in name order, never following a link.
pub fn walk(tree: &dyn Tree, top: &str) -> Walked {
    let mut w = Walked::default();
    let mut stack = vec![String::new()];
    while let Some(rel) = stack.pop() {
        let mut names = match tree.list(&join(top, &rel)) {
            Ok(n) => n,
            Err(e) => {
                w.unreadable.push(format!("{} ({})", shown(&rel), e));
                continue;
            }
        };
        names.sort_by(|a, b| a.0.cmp(&b.0));
        let mut subdirs = Vec::new();
        for (name, seen) in names {
            let r = join(&rel, &name);
            let (s, raw) = match seen {
                Ok(x) => x,
                Err(e) => {
                    w.unreadable.push(format!("{} ({})", r, e));
                    continue;
                }
            };
            match sort(&name, &s) {
                Sort::Copy(n) => {
                    if raw {
                        w.raw.insert(r.clone());
                    }
                    w.copy.push((r, n))
                }
                Sort::Placeholder => w.placeholders += 1,
                Sort::Skip(why, counted) => w.skipped.push((r, why, counted)),
                Sort::Unsure(why) => w.unsure.push((r, why)),
                Sort::Walk => subdirs.push(r),
            }
        }
        // pushed in reverse so the walk goes in name order
        stack.extend(subdirs.into_iter().rev());
    }
    w
}

fn shown(rel: &str) -> String {
    if rel.is_empty() { ".".into() } else { rel.to_string() }
}

/// `C:\Users\Ann\Documents` -> `Users/Ann/Documents`, only on C: and never
/// with `..` in it.
pub fn on_volume(win: &str) -> Option<String> {
    let rest = win.strip_prefix("C:\\").or_else(|| win.strip_prefix("c:\\"))?;
    let parts: Vec<&str> = rest.split('\\').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() || parts.iter().any(|p| *p == "." || *p == ".." || p.contains('/')) {
        return None;
    }
    Some(parts.join("/"))
}

/// Where the folders land: the person's own XDG folders
/// (`~/.config/user-dirs.dirs`, named in their language), else `~/<Name>`.
pub fn destinations(home: &Path) -> Vec<(String, PathBuf)> {
    let t = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    FOLDERS
        .iter()
        .map(|(name, xdg)| {
            let key = format!("XDG_{}_DIR=", xdg);
            let from_file = t
                .lines()
                .map(str::trim)
                .find_map(|l| l.strip_prefix(&key))
                .map(|v| v.trim_matches('"').to_string())
                .and_then(|v| v.strip_prefix("$HOME/").map(str::to_string))
                // only a folder inside the home, named plainly (no `..`, review 2026-11-07)
                .filter(|r| Path::new(r).components().all(|c| matches!(c, std::path::Component::Normal(_))))
                .map(|r| home.join(r))
                // a folder set to the home itself (XDG's "turned off") is not a destination
                .filter(|p| p != home);
            (name.to_string(), from_file.unwrap_or_else(|| home.join(name)))
        })
        .collect()
}

pub struct Facts<'a> {
    pub job: &'a Value,
    pub outcome: &'a Value,
    /// Where the Windows partition is mounted read-only, or why it is not.
    pub windows: Result<PathBuf, String>,
    pub home: &'a Path,
    /// Free bytes on the drive that holds the home.
    pub free: Option<u64>,
    pub rolled_back: bool,
    pub reclaimed: bool,
    /// Bytes an earlier, cut-off run already put home (its journal): not needed again.
    pub already_home: u64,
    /// What the person chose to bring (2026-11-23), or None: everything.
    pub only: Option<&'a Value>,
    /// The plan is for choosing from (the check), not for copying now: it
    /// lists every file, and too little room for all of it is not a refusal,
    /// since the person may choose less.
    pub choosing: bool,
}

/// Whether a file is among what the person chose. A choice is, per folder
/// name, a list of paths inside it: `""` the whole folder, `Taxes/` that
/// folder and all under it, `Taxes/a.pdf` that one file. No choice at all
/// means everything; a folder the choice does not name means none of it.
/// A choice only ever narrows what the walk found: it cannot name a file
/// the walk did not offer.
pub fn chosen(only: Option<&Value>, folder: &str, rel: &str) -> bool {
    let Some(o) = only else { return true };
    o.get(folder).and_then(Value::as_array).is_some_and(|a| a.iter().filter_map(Value::as_str).any(|p| p.is_empty() || p == rel || (p.ends_with('/') && rel.starts_with(p))))
}

/// A choice that is not in the shape above is refused, never guessed at.
pub fn choice_ok(only: &Value) -> bool {
    only.as_object().is_some_and(|o| o.values().all(|v| v.as_array().is_some_and(|a| a.iter().all(Value::is_string))))
}

fn s<'a>(v: &'a Value, p: &str) -> &'a str {
    v.pointer(p).and_then(Value::as_str).unwrap_or("")
}

/// The disks of the person's WSL Linuxes (the owner, 2026-12-06: they are
/// not offered in the pull, so say so plainly). Each WSL Linux keeps its files
/// in one disk image, `ext4.vhdx`: under the Store package that installed it
/// (`AppData/Local/Packages/<package>/LocalState`), or, for one installed by
/// `wsl --install` since 2024, under `AppData/Local/wsl/<id>`. Docker's own
/// disk is elsewhere and is not the person's. Only read, never a reason to
/// refuse: a folder that cannot be listed adds nothing.
pub fn wsl_disks(win: &Path, user: &str) -> Vec<Value> {
    let local = win.join(user).join("AppData").join("Local");
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    let dirs = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    for d in dirs(local.join("Packages")) {
        let disk = d.join("LocalState").join("ext4.vhdx");
        if disk.is_file() {
            // CanonicalGroupLimited.Ubuntu24.04LTS_79rhkp1fndgsc: the name between the publisher and the id
            let pkg = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let mid = pkg.rsplit_once('_').map_or(pkg.as_str(), |(a, _)| a);
            let name = mid.split_once('.').map_or(mid, |(_, b)| b).to_string();
            found.push((name, disk));
        }
    }
    for d in dirs(local.join("wsl")) {
        let disk = d.join("ext4.vhdx");
        if disk.is_file() {
            found.push((String::new(), disk));
        }
    }
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
        .into_iter()
        .map(|(name, disk)| {
            let rel = disk.strip_prefix(win).map(|r| r.to_string_lossy().replace('/', "\\")).unwrap_or_default();
            json!({ "name": name, "path": format!("C:\\{rel}"), "bytes": std::fs::metadata(&disk).map_or(0, |m| m.len()) })
        })
        .collect()
}

/// The plan: what is copied where, what is not and why, or every reason to
/// refuse. Writes nothing.
pub fn plan(f: &Facts, probe: &dyn Probe, raw: Option<&crate::ntfsread::Volume>) -> Value {
    let mut no: Vec<String> = Vec::new();
    if f.job.get("schema") != Some(&json!("job/1")) {
        return json!({ "result": "refused", "why": ["the job is not readable, so where your files are is not known"] });
    }
    if s(f.job, "/intent/path") != "keep-windows" || s(f.outcome, "/path_taken") != "keep-windows" || f.outcome.pointer("/windows/kept") != Some(&json!(true)) {
        return json!({ "result": "nothing-to-do", "why": ["Windows was not kept on this computer, so there are no files on it to bring over"] });
    }
    if f.reclaimed {
        return json!({ "result": "nothing-to-do", "why": ["Windows was deleted from this computer (reclaim), so its files are gone"] });
    }
    if f.rolled_back {
        no.push("Windows was made to start first again (the rollback): finish going back, or undo that, before copying".into());
    }
    let expect_placeholders = match s(f.job, "/harvest/cloud_files/result") {
        "left-in-cloud" => true,
        "none-found" | "materialized" => false,
        other => {
            no.push(format!("the job does not say how OneDrive's files were left ({:?})", other));
            false
        }
    };
    let folders: Vec<&Value> = f.job.pointer("/harvest/folders").and_then(Value::as_array).into_iter().flatten().filter(|d| d.get("exists") == Some(&json!(true))).collect();
    if folders.is_empty() {
        return json!({ "result": "nothing-to-do", "why": ["Windows had none of the usual folders (Desktop, Documents, Pictures, Music, Videos, Downloads) with anything in them"] });
    }
    // where each one is on the volume, and none inside another (it would be copied twice)
    let mut mapped: Vec<(&Value, String)> = Vec::new();
    for d in &folders {
        match on_volume(s(d, "/path")) {
            Some(v) => mapped.push((d, v)),
            None => no.push(format!("{} is at {:?}, not on Windows' own drive C:, and only that drive is read", s(d, "/name"), s(d, "/path"))),
        }
    }
    for (a, va) in &mapped {
        for (b, vb) in &mapped {
            if !std::ptr::eq(*a, *b) && vb.eq_ignore_ascii_case(va) && s(a, "/name") < s(b, "/name") {
                no.push(format!("{} and {} are the same folder, so its files would be copied twice", s(a, "/name"), s(b, "/name")));
            }
            if !std::ptr::eq(*a, *b) && vb.to_lowercase().starts_with(&format!("{}/", va.to_lowercase())) {
                no.push(format!("{} is inside {}, so its files would be copied twice", s(b, "/name"), s(a, "/name")));
            }
        }
    }
    let win = match &f.windows {
        Ok(w) => w.clone(),
        Err(e) => {
            no.push(format!("Windows' drive could not be read: {}", e));
            return json!({ "result": "refused", "why": no });
        }
    };
    // a Windows that hibernated (or shut down with Fast Startup) may hold newer files in its
    // memory image than on the drive: read now, they could come over stale (review, 2026-11-07)
    if let Ok(mut h) = std::fs::File::open(win.join("hiberfil.sys")) {
        let mut b = [0u8; 4];
        if std::io::Read::read_exact(&mut h, &mut b).is_ok() && (b.eq_ignore_ascii_case(b"hibr") || b.eq_ignore_ascii_case(b"wake")) {
            no.push("Windows was not fully shut down (it hibernated, or Fast Startup kept it half-asleep), so its newest changes may not be on the drive. Start Windows, then choose Restart (not Shut down), let it reach the sign-in screen, and start Linux from there".into());
        }
    }
    if f.only.is_some_and(|o| !choice_ok(o)) {
        no.push("what was chosen to bring over could not be read".into());
        return json!({ "result": "refused", "why": no });
    }
    let dest = destinations(f.home);
    let mut out = Vec::new();
    let mut total = 0u64;
    let (mut all, mut picked_files) = (true, 0usize);
    for (d, v) in &mapped {
        let name = s(d, "/name");
        let to = dest.iter().find(|(n, _)| n == name).map(|(_, p)| p.clone()).unwrap_or_else(|| f.home.join(name));
        let w = walk(&Mounted::new(win.clone(), probe, raw), v);
        let job_files = d.get("files").and_then(Value::as_u64).unwrap_or(0);
        let job_ph = if expect_placeholders { d.get("cloud_only_files").and_then(Value::as_u64).unwrap_or(0) } else { 0 };
        for u in &w.unreadable {
            no.push(format!("in {}, {} could not be read", name, u));
        }
        if !w.unsure.is_empty() {
            no.push(format!("in {}, {} files cannot be told apart from files that live only in OneDrive (the first: {}), so nothing is copied", name, w.unsure.len(), w.unsure[0].0));
        }
        // the harvest's count is the check that nothing hides from this walk (V8's residue)
        if w.files() != job_files {
            no.push(format!("{} holds {} files now, but {} were counted before the conversion: it is not the folder that was checked, so nothing is copied", name, w.files(), job_files));
        }
        if w.placeholders != job_ph {
            no.push(format!(
                "{} has {} files that live only in OneDrive, but {} were counted before the conversion: they could not all be recognised, so nothing is copied",
                name, w.placeholders, job_ph
            ));
        }
        // the checks above are on the whole folder; the choice only narrows what is copied
        let picked: Vec<&(String, u64)> = w.copy.iter().filter(|(r, _)| chosen(f.only, name, r)).collect();
        let bytes: u64 = picked.iter().map(|(_, b)| b).sum();
        all &= picked.len() == w.copy.len();
        picked_files += picked.len();
        total += bytes;
        out.push(json!({
            "name": name,
            "from": s(d, "/path"),
            "to": to.to_string_lossy(),
            "files": picked.len(),
            "bytes": bytes,
            "all_files": w.copy.len(),
            "all_bytes": w.bytes(),
            "entries": if f.choosing { w.copy.iter().map(|(r, b)| json!([r, b])).collect::<Vec<_>>() } else { Vec::new() },
            "in_onedrive": w.placeholders,
            "not_copied": w.skipped.iter().map(|(p, why, _)| json!({ "path": p, "why": why })).collect::<Vec<_>>(),
            "counted_before": { "files": job_files, "in_onedrive": job_ph },
        }));
    }
    if f.only.is_some() && picked_files == 0 {
        no.push("nothing was chosen to bring over".into());
    }
    // what an earlier run already put home counts only when everything is wanted: with a
    // choice, it cannot be told here which of those files are among the chosen
    let need = if all { total.saturating_sub(f.already_home) } else { total };
    let mut short = false;
    match f.free {
        Some(free) if free < need.saturating_add(MARGIN) && f.choosing => short = true,
        Some(free) if free < need.saturating_add(MARGIN) => {
            no.push(format!("this Linux has {} free, and the files need {} plus {} to spare: {} more space is needed", gb(free), gb(need), gb(MARGIN), gb(need + MARGIN - free)))
        }
        None => no.push("the free space on this Linux could not be read".into()),
        _ => {}
    }
    // the browsers' bookmarks, read only (R20, decided 2026-11-07): never a reason to refuse
    let bookmarks = crate::bookmarks::user_dir(f.job).map(|u| crate::bookmarks::summary(&crate::bookmarks::find(&win, &u))).unwrap_or(json!([]));
    let wsl = crate::bookmarks::user_dir(f.job).map(|u| wsl_disks(&win, &u)).unwrap_or_default();
    if !no.is_empty() {
        return json!({ "result": "refused", "why": no, "folders": out, "bookmarks": bookmarks, "wsl": wsl });
    }
    json!({ "result": "plan", "folders": out, "bytes": total, "free": f.free, "bookmarks": bookmarks, "wsl": wsl,
            "chosen": if all { "all" } else { "some" }, "only": f.only, "short": short, "margin": MARGIN, "already_home": f.already_home })
}

pub fn gb(b: u64) -> String {
    format!("{:.1} GB", b as f64 / 1e9)
}

pub mod live {
    use super::*;
    use std::ffi::CString;

    /// ntfs-3g's extended attributes (its `system.ntfs_*` names).
    pub struct Ntfs3g;
    impl Probe for Ntfs3g {
        fn ntfs(&self, p: &Path) -> Ntfs {
            let le = |b: &[u8]| (b.len() >= 4).then(|| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            Ntfs { reparse_tag: xattr(p, "system.ntfs_reparse_data").and_then(|b| le(&b)), attrib: xattr(p, "system.ntfs_attrib").and_then(|b| le(&b)) }
        }
    }

    fn xattr(p: &Path, name: &str) -> Option<Vec<u8>> {
        let cp = CString::new(p.as_os_str().as_encoded_bytes()).ok()?;
        let cn = CString::new(name).ok()?;
        let mut buf = vec![0u8; 16 * 1024];
        // SAFETY: both strings are NUL-terminated and buf is valid for its length.
        let n = unsafe { libc::lgetxattr(cp.as_ptr(), cn.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            return None;
        }
        buf.truncate(n as usize);
        Some(buf)
    }

    pub fn free_bytes(p: &Path) -> Option<u64> {
        let cp = CString::new(p.as_os_str().as_encoded_bytes()).ok()?;
        // SAFETY: statvfs fills the struct it is given.
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        // SAFETY: cp is a NUL-terminated string; st is a live statvfs for the call to fill, read
        // only if it returned 0.
        (unsafe { libc::statvfs(cp.as_ptr(), &mut st) } == 0).then(|| st.f_bavail * st.f_frsize)
    }

    /// `settle-in pull plan --windows-mount DIR --home DIR [--root DIR]`:
    /// the caller mounted Windows read-only; nothing is written.
    pub fn plan_at(root: &str, windows_mount: &str, home: &str) -> Value {
        let r = root.trim_end_matches('/');
        let handoff = format!("{}/{}", r, crate::HANDOFF);
        let job = crate::read_json(&format!("{}/job.json", handoff)).unwrap_or(Value::Null);
        let outcome = crate::read_json(&format!("{}/outcome.json", handoff)).unwrap_or(Value::Null);
        let m = format!("{}{}", r, windows_mount.trim_end_matches('/'));
        let windows = match crate::reclaim::live::mount_of(r, windows_mount.trim_end_matches('/')) {
            None if r.is_empty() => Err(format!("{} is not a mount point", windows_mount)),
            Some((_, opts, _)) if !opts.split(',').any(|o| o == "ro") => Err(format!("{} is mounted read-write; Windows is only ever read here read-only", windows_mount)),
            _ => Ok(PathBuf::from(&m)),
        };
        let home = PathBuf::from(format!("{}{}", r, home));
        let f = Facts {
            job: &job,
            outcome: &outcome,
            windows,
            home: &home,
            free: free_bytes(&home),
            rolled_back: Path::new(&format!("{}/boot/efi/upgrade_/rolled-back.json", r)).exists(),
            reclaimed: Path::new(&format!("{}/boot/efi/{}", r, crate::reclaimrun::ESP_DONE_REL)).exists(),
            already_home: 0,
            only: None,
            choosing: false,
        };
        plan(&f, &Ntfs3g, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Made-up ntfs-3g answers, by path relative to the tree.
    struct Fake(PathBuf, HashMap<&'static str, Ntfs>);
    impl Probe for Fake {
        fn ntfs(&self, p: &Path) -> Ntfs {
            let rel = p.strip_prefix(&self.0).unwrap().to_string_lossy().to_string();
            self.1.get(rel.as_str()).copied().unwrap_or_default()
        }
    }

    fn tree(tag: &str) -> PathBuf {
        let t = std::env::temp_dir().join(format!("settle-in-pull-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let docs = t.join("win/Users/Ann/Documents");
        std::fs::create_dir_all(docs.join("Taxes/2025")).unwrap();
        std::fs::create_dir_all(t.join("win/Users/Ann/Pictures")).unwrap();
        std::fs::create_dir_all(t.join("home/.config")).unwrap();
        std::fs::write(docs.join("letter.txt"), "dear").unwrap();
        std::fs::write(docs.join("desktop.ini"), "[.ShellClassInfo]").unwrap();
        std::fs::write(docs.join("Taxes/2025/return.pdf"), vec![7u8; 5000]).unwrap();
        std::fs::write(docs.join("cloud.docx"), "").unwrap();
        std::os::unix::fs::symlink("/etc", docs.join("My Music")).unwrap();
        std::fs::write(t.join("win/Users/Ann/Pictures/cat.jpg"), vec![1u8; 3000]).unwrap();
        // a pipe, as ntfs-3g shows Windows' empty system files
        let fifo = std::ffi::CString::new(docs.join("pipe").to_string_lossy().as_bytes()).unwrap();
        // SAFETY: fifo is a NUL-terminated string that outlives the call.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
        std::fs::write(t.join("home/.config/user-dirs.dirs"), "XDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\nXDG_PICTURES_DIR=\"$HOME/Bilder\"\n").unwrap();
        t
    }

    fn job(docs_files: u64, cloud: u64) -> Value {
        json!({ "schema": "job/1", "intent": { "path": "keep-windows" }, "harvest": {
            "cloud_files": { "result": if cloud > 0 { "left-in-cloud" } else { "none-found" } },
            "folders": [
                { "name": "Documents", "path": "C:\\Users\\Ann\\Documents", "exists": true, "files": docs_files, "cloud_only_files": cloud },
                { "name": "Pictures", "path": "C:\\Users\\Ann\\Pictures", "exists": true, "files": 1, "cloud_only_files": 0 },
                { "name": "Music", "path": "C:\\Users\\Ann\\Music", "exists": false, "files": 0, "cloud_only_files": 0 } ] } })
    }

    fn outcome() -> Value {
        json!({ "path_taken": "keep-windows", "windows": { "kept": true } })
    }

    fn run(t: &Path, job: &Value, fake: HashMap<&'static str, Ntfs>, free: u64) -> Value {
        let o = outcome();
        let home = t.join("home");
        let f = Facts { job, outcome: &o, windows: Ok(t.join("win")), home: &home, free: Some(free), rolled_back: false, reclaimed: false, already_home: 0, only: None, choosing: false };
        plan(&f, &Fake(t.join("win"), fake), None)
    }

    #[test]
    fn a_choice_narrows_the_copy_and_never_the_checks() {
        let t = tree("choice");
        let (o, home, jb, wrong) = (outcome(), t.join("home"), job(6, 1), job(9, 1));
        let (only, bad) = (json!({ "Documents": ["Taxes/"] }), json!({ "Documents": "all" }));
        let cases = [(json!({ "Documents": ["letter.txt"] }), 1), (json!({ "Documents": [""], "Pictures": [""] }), 3), (json!({ "Documents": ["Taxes"] }), 0), (json!({ "Documents": ["let"] }), 0)];
        let mut f = Facts { job: &jb, outcome: &o, windows: Ok(t.join("win")), home: &home, free: Some(100 << 30), rolled_back: false, reclaimed: false, already_home: 0, only: None, choosing: true };
        let go = |f: &Facts| plan(f, &Fake(t.join("win"), cloud_doc()), None);
        // the plan to choose from lists every file
        let p = go(&f);
        assert_eq!((p["result"].as_str(), p["chosen"].as_str()), (Some("plan"), Some("all")));
        assert_eq!(p["folders"][0]["entries"], json!([["letter.txt", 4], ["Taxes/2025/return.pdf", 5000]]));
        // one folder inside Documents, and nothing of Pictures
        f.only = Some(&only);
        let p = go(&f);
        assert_eq!((p["result"].as_str(), p["chosen"].as_str(), p["bytes"].as_u64()), (Some("plan"), Some("some"), Some(5000)), "{p:#}");
        assert_eq!((&p["folders"][0]["files"], &p["folders"][0]["all_files"], &p["folders"][1]["files"]), (&json!(1), &json!(2), &json!(0)));
        // one file; a whole folder; a name that is only the start of another is not it
        for (c, files) in &cases {
            let files = *files;
            f.only = Some(c);
            let p = go(&f);
            let n: u64 = p["folders"].as_array().into_iter().flatten().map(|x| x["files"].as_u64().unwrap()).sum();
            assert_eq!(n, files, "{c}");
            assert_eq!(p["result"], if files == 0 { "refused" } else { "plan" }, "nothing chosen is refused: {c}");
        }
        // a choice does not get past the count check on the whole folder
        f.job = &wrong;
        f.only = Some(&only);
        assert_eq!(go(&f)["result"], "refused");
        f.job = &jb;
        // a choice that is not a choice
        f.only = Some(&bad);
        assert_eq!(go(&f)["why"][0], "what was chosen to bring over could not be read");
        // too little room for everything: a refusal when copying, not when choosing
        f.only = None;
        f.free = Some(1 << 30);
        assert_eq!((go(&f)["result"].as_str(), go(&f)["short"].as_bool()), (Some("plan"), Some(true)));
        f.choosing = false;
        assert_eq!(go(&f)["result"], "refused");
    }

    fn cloud_doc() -> HashMap<&'static str, Ntfs> {
        HashMap::from([("Users/Ann/Documents/cloud.docx", Ntfs { reparse_tag: Some(0x9000_601A), attrib: Some(0x0040_0020) })])
    }

    #[test]
    fn finds_the_wsl_disks_and_nothing_else() {
        // the G16 had a WSL Ubuntu (2026-12-06); both places WSL keeps a disk, and Docker's, which is not the person's
        let w = std::env::temp_dir().join(format!("settle-in-wsl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&w);
        let local = w.join("Users/Ann/AppData/Local");
        for d in [
            "Packages/CanonicalGroupLimited.Ubuntu24.04LTS_79rhkp1fndgsc/LocalState",
            "Packages/Microsoft.WindowsCalculator_8wekyb3d8bbwe/LocalState",
            "wsl/{6c3a1b2e-0000-4000-8000-000000000001}",
            "Docker/wsl/disk",
        ] {
            std::fs::create_dir_all(local.join(d)).unwrap();
        }
        std::fs::write(local.join("Packages/CanonicalGroupLimited.Ubuntu24.04LTS_79rhkp1fndgsc/LocalState/ext4.vhdx"), vec![0u8; 3000]).unwrap();
        std::fs::write(local.join("wsl/{6c3a1b2e-0000-4000-8000-000000000001}/ext4.vhdx"), vec![0u8; 10]).unwrap();
        std::fs::write(local.join("Docker/wsl/disk/docker_data.vhdx"), b"x").unwrap();
        let found = wsl_disks(&w, "Users/Ann");
        assert_eq!(
            found,
            json!([
                { "name": "Ubuntu24.04LTS", "path": "C:\\Users\\Ann\\AppData\\Local\\Packages\\CanonicalGroupLimited.Ubuntu24.04LTS_79rhkp1fndgsc\\LocalState\\ext4.vhdx", "bytes": 3000 },
                { "name": "", "path": "C:\\Users\\Ann\\AppData\\Local\\wsl\\{6c3a1b2e-0000-4000-8000-000000000001}\\ext4.vhdx", "bytes": 10 },
            ])
            .as_array()
            .unwrap()
            .clone()
        );
        assert!(wsl_disks(&w, "Users/Nobody").is_empty(), "no profile, nothing found, no error");
        let _ = std::fs::remove_dir_all(&w);
    }

    #[test]
    fn plans_and_sorts_every_entry() {
        let t = tree("plan");
        // letter, desktop.ini, return.pdf, cloud.docx, the pipe, and the link (a file link to the
        // harvest: ntfs-3g gives it no folder bit here): six files
        let p = run(&t, &job(6, 1), cloud_doc(), 100 << 30);
        assert_eq!(p["result"], "plan", "{p:#}");
        let d = &p["folders"][0];
        assert_eq!(d["to"], t.join("home/Dokumente").to_string_lossy().to_string());
        assert_eq!(d["files"], 2);
        assert_eq!(d["bytes"], 5004);
        assert_eq!(d["in_onedrive"], 1);
        let why: Vec<(&str, &str)> = d["not_copied"].as_array().unwrap().iter().map(|n| (n["path"].as_str().unwrap(), n["why"].as_str().unwrap())).collect();
        assert_eq!(why, [("My Music", "a link to somewhere else (not followed)"), ("desktop.ini", "Windows' own folder settings"), ("pipe", "a Windows system file, not a document")]);
        assert_eq!(p["folders"][1]["to"], t.join("home/Bilder").to_string_lossy().to_string());
        assert_eq!(p["folders"].as_array().unwrap().len(), 2, "a folder that did not exist is not walked");
        assert_eq!(p["bytes"], 8004);
    }

    #[test]
    fn a_placeholder_not_recognised_refuses() {
        let t = tree("blind");
        // the job counted one OneDrive-only file; ntfs-3g shows nothing special about it
        let p = run(&t, &job(6, 1), HashMap::new(), 100 << 30);
        assert_eq!(p["result"], "refused");
        assert!(p["why"].to_string().contains("Documents has 0 files that live only in OneDrive, but 1 were counted"), "{p:#}");
    }

    #[test]
    fn a_folder_not_as_counted_refuses() {
        let t = tree("count");
        let p = run(&t, &job(7, 1), cloud_doc(), 100 << 30);
        assert!(p["why"].to_string().contains("Documents holds 6 files now, but 7 were counted"), "{p:#}");
        // a folder link is not a file to the harvest
        let fake = HashMap::from([
            ("Users/Ann/Documents/cloud.docx", Ntfs { reparse_tag: Some(0x9000_601A), attrib: Some(0x0040_0020) }),
            ("Users/Ann/Documents/My Music", Ntfs { reparse_tag: Some(TAG_MOUNT_POINT), attrib: Some(0x410) }),
        ]);
        assert_eq!(run(&t, &job(5, 1), fake, 100 << 30)["result"], "plan");
    }

    #[test]
    fn too_little_room_names_the_gap() {
        let t = tree("room");
        let p = run(&t, &job(6, 1), cloud_doc(), 1 << 30);
        assert_eq!(p["result"], "refused");
        assert!(p["why"].to_string().contains("more space is needed"), "{p:#}");
    }

    #[test]
    fn the_sorting_rules() {
        let t = tree("sort");
        let f = t.join("win/Users/Ann/Documents/letter.txt");
        let md = std::fs::symlink_metadata(&f).unwrap();
        assert_eq!(sort("letter.txt", &Seen::of(&md, Ntfs::default())), Sort::Copy(4));
        // the harvest's rule: the recall-on-data-access or offline bit, with or without a tag
        for tag in [Some(0x9000_001Au32), Some(0x9000_101A), Some(0x9000_F01A), None] {
            assert_eq!(sort("x", &Seen::of(&md, Ntfs { reparse_tag: tag, attrib: Some(ATTR_RECALL_ON_DATA_ACCESS | 0x20) })), Sort::Placeholder);
            assert_eq!(sort("x", &Seen::of(&md, Ntfs { reparse_tag: tag, attrib: Some(ATTR_OFFLINE) })), Sort::Placeholder);
        }
        // downloaded: the cloud tag stays, the recall bit goes (the rig's 0x80420); it is copied
        assert_eq!(sort("x", &Seen::of(&md, Ntfs { reparse_tag: Some(0x9000_601A), attrib: Some(0x80420) })), Sort::Copy(4));
        // a cloud tag with unreadable attributes cannot be told apart, so it is not copied
        assert_eq!(sort("x", &Seen::of(&md, Ntfs { reparse_tag: Some(0x9000_601A), attrib: None })), Sort::Unsure("it could not be told whether it is only in OneDrive"));
        // an app alias (IO_REPARSE_TAG_APPEXECLINK) is not a document
        assert_eq!(sort("x", &Seen::of(&md, Ntfs { reparse_tag: Some(0x8000_001B), attrib: Some(0x420) })), Sort::Skip("a special Windows file (a reparse point)", true));
        // a junction is not walked and not a file; any other reparse folder (OneDrive's) is walked
        let dmd = std::fs::symlink_metadata(t.join("win/Users/Ann/Documents/Taxes")).unwrap();
        assert_eq!(sort("Taxes", &Seen::of(&dmd, Ntfs { reparse_tag: Some(TAG_MOUNT_POINT), attrib: None })), Sort::Skip("a link to another folder (not followed)", false));
        assert_eq!(sort("Taxes", &Seen::of(&dmd, Ntfs { reparse_tag: Some(0x9000_701A), attrib: None })), Sort::Walk);
        // bytes with no space on the disk
        let sparse = t.join("sparse");
        std::fs::File::create(&sparse).unwrap().set_len(1 << 20).unwrap();
        assert_eq!(sort("sparse", &Seen::of(&std::fs::symlink_metadata(&sparse).unwrap(), Ntfs::default())), Sort::Skip("it has no data on the disk (perhaps only in the cloud)", true));
    }

    #[test]
    fn the_review_rules() {
        let t = tree("review");
        let docs = t.join("win/Users/Ann/Documents");
        // a cloud file with only part of it on the disk (a sparse file stands in)
        let part = docs.join("half.docx");
        std::fs::File::create(&part).unwrap().set_len(1 << 20).unwrap();
        let md = std::fs::symlink_metadata(&part).unwrap();
        assert_eq!(sort("half.docx", &Seen::of(&md, Ntfs { reparse_tag: Some(0x9000_601A), attrib: Some(0x80420) })), Sort::Skip("only part of it is on this computer; the rest is in OneDrive", true));
        std::fs::remove_file(&part).unwrap();
        // a cloud tag on something shown as a link: unsure, and the plan refuses
        let mut fake = cloud_doc();
        fake.insert("Users/Ann/Documents/My Music", Ntfs { reparse_tag: Some(0x9000_301A), attrib: Some(0x400) });
        let p = run(&t, &job(6, 1), fake, 100 << 30);
        assert_eq!(p["result"], "refused");
        assert!(p["why"].to_string().contains("cannot be told apart from files that live only in OneDrive"), "{p:#}");
        // a hibernated Windows is not read
        std::fs::write(t.join("win/hiberfil.sys"), b"HIBR\0\0\0\0").unwrap();
        assert!(run(&t, &job(6, 1), cloud_doc(), 100 << 30)["why"].to_string().contains("was not fully shut down"));
        std::fs::write(t.join("win/hiberfil.sys"), b"\0\0\0\0").unwrap();
        assert_eq!(run(&t, &job(6, 1), cloud_doc(), 100 << 30)["result"], "plan", "a hiberfil.sys Windows wiped is fine");
        // two folders mapped to one path
        let mut j = job(6, 1);
        j["harvest"]["folders"][1]["path"] = json!("C:\\Users\\Ann\\documents");
        assert!(run(&t, &j, cloud_doc(), 100 << 30)["why"].to_string().contains("are the same folder"));
        // a resume needs room only for what is not home yet
        let o = outcome();
        let home = t.join("home");
        let jb = job(6, 1);
        let mut f =
            Facts { job: &jb, outcome: &o, windows: Ok(t.join("win")), home: &home, free: Some((2 << 30) + 100), rolled_back: false, reclaimed: false, already_home: 0, only: None, choosing: false };
        assert_eq!(plan(&f, &Fake(t.join("win"), cloud_doc()), None)["result"], "refused", "8004 bytes plus 2 GiB spare do not fit");
        f.already_home = 8004;
        assert_eq!(plan(&f, &Fake(t.join("win"), cloud_doc()), None)["result"], "plan", "they do once the journal says they are home");
    }

    #[test]
    fn paths_and_refusals_before_the_walk() {
        assert_eq!(on_volume("C:\\Users\\Ann\\OneDrive\\Documents").as_deref(), Some("Users/Ann/OneDrive/Documents"));
        assert_eq!(on_volume("D:\\Photos"), None);
        assert_eq!(on_volume("C:\\Users\\..\\Windows"), None);
        let t = tree("pre");
        let mut j = job(5, 1);
        j["harvest"]["folders"][1]["path"] = json!("C:\\Users\\Ann\\Documents\\Taxes");
        j["harvest"]["folders"][0]["path"] = json!("D:\\Docs");
        let p = run(&t, &j, cloud_doc(), 100 << 30);
        assert!(p["why"].to_string().contains("not on Windows' own drive C:"), "{p:#}");
        let mut j = job(5, 1);
        j["harvest"]["folders"][1]["path"] = json!("C:\\Users\\Ann\\Documents\\Taxes");
        assert!(run(&t, &j, cloud_doc(), 100 << 30)["why"].to_string().contains("Pictures is inside Documents"));
        let mut j = job(5, 1);
        j["intent"]["path"] = json!("clean-slate");
        assert_eq!(run(&t, &j, cloud_doc(), 100 << 30)["result"], "nothing-to-do");
    }

    fn raw(tag: Option<u32>, attrib: u32, dir: bool, len: u64, on_disk: Option<u64>, packed: bool) -> Seen {
        Seen::of_raw(&crate::ntfsread::Entry { name: "x".into(), dir, len, on_disk, attrib, reparse_tag: tag, packed, mtime: (0, 0), atime: (0, 0) })
    }

    #[test]
    fn our_reader_sorts_as_the_harvest_counts() {
        // inside OneDrive (R43): a folder is walked, a downloaded file copied, a placeholder counted
        assert_eq!(sort("Sub", &raw(Some(0x9000_701A), 0x10, true, 0, Some(0), false)), Sort::Walk);
        assert_eq!(sort("a.pdf", &raw(Some(0x9000_601A), 0x80420, false, 123456, Some(123456), false)), Sort::Copy(123456));
        assert_eq!(sort("b.docx", &raw(Some(0x9000_601A), 0x401620, false, 70000, Some(0), false)), Sort::Placeholder);
        // only fully downloaded files come over (decided 2026-11-07, the owner)
        assert_eq!(sort("c.bin", &raw(Some(0x9000_601A), 0x620, false, 300000, Some(65536), false)), Sort::Skip("only part of it is on this computer; the rest is in OneDrive", true));
        assert_eq!(sort("d.bin", &raw(Some(0x9000_601A), 0x420, false, 300000, None, false)), Sort::Skip("it could not be told whether all of it is on this computer", true));
        // compressed or encrypted: never its raw bytes
        assert!(matches!(sort("e.txt", &raw(Some(0x9000_601A), 0xC20, false, 5000, Some(5000), true)), Sort::Skip(w, true) if w.contains("compressed")));
        // a junction and a file symlink, seen by our reader, are counted as ntfs-3g's are
        assert_eq!(sort("J", &raw(Some(TAG_MOUNT_POINT), 0x410, true, 0, Some(0), false)), Sort::Skip("a link to another folder (not followed)", false));
        assert_eq!(sort("l.txt", &raw(Some(TAG_SYMLINK), 0x420, false, 0, Some(0), false)), Sort::Skip("a link to somewhere else (not followed)", true));
        // a small file lives in its MFT record: all of it is on the disk
        assert_eq!(sort("f.txt", &raw(Some(0x9000_601A), 0x420, false, 600, Some(600), false)), Sort::Copy(600));
    }

    /// A made-up tree where ntfs-3g shows a OneDrive folder as a broken
    /// link, as it did on the rig (v3-pull.csv line 3).
    struct Listed(HashMap<&'static str, Listing>);
    impl Tree for Listed {
        fn list(&self, rel: &str) -> Result<Listing, String> {
            self.0.get(rel).cloned().ok_or_else(|| "not a folder".to_string())
        }
    }

    #[test]
    fn a_walk_marks_what_our_reader_read() {
        let file = |len| Seen { kind: Kind::File, len, on_disk: Some(len), ntfs: Ntfs::default(), packed: false };
        let t = Listed(HashMap::from([
            ("D", vec![("a.txt".to_string(), Ok((file(3), false))), ("OneDrive".to_string(), Ok((raw(Some(0x9000_701A), 0x10, true, 0, Some(0), false), true)))]),
            ("D/OneDrive", vec![("b.pdf".to_string(), Ok((raw(Some(0x9000_601A), 0x80420, false, 9, Some(9), false), true))), ("bad".to_string(), Err("broken".to_string()))]),
        ]));
        let w = walk(&t, "D");
        assert_eq!(w.copy, vec![("a.txt".to_string(), 3), ("OneDrive/b.pdf".to_string(), 9)]);
        assert!(w.raw.contains("OneDrive/b.pdf") && !w.raw.contains("a.txt"));
        assert_eq!(w.unreadable, vec!["OneDrive/bad (broken)".to_string()]);
    }
}
