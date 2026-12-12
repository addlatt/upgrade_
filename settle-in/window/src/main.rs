//! settle-in's window (decided 2026-09-27, the owner: egui). It opens once,
//! at the person's first sign-in (/etc/xdg/autostart), and shows what the
//! first startup did. It decides nothing and holds no words of its own: it
//! draws the sections `settle-in summary` gives it (the owner's approved
//! text lives there), and its one button runs
//! `pkexec settle-in remove-old-boot-entry`, which asks for the person's
//! password and re-checks everything as root before it touches the firmware.
//!
//! This is a separate program from the static core because a static
//! program cannot load the system's display libraries; it links them the
//! ordinary way (architecture.md, "It runs on any Linux").

mod goback;
mod pull;
mod reclaim;

use eframe::egui;
use serde_json::Value;
use std::process::Command;
use std::sync::mpsc;

/// The charger (decided 2026-12-12, the owner): converting, reclaiming and
/// going back to Windows need it. The rule is the core's (`settle-in`'s
/// power.rs): a battery is present and no charger is online. It is read here
/// every second, so a next button waits for the charger and goes on by
/// itself once it is in. The words come from the core.
pub struct Charger {
    at: Option<std::time::Instant>,
    on_battery: bool,
}

impl Charger {
    pub fn new() -> Self {
        Charger { at: None, on_battery: false }
    }

    /// True when the person may go on. Otherwise shows `words`, highlighted.
    pub fn ok(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, words: &str) -> bool {
        if self.at.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1)) {
            self.on_battery = on_battery("");
            self.at = Some(std::time::Instant::now());
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        if self.on_battery {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(words).strong().size(16.0).color(ui.visuals().warn_fg_color));
        }
        !self.on_battery
    }
}

/// The core's rule, on `root`'s `sys/class/power_supply` ("" on the computer).
pub fn on_battery(root: &str) -> bool {
    let read = |p: String| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    let Ok(rd) = std::fs::read_dir(format!("{}/sys/class/power_supply", root)) else { return false };
    let (mut battery, mut online) = (false, false);
    for e in rd.flatten() {
        let d = e.path().to_string_lossy().to_string();
        match read(format!("{}/type", d)).as_deref() {
            Some("Battery") => battery = true,
            Some("Mains") | Some("USB") => online |= read(format!("{}/online", d)).as_deref() == Some("1"),
            _ => {}
        }
    }
    battery && !online
}

pub fn core() -> String {
    std::env::var("SETTLE_IN_BIN").unwrap_or_else(|_| "/usr/local/libexec/upgrade_/settle-in".to_string())
}

fn marker() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/state")))
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));
    base.join("upgrade_/settle-in-shown") // one mark for the window and the console: shown once per person
}

/// A login screen's own session, not a person's: the greeter's session class,
/// or a system account (below UID_MIN, 1000 on Fedora). Fedora 44's KDE login
/// screen runs /etc/xdg/autostart too, and the window opened over it before
/// anyone signed in (rig, 2026-10-03).
fn is_login_screen(session_class: Option<&str>, uid: u32) -> bool {
    session_class == Some("greeter") || uid < 1000
}

