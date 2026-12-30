//! "Go back to Windows" (architecture.md, "The way back to Windows"): the
//! same window program, opened from the app menu with `--go-back`. Like the
//! summary window it decides nothing and has no words of its own: the core
//! (`settle-in go-back screen`) gives the words, `sticks` lists the sticks
//! with every refusal, and the one write runs as `pkexec settle-in go-back
//! walkaway prepare`, which checks everything again as root. (The guided
//! stick, `go-back check` and `write`, left with roadmap item 20.)
//!
//! Decided 2026-09-29 (the owner): the way back is 100% managed (RISKS R33).
//! The pages are now: the cost, what happens (both drives by name), the stick,
//! the typed sentence, then `pkexec settle-in go-back walkaway prepare`, which
//! downloads Windows from Microsoft's catalog, writes the stick and sets a
//! one-time start from it. Then "Restart now", the commit line: no countdown
//! after it (decided 2026-11-02, the owner); the gate still refuses before it erases.

use eframe::egui;
use serde_json::{Value, json};
use std::io::BufRead;
use std::process::{Command, Stdio};
use std::sync::mpsc;

fn core() -> String {
    crate::core()
}

fn json_of(args: &[&str]) -> Option<Value> {
    let o = Command::new(core()).args(args).output().ok()?;
    serde_json::from_slice(&o.stdout).ok()
}

enum Page {
    Intro,
    /// Windows was kept: the way back is the rollback (decided 2026-10-12, the owner)
    KeptIntro,
    KeptWord,
    KeptDone,
    What,
    Stick,
    Consent,
    Preparing,
    Ready,
    Undone,
    Failed(Value),
}

/// A long job in a thread: its stderr progress lines and its final JSON.
struct Job {
    rx: mpsc::Receiver<Value>,
    /// None while the current step has said no percentage (shown as working, not frozen)
    progress: Option<f32>,
    step: String,
    since: std::time::Instant,
}

fn spawn(ctx: &egui::Context, prog: &str, args: Vec<String>) -> Job {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    let prog = prog.to_string();
    std::thread::spawn(move || {
        let child = Command::new(&prog).args(&args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(json!({ "done": { "result": "stopped", "why": e.to_string(), "stick_changed": false } }));
                ctx.request_repaint();
                return;
            }
        };
        if let Some(err) = child.stderr.take() {
            for l in std::io::BufReader::new(err).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                    let _ = tx.send(json!({ "line": v }));
                    ctx.request_repaint();
                }
            }
        }
        let out = child.wait_with_output();
        let v = match out {
            Ok(o) => serde_json::from_slice::<Value>(&o.stdout).unwrap_or_else(|_| {
                json!({ "result": "stopped", "stick_changed": false,
                    "why": if o.status.code() == Some(126) { "the password was not given".to_string() } else { "the program gave no answer".to_string() } })
            }),
            Err(e) => json!({ "result": "stopped", "why": e.to_string(), "stick_changed": false }),
        };
        let _ = tx.send(json!({ "done": v }));
        ctx.request_repaint();
    });
    Job { rx, progress: None, step: String::new(), since: std::time::Instant::now() }
}

pub struct GoBack {
    screen: Value,
    plan: Value,
    page: Page,
    sentence: String,
    sticks: Vec<Value>,
    sticks_at: Option<std::time::Instant>,
    stick: Option<usize>,
    typed: String,
    job: Option<Job>,
    charger: crate::Charger,
}

impl GoBack {
    pub fn new(screen: Value) -> Self {
        let kept = screen["kept"] == json!(true);
        // a kept Windows needs no erase plan; asking for one would only list drives to erase
        let plan = if kept { json!({}) } else { json_of(&["go-back", "walkaway", "plan"]).unwrap_or(json!({})) };
        GoBack {
            screen,
            plan,
            page: if kept { Page::KeptIntro } else { Page::Intro },
            sentence: String::new(),
            sticks: Vec::new(),
            sticks_at: None,
            stick: None,
            typed: String::new(),
            job: None,
            charger: crate::Charger::new(),
        }
    }

    /// The kept-Windows words (`settle-in rollback`'s, carried on the screen).
    fn kw(&self, p: &str) -> String {
        self.screen.pointer(&format!("/words/{}", p)).and_then(Value::as_str).unwrap_or("").to_string()
    }

