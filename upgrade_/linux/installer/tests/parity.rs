//! The installer's two steps against verify.sh 0.6.0 and outcome.sh 0.6.1
//! (RISKS R32; VALIDATION V13, V1, V2, V9, R21). `cases.json` is the
//! faked machines (by `make-cases.py`); `golden.json` is what the scripts
//! did for each, recorded once by `record.sh` through the sandbox
//! (`sandbox.py`), frozen. Recorded again once from the program's own
//! output for 0.1.2 (2026-10-17, R38: the console moved from tty6 to tty9,
//! and two cases where another program holds it), reviewed as a diff: only
//! the console's path, one new log line and the new cases moved. Recorded
//! again from the program for 0.1.3 (2026-10-17: the kickstart's chroot
//! %post moved into `outcome`, post.rs), reviewed as a diff: the 31 verify
//! cases unchanged, no old case's outcome.json moved, the outcome cases
//! gained the post step's tool calls, files and log lines, and six new
//! cases (keep-Windows and erase, console and desktop). Recorded again
//! from the program for 0.2.0 (2026-11-02: the erase countdown removed,
//! the owner's decision that the window's last click is the commit line),
//! reviewed as a diff: six countdown cases gone (52 to 46), the erase cases
//! without the countdown's screens, tool calls and lines, `commit.json`
//! in place of `countdown.json`, no keep-Windows case moved. Recorded again
//! from the program for 0.3.0 (2026-11-07: the BitLocker recovery key
//! copied into the handoff folder for settle-in's pull), reviewed as a
//! diff: no case moved but for the version and the one new log line, and
//! two new cases (the key copied root-only and left on the stick; an erase
//! job's key not copied); then once more for the pull's app-menu entry,
//! reviewed as a diff: installed in the 14 keep-Windows cases whose
//! settle-in installs (one file, one restorecon call, one log line), in
//! none of the other 7, and the fixture kit's SHA256SUMS naming it. The
//! version line moved once more for 0.4.0 (2026-11-20: reclaim's start on
//! an Ubuntu stick, a step no case here reaches): 42 lines, each only
//! `upgrade-installer 0.3.0` to `0.4.0`, and this test then passed. And
//! for 0.5.0 (2026-11-25: Ubuntu's early check turns the installer's
//! drivers on for an NVIDIA card the stick carries a driver for, R47, a
//! step no case here reaches): the same lines, each only the version.
//! Recorded again from the program for 0.6.0 (2026-12-13), on GitHub's
//! Linux machine, after the sandbox got its own /sys and /dev: until then
//! the golden had passed only on WSL (the host's /dev/sda stood in for the
//! faked disk, and with no /sys/class/graphics on the host the faked
//! screen size was never seen). Reviewed as a diff: 92 lines, 42 of them
//! only `upgrade-installer 0.5.0` to `0.6.0` (0.5.1 and 0.6.0 moved no
//! case) and 50 the two fb0 files of 25 cases, empty to `1920,1080`.
//! This test runs the program through the same sandbox for every case and requires the same result: the exit code,
//! every line printed, every file left on the stick, in the installed
//! system and under /tmp, every tool called in order, every screen drawn
//! on the console, and the firmware's entries after.
//!
//! The sandbox needs a user and process namespace (`unshare -Urmpf
//! --mount-proc`) and python3; the
//! test fails plainly without them rather than passing by doing nothing.

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn cases() -> Vec<Value> {
    serde_json::from_str(include_str!("cases.json")).unwrap()
}

fn golden() -> Value {
    serde_json::from_str(include_str!("golden.json")).unwrap()
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}

/// The first place two values differ, as a path and both sides.
fn first_difference(a: &Value, b: &Value, path: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()).collect::<std::collections::BTreeSet<_>>() {
                match (x.get(k), y.get(k)) {
                    (Some(p), Some(q)) => {
                        if let Some(d) = first_difference(p, q, &format!("{path}/{k}")) {
                            return Some(d);
                        }
                    }
                    (p, q) => return Some(format!("{path}/{k}: got {} want {}", p.map_or("(absent)".into(), short), q.map_or("(absent)".into(), short))),
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) => {
            for i in 0..x.len().max(y.len()) {
                match (x.get(i), y.get(i)) {
                    (Some(p), Some(q)) => {
                        if let Some(d) = first_difference(p, q, &format!("{path}[{i}]")) {
                            return Some(d);
                        }
                    }
                    (p, q) => return Some(format!("{path}[{i}]: got {} want {}", p.map_or("(absent)".into(), short), q.map_or("(absent)".into(), short))),
                }
            }
            None
        }
        _ => {
            if same(a, b) {
                None
            } else {
                Some(format!("{path}: got {} want {}", short(a), short(b)))
            }
        }
    }
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 400 { format!("{}...", &s[..400]) } else { s }
}

#[test]
fn every_case_does_what_the_scripts_did() {
    let probe = Command::new("unshare").args(["-Urmpf", "--mount-proc", "true"]).output();
    assert!(probe.map(|o| o.status.success()).unwrap_or(false), "this test needs a user namespace (unshare -Urmpf --mount-proc) and python3; the sandbox cannot run here");
    let bin = env!("CARGO_BIN_EXE_upgrade-installer");
    let out_root = here().join("target").join("sandbox").join("parity");
    let g = golden();
    let mut failed = Vec::new();
    let mut n = 0;
    for (i, case) in cases().iter().enumerate() {
        n += 1;
        let name = case["name"].as_str().unwrap();
        let mode = case["mode"].as_str().unwrap();
        let out = out_root.join(format!("case-{:02}", i + 1));
        let mut cmd = Command::new("python3");
        cmd.arg(here().join("tests/sandbox.py")).arg(here().join("tests/cases.json")).arg(name).arg(bin).arg(mode).arg("JOB");
        if mode == "verify" {
            cmd.arg("LABEL");
        }
        cmd.arg("--out").arg(&out);
        let r = cmd.output().expect("python3 runs");
        assert!(r.status.success(), "the sandbox failed on {name}:\n{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
        let mut got: Value = serde_json::from_str(&std::fs::read_to_string(out.join("result.json")).unwrap()).unwrap();
        got.as_object_mut().unwrap().remove("sandbox_stderr");
        let want = &g[name];
        assert!(!want.is_null(), "no golden for {name}");
        if let Some(d) = first_difference(&got, want, "") {
            failed.push(format!("{name}\n    {d}"));
        }
    }
    assert!(n >= 40, "the cases file lost cases");
    assert!(failed.is_empty(), "{} of {n} cases differ from the scripts:\n  {}", failed.len(), failed.join("\n  "));
}
