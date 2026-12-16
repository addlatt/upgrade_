//! Bring the files home: the copy (decided 2026-11-07, the owner; the
//! keep-Windows path only; architecture.md, Module 3, step 2).
//!
//! The one writer in the pull, and it writes only into the person's own
//! home. Windows is opened read-only twice over (`cryptsetup --readonly`,
//! then ntfs-3g `-o ro`, and our own reader inside OneDrive folders opens
//! the device read-only), so whatever goes wrong here, Windows and every
//! file on it stay as they were, one boot-menu pick away (rule #4: a
//! writer is held to more than a reader). The rules, each for a way a copy
//! loses or mangles a file:
//!
//! - The source is opened `O_NOFOLLOW | O_NONBLOCK` (a pipe cannot hang
//!   it) and checked again after opening: a regular file of the size the
//!   plan saw, or it is not copied and is listed.
//! - Its bytes are hashed while they are read; the copy is synced, read
//!   back and hashed again. Two different hashes: the copy is deleted,
//!   tried once more, then listed as failed.
//! - A copy is put in place with `link()`, which never replaces a file: a
//!   name already there keeps its file, and the copy becomes
//!   "name (from Windows).ext".
//! - A journal, synced after every file, lets a power cut resume without a
//!   file copied twice. The part file's name comes from the file's own
//!   path, so a copy put in place just before the cut is found again by
//!   its inode.
//! - Out of space stops the copy; one file that cannot be read does not.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ffi::CString;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const JOURNAL_REL: &str = "var/lib/upgrade_/settle-in/pull-journal.tsv";
pub const REPORT_REL: &str = "var/lib/upgrade_/settle-in/pull.json";
pub const KEY_REL: &str = "var/lib/upgrade_/artifacts/credentials/bitlocker-C.txt";
pub const SUFFIX: &str = " (from Windows)";

/// Who the copies belong to.
#[derive(Clone, Copy)]
pub struct Owner {
    pub uid: u32,
    pub gid: u32,
}

#[derive(Debug, PartialEq)]
pub enum CopyErr {
    /// Not copied, and listed: the source changed or could not be read.
    Skip(String),
    /// The home's drive is full: the copy stops.
    NoSpace,
    /// The journal could not be written: the copy stops.
    Journal(String),
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{:02x}", b)).collect()
}

/// `photo.jpg` -> `photo (from Windows).jpg`, then `photo (from Windows 2).jpg`.
pub fn clash_name(name: &str, n: u32) -> String {
    let tag = if n <= 1 { SUFFIX.to_string() } else { format!(" (from Windows {})", n) };
    match name.rfind('.') {
        Some(i) if i > 0 => format!("{}{}{}", &name[..i], tag, &name[i..]),
        _ => format!("{}{}", name, tag),
    }
}

/// The part file of one source path: the same name every run, so a resume finds it.
pub fn part_name(key: &str) -> String {
    format!(".upgrade_-part-{}", &hex(&Sha256::digest(key.as_bytes()))[..16])
}

fn io_err(e: &std::io::Error) -> CopyErr {
    if e.raw_os_error() == Some(libc::ENOSPC) || e.raw_os_error() == Some(libc::EDQUOT) { CopyErr::NoSpace } else { CopyErr::Skip(e.to_string()) }
}

fn hash_reader(f: &mut std::fs::File) -> std::io::Result<String> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

fn cname(name: &str) -> std::io::Result<CString> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err(std::io::Error::other(format!("{:?} is not a name a file can have here", name)));
    }
    CString::new(name.as_bytes()).map_err(|_| std::io::Error::other("a name with a NUL in it"))
}

fn last_os() -> std::io::Error {
    std::io::Error::last_os_error()
}

/// A folder in the person's home, held open. Every name in it is reached
/// through this descriptor with `O_NOFOLLOW` (and `AT_SYMLINK_NOFOLLOW`),
/// and the owner, mode and times are set on the open file: root never
/// follows a link the person could put in the way (review, 2026-11-07).
pub struct Dir {
    fd: std::fs::File,
    pub path: PathBuf,
}

impl Dir {
    fn open_at(parent: Option<&Dir>, path: &Path, name: &str) -> std::io::Result<Dir> {
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        let fd = match parent {
            Some(p) => {
                let c = cname(name)?;
                // SAFETY: c is NUL-terminated; the descriptor is valid while p lives.
                unsafe { libc::openat(std::os::fd::AsRawFd::as_raw_fd(&p.fd), c.as_ptr(), flags) }
            }
            None => {
                let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| std::io::Error::other("a path with a NUL"))?;
                // SAFETY: c is NUL-terminated.
                unsafe { libc::open(c.as_ptr(), flags) }
            }
        };
        if fd < 0 {
            let e = last_os();
            return Err(if e.raw_os_error() == Some(libc::ELOOP) || e.raw_os_error() == Some(libc::ENOTDIR) {
                std::io::Error::other(format!("{} is a link or not a folder, and is not followed", path.display()))
            } else {
                e
            });
        }
        // SAFETY: fd is a descriptor we own from here on.
        Ok(Dir { fd: unsafe { std::os::fd::FromRawFd::from_raw_fd(fd) }, path: path.to_path_buf() })
    }

    fn raw(&self) -> i32 {
        std::os::fd::AsRawFd::as_raw_fd(&self.fd)
    }

    /// The home itself (its own path, not followed if it is a link), then
    /// each folder of `rel` below it, made when missing and given to the person.
    pub fn open_base(home: &Path, rel: &Path, owner: Option<Owner>) -> std::io::Result<Dir> {
        let mut d = Dir::open_at(None, home, "")?;
        for c in rel.components() {
            let name = match c {
                std::path::Component::Normal(n) => n.to_string_lossy().to_string(),
                _ => return Err(std::io::Error::other(format!("{} is not inside the home", rel.display()))),
            };
            d = d.sub(&name, owner)?;
        }
        Ok(d)
    }

    /// A folder inside this one, made (and given to the person) when missing.
    pub fn sub(&self, name: &str, owner: Option<Owner>) -> std::io::Result<Dir> {
        let c = cname(name)?;
        // SAFETY: c is NUL-terminated.
        let made = unsafe { libc::mkdirat(self.raw(), c.as_ptr(), 0o755) } == 0;
        if !made && last_os().raw_os_error() != Some(libc::EEXIST) {
            return Err(last_os());
        }
        let d = Dir::open_at(Some(self), &self.path.join(name), name)?;
        if made {
            if let Some(o) = owner {
                // SAFETY: the descriptor is open.
                if unsafe { libc::fchown(d.raw(), o.uid, o.gid) } != 0 {
                    return Err(last_os());
                }
            }
        }
        Ok(d)
    }

    fn create(&self, name: &str) -> std::io::Result<std::fs::File> {
        let c = cname(name)?;
        // SAFETY: c is NUL-terminated.
        let fd = unsafe { libc::openat(self.raw(), c.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC, 0o600) };
        if fd < 0 {
            return Err(last_os());
        }
        // SAFETY: fd is a descriptor we own from here on.
        Ok(unsafe { std::os::fd::FromRawFd::from_raw_fd(fd) })
    }

    fn open_read(&self, name: &str) -> std::io::Result<std::fs::File> {
        let c = cname(name)?;
        // SAFETY: c is NUL-terminated.
        let fd = unsafe { libc::openat(self.raw(), c.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err(last_os());
        }
        // SAFETY: fd is a descriptor we own from here on.
        Ok(unsafe { std::os::fd::FromRawFd::from_raw_fd(fd) })
    }

    /// A hard link, never over a name that is there (and never following one).
    fn link(&self, from: &str, to: &str) -> std::io::Result<()> {
        let (a, b) = (cname(from)?, cname(to)?);
        // SAFETY: both NUL-terminated; flags 0 = the link itself is not followed.
        if unsafe { libc::linkat(self.raw(), a.as_ptr(), self.raw(), b.as_ptr(), 0) } != 0 {
            return Err(last_os());
        }
        Ok(())
    }

    fn unlink(&self, name: &str) {
        if let Ok(c) = cname(name) {
            // SAFETY: c is NUL-terminated.
            unsafe {
                libc::unlinkat(self.raw(), c.as_ptr(), 0);
            }
        }
    }

    /// (device, inode, is a regular file) of a name, not following a link.
    fn stat(&self, name: &str) -> Option<(u64, u64, bool)> {
        let c = cname(name).ok()?;
        // SAFETY: st is filled by fstatat.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        (unsafe { libc::fstatat(self.raw(), c.as_ptr(), &mut st, libc::AT_SYMLINK_NOFOLLOW) } == 0).then(|| (st.st_dev, st.st_ino, st.st_mode & libc::S_IFMT == libc::S_IFREG))
    }

    fn sync(&self) {
        let _ = self.fd.sync_all();
    }

    /// A new file with these bytes, the person's, never over a name that is
    /// there (a clash gets "(from Windows)"). Where it landed.
    pub fn place_new(&self, name: &str, bytes: &[u8], owner: Option<Owner>) -> std::io::Result<PathBuf> {
        use std::os::fd::AsRawFd;
        let tmp = format!(".upgrade_-new-{}", std::process::id());
        self.unlink(&tmp);
        let mut f = self.create(&tmp)?;
        let r = (|| {
            f.write_all(bytes)?;
            f.sync_all()?;
            // SAFETY: the descriptor is open.
            unsafe {
                if libc::fchmod(f.as_raw_fd(), 0o644) != 0 {
                    return Err(last_os());
                }
                if let Some(o) = owner {
                    if libc::fchown(f.as_raw_fd(), o.uid, o.gid) != 0 {
                        return Err(last_os());
                    }
                }
            }
            for n in 0..64u32 {
                let to = if n == 0 { name.to_string() } else { clash_name(name, n) };
                match self.link(&tmp, &to) {
                    Ok(()) => return Ok(self.path.join(to)),
                    Err(e) if e.raw_os_error() == Some(libc::EEXIST) => continue,
                    Err(e) => return Err(e),
                }
            }
            Err(std::io::Error::other("64 files of that name are already there"))
        })();
        self.unlink(&tmp);
        self.sync();
        r
    }
}

