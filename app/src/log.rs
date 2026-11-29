//! The app's log (#275, spec #264, ADR 0054): everything goes through `tracing`, whose lines land in a rolling
//! file of about 3 MB in the platform's data folder. It is always on and local only: nothing in it leaves the
//! machine unless the user sends a report, and the Report seam redacts that. Errors and warnings are marked in
//! the line (`ERROR`, `WARN`), so the Report seam can pull them out of the rest, and a panic is logged as an error.
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;

/// What the log may take on disk: the current file and the one before it, together.
pub const CAP_BYTES: u64 = 3 * 1024 * 1024;

const CURRENT: &str = "scopecreep.log";
const PREVIOUS: &str = "scopecreep.previous.log";

/// A file that keeps the newest lines within a cap. When the current file is full it becomes the previous one
/// (replacing the one before), like two notebooks where the full one is thrown out when the fresh one fills.
pub struct CappedFile {
    dir: PathBuf,
    /// What each of the two files may hold.
    each: u64,
    file: File,
    size: u64,
}

impl CappedFile {
    /// Open (creating the folder and the file) the log in `dir`, adding to what is there.
    pub fn open(dir: &Path, cap: u64) -> io::Result<CappedFile> {
        std::fs::create_dir_all(dir)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(CURRENT))?;
        let size = file.metadata()?.len();
        Ok(CappedFile {
            dir: dir.to_path_buf(),
            each: (cap / 2).max(1),
            file,
            size,
        })
    }

    fn roll(&mut self) -> io::Result<()> {
        self.file.flush()?;
        std::fs::rename(self.dir.join(CURRENT), self.dir.join(PREVIOUS))?;
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(CURRENT))?;
        self.size = 0;
        Ok(())
    }
}

impl Write for CappedFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.size > 0 && self.size + buf.len() as u64 > self.each {
            self.roll()?;
        }
        let n = self.file.write(buf)?;
        self.size += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// The text of the log in `dir`, oldest first (the previous file, then the current one). Empty when there is none.
pub fn read(dir: &Path) -> String {
    [PREVIOUS, CURRENT]
        .iter()
        .filter_map(|name| std::fs::read(dir.join(name)).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect()
}

/// The subscriber the app uses: every line to `file` (information and above), and warnings and errors to stderr
/// too when `to_stderr` is set, as the bare `eprintln` calls did.
pub fn subscriber(file: CappedFile, to_stderr: bool) -> impl Subscriber + Send + Sync {
    let to_file = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .with_filter(LevelFilter::INFO);
    let to_stderr = to_stderr.then(|| {
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .without_time()
            .with_writer(io::stderr)
            .with_filter(LevelFilter::WARN)
    });
    tracing_subscriber::registry().with(to_file).with(to_stderr)
}

/// A warning said once per distinct message: for a fault that repeats every frame, which would otherwise push
/// everything else out of the log.
pub fn warn_once(message: String) {
    static SAID: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
    let first = SAID
        .lock()
        .map(|mut said| {
            said.get_or_insert_with(Default::default)
                .insert(message.clone())
        })
        .unwrap_or(true);
    if first {
        tracing::warn!("{message}");
    }
}

/// Send the graphics device's uncaptured errors (validation, out of memory, device lost) to the log as errors.
pub fn watch_device(device: &wgpu::Device) {
    device.on_uncaptured_error(std::sync::Arc::new(|e| {
        tracing::error!("graphics error: {e}")
    }));
}

/// Turn the log on for this process: into `dir`, with warnings and errors on stderr too, and panics logged.
/// Returns whether the file could be opened; the app runs without a log if not.
pub fn init(dir: &Path) -> bool {
    let Ok(file) = CappedFile::open(dir, CAP_BYTES) else {
        return false;
    };
    if tracing::subscriber::set_global_default(subscriber(file, true)).is_err() {
        return false;
    }
    install_panic_hook();
    true
}

/// Log every panic as one `ERROR` line, then do what the hook did before (print it). A panic is the end of
/// something the user may want to report.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let said = info
            .to_string()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        tracing::error!("panic: {said}");
        previous(info);
    }));
}
