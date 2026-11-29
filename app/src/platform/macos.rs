//! The app on macOS (Apple Silicon, Metal).
use crate::build_info::Build;
use muda::{AboutMetadata, Menu, PredefinedMenuItem, Submenu};
use std::path::PathBuf;
use std::process::{Child, Command};
use winit::window::WindowAttributes;

/// What the primary shortcut modifier is called in a menu: Cmd, where Linux uses Ctrl.
pub const PRIMARY_MODIFIER: &str = "Cmd";

/// The primary modifier is the Command key (winit's "super"), and Control is left to the system.
pub const PRIMARY_IS_CMD: bool = true;

/// The folder the app remembers its settings in: `~/Library/Application Support/ScopeCreep`. None without `HOME`.
pub fn settings_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|v| !v.is_empty())?;
    Some(
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("ScopeCreep"),
    )
}

/// The Python to run the Resolve helper under. Resolve on a Mac has no Python of its own, so this is the system's
/// `python3` (Apple's, from the Command Line Tools). The helper finds Resolve's scripting module
/// (`/Library/Application Support/Blackmagic Design/DaVinci Resolve/Developer/Scripting/Modules`) and
/// `fusionscript.so` (in Resolve's app bundle) itself, as on Windows.
pub fn resolve_python() -> PathBuf {
    PathBuf::from("/usr/bin/python3")
}

/// The variable that makes the helper start its parent watcher (app/resolve/colour_setup_helper.py).
const WATCH_PARENT_ENV: &str = "SCOPECREEP_HELPER_WATCH_PARENT";

/// Start the Resolve helper's process so it dies with the app, even when the app is killed. macOS has no
/// parent-death signal, so the helper starts a small watcher process of its own that kills it once the app is
/// gone (the way a bouncer outside a club closes it when the owner leaves: a helper stuck inside a Resolve call
/// could not leave by itself). The standard library's children inherit only the descriptors marked to be.
pub fn spawn_tied_to_app(command: &mut Command) -> std::io::Result<Child> {
    command.env(WATCH_PARENT_ENV, "1").spawn()
}

/// Start the system's opener on `url`.
pub fn open_url(url: &str) -> std::io::Result<Child> {
    Command::new("open").arg(url).spawn()
}

/// Open a downloaded Installer (a `.pkg`) with `open`, which starts Apple's Installer on it; the Installer asks
/// for the administrator password it needs to write to `/Applications`. Returns once `open` has handed it over
/// (or failed); it does not wait for the Installer (ADR 0055).
pub fn open_installer(path: &std::path::Path) -> std::io::Result<()> {
    let status = Command::new("open").arg(path).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "macOS would not open the Installer ({status})"
        )))
    }
}

/// The window's platform attributes: none needed. winit gives the Window the screen's backing scale (2 on a
/// Retina display), so the Window's scale factor is 2 there and every size in the app follows it.
pub fn window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    attributes
}

/// The graphics backend: Metal, the only one a Mac has. `WGPU_BACKEND` still overrides it, for trying another.
pub fn graphics(mut descriptor: wgpu::InstanceDescriptor) -> wgpu::InstanceDescriptor {
    descriptor.backends = wgpu::Backends::METAL;
    descriptor
}

/// The operating system's family, as the Report's OS row says it.
pub const OS_NAME: &str = "macOS";

/// What `program` with `args` printed, trimmed; None when it failed or printed nothing.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

/// The macOS version (`sw_vers`), or "unknown".
pub fn os_version() -> String {
    run("sw_vers", &["-productVersion"]).unwrap_or_else(|| "unknown".to_string())
}

/// The processor's name (`sysctl`), or "unknown".
pub fn cpu_name() -> String {
    run("sysctl", &["-n", "machdep.cpu.brand_string"]).unwrap_or_else(|| "unknown".to_string())
}

/// Put `text` on the clipboard with `pbcopy`.
pub fn copy_to_clipboard(text: &str) -> std::io::Result<()> {
    super::feed_text(Command::new("pbcopy"), text)
}

/// The app menu in the system menu bar, kept alive for as long as the app runs.
pub struct AppMenu {
    _menu: Menu,
}

/// Put the standard macOS app menu in the system menu bar: About ScopeCreep, Hide, Hide Others, Show All and
/// Quit ScopeCreep (Cmd+Q). The app's own menu bar stays inside the Window. Call it on the main thread once the
/// event loop has started, so it replaces the default menu winit makes.
pub fn install_app_menu() -> Option<AppMenu> {
    let menu = Menu::new();
    let app = Submenu::new("ScopeCreep", true);
    let about = AboutMetadata {
        name: Some("ScopeCreep".into()),
        version: Some(Build::current().version),
        copyright: Some("Copyright Tom Zandt-Valentine".into()),
        website: Some("https://github.com/TomZandt/ScopeCreep".into()),
        website_label: Some("ScopeCreep on GitHub".into()),
        ..Default::default()
    };
    app.append_items(&[
        &PredefinedMenuItem::about(Some("About ScopeCreep"), Some(about)),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::hide(None),
        &PredefinedMenuItem::hide_others(None),
        &PredefinedMenuItem::show_all(None),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::quit(Some("Quit ScopeCreep")),
    ])
    .ok()?;
    menu.append(&app).ok()?;
    menu.init_for_nsapp();
    Some(AppMenu { _menu: menu })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helper_is_started_with_its_parent_watcher_on() {
        let mut command = Command::new("/usr/bin/true");
        let mut child = spawn_tied_to_app(&mut command).unwrap();
        child.wait().unwrap();
        let on = command
            .get_envs()
            .any(|(k, v)| k == WATCH_PARENT_ENV && v == Some(std::ffi::OsStr::new("1")));
        assert!(on);
    }
}