/// The name in `dir` that is the same file (inode) as the part file: a copy
/// put in place before a power cut, under its own name or a clash name.
fn landed(dir: &Dir, name: &str, part: &str) -> Option<String> {
    let (pd, pi, _) = dir.stat(part)?;
    (0..64u32).map(|n| if n == 0 { name.to_string() } else { clash_name(name, n) }).find(|c| dir.stat(c).is_some_and(|(d, i, f)| f && d == pd && i == pi))
}

/// Copy one file into `dir` as `name` (or a clash name), checked by its
/// hash both ways. `commit` (the journal) is told where it landed before
/// the part file goes, so a cut at any point resumes to one copy. Returns
/// where it landed and its sha256.
pub fn copy_one(src: &dyn Src, size: u64, dir: &Dir, name: &str, key: &str, owner: Option<Owner>, commit: &mut dyn FnMut(&Path, &str) -> std::io::Result<()>) -> Result<(PathBuf, String), CopyErr> {
    let part = part_name(key);
    let finish = |to: String, sha: String, commit: &mut dyn FnMut(&Path, &str) -> std::io::Result<()>| -> Result<(PathBuf, String), CopyErr> {
        let to = dir.path.join(to);
        commit(&to, &sha).map_err(|e| CopyErr::Journal(e.to_string()))?;
        dir.unlink(&part);
        dir.sync();
        Ok((to, sha))
    };
    // a resume: the copy was put in place, the journal line not yet written
    if let Some(n) = landed(dir, name, &part) {
        let sha = dir.open_read(&n).and_then(|mut f| hash_reader(&mut f)).map_err(|e| io_err(&e))?;
        return finish(n, sha, commit);
    }
    dir.unlink(&part);
    let mut last = String::new();
    for _ in 0..2 {
        match copy_attempt(src, size, dir, &part, owner) {
            Ok(sha) => {
                // put in place, never over a file that is there
                for n in 0..64u32 {
                    let to = if n == 0 { name.to_string() } else { clash_name(name, n) };
                    match dir.link(&part, &to) {
                        Ok(()) => {
                            dir.sync();
                            return finish(to, sha, commit);
                        }
                        Err(e) if e.raw_os_error() == Some(libc::EEXIST) => continue,
                        Err(e) => {
                            dir.unlink(&part);
                            return Err(io_err(&e));
                        }
                    }
                }
                dir.unlink(&part);
                return Err(CopyErr::Skip("64 files of that name are already there".into()));
            }
            Err(e @ (CopyErr::NoSpace | CopyErr::Journal(_))) => {
                dir.unlink(&part);
                return Err(e);
            }
            Err(CopyErr::Skip(why)) => {
                dir.unlink(&part);
                last = why;
            }
        }
    }
    Err(CopyErr::Skip(last))
}

/// Where a file's bytes come from: a path under ntfs-3g, or our own reader
/// inside a OneDrive folder (R43).
pub trait Src {
    /// Check it is still the file the plan saw (an ordinary file of `size`
    /// bytes, all of it on the disk), then hand every byte to `each`.
    /// Returns its last access and last write times.
    fn read_all(&self, size: u64, each: &mut dyn FnMut(&[u8]) -> Result<(), CopyErr>) -> Result<[(i64, i64); 2], CopyErr>;
}

impl Src for PathBuf {
    fn read_all(&self, size: u64, each: &mut dyn FnMut(&[u8]) -> Result<(), CopyErr>) -> Result<[(i64, i64); 2], CopyErr> {
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(self)
            .map_err(|e| CopyErr::Skip(format!("it could not be opened ({})", e)))?;
        let md = f.metadata().map_err(|e| CopyErr::Skip(e.to_string()))?;
        if !md.file_type().is_file() {
            return Err(CopyErr::Skip("it is no longer an ordinary file".into()));
        }
        if md.len() != size {
            return Err(CopyErr::Skip(format!("it changed since the plan ({} bytes then, {} now)", size, md.len())));
        }
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = match f.read(&mut buf) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(CopyErr::Skip(format!("Windows' drive could not be read here ({})", e))),
            };
            if n == 0 {
                break;
            }
            each(&buf[..n])?;
        }
        Ok([(md.atime(), md.atime_nsec()), (md.mtime(), md.mtime_nsec())])
    }
}