fn sections() -> Option<Value> {
    let out = Command::new(core()).arg("summary").output().ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

struct App {
    screen: Value,
    drawn: bool,
    shown_at: Option<std::time::Instant>,
    focus_logged: bool,
    running: Option<mpsc::Receiver<Value>>,
    last: Option<String>,
    /// The pull's own window, while it is open (the files, 2026-11-07).
    pull: Option<std::process::Child>,
}

impl App {
    fn press(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = Command::new("pkexec").arg(core()).arg("remove-old-boot-entry").output();
            let v = match r {
                Ok(o) => serde_json::from_slice::<Value>(&o.stdout)
                    .unwrap_or_else(|_| serde_json::json!({ "result": "failed", "why": if o.status.code() == Some(126) { "the password was not given".to_string() } else { String::from_utf8_lossy(&o.stderr).trim().to_string() } })),
                Err(e) => serde_json::json!({ "result": "failed", "why": e.to_string() }),
            };
            let _ = tx.send(v);
            ctx.request_repaint();
        });
        self.running = Some(rx);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // the evidence that the window reached the screen (not just that it was started):
        // one line in the journal on the first frame drawn (the rig's verdict reads it)
        if !self.drawn {
            self.drawn = true;
            self.shown_at = Some(std::time::Instant::now());
            eprintln!("settle-in-window: showing the summary");
            // ask to come first (the owner, 2026-09-27): the welcome apps open at the same
            // sign-in; a desktop may refuse, so the attention request is the fallback
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
        // whether the desktop honoured it, as evidence (the rig's capture reads it)
        if !self.focus_logged && self.shown_at.map(|t| t.elapsed().as_secs() >= 3).unwrap_or(false) {
            self.focus_logged = true;
            let focused = ctx.input(|i| i.viewport().focused).unwrap_or(false);
            eprintln!("settle-in-window: {}", if focused { "in front (the desktop gave it focus)" } else { "not given focus by the desktop" });
        }
        if !self.focus_logged {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        // when the pull's window closes, the files section shows what it did
        if let Some(c) = self.pull.as_mut() {
            if !matches!(c.try_wait(), Ok(None)) {
                self.pull = None;
                if let Some(s) = sections() {
                    self.screen = s;
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(1000));
            }
        }
        if let Some(rx) = &self.running
            && let Ok(v) = rx.try_recv() {
                self.running = None;
                // the line shown when the button did not work (approved 2026-09-27)
                self.last = match v["result"].as_str() {
                    Some("removed") | Some("nothing-to-remove") => None,
                    _ => Some(format!("Not removed: {}", v["why"].as_str().unwrap_or("it did not work"))),
                };
                if let Some(s) = sections() {
                    self.screen = s;
                }
            }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(self.screen["title"].as_str().unwrap_or(""));
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                for s in self.screen["sections"].as_array().cloned().unwrap_or_default() {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(s["heading"].as_str().unwrap_or("")).strong().size(17.0));
                    // a section with a table (the programs, roadmap item 28) is drawn as one; its lines are the console's
                    if s["table"].is_object() {
                        table(ui, &s["table"]);
                    } else {
                        for l in s["lines"].as_array().cloned().unwrap_or_default() {
                            ui.label(l.as_str().unwrap_or(""));
                        }
                    }
                    if let Some(b) = s["button"].as_str() {
                        ui.add_space(4.0);
                        let is_pull = s["action"] == "pull";
                        let busy = if is_pull { self.pull.is_some() } else { self.running.is_some() };
                        if ui.add_enabled(!busy, egui::Button::new(b)).clicked() {
                            if is_pull {
                                self.pull = std::env::current_exe().ok().and_then(|me| Command::new(me).arg("--pull").spawn().ok());
                            } else {
                                self.press(&ctx);
                            }
                        }
                        if busy {
                            ui.spinner();
                        }
                        ui.label(egui::RichText::new(s["button_note"].as_str().unwrap_or("")).weak());
                        if let Some(l) = self.last.as_ref().filter(|_| !is_pull) {
                            ui.label(l);
                        }
                    }
                }
            });
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if ui.button(self.screen["close"].as_str().unwrap_or("Close")).clicked() {
                    // marked shown only now, when the person closes it: a session that
                    // never drew the window must not lose it (rig run 2, 2026-09-27)
                    let m = marker();
                    if let Some(d) = m.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::write(&m, "shown\n");
                    eprintln!("settle-in-window: closed by the person");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

/// The programs as a table (the owner, 2026-12-06: each program's state at a
/// glance, a link where this Linux has a version). The words are the core's;
/// this only lays them out. A link opens in the person's own browser.
fn table(ui: &mut egui::Ui, t: &Value) {
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    ui.add_space(4.0);
    egui::Grid::new("programs-table").striped(true).num_columns(3).spacing([18.0, 8.0]).max_col_width(300.0).show(ui, |ui| {
        for c in t["columns"].as_array().cloned().unwrap_or_default() {
            ui.label(egui::RichText::new(s(&c)).strong());
        }
        ui.end_row();
        for r in t["rows"].as_array().cloned().unwrap_or_default() {
            ui.add(egui::Label::new(s(&r["program"])).wrap());
            let state = s(&r["state"]);
            let colour = if state.starts_with("Runs on") && !state.starts_with("Runs on Linux") {
                Some(egui::Color32::from_rgb(40, 140, 60))
            } else if state.contains("alternative required") {
                Some(egui::Color32::from_rgb(190, 110, 20))
            } else {
                None
            };
            ui.vertical(|ui| {
                let mut text = egui::RichText::new(state);
                if let Some(c) = colour {
                    text = text.color(c);
                }
                ui.add(egui::Label::new(text).wrap());
                let note = s(&r["note"]);
                if !note.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(note).weak().small()).wrap());
                }
            });
            let url = s(&r["link"]);
            if url.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(s(&r["plain"])).weak()).wrap());
            } else if ui.link(url.trim_start_matches("https://")).on_hover_text(&url).clicked() {
                let _ = Command::new("xdg-open").arg(&url).spawn();
            }
            ui.end_row();
        }
    });
    if t["fold"].is_object() {
        ui.add_space(6.0);
        egui::CollapsingHeader::new(s(&t["fold"]["title"])).id_salt("programs-unknown").show(ui, |ui| {
            for l in t["fold"]["lines"].as_array().cloned().unwrap_or_default() {
                ui.label(egui::RichText::new(s(&l)).weak());
            }
        });
    }
    for n in t["notes"].as_array().cloned().unwrap_or_default() {
        ui.label(egui::RichText::new(s(&n)).weak());
    }
}

/// "Go back to Windows", from the app menu: its own window, any number of times.
struct GoBackApp(goback::GoBack);

impl eframe::App for GoBackApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            if self.0.ui(&ctx, ui) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }
}