    fn kept_lines(&self, ui: &mut egui::Ui, p: &str) {
        for l in self.screen.pointer(&format!("/words/{}", p)).and_then(Value::as_array).cloned().unwrap_or_default() {
            ui.label(l.as_str().unwrap_or(""));
        }
    }

    fn w(&self, p: &str) -> String {
        self.plan.pointer(&format!("/words/{}", p)).and_then(Value::as_str).unwrap_or("").to_string()
    }

    fn lines(&self, ui: &mut egui::Ui, p: &str) {
        for l in self.plan.pointer(&format!("/words/{}", p)).and_then(Value::as_array).cloned().unwrap_or_default() {
            ui.label(l.as_str().unwrap_or(""));
        }
    }

    fn drives_ok(&self) -> bool {
        self.plan["drives"].as_array().map(|a| !a.is_empty()).unwrap_or(false)
    }

    fn refresh_sticks(&mut self) {
        // Windows 11's files take about 7 GB on the stick: 16 GB sticks (the words say so)
        let min = 14_000_000_000u64.to_string();
        self.sticks = json_of(&["go-back", "sticks", "--min-bytes", &min]).and_then(|v| v.as_array().cloned()).unwrap_or_default();
        self.sticks_at = Some(std::time::Instant::now());
        // a pick that is no longer offered is dropped (unplugged, or it changed)
        if let Some(i) = self.stick
            && self.sticks.get(i).map(|s| s["offered"] != json!(true)).unwrap_or(true)
        {
            self.stick = None;
            self.typed.clear();
        }
    }