/// A file inside a OneDrive folder, read by our own reader.
pub struct RawSrc<'a> {
    pub vol: &'a crate::ntfsread::Volume,
    /// Volume-relative (`Users/Ann/OneDrive/Documents/letter.docx`).
    pub rel: String,
}

impl Src for RawSrc<'_> {
    fn read_all(&self, size: u64, each: &mut dyn FnMut(&[u8]) -> Result<(), CopyErr>) -> Result<[(i64, i64); 2], CopyErr> {
        let e = self.vol.stat(&self.rel).map_err(|e| CopyErr::Skip(format!("it could not be opened ({})", e)))?;
        let s = crate::pull::Seen::of_raw(&e);
        // the same rule the plan used, again now: still a whole file on the disk, of the same size
        match crate::pull::sort(&e.name, &s) {
            crate::pull::Sort::Copy(n) if n == size => {}
            crate::pull::Sort::Copy(n) => return Err(CopyErr::Skip(format!("it changed since the plan ({} bytes then, {} now)", size, n))),
            _ => return Err(CopyErr::Skip("it is no longer a file wholly on this computer".into())),
        }
        let mut fail: Option<CopyErr> = None;
        let r = self.vol.read(&self.rel, &mut |b| {
            each(b).map_err(|e| {
                fail = Some(e);
                std::io::Error::other("stopped")
            })
        });
        if let Some(e) = fail {
            return Err(e);
        }
        r.map_err(|e| CopyErr::Skip(format!("Windows' drive could not be read here ({})", e)))?;
        Ok([e.atime, e.mtime])
    }
}

fn copy_attempt(src: &dyn Src, size: u64, dir: &Dir, part: &str, owner: Option<Owner>) -> Result<String, CopyErr> {
    use std::os::fd::AsRawFd;
    let mut out = dir.create(part).map_err(|e| io_err(&e))?;
    let mut h = Sha256::new();
    let mut total = 0u64;
    let [at, mt] = src.read_all(size, &mut |b| {
        h.update(b);
        out.write_all(b).map_err(|e| io_err(&e))?;
        total += b.len() as u64;
        Ok(())
    })?;
    if total != size {
        return Err(CopyErr::Skip(format!("{} of its {} bytes could be read", total, size)));
    }
    out.sync_all().map_err(|e| io_err(&e))?;
    // the synced pages out of memory, so the read back comes from the disk, not the cache
    // SAFETY: the descriptor is open.
    unsafe {
        libc::posix_fadvise(out.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED);
    }
    let want = hex(&h.finalize());
    let got = dir.open_read(part).and_then(|mut r| hash_reader(&mut r)).map_err(|e| io_err(&e))?;
    if got != want {
        return Err(CopyErr::Skip("the copy did not read back the same as the original".into()));
    }
    // the person's file, with the time Windows gave it, set on the open file
    let times = [libc::timespec { tv_sec: at.0, tv_nsec: at.1 }, libc::timespec { tv_sec: mt.0, tv_nsec: mt.1 }];
    // SAFETY: the descriptor is open; times holds two timespecs.
    unsafe {
        libc::futimens(out.as_raw_fd(), times.as_ptr());
        if libc::fchmod(out.as_raw_fd(), 0o644) != 0 {
            return Err(CopyErr::Skip(format!("its permissions could not be set ({})", last_os())));
        }
        if let Some(o) = owner {
            if libc::fchown(out.as_raw_fd(), o.uid, o.gid) != 0 {
                return Err(CopyErr::Skip(format!("it could not be given to you ({})", last_os())));
            }
        }
    }
    Ok(want)
}

/// A journal field: a backslash, a tab and a line break written as `\\`, `\t`, `\n`.
fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The journal: one line per file put in place, `folder TAB rel TAB dest TAB sha256`.
pub struct Journal {
    path: PathBuf,
    pub done: HashMap<(String, String), (String, String)>,
}

impl Journal {
    pub fn open(path: &Path) -> Journal {
        let mut done = HashMap::new();
        for l in std::fs::read_to_string(path).unwrap_or_default().lines() {
            // a torn last line (a power cut mid-write) has fewer than four fields and is ignored
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() == 4 && f[3].len() == 64 {
                done.insert((unesc(f[0]), unesc(f[1])), (unesc(f[2]), f[3].to_string()));
            }
        }
        Journal { path: path.to_path_buf(), done }
    }

    pub fn add(&mut self, folder: &str, rel: &str, dest: &str, sha: &str) -> std::io::Result<()> {
        if let Some(d) = self.path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut f = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(&self.path)?;
        f.write_all(format!("{}\t{}\t{}\t{}\n", esc(folder), esc(rel), esc(dest), sha).as_bytes())?;
        f.sync_all()?;
        self.done.insert((folder.to_string(), rel.to_string()), (dest.to_string(), sha.to_string()));
        Ok(())
    }

