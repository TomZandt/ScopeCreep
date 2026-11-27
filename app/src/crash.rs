//! The Crash report and the quiet strip after a crash (#278, spec #264, ADR 0054). A panic hook writes a Crash
//! report (the Diagnostics and the backtrace, redacted through the Report seam) to `crashes/` in the data folder,
//! keeping the last few. At the next launch [`take_unseen`] hands over the newest one that has not been offered
//! yet, and the app shows [`CrashStrip`]: one line with Report and Dismiss, never a modal. It is offered once per
//! crash (like a note pinned to the door once: taking it down is the same whether it was read or not), so Dismiss
//! only closes it for this session. Hard native crashes are #265.
use crate::build_info::Build;
use crate::components::*;
use crate::report::{self, Input, Machine};
use crate::style;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How many Crash reports are kept.
pub const KEEP: usize = 5;
const FOLDER: &str = "crashes";
const SHOWN: &str = "shown";
const HEADING: &str = "## Backtrace\n\n```\n";

/// A Crash report that has not been offered before: what Report fills the preview with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crash {
    /// The backtrace, already redacted.
    pub backtrace: String,
}

/// Write the Crash report for a panic into `dir`: the Diagnostics, the problems in `log` and `backtrace`, all
/// redacted. Keeps the last [`KEEP`].
pub fn write(
    dir: &Path,
    build: &Build,
    machine: &Machine,
    log: &str,
    backtrace: &str,
) -> io::Result<PathBuf> {
    let folder = dir.join(FOLDER);
    std::fs::create_dir_all(&folder)?;
    let text = report::report_with_backtrace(
        &Input {
            build,
            machine,
            log,
            sentence: "",
        },
        backtrace,
    )
    .text;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = folder.join(format!("crash-{stamp:040}.md"));
    std::fs::write(&path, text)?;
    prune(&folder);
    Ok(path)
}

/// The crash report files in `folder`, oldest first.
fn reports(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    found.sort();
    found
}

fn marker(report: &Path) -> PathBuf {
    report.with_extension(SHOWN)
}

fn prune(folder: &Path) {
    let all = reports(folder);
    for old in all.iter().take(all.len().saturating_sub(KEEP)) {
        let _ = std::fs::remove_file(old);
        let _ = std::fs::remove_file(marker(old));
    }
}

/// The newest Crash report not offered before, marked as offered so the next launch does not show it again.
/// None when there is no crash to report.
pub fn take_unseen(dir: &Path) -> Option<Crash> {
    let newest = reports(&dir.join(FOLDER)).pop()?;
    if marker(&newest).exists() {
        return None;
    }
    let text = std::fs::read_to_string(&newest).ok()?;
    std::fs::write(marker(&newest), "").ok()?;
    let backtrace = text
        .split_once(HEADING)?
        .1
        .trim_end()
        .trim_end_matches("```")
        .trim_end()
        .to_string();
    Some(Crash { backtrace })
}

static MACHINE: Mutex<Option<Machine>> = Mutex::new(None);

/// Tell the panic hook what this machine is once the GPU is known, so a Crash report carries the whole table.
pub fn set_machine(machine: Machine) {
    if let Ok(mut slot) = MACHINE.lock() {
        *slot = Some(machine);
    }
}

fn env(names: &[&str]) -> String {
    names
        .iter()
        .find_map(|n| std::env::var(n).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default()
}

/// What is known of the machine before the GPU is (a panic can come first).
fn early_machine() -> Machine {
    Machine {
        os: crate::platform::OS_NAME.to_string(),
        os_version: crate::platform::os_version(),
        cpu: crate::platform::cpu_name(),
        gpu: "unknown".to_string(),
        driver: "unknown".to_string(),
        backend: "unknown".to_string(),
        sender: "unknown".to_string(),
        extra: Vec::new(),
        home: env(&["HOME", "USERPROFILE"]),
        user: env(&["USER", "USERNAME", "LOGNAME"]),
    }
}

/// On every panic, write a Crash report into `root`'s `crashes` folder (after the log's hook has logged the panic, so the log is
/// current), then do what the hook did before.
pub fn install_hook(root: PathBuf, log_dir: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        let machine = MACHINE
            .lock()
            .ok()
            .and_then(|m| m.clone())
            .unwrap_or_else(early_machine);
        let log = crate::log::read(&log_dir);
        let _ = write(&root, &Build::current(), &machine, &log, &trace);
    }));
}

/// What a click on the strip lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripHit {
    /// Open the Report a problem preview with the backtrace.
    Report,
    Dismiss,
    /// On the strip but on nothing.
    Inside,
}

/// Where the strip's parts are in a Window (device pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct StripLayout {
    pub area: [f32; 4],
    pub message: [f32; 4],
    pub report: [f32; 4],
    pub dismiss: [f32; 4],
}

/// The quiet strip: one line along the foot of the Window, over the Panels, taking only its own clicks.
#[derive(Clone, Debug)]
pub struct CrashStrip {
    pub crash: Crash,
}

const MESSAGE: &str = "ScopeCreep closed unexpectedly last time.";

impl CrashStrip {
    pub fn new(crash: Crash) -> CrashStrip {
        CrashStrip { crash }
    }

    fn buttons() -> [Chip; 2] {
        [Chip::new("Report"), Chip::new("Dismiss")]
    }

    pub fn layout(&self, window: [f32; 2], scale: f32) -> StripLayout {
        let pad = style::SPACE_CRASH_PAD * scale;
        let gap = style::SPACE_CRASH_GAP * scale;
        let chip_h = style::SPACE_CHIP_HEIGHT * scale;
        let height = chip_h + 2.0 * pad;
        let area = [0.0, (window[1] - height).max(0.0), window[0], height];
        let chips = Self::buttons();
        let row_width = chip_row_width(&chips, scale);
        let at = [area[0] + area[2] - pad - row_width, area[1] + pad];
        let rects = chip_row(&chips, at, scale);
        StripLayout {
            area,
            message: [
                area[0] + gap,
                area[1] + pad,
                (at[0] - gap - area[0] - gap).max(0.0),
                chip_h,
            ],
            report: rects[0],
            dismiss: rects[1],
        }
    }

    /// What a click at `point` lands on; None off the strip, so the Window behind it takes the click.
    pub fn hit(&self, window: [f32; 2], point: [f32; 2], scale: f32) -> Option<StripHit> {
        let l = self.layout(window, scale);
        if !contains(l.area, point) {
            None
        } else if contains(l.report, point) {
            Some(StripHit::Report)
        } else if contains(l.dismiss, point) {
            Some(StripHit::Dismiss)
        } else {
            Some(StripHit::Inside)
        }
    }

    pub fn draw(&self, window: [f32; 2], cursor: [f32; 2], scale: f32) -> Vec<Prim> {
        let l = self.layout(window, scale);
        let mut prims: Vec<Prim> =
            framed(l.area, style::LINE_BORDER, style::SURFACE_MENU, scale).into();
        prims.push(text(
            MESSAGE,
            l.message,
            Face::Label,
            style::TEXT_PRIMARY,
            Align::Left,
        ));
        for (chip, r) in Self::buttons().iter().zip([l.report, l.dismiss]) {
            let state = if contains(r, cursor) {
                State::Hover
            } else {
                State::Normal
            };
            prims.extend(chip.draw([r[0], r[1]], false, state, scale));
        }
        prims
    }
}