    pub fn ui(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) -> bool {
        // a running job: take what it said
        let mut finished = None;
        if let Some(job) = &mut self.job {
            while let Ok(m) = job.rx.try_recv() {
                if let Some(l) = m.get("line") {
                    // a step that starts (or a new step) clears the old percentage
                    if let Some(s) = l["step"].as_str()
                        && (l["start"] == json!(true) || s != job.step)
                        && l.get("progress").is_none()
                    {
                        if l["start"] == json!(true) || s != job.step {
                            job.step = s.to_string();
                            job.progress = None;
                            job.since = std::time::Instant::now();
                        }
                    }
                    if let (Some(d), Some(t)) = (l["progress"].as_u64(), l["total"].as_u64())
                        && t > 0
                    {
                        job.progress = Some(d as f32 / t as f32);
                    }
                }
                if let Some(d) = m.get("done") {
                    finished = Some(d.clone());
                }
            }
        }
        if let Some(d) = finished {
            self.job = None;
            self.page = match (&self.page, d["result"].as_str()) {
                (Page::Preparing, Some("ready")) => Page::Ready,
                (Page::Ready, Some("undone")) => Page::Undone,
                (Page::KeptWord, Some("done")) => Page::KeptDone,
                _ => Page::Failed(d),
            };
        }
        let busy = self.job.is_some();
        let mut close = false;
        ui.heading(self.screen["title"].as_str().unwrap_or("Go back to Windows"));
        // every step before the last click waits for the charger (decided 2026-12-12, the owner)
        let charged = if matches!(self.page, Page::Intro | Page::KeptIntro | Page::KeptWord | Page::What | Page::Stick | Page::Consent | Page::Ready) {
            let w = self.screen["charger"].as_str().unwrap_or("").to_string();
            self.charger.ok(ctx, ui, &w)
        } else {
            true
        };
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
            match &self.page {
                Page::Intro => {
                    // the cost first; the guided download step is not part of the managed way
                    for sec in self.screen["sections"].as_array().cloned().unwrap_or_default() {
                        if sec.get("link").is_some() {
                            continue;
                        }
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new(sec["heading"].as_str().unwrap_or("")).strong().size(17.0));
                        for l in sec["lines"].as_array().cloned().unwrap_or_default() {
                            ui.label(l.as_str().unwrap_or(""));
                        }
                    }
                }
                Page::KeptIntro => {
                    for sec in self.screen["sections"].as_array().cloned().unwrap_or_default() {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new(sec["heading"].as_str().unwrap_or("")).strong().size(17.0));
                        for l in sec["lines"].as_array().cloned().unwrap_or_default() {
                            ui.label(l.as_str().unwrap_or(""));
                        }
                    }
                }
                Page::KeptWord => {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(self.kw("word/heading")).strong().size(17.0));
                    self.kept_lines(ui, "intro/lines");
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(self.kw("word/prompt")).strong());
                    ui.add_enabled(!busy, egui::TextEdit::singleline(&mut self.typed));
                    if busy {
                        ui.add(egui::ProgressBar::new(0.0).animate(true));
                        ctx.request_repaint_after(std::time::Duration::from_millis(500));
                    }
                }
                Page::KeptDone => {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(self.kw("done/heading")).strong().size(17.0));
                    self.kept_lines(ui, "done/lines");
                    ui.add_space(8.0);
                    if ui.add(egui::Button::new(egui::RichText::new(self.kw("done/restart")).strong())).clicked() {
                        let _ = Command::new("systemctl").arg("reboot").spawn();
                    }
                }
                Page::What => {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(self.w("what/heading")).strong().size(17.0));
                    self.lines(ui, "what/lines");
                    for d in self.plan.pointer("/words/what/drives").and_then(Value::as_array).cloned().unwrap_or_default() {
                        ui.label(egui::RichText::new(format!("    {}", d.as_str().unwrap_or(""))).strong());
                    }
                    ui.label(self.w("what/after"));
                }
                Page::Stick => {
                    if self.sticks_at.map(|t| t.elapsed().as_secs() >= 2).unwrap_or(true) {
                        self.refresh_sticks();
                    }
                    ctx.request_repaint_after(std::time::Duration::from_secs(2));
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(self.w("stick/heading")).strong().size(17.0));
                    self.lines(ui, "stick/lines");
                    ui.add_space(6.0);
                    let offered: Vec<usize> = (0..self.sticks.len()).filter(|i| self.sticks[*i]["offered"] == json!(true)).collect();
                    if offered.is_empty() {
                        ui.label(self.screen.pointer("/wizard/stick/none").and_then(Value::as_str).unwrap_or(""));
                    }
                    for i in offered {
                        let s = self.sticks[i]["shown_as"].as_str().unwrap_or("").to_string();
                        if ui.add(egui::RadioButton::new(self.stick == Some(i), s)).clicked() {
                            self.stick = Some(i);
                            self.typed.clear();
                        }
                        // the upgrade_ stick, offered only after an erase: what is lost is said beside it
                        if let Some(note) = self.sticks[i]["note"].as_str() {
                            ui.label(format!("    ({note})"));
                        }
                    }
                    let refused: Vec<Value> = self.sticks.iter().filter(|s| s["offered"] != json!(true)).cloned().collect();
                    if !refused.is_empty() {
                        egui::CollapsingHeader::new(self.screen.pointer("/wizard/stick/refused_heading").and_then(Value::as_str).unwrap_or("Not offered:")).show(ui, |ui| {
                            for r in refused {
                                ui.label(format!(
                                    "{}: {}",
                                    r["shown_as"].as_str().unwrap_or(""),
                                    r["refused_because"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>().join("; ")
                                ));
                            }
                        });
                    }
                    if let Some(i) = self.stick {
                        let word = self.sticks[i]["confirm_word"].as_str().unwrap_or("").to_string();
                        ui.add_space(8.0);
                        ui.label(format!("{}  {}", self.screen.pointer("/wizard/stick/type_prompt").and_then(Value::as_str).unwrap_or(""), word));
                        ui.add(egui::TextEdit::singleline(&mut self.typed));
                    }
                }
                Page::Consent => {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(self.w("consent/heading")).strong().size(17.0));
                    self.lines(ui, "consent/lines");
                    ui.label(egui::RichText::new(self.w("consent/sentence")).strong());
                    ui.add(egui::TextEdit::multiline(&mut self.sentence).desired_rows(2));
                    ui.label(egui::RichText::new(self.w("consent/note")).weak());
                }
                Page::Preparing => {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(self.w("preparing/heading")).strong().size(17.0));
                    if let Some(j) = &self.job {
                        let name = self.plan.pointer(&format!("/words/preparing/steps/{}", j.step)).and_then(Value::as_str).unwrap_or(&j.step).to_string();
                        ui.label(name);
                        match j.progress {
                            Some(p) => {
                                ui.add(egui::ProgressBar::new(p).show_percentage());
                            }
                            None => {
                                ui.add(egui::ProgressBar::new(0.0).animate(true));
                                let s = j.since.elapsed().as_secs();
                                ui.label(format!("{} {}:{:02}", self.w("preparing/working"), s / 60, s % 60));
                            }
                        }
                        ctx.request_repaint_after(std::time::Duration::from_millis(500));
                    }
                }
                Page::Ready => {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(self.w("ready/heading")).strong().size(17.0));
                    self.lines(ui, "ready/lines");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(charged && !busy, egui::Button::new(egui::RichText::new(self.w("ready/restart")).strong())).clicked() {
                            let _ = Command::new("systemctl").arg("reboot").spawn();
                        }
                        if ui.add_enabled(!busy, egui::Button::new(self.w("ready/undo"))).clicked() {
                            self.job = Some(spawn(ctx, "pkexec", vec![core(), "go-back".into(), "walkaway".into(), "undo".into()]));
                        }
                    });
                }
                Page::Undone => {
                    ui.add_space(10.0);
                    ui.label(self.w("ready/undone"));
                }
                Page::Failed(d) => {
                    ui.add_space(10.0);
                    if self.screen["kept"] == json!(true) {
                        // the rollback's refusals come as a list; a failure names what was done before it stopped
                        let why = match &d["why"] {
                            Value::Array(a) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "),
                            v => v.as_str().unwrap_or("").to_string(),
                        };
                        let lead = if d["result"] == "refused" { self.kw("refused") } else { self.kw("failed") };
                        ui.label(format!("{}{}", lead, why));
                    } else {
                        ui.label(format!("{}{}", self.w("failed"), d["why"].as_str().unwrap_or("")));
                        if d["computer_changed"] != json!(true) {
                            ui.label(self.w("failed_unchanged"));
                        }
                    }
                }
            }
        });
        ui.add_space(12.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let closable = !busy && !matches!(self.page, Page::Preparing | Page::KeptDone);
            if ui.add_enabled(closable, egui::Button::new(self.screen["close"].as_str().unwrap_or("Close"))).clicked() {
                close = true;
            }
            let next = self.screen["next_plain"].as_str().unwrap_or("Next");
            match self.page {
                Page::Intro if self.drives_ok() => {
                    if ui.add_enabled(charged, egui::Button::new(next)).clicked() {
                        self.page = Page::What;
                    }
                }
                Page::KeptIntro => {
                    if ui.add_enabled(charged, egui::Button::new(next)).clicked() {
                        self.page = Page::KeptWord;
                        self.typed.clear();
                    }
                }
                Page::KeptWord => {
                    if ui.add_enabled(charged && !busy && self.typed.trim() == "WINDOWS", egui::Button::new(self.kw("word/button"))).clicked() {
                        self.job = Some(spawn(ctx, "pkexec", vec![core(), "rollback".into()]));
                    }
                }
                Page::What => {
                    if ui.add_enabled(charged, egui::Button::new(next)).clicked() {
                        self.page = Page::Stick;
                        self.refresh_sticks();
                    }
                }
                Page::Stick => {
                    let word = self.stick.and_then(|i| self.sticks.get(i)).and_then(|s| s["confirm_word"].as_str()).unwrap_or("").to_string();
                    if ui.add_enabled(charged && !word.is_empty() && self.typed.trim() == word, egui::Button::new(next)).clicked() {
                        self.page = Page::Consent;
                    }
                }
                Page::Consent => {
                    let exact = self.sentence.trim() == self.w("consent/sentence");
                    if ui.add_enabled(charged && exact, egui::Button::new(self.w("consent/button"))).clicked() {
                        let s = self.stick.and_then(|i| self.sticks.get(i)).cloned().unwrap_or(json!({}));
                        let account = std::env::var("USER").unwrap_or_default();
                        self.job = Some(spawn(
                            ctx,
                            "pkexec",
                            vec![
                                core(),
                                "go-back".into(),
                                "walkaway".into(),
                                "prepare".into(),
                                "--sentence".into(),
                                self.sentence.trim().to_string(),
                                "--account".into(),
                                account,
                                "--serial".into(),
                                s["serial"].as_str().unwrap_or("").into(),
                                "--size".into(),
                                s["size_bytes"].to_string(),
                                "--typed".into(),
                                self.typed.trim().to_string(),
                                "--language".into(),
                                self.plan["language"].as_str().unwrap_or("en-us").into(),
                            ],
                        ));
                        self.page = Page::Preparing;
                    }
                }
                _ => {}
            }
        });
        close
    }
}