    /// Bytes already home: journalled copies still there at their size.
    pub fn bytes_home(&self) -> u64 {
        self.done.values().filter_map(|(d, _)| std::fs::symlink_metadata(d).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
    }
}

/// The copy of every folder in a plan the caller has just made.
/// `progress` is told after every file.
pub fn copy_all(
    plan: &Value,
    win: &Path,
    home: &Path,
    journal: &mut Journal,
    owner: Option<Owner>,
    probe: &dyn crate::pull::Probe,
    raw: Option<&crate::ntfsread::Volume>,
    progress: &mut dyn FnMut(&Value),
) -> Value {
    if plan["result"] != "plan" {
        return json!({ "result": "refused", "why": plan["why"].clone() });
    }
    let total_files: u64 = plan["folders"].as_array().into_iter().flatten().map(|f| f["files"].as_u64().unwrap_or(0)).sum();
    let total_bytes = plan["bytes"].as_u64().unwrap_or(0);
    let (mut files_done, mut bytes_done) = (0u64, 0u64);
    let mut folders = Vec::new();
    let mut stopped: Option<String> = None;
    for f in plan["folders"].as_array().cloned().unwrap_or_default() {
        let name = f["name"].as_str().unwrap_or("").to_string();
        let to = PathBuf::from(f["to"].as_str().unwrap_or(""));
        let from = crate::pull::on_volume(f["from"].as_str().unwrap_or("")).unwrap_or_default();
        let (mut copied, mut resumed, mut bytes) = (0u64, 0u64, 0u64);
        let mut failed: Vec<Value> = Vec::new();
        let mut renamed: Vec<Value> = Vec::new();
        // every destination is a folder inside the home, reached without following a link
        let to_rel = match to.strip_prefix(home) {
            Ok(r) if r.components().all(|c| matches!(c, std::path::Component::Normal(_))) => Some(r.to_path_buf()),
            _ => None,
        };
        if to_rel.is_none() {
            stopped = Some(format!("{} is not a folder inside your home", to.display()));
        }
        let mut cache: Option<(PathBuf, Dir)> = None;
        if stopped.is_none() {
            let to_rel = to_rel.unwrap_or_default();
            let w = crate::pull::walk(&crate::pull::Mounted::new(win.to_path_buf(), probe, raw), &from);
            // only what the person chose (the plan carries the choice; none is everything)
            let only = plan.get("only").filter(|v| !v.is_null());
            for (rel, size) in w.copy.iter().filter(|(r, _)| crate::pull::chosen(only, &name, r)) {
                let relp = Path::new(rel);
                let file_name = relp.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let key = format!("{}/{}", name, rel);
                let sub = to_rel.join(relp.parent().unwrap_or(Path::new("")));
                if cache.as_ref().map(|(p, _)| p != &sub).unwrap_or(true) {
                    cache = match Dir::open_base(home, &sub, owner) {
                        Ok(d) => Some((sub.clone(), d)),
                        Err(e) => {
                            if e.raw_os_error() == Some(libc::ENOSPC) {
                                stopped = Some("this Linux's drive is full".into());
                                break;
                            }
                            failed.push(json!({ "path": rel, "why": format!("its folder could not be made ({})", e) }));
                            files_done += 1;
                            bytes_done += size;
                            continue;
                        }
                    };
                }
                let Some((_, dir)) = cache.as_ref() else { continue };
                if let Some((dest, _)) = journal.done.get(&(name.clone(), rel.clone())) {
                    if std::fs::symlink_metadata(dest).is_ok_and(|m| m.is_file() && m.len() == *size) {
                        // a cut after the journal line, before the part file went
                        dir.unlink(&part_name(&key));
                        resumed += 1;
                        files_done += 1;
                        bytes_done += size;
                        bytes += size;
                        continue;
                    }
                }
                let mut commit = |to: &Path, sha: &str| journal.add(&name, rel, &to.to_string_lossy(), sha);
                let by_path = win.join(&from).join(relp);
                let by_raw = raw.filter(|_| w.raw.contains(rel)).map(|vol| RawSrc { vol, rel: format!("{}/{}", from, rel) });
                let src: &dyn Src = match &by_raw {
                    Some(r) => r,
                    None => &by_path,
                };
                match copy_one(src, *size, dir, &file_name, &key, owner, &mut commit) {
                    Ok((dest, _)) => {
                        if dest.file_name().map(|n| n.to_string_lossy().to_string()) != Some(file_name.clone()) {
                            renamed.push(json!({ "path": rel, "as": dest.file_name().map(|n| n.to_string_lossy().to_string()) }));
                        }
                        copied += 1;
                        bytes += size;
                    }
                    Err(CopyErr::NoSpace) => {
                        stopped = Some("this Linux's drive is full".into());
                        break;
                    }
                    Err(CopyErr::Journal(e)) => {
                        stopped = Some(format!("the copy's journal could not be written ({})", e));
                        break;
                    }
                    Err(CopyErr::Skip(why)) => failed.push(json!({ "path": rel, "why": why })),
                }
                files_done += 1;
                bytes_done += size;
                progress(&json!({ "folder": name, "files_done": files_done, "files": total_files, "bytes_done": bytes_done, "bytes": total_bytes }));
            }
        }
        folders.push(json!({
            "name": name, "to": to.to_string_lossy(), "copied": copied, "already_copied": resumed, "bytes": bytes,
            "failed": failed, "renamed": renamed, "not_copied": f["not_copied"].clone(), "in_onedrive": f["in_onedrive"].clone(),
        }));
    }
    let any_failed = folders.iter().any(|f| f["failed"].as_array().is_some_and(|a| !a.is_empty()));
    json!({
        "result": if stopped.is_some() { "stopped" } else if any_failed { "done-with-failures" } else { "done" },
        "why": stopped,
        "folders": folders,
        "files": files_done,
        "bytes": bytes_done,
        "chosen": if plan["chosen"] == "some" { "some" } else { "all" },
        "only": plan["only"].clone(),
    })
}

/// The recovery key file's lines: its conversion status and the keys that
/// pass the check (`evaluate/job/src/recovery.rs`'s format).
pub fn read_key_file(text: &str) -> (Option<i64>, Vec<String>) {
    let mut status = None;
    let mut keys = Vec::new();
    for l in text.lines().map(str::trim) {
        if let Some(s) = l.strip_prefix("conversion-status:") {
            status = s.trim().parse().ok();
        } else if !l.starts_with('#') && valid_key(l) {
            keys.push(l.to_string());
        }
    }
    (status, keys)
}

/// Eight groups of six digits, each a multiple of 11 below 720,896.
pub fn valid_key(k: &str) -> bool {
    let g: Vec<&str> = k.split('-').collect();
    g.len() == 8 && g.iter().all(|g| g.len() == 6 && g.bytes().all(|b| b.is_ascii_digit()) && g.parse::<u32>().is_ok_and(|n| n % 11 == 0 && n < 720_896))
}

/// The keys reclaim opens Windows with (the owner, 2026-12-12: never typed).
/// `files` are the key files' texts in the order they are looked for: this
/// Linux's copy, then the stick's. The first with a key is used, and its
/// conversion status must say the drive is wholly encrypted, as the pull
/// asks. No key anywhere is an empty list: the drive is then tried with no
/// key, which opens only one Windows itself keeps unlocked. Pure.
pub fn carried_keys(files: &[Option<String>]) -> Result<Vec<String>, String> {
    for text in files.iter().flatten() {
        let (status, keys) = read_key_file(text);
        if keys.is_empty() {
            continue;
        }
        return match status {
            Some(1) => Ok(keys),
            Some(2..=5) => Err("Windows was still encrypting or decrypting its drive when it was checked, and a drive caught halfway is not read here. Start Windows, let it finish (Settings, Privacy and security, Device encryption), then try again".into()),
            _ => Err("the recovery key's record does not say whether Windows' drive is wholly encrypted (it is from an older kit), so the drive is not read".into()),
        };
    }
    Ok(vec![])
}

/// What a locked drive with no key says.
pub const NO_KEY: &str =
    "Windows' drive is locked with BitLocker, and its recovery key did not come across. Find it at aka.ms/myrecoverykey (sign in with the Microsoft account you use on Windows) and type it in";

/// The key to open a BitLocker drive with: the one typed (refused when it is
/// not a key), else the one carried, else none. None is not a refusal yet: the
/// drive is tried with no key, which opens only one Windows itself keeps
/// unlocked.
pub fn key_choice(typed: Option<&str>, carried: &[String]) -> Result<Option<String>, String> {
    match typed {
        Some(k) if valid_key(k.trim()) => Ok(Some(k.trim().to_string())),
        Some(_) => Err("that is not a BitLocker recovery key: it is eight groups of six digits, like 123456-123456-...".into()),
        None => Ok(carried.first().cloned()),
    }
}

pub mod live {
    use super::*;
    use crate::reclaimrun::live::run;
    use std::process::{Command, Stdio};

    const MAPPER: &str = "upgrade_-pull-windows";
    const MOUNT_REL: &str = "run/upgrade_/pull-windows";
    const PATH_ENV: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