fn go_back() {
    let screen = match Command::new(core()).args(["go-back", "screen"]).output() {
        Ok(o) if o.status.success() => serde_json::from_slice::<Value>(&o.stdout).ok(),
        _ => None,
    };
    let Some(screen) = screen else {
        eprintln!("settle-in-window: the go-back screen could not be read from {}", core());
        std::process::exit(1);
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Go back to Windows").with_inner_size([620.0, 680.0]),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("Go back to Windows", opts, Box::new(|_cc| Ok(Box::new(GoBackApp(goback::GoBack::new(screen)))))) {
        eprintln!("settle-in-window: could not open the window: {}", e);
        std::process::exit(1);
    }
}

/// "Bring my files from Windows" (the pull, 2026-11-07).
struct PullApp(Option<pull::Pull>);

impl eframe::App for PullApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = self.0.get_or_insert_with(|| pull::Pull::new(&ctx));
        egui::CentralPanel::default().show(ui, |ui| {
            if p.ui(&ctx, ui) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }
}

fn pull_window() {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Bring my files from Windows").with_inner_size([620.0, 560.0]),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("Bring my files from Windows", opts, Box::new(|_cc| Ok(Box::new(PullApp(None))))) {
        eprintln!("settle-in-window: could not open the window: {}", e);
        std::process::exit(1);
    }
}

/// "Free up Windows' space" (RISKS R41), from the app menu.
struct ReclaimApp(reclaim::Reclaim);

impl eframe::App for ReclaimApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            if self.0.ui(&ctx, ui) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }
}

fn reclaim_window() {
    let words = match Command::new(core()).args(["reclaim", "words"]).output() {
        Ok(o) if o.status.success() => serde_json::from_slice::<Value>(&o.stdout).ok(),
        _ => None,
    };
    let Some(words) = words else {
        eprintln!("settle-in-window: the reclaim words could not be read from {}", core());
        std::process::exit(1);
    };
    let title = words["title"].as_str().unwrap_or("Free up Windows' space").to_string();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(&title).with_inner_size([620.0, 620.0]),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(&title, opts, Box::new(|_cc| Ok(Box::new(ReclaimApp(reclaim::Reclaim::new(words)))))) {
        eprintln!("settle-in-window: could not open the window: {}", e);
        std::process::exit(1);
    }
}

fn main() {
    if std::env::args().any(|a| a == "--go-back") {
        return go_back();
    }
    if std::env::args().any(|a| a == "--reclaim") {
        return reclaim_window();
    }
    if std::env::args().any(|a| a == "--pull") {
        return pull_window();
    }
    let uid = std::fs::metadata("/proc/self").map(|m| std::os::unix::fs::MetadataExt::uid(&m)).unwrap_or(0);
    let class = std::env::var("XDG_SESSION_CLASS").ok();
    if is_login_screen(class.as_deref(), uid) {
        eprintln!("settle-in-window: a login screen's session (class {:?}, uid {}); not opening", class, uid);
        return;
    }
    // once per person: after it has been shown, a later sign-in does not open it again
    let m = marker();
    if m.exists() {
        eprintln!("settle-in-window: already shown to this person; not opening");
        return;
    }
    let Some(screen) = sections() else {
        eprintln!("settle-in-window: no summary to show (not an upgrade_ install, or settle-in has not run)");
        return;
    };
    // a few seconds after the sign-in, so the desktop's own welcome app opens first
    // and this window, opening after it, is the newest (the owner, 2026-09-27)
    std::thread::sleep(std::time::Duration::from_secs(5));
    let title = screen["title"].as_str().unwrap_or("settle-in").to_string();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(&title).with_inner_size([560.0, 620.0]).with_active(true),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(&title, opts, Box::new(|_cc| Ok(Box::new(App { screen, drawn: false, shown_at: None, focus_logged: false, running: None, last: None, pull: None })))) {
        eprintln!("settle-in-window: could not open the window: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_charger_rule_is_the_cores() {
        // the same cases as settle-in's power.rs: the G16's supplies, then a charger in
        let r = std::env::temp_dir().join(format!("settle-in-window-power-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        let put = |n: &str, t: &str, o: Option<&str>| {
            let d = r.join("sys/class/power_supply").join(n);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("type"), format!("{}\n", t)).unwrap();
            if let Some(o) = o { std::fs::write(d.join("online"), format!("{}\n", o)).unwrap(); }
        };
        let root = r.to_string_lossy().to_string();
        put("ACAD", "Mains", Some("0"));
        assert!(!super::on_battery(&root), "no battery: a desktop");
        put("BAT1", "Battery", None);
        put("ucsi-source-psy-USBC000:001", "USB", Some("0"));
        assert!(super::on_battery(&root));
        put("ucsi-source-psy-USBC000:001", "USB", Some("1"));
        assert!(!super::on_battery(&root));
        let _ = std::fs::remove_dir_all(&r);
    }

    use super::is_login_screen;
    #[test]
    fn a_greeter_session_never_opens_the_window() {
        assert!(is_login_screen(Some("greeter"), 1000));
        assert!(is_login_screen(None, 977)); // a login manager's system account
        assert!(!is_login_screen(Some("user"), 1000));
        assert!(!is_login_screen(None, 1001));
    }
}
