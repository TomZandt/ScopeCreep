//! The app on Linux.
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use winit::window::WindowAttributes;

/// What the primary shortcut modifier is called in a menu.
pub const PRIMARY_MODIFIER: &str = "Ctrl";

/// Whether the primary modifier is the Command key (a Mac) rather than Control.
pub const PRIMARY_IS_CMD: bool = false;

/// The system menu bar's app menu: none here, the app's menu bar is in its Window.
pub struct AppMenu;

/// Put the app menu in the system menu bar (a Mac has one): nothing to do here.
pub fn install_app_menu() -> Option<AppMenu> {
    None
}

/// The folder the app remembers its settings in: `$XDG_CONFIG_HOME/scopecreep`, else `~/.config/scopecreep`.
/// None with neither set.
pub fn settings_folder() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("scopecreep"))
}

/// The Python to run the Resolve helper under: Resolve's bundled one, which can import its scripting module
/// with no setup (Resolve 21.1+).
pub fn resolve_python() -> PathBuf {
    PathBuf::from("/opt/resolve/bin/ResolvePython")
}

/// Start the Resolve helper's process so it dies with the app, even when the app is killed, and holds nothing
/// the app opened.
pub fn spawn_tied_to_app(command: &mut Command) -> std::io::Result<Child> {
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        command.pre_exec(|| {
            // A helper stuck in a Resolve call must not outlive the app...
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            // ...nor hold anything the app inherited (found in testing: a lock file's descriptor). Marked
            // close-on-exec rather than closed, so the standard library's exec-error pipe still works.
            libc::close_range(3, u32::MAX, libc::CLOSE_RANGE_CLOEXEC as libc::c_int);
            Ok(())
        });
    }
    command.spawn()
}

/// Start the system's opener on `url`.
pub fn open_url(url: &str) -> std::io::Result<Child> {
    Command::new("xdg-open").arg(url).spawn()
}

/// Open a downloaded Installer. Linux never does (its Update opens the Release page): always an error.
pub fn open_installer(_path: &std::path::Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Linux updates from the Release page",
    ))
}

/// The window's platform attributes: the title-bar icon (X11) and the Wayland app id, so the desktop can match
/// the app launcher's entry (the icon there is the hicolor one the Installer puts in).
pub fn window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::wayland::WindowAttributesExtWayland;
    attributes
        .with_window_icon(super::window_icon())
        .with_name("scopecreep", "scopecreep")
}

/// The graphics backends wgpu may choose from: any. `WGPU_BACKEND` narrows them, for trying another.
pub fn graphics(mut descriptor: wgpu::InstanceDescriptor) -> wgpu::InstanceDescriptor {
    descriptor.backends = wgpu::Backends::all();
    descriptor
}

/// The operating system's family, as the Report's OS row says it.
pub const OS_NAME: &str = "Linux";

/// The distribution and version (`PRETTY_NAME` in os-release), or "unknown".
pub fn os_version() -> String {
    std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                .map(|v| v.trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

/// The processor's model name, or "unknown".
pub fn cpu_name() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split_once(':'))
                .map(|(_, name)| name.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

/// Put `text` on the clipboard, through the tool the session has: `wl-copy` on Wayland, else `xclip` or `xsel`.
pub fn copy_to_clipboard(text: &str) -> std::io::Result<()> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    let mut tools: Vec<Command> = Vec::new();
    if wayland {
        tools.push(Command::new("wl-copy"));
    }
    let mut xclip = Command::new("xclip");
    xclip.args(["-selection", "clipboard"]);
    tools.push(xclip);
    let mut xsel = Command::new("xsel");
    xsel.arg("-ib");
    tools.push(xsel);
    let mut last = std::io::Error::other("no clipboard tool (wl-copy, xclip or xsel)");
    for tool in tools {
        match super::feed_text(tool, text) {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
    }
    Err(last)
}