    /// Windows, opened read-only for as long as this lives.
    pub struct Opened {
        pub dir: PathBuf,
        /// The device ntfs-3g mounted: our own reader opens it too, read-only (R43).
        pub source: String,
        mapped: bool,
        /// Our own reader on the same volume, for the OneDrive folders; closed
        /// first, or the unlocked device stays busy and cannot be locked again
        /// (v3-pull.csv line 4, 2026-11-07).
        vol: Option<crate::ntfsread::Volume>,
    }
    impl Opened {
        /// The reader, when it opened. When it did not, the OneDrive folders
        /// are unsure and the plan refuses.
        pub fn volume(&self) -> Option<&crate::ntfsread::Volume> {
            self.vol.as_ref()
        }
    }
    impl Drop for Opened {
        fn drop(&mut self) {
            drop(self.vol.take());
            let _ = run("umount", &[&self.dir.to_string_lossy()]);
            if self.mapped {
                let _ = run("cryptsetup", &["close", MAPPER]);
            }
        }
    }

    fn is_root() -> bool {
        // SAFETY: geteuid has no preconditions.
        unsafe { libc::geteuid() == 0 }
    }

    /// BitLocker's signature, `-FVE-FS-` at byte 3 of the partition.
    pub(crate) fn is_bitlocker(dev: &str) -> Result<bool, String> {
        let mut f = std::fs::File::open(dev).map_err(|e| format!("{}: {}", dev, e))?;
        let mut b = [0u8; 11];
        f.read_exact(&mut b).map_err(|e| format!("{}: {}", dev, e))?;
        Ok(&b[3..11] == b"-FVE-FS-")
    }

    /// Open a BitLocker partition read-only as `/dev/mapper/<mapper>`. The key
    /// goes on stdin, as the rig read it (rig/hyperv/guest/v3-read.sh), never
    /// on a command line. An empty key opens only a drive Windows itself
    /// keeps unlocked (its key on the disk in the clear), and fails on a
    /// locked one.
    pub(crate) fn open_bitlk(dev: &str, mapper: &str, key: &str) -> Result<(), String> {
        let mut c = Command::new("cryptsetup")
            .args(["open", "--type", "bitlk", "--readonly", dev, mapper])
            .env("PATH", PATH_ENV)
            .env("LC_ALL", "C")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cryptsetup could not start ({})", e))?;
        if let Some(mut i) = c.stdin.take() {
            let _ = i.write_all(format!("{}\n", key).as_bytes());
        }
        let o = c.wait_with_output().map_err(|e| e.to_string())?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    }

    /// The person: who started pkexec, their uid, gid and home.
    pub fn person(r: &str) -> Option<(String, Owner, PathBuf)> {
        let name = crate::walkaway::person(if r.is_empty() { "/" } else { r })?;
        let passwd = std::fs::read_to_string(format!("{}/etc/passwd", r)).ok()?;
        let f: Vec<String> = passwd.lines().map(|l| l.split(':').map(str::to_string).collect::<Vec<_>>()).find(|f| f.len() >= 7 && f[0] == name)?;
        Some((name, Owner { uid: f[2].parse().ok()?, gid: f[3].parse().ok()? }, PathBuf::from(format!("{}{}", r, f[5]))))
    }

    /// Find, unlock (when it is BitLocker) and mount Windows read-only.
    pub fn open_windows(r: &str, typed_key: Option<&str>) -> Result<Opened, String> {
        let outcome = crate::read_json(&format!("{}/{}/outcome.json", r, crate::HANDOFF)).unwrap_or(Value::Null);
        let (disk, _, _) = crate::reclaim::live::linux_disk(r);
        let disk = disk.ok_or("the disk Linux runs from is not known")?;
        let table = crate::reclaim::live::disk_table(r, &disk).map_err(|e| format!("the disk's partition table is not whole ({})", e))?;
        let dev = crate::reclaim::live::windows_device(r, &disk, &table, &outcome).ok_or("the Windows partition the install recorded is not on this disk")?;
        let dev = format!("{}{}", r, dev);
        let mp = format!("{}/{}", r, MOUNT_REL);
        let _ = run("umount", &[&mp]);
        let _ = run("cryptsetup", &["close", MAPPER]);
        std::fs::create_dir_all(&mp).map_err(|e| format!("{}: {}", mp, e))?;
        let mut source = dev.clone();
        let mut mapped = false;
        if is_bitlocker(&dev)? {
            let text = std::fs::read_to_string(format!("{}/{}", r, KEY_REL)).unwrap_or_default();
            let (status, keys) = read_key_file(&text);
            match status {
                Some(1) => {}
                Some(2..=5) => return Err("Windows was still encrypting or decrypting its drive when it was checked, and a drive caught halfway is not read here. Start Windows, let it finish (Settings, Privacy and security, Device encryption), then try again".into()),
                _ => return Err("this Linux does not know whether Windows' drive is wholly encrypted (the record from Windows is missing or from an older kit), so it is not read".into()),
            }
            // No key typed and none carried: the drive may be one Windows keeps unlocked, its key
            // on the disk in the clear (a fresh Windows 11 before a Microsoft account signs in; the
            // Aspire, 2026-11-18). cryptsetup opens that with no key, and fails on a locked one.
            let key = key_choice(typed_key, &keys)?.unwrap_or_default();
            let no_key = key.is_empty();
            if let Err(e) = open_bitlk(&dev, MAPPER, &key) {
                if no_key {
                    return Err(NO_KEY.into());
                }
                return Err(format!("Windows' drive could not be unlocked with its recovery key ({})", e));
            }
            mapped = true;
            source = format!("/dev/mapper/{}", MAPPER);
        }
        if let Err(e) = run("mount", &["-t", "ntfs-3g", "-o", "ro,nosuid,nodev,noexec", &source, &mp]) {
            if mapped {
                let _ = run("cryptsetup", &["close", MAPPER]);
            }
            return Err(format!("Windows' drive could not be opened read-only ({}). If it is open in the file manager, close it there and try again", e));
        }
        let vol = crate::ntfsread::Volume::open(Path::new(&source)).ok();
        Ok(Opened { dir: PathBuf::from(mp), source, mapped, vol })
    }

    /// One pull at a time: a check from a second window must not unmount a running copy.
    fn lock(r: &str) -> Result<std::fs::File, Value> {
        use std::os::fd::AsRawFd;
        let p = format!("{}/var/lib/upgrade_/settle-in/pull.lock", r);
        let _ = std::fs::create_dir_all(format!("{}/var/lib/upgrade_/settle-in", r));
        let f = std::fs::OpenOptions::new().create(true).write(true).mode(0o600).open(&p).map_err(|e| json!({ "result": "refused", "why": [format!("{}: {}", p, e)] }))?;
        // SAFETY: the descriptor is open.
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(json!({ "result": "refused", "why": ["your files are already being brought over in another window: wait for it to finish"] }));
        }
        Ok(f)
    }

    fn facts<'a>(r: &str, job: &'a Value, outcome: &'a Value, win: Result<PathBuf, String>, home: &'a Path, only: Option<&'a Value>, choosing: bool) -> crate::pull::Facts<'a> {
        crate::pull::Facts {
            job,
            outcome,
            windows: win,
            home,
            free: crate::pull::live::free_bytes(home),
            rolled_back: Path::new(&format!("{}/boot/efi/upgrade_/rolled-back.json", r)).exists(),
            reclaimed: Path::new(&format!("{}/boot/efi/{}", r, crate::reclaimrun::ESP_DONE_REL)).exists(),
            already_home: Journal::open(Path::new(&format!("{}/{}", r, JOURNAL_REL))).bytes_home(),
            only,
            choosing,
        }
    }

