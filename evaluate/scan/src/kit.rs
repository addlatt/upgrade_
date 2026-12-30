//! The stick's layout, in one place (decided 2026-12-12, the owner): what a
//! person sees when they open the stick in Windows is `UPGRADE.exe` and the
//! `upgrade_` folder. Everything else is either under `upgrade_\` (ours to
//! place) or hidden where it is (a path somebody else fixed: the firmware,
//! GRUB, Anaconda, Ubuntu's installer, or a reader of ours a real machine has
//! already proven).
//!
//! Every program that names a kit path or hides a kit file asks here, so the
//! layout has one home: the window, the fetch, the stick writer, the scanner
//! and the job writer.
//!
//! Hiding changes no path. It sets FAT's hidden and system attributes, which
//! Explorer honours and nothing that starts the stick reads: that last half is
//! an argument until a real machine has started a hidden `EFI\` (RISKS R16).

use std::path::{Path, PathBuf};

/// The one program a person starts, at the stick's root.
pub const WINDOW: &str = "UPGRADE.exe";
/// The kit's own folder at the stick's root: its programs, tools and records.
pub const FOLDER: &str = "upgrade_";
/// The programs the window runs, under `upgrade_\`.
pub const PROGRAMS_DIR: &str = "upgrade_\\programs";
/// The technician's scripts, under `upgrade_\`.
pub const TOOLS_DIR: &str = "upgrade_\\tools";

pub const SCAN: &str = "upgrade-scan.exe";
pub const HARVEST: &str = "upgrade-harvest.exe";
pub const JOB: &str = "upgrade-job.exe";
pub const PROLOGUE: &str = "upgrade-prologue.exe";
pub const FETCH: &str = "upgrade-fetch.exe";
/// Every program in `PROGRAMS_DIR` (make-kit.sh places exactly these).
pub const PROGRAMS: [&str; 5] = [SCAN, HARVEST, JOB, PROLOGUE, FETCH];

/// What may show at the stick's root.
pub const ROOT_VISIBLE: [&str; 2] = [WINDOW, FOLDER];

/// What sits at the stick's root because its reader fixed the path, and is
/// hidden there. A name that is not on a given stick is skipped (`images` is
/// Fedora's, `casper` Ubuntu's).
pub const ROOT_HIDDEN: [&str; 16] = [
    // the firmware and GRUB
    "EFI",
    "startup.nsh",
    // Fedora's installer (inst.stage2=hd:LABEL=UPGV0)
    "images",
    // Ubuntu's disc, as casper and subiquity find it at /cdrom
    "boot",
    "casper",
    "pool",
    "dists",
    ".disk",
    "md5sum.txt",
    "boot.catalog",
    "autoinstall.yaml",
    // the kit's own records, read from the root by both sides
    "SHA256SUMS",
    "KIT-MANIFEST.txt",
    "release.json",
    "stick.json",
    "machine-capture.json",
];

/// A kit program's path under a stick root given as text (`E:\`), as the
/// window and the rig build it: `E:\upgrade_\programs\upgrade-scan.exe`.
pub fn program(root: &str, name: &str) -> String {
    format!("{}\\{PROGRAMS_DIR}\\{name}", root.trim_end_matches('\\'))
}

/// A kit-relative Windows path under `root`, on this OS.
pub fn under(root: &Path, rel: &str) -> PathBuf {
    rel.split(['\\', '/']).filter(|p| !p.is_empty() && *p != ".").fold(root.to_path_buf(), |p, part| p.join(part))
}

/// The stick's root, from where one of its programs runs: the folder itself
/// for the window (at the root), two up for a program in `PROGRAMS_DIR`.
/// Anything else is taken as it is (a developer's folder, the rig's `C:\upgr39`).
pub fn root_from(program_dir: &Path) -> PathBuf {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase());
    let mut want = PROGRAMS_DIR.rsplit('\\');
    let (leaf, parent) = (want.next().unwrap_or_default(), want.next().unwrap_or_default());
    match (name(program_dir), program_dir.parent()) {
        (Some(l), Some(up)) if l == leaf && name(up).as_deref() == Some(parent) => up.parent().map(Path::to_path_buf).unwrap_or_else(|| program_dir.to_path_buf()),
        _ => program_dir.to_path_buf(),
    }
}