    /// `settle-in pull check` (root): the plan, with Windows opened by us
    /// read-only and closed again. Writes nothing.
    pub fn check(root: &str, typed_key: Option<&str>) -> Value {
        let r = root.trim_end_matches('/');
        if r.is_empty() && !is_root() {
            return json!({ "result": "refused", "why": ["this needs administrator rights (run it through pkexec)"] });
        }
        let job = crate::read_json(&format!("{}/{}/job.json", r, crate::HANDOFF)).unwrap_or(Value::Null);
        let outcome = crate::read_json(&format!("{}/{}/outcome.json", r, crate::HANDOFF)).unwrap_or(Value::Null);
        let Some((_, _, home)) = person(r) else {
            return json!({ "result": "refused", "why": ["whose files these are could not be told (start this from your own account)"] });
        };
        let _lock = match lock(r) {
            Ok(l) => l,
            Err(v) => return v,
        };
        // nothing to open when there is nothing to pull
        let pre = crate::pull::plan(&facts(r, &job, &outcome, Err("not opened".into()), &home, None, true), &crate::pull::live::Ntfs3g, None);
        if pre["result"] == "nothing-to-do" {
            return pre;
        }
        let opened = open_windows(r, typed_key);
        let win = opened.as_ref().map(|o| o.dir.clone()).map_err(|e| e.clone());
        let vol = opened.as_ref().ok().and_then(|o| o.volume());
        let mut p = crate::pull::plan(&facts(r, &job, &outcome, win, &home, None, true), &crate::pull::live::Ntfs3g, vol);
        // what was chosen last time, so a copy that stopped is offered again as it was
        let before = crate::read_json(&format!("{}/{}", r, REPORT_REL)).unwrap_or(Value::Null);
        if before["chosen"] == "some" {
            p["last_only"] = before["only"].clone();
        }
        if let Err(e) = &opened {
            p["needs_key"] = json!(e.contains("aka.ms/myrecoverykey") || e.contains("not a BitLocker recovery key") || e.contains("could not be unlocked"));
        }
        drop(opened);
        p
    }

    /// `settle-in pull run` (root): the plan made again, then the copy,
    /// then the key deleted. Prints `progress {...}` lines, then the result.
    pub fn run_pull(root: &str, typed_key: Option<&str>, only: Option<&Value>) -> Value {
        let r = root.trim_end_matches('/');
        if r.is_empty() && !is_root() {
            return json!({ "result": "refused", "why": ["this needs administrator rights (run it through pkexec)"] });
        }
        let job = crate::read_json(&format!("{}/{}/job.json", r, crate::HANDOFF)).unwrap_or(Value::Null);
        let outcome = crate::read_json(&format!("{}/{}/outcome.json", r, crate::HANDOFF)).unwrap_or(Value::Null);
        let Some((who, owner, home)) = person(r) else {
            return json!({ "result": "refused", "why": ["whose files these are could not be told (start this from your own account)"] });
        };
        let _lock = match lock(r) {
            Ok(l) => l,
            Err(v) => return v,
        };
        // once every file is home, a second run copies nothing
        let before = crate::read_json(&format!("{}/{}", r, REPORT_REL)).unwrap_or(Value::Null);
        // (a run that brought only what was chosen leaves the rest to be chosen later)
        if before["result"] == "done" && before["chosen"] != "some" {
            let mut out = before.clone();
            out["result"] = json!("nothing-to-do");
            out["why"] = json!(["your files were already brought over"]);
            return out;
        }
        // no sleep while it copies (the walk-away's lesson: KDE slept 45 minutes in, 2026-10-28)
        let awake = crate::awake::hold("bringing your files over from Windows");
        let opened = match open_windows(r, typed_key) {
            Ok(o) => o,
            Err(e) => {
                return json!({ "result": "refused", "why": [e] });
            }
        };
        let vol = opened.volume();
        let plan = crate::pull::plan(&facts(r, &job, &outcome, Ok(opened.dir.clone()), &home, only, false), &crate::pull::live::Ntfs3g, vol);
        let mut journal = Journal::open(Path::new(&format!("{}/{}", r, JOURNAL_REL)));
        let mut out = copy_all(&plan, &opened.dir, &home, &mut journal, Some(owner), &crate::pull::live::Ntfs3g, vol, &mut |p| {
            println!("progress {}", p);
            let _ = std::io::stdout().flush();
        });
        // the bookmarks, into the person's Documents (R20: bookmarks only, as files to import);
        // once written, a later run (after failures) does not write them again
        let written_before = before["bookmarks"].as_array().is_some_and(|a| a.iter().any(|b| b["result"] == "written"));
        if written_before {
            out["bookmarks"] = before["bookmarks"].clone();
        } else if out["result"] != "stopped" && out["result"] != "refused" {
            if let Some(u) = crate::bookmarks::user_dir(&job) {
                let found = crate::bookmarks::find(&opened.dir, &u);
                let docs = plan["folders"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|f| f["name"] == "Documents")
                    .and_then(|f| f["to"].as_str())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| crate::pull::destinations(&home).into_iter().find(|(n, _)| n == "Documents").map(|(_, p)| p).unwrap_or_else(|| home.join("Documents")));
                let opened_docs =
                    docs.strip_prefix(&home).map_err(|_| std::io::Error::other(format!("{} is not inside your home", docs.display()))).and_then(|r| Dir::open_base(&home, r, Some(owner)));
                out["bookmarks"] = match opened_docs {
                    Ok(d) => crate::bookmarks::write(&found, &d, Some(owner)),
                    Err(e) => json!([{ "browser": "all", "result": "failed", "why": e.to_string() }]),
                };
            }
        }
        drop(opened);
        drop(awake);
        // the key is spent here once every file is home (R13; scrub_after: settle-in-pull). The
        // stick's copy is kept: the kept Windows is still encrypted and may ask for it after a
        // startup change, and it may be the person's only copy (review, 2026-11-07; decision owed)
        // not after a choice of only some: the rest may be wanted later, and needs the key
        if out["result"] == "done" && out["chosen"] != "some" {
            let here = std::fs::remove_file(format!("{}/{}", r, KEY_REL)).is_ok() || !Path::new(&format!("{}/{}", r, KEY_REL)).exists();
            let bitlocker = before.get("bitlocker").is_some() || job.pointer("/harvest/bitlocker/recovery_key_file").is_some_and(Value::is_string);
            out["key"] = json!({ "deleted_here": here, "stick": if bitlocker { "kept" } else { "none" } });
        }
        out["person"] = json!(who);
        let _ = crate::save(&format!("{}/{}", r, REPORT_REL), &out);
        let _ = crate::record_pull(r, &out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plain;
    impl crate::pull::Probe for Plain {
        fn ntfs(&self, _: &Path) -> crate::pull::Ntfs {
            crate::pull::Ntfs::default()
        }
    }

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("settle-in-pullrun-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn names_on_a_clash() {
        assert_eq!(clash_name("photo.jpg", 1), "photo (from Windows).jpg");
        assert_eq!(clash_name("photo.jpg", 2), "photo (from Windows 2).jpg");
        assert_eq!(clash_name("README", 1), "README (from Windows)");
        assert_eq!(clash_name(".bashrc", 1), ".bashrc (from Windows)");
        assert_eq!(part_name("Documents/a.txt"), part_name("Documents/a.txt"));
        assert_ne!(part_name("Documents/a.txt"), part_name("Documents/b.txt"));
    }

    #[test]
    fn copies_checks_and_never_replaces() {
        let d = dir("one");
        let src = d.join("src.txt");
        std::fs::write(&src, "the person's words").unwrap();
        let to = d.join("to");
        std::fs::create_dir_all(&to).unwrap();
        let td = Dir::open_base(&to, Path::new(""), None).unwrap();
        let (p, sha) = copy_one(&src, 18, &td, "src.txt", "k1", None, &mut |_, _| Ok(())).unwrap();
        assert_eq!(p, to.join("src.txt"));
        assert_eq!(std::fs::read(&p).unwrap(), b"the person's words");
        assert_eq!(sha, hex(&Sha256::digest(b"the person's words")));
        assert_eq!(std::fs::metadata(&p).unwrap().mtime(), std::fs::metadata(&src).unwrap().mtime());
        // a file already there keeps its bytes
        std::fs::write(to.join("mine.txt"), "already here").unwrap();
        let (p2, _) = copy_one(&src, 18, &td, "mine.txt", "k2", None, &mut |_, _| Ok(())).unwrap();
        assert_eq!(p2, to.join("mine (from Windows).txt"));
        assert_eq!(std::fs::read_to_string(to.join("mine.txt")).unwrap(), "already here");
        // no part file left behind
        assert!(std::fs::read_dir(&to).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with(".upgrade_-part")));
    }