/// The stick's root, from this program's own path.
pub fn own_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let s = dir.to_string_lossy();
    Some(root_from(Path::new(s.strip_prefix(r"\\?\").unwrap_or(&s))))
}

/// The root's entries that should be hidden and are there.
pub fn to_hide(root: &Path) -> Vec<PathBuf> {
    ROOT_HIDDEN.iter().map(|n| root.join(n)).filter(|p| p.exists()).collect()
}

/// What shows at the root that the layout has no place for, by name
/// (make-kit.sh's own check asks the same of the folder it builds).
pub fn strays(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| !ROOT_VISIBLE.iter().chain(ROOT_HIDDEN.iter()).any(|k| k.eq_ignore_ascii_case(n)))
        .collect();
    out.sort();
    out
}

/// Is this folder a kit's root? It holds the window and the kit's folder.
pub fn is_kit(root: &Path) -> bool {
    root.join(WINDOW).is_file() && root.join(FOLDER).is_dir()
}

/// Hide what belongs out of sight at the stick's root. Returns what could not
/// be hidden, in words: a stick that shows a file too many still works, so no
/// caller stops on it. A folder that is not a kit's root is left alone (a
/// developer's own `boot` or `EFI` is not ours to hide). Off Windows there is
/// nothing to set and nothing to say.
pub fn hide(root: &Path) -> Vec<String> {
    if !is_kit(root) {
        return Vec::new();
    }
    to_hide(root).iter().filter_map(|p| attributes::set(p, true).err().map(|e| format!("{} could not be hidden ({e})", p.display()))).collect()
}

/// Make a file ordinary again before it is replaced: Windows refuses to copy
/// over a hidden file. A file that is not there is not an error. `hide` puts
/// the attributes back when the program is done.
pub fn show(path: &Path) {
    if path.exists() {
        let _ = attributes::set(path, false);
    }
}

/// Write one of the root's files: made ordinary, written, and the root
/// hidden again. Anywhere but a kit's root it is a plain write.
pub fn write(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    show(path);
    std::fs::write(path, bytes)?;
    if let Some(root) = path.parent() {
        let _ = hide(root);
    }
    Ok(())
}

#[cfg(windows)]
mod attributes {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    const INVALID: u32 = u32::MAX;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileAttributesW(name: *const u16) -> u32;
        fn SetFileAttributesW(name: *const u16, attributes: u32) -> i32;
    }

    /// Only the two bits change: read-only, directory and archive stay as they are.
    pub fn set(path: &Path, hidden: bool) -> Result<(), String> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        // SAFETY: wide is a NUL-terminated wide string that outlives the call.
        let now = unsafe { GetFileAttributesW(wide.as_ptr()) };
        if now == INVALID {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let want = if hidden { now | HIDDEN | SYSTEM } else { now & !(HIDDEN | SYSTEM) };
        // SAFETY: wide is a NUL-terminated wide string that outlives the call.
        if want != now && unsafe { SetFileAttributesW(wide.as_ptr(), want) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod attributes {
    pub fn set(_: &std::path::Path, _: bool) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bench(name: &str, entries: &[&str]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("upgrade-kit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for e in entries {
            match e.strip_suffix('/') {
                Some(dir) => std::fs::create_dir_all(d.join(dir)).unwrap(),
                None => {
                    std::fs::create_dir_all(d.join(e).parent().unwrap()).unwrap();
                    std::fs::write(d.join(e), b"x").unwrap();
                }
            }
        }
        d
    }

    #[test]
    fn a_program_is_named_under_the_kits_folder() {
        assert_eq!(program("E:\\", SCAN), r"E:\upgrade_\programs\upgrade-scan.exe");
        assert_eq!(program("E:", FETCH), r"E:\upgrade_\programs\upgrade-fetch.exe");
    }

    #[test]
    fn the_root_is_found_from_the_window_and_from_a_program() {
        let d = bench("root", &["upgrade_/programs/", "elsewhere/programs/"]);
        assert_eq!(root_from(&d), d, "the window sits at the root");
        assert_eq!(root_from(&d.join("upgrade_").join("programs")), d);
        assert_eq!(root_from(&d.join("upgrade_").join("PROGRAMS")), d, "FAT does not keep case");
        assert_eq!(root_from(&d.join("elsewhere").join("programs")), d.join("elsewhere").join("programs"), "only the kit's own folder");
        assert_eq!(root_from(&d.join("upgrade_")), d.join("upgrade_"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_what_is_there_is_hidden_and_never_the_two_that_show() {
        let d = bench("hide", &["UPGRADE.exe", "upgrade_/programs/upgrade-scan.exe", "EFI/BOOT/BOOTX64.EFI", "casper/vmlinuz", "SHA256SUMS", "autoinstall.yaml"]);
        let names: Vec<String> = to_hide(&d).iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, ["EFI", "casper", "autoinstall.yaml", "SHA256SUMS"]);
        assert!(hide(&d).is_empty());
        assert!(strays(&d).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_that_is_not_a_kit_is_left_alone() {
        let d = bench("notkit", &["EFI/", "boot/", "machine-capture.json"]);
        assert!(!is_kit(&d) && hide(&d).is_empty());
        write(&d.join("machine-capture.json"), "{}").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("machine-capture.json")).unwrap(), "{}");
        std::fs::write(d.join("UPGRADE.exe"), b"x").unwrap();
        std::fs::create_dir_all(d.join("upgrade_")).unwrap();
        assert!(is_kit(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_the_layout_has_no_place_for_is_named() {
        let d = bench("strays", &["UPGRADE.exe", "upgrade_/", "EFI/", "UPGRADE.cmd", "upgrade-scan.exe", "README-STICK.txt"]);
        assert_eq!(strays(&d), ["README-STICK.txt", "UPGRADE.cmd", "upgrade-scan.exe"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// make-kit.sh's step 7: `UPGRADE_KIT_ROOT` is the folder it just built.
    #[test]
    #[ignore]
    fn the_built_kit_keeps_to_the_layout() {
        let root = PathBuf::from(std::env::var("UPGRADE_KIT_ROOT").expect("UPGRADE_KIT_ROOT names the built kit"));
        assert!(is_kit(&root), "{} holds no {WINDOW} and {FOLDER}", root.display());
        assert_eq!(strays(&root), Vec::<String>::new(), "at the root with no place in the layout");
        let dir = under(&root, PROGRAMS_DIR);
        let mut there: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        there.sort();
        let mut want: Vec<String> = PROGRAMS.iter().map(|p| p.to_string()).collect();
        want.sort();
        assert_eq!(there, want, "in {}", dir.display());
        assert!(under(&root, TOOLS_DIR).is_dir());
    }

    #[test]
    fn no_name_is_both_shown_and_hidden() {
        for v in ROOT_VISIBLE {
            assert!(!ROOT_HIDDEN.iter().any(|h| h.eq_ignore_ascii_case(v)));
        }
        assert!(PROGRAMS_DIR.starts_with(FOLDER) && TOOLS_DIR.starts_with(FOLDER));
    }

    #[test]
    fn a_kit_path_is_joined_for_this_os() {
        assert_eq!(under(Path::new("r"), ".\\upgrade_\\programs\\x.exe"), Path::new("r").join("upgrade_").join("programs").join("x.exe"));
        assert_eq!(under(Path::new("r"), "./EFI/BOOT/grub.cfg"), Path::new("r").join("EFI").join("BOOT").join("grub.cfg"));
    }
}