    #[test]
    fn a_changed_or_strange_source_is_not_copied() {
        let d = dir("odd");
        let src = d.join("grew.txt");
        std::fs::write(&src, "longer now").unwrap();
        let to = d.join("to");
        std::fs::create_dir_all(&to).unwrap();
        let td = Dir::open_base(&to, Path::new(""), None).unwrap();
        assert!(matches!(copy_one(&src, 3, &td, "grew.txt", "k", None, &mut |_, _| Ok(())), Err(CopyErr::Skip(w)) if w.contains("changed since the plan")));
        // a pipe: opened without waiting, refused
        let fifo = d.join("pipe");
        let c = CString::new(fifo.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o644) }, 0);
        assert!(matches!(copy_one(&fifo, 0, &td, "pipe", "k", None, &mut |_, _| Ok(())), Err(CopyErr::Skip(w)) if w.contains("no longer an ordinary file")));
        // a link: not followed
        std::os::unix::fs::symlink(&src, d.join("link")).unwrap();
        assert!(matches!(copy_one(&d.join("link"), 10, &td, "link", "k", None, &mut |_, _| Ok(())), Err(CopyErr::Skip(w)) if w.contains("could not be opened")));
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 0, "nothing landed");
    }

    #[test]
    fn a_cut_after_landing_resumes_without_a_second_copy() {
        let d = dir("cut");
        let src = d.join("a.txt");
        std::fs::write(&src, "abc").unwrap();
        let to = d.join("to");
        std::fs::create_dir_all(&to).unwrap();
        let td = Dir::open_base(&to, Path::new(""), None).unwrap();
        // the state a power cut leaves: the part file and its link in place, no journal line
        let part = to.join(part_name("Documents/a.txt"));
        std::fs::write(&part, "abc").unwrap();
        std::fs::hard_link(&part, to.join("a.txt")).unwrap();
        let (p, _) = copy_one(&src, 3, &td, "a.txt", "Documents/a.txt", None, &mut |_, _| Ok(())).unwrap();
        assert_eq!(p, to.join("a.txt"));
        assert!(!to.join("a (from Windows).txt").exists(), "not copied twice");
        assert!(!part.exists());
    }

    #[test]
    fn a_journal_that_fails_stops_and_resumes_to_one_copy() {
        let d = dir("jfail");
        let src = d.join("a.txt");
        std::fs::write(&src, "abc").unwrap();
        let to = d.join("to");
        std::fs::create_dir_all(&to).unwrap();
        let td = Dir::open_base(&to, Path::new(""), None).unwrap();
        let r = copy_one(&src, 3, &td, "a.txt", "Documents/a.txt", None, &mut |_, _| Err(std::io::Error::other("disk gone")));
        assert!(matches!(r, Err(CopyErr::Journal(_))));
        assert!(to.join("a.txt").exists() && to.join(part_name("Documents/a.txt")).exists(), "the part stays, so the resume can find the copy");
        let mut told = None;
        let (p, _) = copy_one(&src, 3, &td, "a.txt", "Documents/a.txt", None, &mut |to, _| {
            told = Some(to.to_path_buf());
            Ok(())
        })
        .unwrap();
        assert_eq!(p, to.join("a.txt"));
        assert_eq!(told, Some(to.join("a.txt")), "the journal is told on the resume");
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 1, "one copy, no part");
    }

    #[test]
    fn the_journal_survives_a_torn_line() {
        let d = dir("journal");
        let j = d.join("j.tsv");
        let mut a = Journal::open(&j);
        a.add("Documents", "x.txt", "/home/ann/Documents/x.txt", &"0".repeat(64)).unwrap();
        std::fs::OpenOptions::new().append(true).open(&j).unwrap().write_all(b"Documents\ty.txt\t/home/a").unwrap();
        let b = Journal::open(&j);
        assert_eq!(b.done.len(), 1);
        assert!(b.done.contains_key(&("Documents".to_string(), "x.txt".to_string())));
    }

    #[test]
    fn the_whole_copy_and_a_resume() {
        let d = dir("all");
        let docs = d.join("win/Users/Ann/Documents");
        std::fs::create_dir_all(docs.join("Taxes")).unwrap();
        std::fs::write(docs.join("a.txt"), "one").unwrap();
        std::fs::write(docs.join("Taxes/b.pdf"), vec![9u8; 4000]).unwrap();
        std::fs::create_dir_all(d.join("home")).unwrap();
        let to = d.join("home/Documents");
        let plan = json!({ "result": "plan", "bytes": 4003, "folders": [{ "name": "Documents", "from": "C:\\Users\\Ann\\Documents", "to": to.to_string_lossy(), "files": 2, "not_copied": [], "in_onedrive": 0 }] });
        let mut j = Journal::open(&d.join("j.tsv"));
        let mut ticks = 0;
        let out = copy_all(&plan, &d.join("win"), &d.join("home"), &mut j, None, &Plain, None, &mut |_| ticks += 1);
        assert_eq!(out["result"], "done", "{out:#}");
        assert_eq!(out["folders"][0]["copied"], 2);
        assert_eq!(ticks, 2);
        assert_eq!(std::fs::read(to.join("Taxes/b.pdf")).unwrap(), vec![9u8; 4000]);
        // run again from the journal: nothing copied twice
        let mut j = Journal::open(&d.join("j.tsv"));
        let again = copy_all(&plan, &d.join("win"), &d.join("home"), &mut j, None, &Plain, None, &mut |_| {});
        assert_eq!(again["folders"][0]["copied"], 0);
        assert_eq!(again["folders"][0]["already_copied"], 2);
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 2, "a.txt and Taxes, no copies");
        // only what was chosen is copied, and more can be chosen later without a second copy
        let d2 = dir("some");
        let docs = d2.join("win/Users/Ann/Documents");
        std::fs::create_dir_all(docs.join("Taxes")).unwrap();
        std::fs::write(docs.join("a.txt"), "one").unwrap();
        std::fs::write(docs.join("Taxes/b.pdf"), vec![9u8; 4000]).unwrap();
        std::fs::write(docs.join("Taxes/c.pdf"), vec![8u8; 10]).unwrap();
        std::fs::create_dir_all(d2.join("home")).unwrap();
        let to = d2.join("home/Documents");
        let mut plan = json!({ "result": "plan", "bytes": 4000, "chosen": "some", "only": { "Documents": ["Taxes/b.pdf"] },
            "folders": [{ "name": "Documents", "from": "C:\\Users\\Ann\\Documents", "to": to.to_string_lossy(), "files": 1, "not_copied": [], "in_onedrive": 0 }] });
        let mut j = Journal::open(&d2.join("j.tsv"));
        let out = copy_all(&plan, &d2.join("win"), &d2.join("home"), &mut j, None, &Plain, None, &mut |_| {});
        assert_eq!((out["result"].as_str(), out["chosen"].as_str(), out["folders"][0]["copied"].as_u64()), (Some("done"), Some("some"), Some(1)), "{out:#}");
        assert!(to.join("Taxes/b.pdf").exists() && !to.join("Taxes/c.pdf").exists() && !to.join("a.txt").exists());
        plan["only"] = json!({ "Documents": ["Taxes/"] });
        let more = copy_all(&plan, &d2.join("win"), &d2.join("home"), &mut j, None, &Plain, None, &mut |_| {});
        assert_eq!((more["folders"][0]["copied"].as_u64(), more["folders"][0]["already_copied"].as_u64()), (Some(1), Some(1)));
        assert!(to.join("Taxes/c.pdf").exists() && !to.join("a.txt").exists());
        assert_eq!(std::fs::read_dir(to.join("Taxes")).unwrap().count(), 2, "b.pdf is not copied twice");
        // a refused plan copies nothing
        assert_eq!(copy_all(&json!({ "result": "refused", "why": ["x"] }), &d, &d, &mut j, None, &Plain, None, &mut |_| {})["result"], "refused");
    }

    #[test]
    fn a_link_in_the_home_is_never_followed() {
        let d = dir("links");
        let home = d.join("home");
        std::fs::create_dir_all(&home).unwrap();
        let elsewhere = d.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        // the person's Documents is a link to somewhere else: refused, nothing written there
        std::os::unix::fs::symlink(&elsewhere, home.join("Documents")).unwrap();
        assert!(Dir::open_base(&home, Path::new("Documents"), None).is_err());
        assert!(Dir::open_base(&home, Path::new("../elsewhere"), None).is_err());
        // a part file swapped for a link: the create refuses it, the target is untouched
        let docs = Dir::open_base(&home, Path::new("Docs2"), None).unwrap();
        std::fs::write(elsewhere.join("secret"), "root's").unwrap();
        std::os::unix::fs::symlink(elsewhere.join("secret"), home.join("Docs2").join(part_name("k"))).unwrap();
        assert!(docs.create(&part_name("k")).is_err());
        assert_eq!(std::fs::read_to_string(elsewhere.join("secret")).unwrap(), "root's");
        // a destination outside the home stops the copy before anything is written
        let plan = json!({ "result": "plan", "bytes": 1, "folders": [{ "name": "Documents", "from": "C:\\Users\\Ann\\Documents", "to": elsewhere.to_string_lossy(), "files": 1, "not_copied": [], "in_onedrive": 0 }] });
        let mut j = Journal::open(&d.join("j.tsv"));
        let out = copy_all(&plan, &d, &home, &mut j, None, &Plain, None, &mut |_| {});
        assert_eq!(out["result"], "stopped");
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 1);
    }

    #[test]
    fn odd_names_are_journalled() {
        let d = dir("jesc");
        let j = d.join("j.tsv");
        let mut a = Journal::open(&j);
        a.add("Documents", "tab\there\nand\\back", "/h/x", &"1".repeat(64)).unwrap();
        a.add("Documents", "line\nbreak", "/h/y", &"2".repeat(64)).unwrap();
        let b = Journal::open(&j);
        assert!(b.done.contains_key(&("Documents".to_string(), "tab\there\nand\\back".to_string())));
        assert!(b.done.contains_key(&("Documents".to_string(), "line\nbreak".to_string())));
    }

    #[test]
    fn the_key_file() {
        let t = "# words\nconversion-status: 1\n000011-000022-000033-000044-000055-000066-000077-000088\nbogus\n";
        assert_eq!(read_key_file(t), (Some(1), vec!["000011-000022-000033-000044-000055-000066-000077-000088".to_string()]));
        assert_eq!(read_key_file("conversion-status: unknown\n# none: x\n"), (None, vec![]));
        assert!(!valid_key("000012-000022-000033-000044-000055-000066-000077-000088"));
    }

    #[test]
    fn the_key_to_open_with() {
        let k = "000011-000022-000033-000044-000055-000066-000077-000088".to_string();
        // typed wins, and a typed thing that is no key is refused before the drive is touched
        assert_eq!(key_choice(Some(&format!(" {} ", k)), &[]), Ok(Some(k.clone())));
        assert!(key_choice(Some("hunter2"), std::slice::from_ref(&k)).unwrap_err().contains("not a BitLocker recovery key"));
        // reclaim's keys (the owner, 2026-12-12): never typed; this Linux's copy first, then the stick's
        let file = |status: u8, key: &str| Some(format!("# BitLocker recovery key\nconversion-status: {status}\n{key}\n"));
        assert_eq!(carried_keys(&[file(1, &k), None]), Ok(vec![k.clone()]));
        assert_eq!(carried_keys(&[None, file(1, &k)]), Ok(vec![k.clone()]), "the stick's copy when this Linux's is gone");
        assert_eq!(carried_keys(&[Some("conversion-status: 1\n".into()), file(1, &k)]), Ok(vec![k.clone()]), "a copy with no key is passed over");
        assert_eq!(carried_keys(&[None, None]), Ok(vec![]), "no key anywhere: tried with none, as before");
        assert!(carried_keys(&[file(3, &k), None]).unwrap_err().contains("halfway"));
        assert!(carried_keys(&[Some(format!("{k}\n")), None]).unwrap_err().contains("wholly encrypted"));
        assert_eq!(key_choice(None, std::slice::from_ref(&k)), Ok(Some(k)));
        // the Aspire, 2026-11-18: a key file that says "none" (a drive Windows keeps unlocked) is
        // no refusal by itself; the drive is tried with no key, and only a failed try refuses
        let (status, keys) = read_key_file("conversion-status: 1\n# none: C: has no recovery password protector\n");
        assert_eq!((status, key_choice(None, &keys)), (Some(1), Ok(None)));
        assert!(NO_KEY.contains("aka.ms/myrecoverykey"), "the refusal still asks for the key (needs_key reads this)");
    }
}
